//! P08. Keep every synthetic peer in the parent while measuring only the SDK child.
#![forbid(unsafe_code)]

mod recovery;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::fake_server::{
    TestPipeTransportBackend, process_handle_count, spawn_fake_server, wait_handle_baseline,
};
use super::super::ffi::{ServerPipeSpec, TestPipeServer};
use crate::client::state::QueueAccountingSnapshot;
use crate::test_support::m8::{Plan, sustained_batch};
use crate::test_support::watchdog::{NATIVE_BUDGET, child_mode, event, isolated};
use crate::transport::windows::ffi::ManualResetEvent;
use crate::transport::windows::{engine::TestOwnerHooks, retirement::RetirementCoordinator};
use crate::{Client, ClientConfig, RemoteControlVersion};

const SESSIONS: usize = 10;
const BATCHES: usize = 250;
const GETTERS: [(&[u8], &[u8]); 4] = [
    (b"IsAlive()", b"R-200"),
    (b"GetVersion()", b"4.0.35"),
    (b"GetRemoteControlVersion()", b"1.1.2"),
    (b"IsTrial()", b"0"),
];
const CHILD: &str = "SOUNDPAD_M8_SYNTHETIC_PEERS";
const PREFIX: &str = r"\\.\pipe\soundpad-sdk-test-";

// Accept only the numeric part of a generated fake name. Never accept a caller's pipe path.
fn endpoint(token: &str) -> Option<String> {
    let (pid, seq) = token.split_once('-')?;
    let (pid, seq) = (pid.parse::<u32>().ok()?, seq.parse::<u64>().ok()?);
    (pid != 0 && seq != 0 && token == format!("{pid}-{seq}"))
        .then(|| format!("{PREFIX}{pid}-{seq}-p08"))
}

#[test]
fn only_generated_test_endpoints_are_accepted() {
    assert_eq!(endpoint("1-2").unwrap(), format!("{PREFIX}1-2-p08"));
    for invalid in [
        crate::transport::policy::DEFAULT_PIPE_NAME,
        "0-1",
        "1-0",
        "+1-2",
        "1-02",
        "1-2-3",
        "1-2\\other",
        "1-2\0",
    ] {
        assert!(endpoint(invalid).is_none());
    }
}

fn token(name: &str) -> &str {
    name.strip_prefix(PREFIX)
        .unwrap()
        .strip_suffix("-p08")
        .unwrap()
}

fn serve_batch(pipe: &mut TestPipeServer, cancel: &ManualResetEvent) {
    let mut seen = [false; GETTERS.len()];
    for _ in 0..GETTERS.len() {
        let request = pipe
            .read_single_message(cancel, 128, 5_000)
            .unwrap()
            .unwrap();
        let index = GETTERS.iter().position(|(q, _)| *q == request).unwrap();
        assert!(!std::mem::replace(&mut seen[index], true));
        pipe.write_single_message(cancel, GETTERS[index].1, 5_000)
            .unwrap();
    }
    assert!(seen.into_iter().all(|value| value));
}

fn assert_idle(state: QueueAccountingSnapshot) {
    // Invalidation advances the epoch. No reservations or payloads may remain.
    assert_eq!(
        state,
        QueueAccountingSnapshot {
            accepting_epoch: state.accepting_epoch,
            ..QueueAccountingSnapshot::default()
        }
    );
}

async fn session(name: String, baseline: u32) {
    let coordinator = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let backend = TestPipeTransportBackend::new_with_hooks(
        name,
        coordinator.clone(),
        TestOwnerHooks {
            write_call_counter: Some(writes.clone()),
            ..TestOwnerHooks::default()
        },
    );
    let (client, worker, shared) =
        Client::connect_for_abort_test(ClientConfig::default(), Arc::new(backend))
            .await
            .unwrap();
    let initial = coordinator.snapshot().unwrap();
    assert!(initial.0.is_some());
    let connected = process_handle_count().unwrap();
    event(112, u64::from(connected));
    assert!(connected > baseline);
    let plan = Plan::parse("steam-paid", "4.0.35", "sustained", None).unwrap();
    let rc = RemoteControlVersion::new(1, 1, 2);
    for _ in 0..BATCHES {
        sustained_batch(&client, &plan, rc).await.unwrap();
    }
    assert_eq!(coordinator.snapshot().unwrap(), initial);
    client.shutdown().await.unwrap();
    worker.await.unwrap();
    assert_eq!(coordinator.snapshot(), Ok((None, None, false)));
    assert_idle(shared.accounting_snapshot());
    let count = writes.load(Ordering::Acquire);
    event(113, count as u64);
    assert_eq!(count, BATCHES * GETTERS.len());
}

#[test]
fn sdk_child_returns_to_baseline_with_peers_in_parent() {
    if let Some(tokens) = child_mode(CHILD) {
        let names = tokens
            .to_str()
            .unwrap()
            .split(';')
            .map(endpoint)
            .collect::<Option<Vec<_>>>()
            .unwrap();
        assert_eq!(names.len(), SESSIONS);
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let baseline = process_handle_count().unwrap();
                event(110, u64::from(baseline));
                for (i, name) in names.into_iter().enumerate() {
                    event(111, (i + 1) as u64);
                    session(name, baseline).await;
                    // The worker has joined. No further runtime polling is needed for cleanup.
                    wait_handle_baseline(baseline);
                    let settled = process_handle_count().unwrap();
                    event(114, u64::from(settled));
                    assert_eq!(settled, baseline);
                }
            });
        return;
    }

    // Pre-create one endpoint per session. No disconnect/reaccept race or reuse of an old pipe.
    let mut peers = Vec::new();
    let completed = Arc::new(AtomicUsize::new(0));
    for _ in 0..SESSIONS {
        let done = completed.clone();
        let peer = spawn_fake_server(
            "p08",
            ServerPipeSpec::default(),
            move |pipe, cancel, stop, _| {
                if !pipe.accept_overlapped(cancel, 180_000).unwrap() {
                    return;
                }
                for _ in 0..BATCHES {
                    serve_batch(pipe, cancel);
                }
                done.fetch_add(1, Ordering::Release);
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(50);
                }
            },
        )
        .unwrap();
        peers.push(peer);
    }
    let tokens = peers
        .iter()
        .map(|peer| token(peer.pipe_name()))
        .collect::<Vec<_>>()
        .join(";");
    isolated(
        "transport::windows::tests::m8::resource_ownership::sdk_child_returns_to_baseline_with_peers_in_parent",
        (CHILD, &tokens),
        NATIVE_BUDGET,
    );
    for peer in peers {
        peer.stop_and_join();
    }
    assert_eq!(completed.load(Ordering::Acquire), SESSIONS);
}
