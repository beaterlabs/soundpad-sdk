//! Public M5 calls over isolated message-mode Windows pipes.

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use crate::transport::windows::engine::TestOwnerHooks;
use crate::transport::windows::retirement::RetirementCoordinator;
use crate::{Client, ClientConfig, DeliveryCertainty, ErrorKind, ProtocolFailureKind, Volume};

use super::fake_server::{
    TestPipeTransportBackend, spawn_fake_server, spawn_pending_read_fake_server,
};
use super::ffi::ServerPipeSpec;

#[test]
fn m5_native_mixed_calls_use_message_framing_and_bounded_structured_parsing() {
    let server = spawn_fake_server(
        "m5_wrappers",
        ServerPipeSpec::default(),
        |pipe, cancel, _, observations| {
            if !pipe.accept_overlapped(cancel, 3000).unwrap_or(false) {
                return;
            }
            for response in [
                b"<Soundlist><Sound index=\"3\" title=\"fixture\"/></Soundlist>".as_slice(),
                b"R-200",
                b"<Soundlist><Sound index=\"x\"/></Soundlist>",
                b"37",
                &[b'x'; 129],
            ] {
                let Ok(Some(command)) = pipe.read_single_message(cancel, 4096, 3000) else {
                    return;
                };
                observations.lock().unwrap().received_messages.push(command);
                if pipe.write_single_message(cancel, response, 3000).is_err() {
                    return;
                }
            }
        },
    )
    .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let retirement = RetirementCoordinator::new();
    let backend = Arc::new(TestPipeTransportBackend::new(
        server.pipe_name(),
        retirement.clone(),
    ));
    runtime.block_on(async {
        let config = ClientConfig::default()
            .with_max_response_bytes(128)
            .unwrap();
        let client = Client::connect_with_backend(config, backend).await.unwrap();
        let list = client.sound_list().await.unwrap();
        assert_eq!(list.sounds()[0].index().get(), 3);
        assert_eq!(list.sounds()[0].title(), Some("fixture"));
        client
            .set_volume(Volume::try_new(37).unwrap())
            .await
            .unwrap();
        let malformed = client.sound_list().await.unwrap_err();
        assert_eq!(
            malformed.kind(),
            &ErrorKind::Protocol(ProtocolFailureKind::InvalidXml)
        );
        assert_eq!(
            malformed.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        assert_eq!(client.volume().await.unwrap().get(), 37);
        let oversized = client.sound_list().await.unwrap_err();
        assert_eq!(
            oversized.kind(),
            &ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge)
        );
        assert_eq!(
            oversized.delivery_certainty(),
            DeliveryCertainty::MayHaveExecuted
        );
        client.shutdown().await.unwrap();
    });
    assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
    assert_eq!(
        server.observation().received_messages,
        [
            b"GetSoundlist()".as_slice(),
            b"SetVolume(37)",
            b"GetSoundlist()",
            b"GetVolume()",
            b"GetSoundlist()"
        ]
    );
    server.stop_and_join();
}

#[test]
fn m5_native_dropped_mutation_before_submission_does_not_write() {
    let (server, received) = spawn_pending_read_fake_server("m5_cancel_mutation").unwrap();
    let retirement = RetirementCoordinator::new();
    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let release_rx = std::sync::Mutex::new(release_rx);
    let writes = Arc::new(AtomicUsize::new(0));
    let hooks = TestOwnerHooks {
        write_call_counter: Some(writes.clone()),
        on_before_native_submission: Some(Arc::new(move |_| {
            let _ = entered_tx.send(());
            let _ = release_rx
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5));
        })),
        ..TestOwnerHooks::default()
    };
    let backend = Arc::new(TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        retirement.clone(),
        hooks,
    ));
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let client = runtime
        .block_on(Client::connect_with_backend(
            ClientConfig::default(),
            backend,
        ))
        .unwrap();
    let other = client.clone();
    let mutation = runtime.spawn(async move { other.toggle_mute().await });
    entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    mutation.abort();
    assert!(runtime.block_on(mutation).unwrap_err().is_cancelled());
    release_tx.send(()).unwrap();
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(2), async {
            while client
                .shared_for_test()
                .accounting_snapshot()
                .active_in_flight
            {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("worker settles the aborted mutation before shutdown");
    });
    assert_eq!(writes.load(Ordering::Acquire), 0);
    assert!(received.try_recv().is_err());
    runtime.block_on(client.shutdown()).unwrap();
    assert_eq!(retirement.snapshot().unwrap(), (None, None, false));
    server.stop_and_join();
}
