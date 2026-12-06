//! Shared oracle for sustained scripted and native fake-peer workloads.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Waker};

use crate::protocol::{limits::ProtocolLimits, response::parse_response};
use crate::{
    Client, ClientConfig, Evidence, RemoteControlVersion, SessionEdition, SoundIndex, SoundRange,
};

use super::mock_transport::MockTransport;

const OPERATIONS: usize = 1_000;
const CLONES: usize = 16;
pub(crate) const M7_SCHEDULES: [(usize, usize); 3] = [(1, 0), (17, 113), (31, 697)];

pub(crate) fn response(request: &[u8], titles: &AtomicUsize) -> Vec<u8> {
    match request {
        b"GetTitleText()" => {
            format!("title-{}", titles.fetch_add(1, Ordering::Relaxed)).into_bytes()
        }
        b"GetRemoteControlVersion()" => b"1.1.2".to_vec(),
        b"GetVersion()" => b"4.0.35".to_vec(),
        b"IsTrial()" => b"0".to_vec(),
        request if request.starts_with(b"DoSearch(\"m7-") => b"R-200".to_vec(),
        request => {
            let range = std::str::from_utf8(request)
                .unwrap()
                .strip_prefix("GetSoundlist(")
                .unwrap()
                .strip_suffix(')')
                .unwrap();
            let (index, end) = range.split_once(',').unwrap();
            assert_eq!(index, end);
            format!("<Soundlist><Sound index=\"{index}\" title=\"sound-{index}\"/></Soundlist>")
                .into_bytes()
        }
    }
}

fn assert_empty(client: &Client) {
    let state = client.shared_for_test().accounting_snapshot();
    assert_eq!(state.reserved_slots, 0);
    assert_eq!(state.reserved_bytes, 0);
    assert_eq!(state.queued_len, 0);
    assert_eq!(state.queued_capacity_bytes, 0);
    assert_eq!(state.active_capacity_bytes, 0);
    assert!(!state.active_in_flight);
}

pub(crate) async fn run_mix(client: &Client, schedule: (usize, usize)) {
    let clients: Vec<_> = (0..CLONES).map(|_| client.clone()).collect();
    let mut titles = 0;
    let mut peak = (0, 0);
    for base in (0..OPERATIONS).step_by(CLONES) {
        let mut tasks = tokio::task::JoinSet::new();
        for (lane, caller) in clients
            .iter()
            .take((OPERATIONS - base).min(CLONES))
            .enumerate()
        {
            let id = ((base + lane) * schedule.0 + schedule.1) % OPERATIONS;
            let caller = caller.clone();
            let title = titles;
            titles += usize::from(id % 20 < 12);
            let mut call = Box::pin(async move {
                match id % 20 {
                    0..=11 => {
                        assert_eq!(caller.title_text().await.unwrap(), format!("title-{title}"))
                    }
                    12..=15 => {
                        let index = SoundIndex::new(i32::try_from(id + 1).unwrap()).unwrap();
                        let expected = format!("sound-{}", id + 1);
                        let list = caller
                            .sound_list_range(SoundRange::new(index, index).unwrap())
                            .await
                            .unwrap();
                        let [sound] = list.sounds() else {
                            panic!("expected one synthetic sound")
                        };
                        assert_eq!(sound.index(), index);
                        assert_eq!(sound.title(), Some(expected.as_str()));
                    }
                    16..=18 => caller.search(&format!("m7-{id}")).await.unwrap(),
                    _ => {
                        let refresh = caller.refresh_capabilities().await.unwrap();
                        let snap = refresh.snapshot();
                        assert_eq!(
                            snap.remote_control_version(),
                            Evidence::Observed(RemoteControlVersion::new(1, 1, 2))
                        );
                        assert_eq!(snap.edition(), Evidence::Observed(SessionEdition::NonTrial));
                        assert!(caller.is_current_capability_snapshot(snap));
                    }
                }
            });
            // Admit the first step in fixed FIFO order on the current-thread
            // runtime. Subsequent refresh steps can interleave normally.
            assert!(
                call.as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
            tasks.spawn(call);
        }
        let state = client.shared_for_test().accounting_snapshot();
        assert_eq!(state.reserved_slots, 0);
        assert_eq!(state.queued_len, (OPERATIONS - base).min(CLONES));
        peak.0 = peak.0.max(state.queued_len);
        peak.1 = peak.1.max(state.queued_capacity_bytes);
        while let Some(result) = tasks.join_next().await {
            result.unwrap();
        }
    }
    assert_eq!(titles, 600);
    assert_eq!(peak.0, CLONES);
    assert!((1..=CLONES * ProtocolLimits::DEFAULT_MAX_REQUEST_BYTES).contains(&peak.1));
    crate::test_support::watchdog::event(40, peak.0 as u64);
    crate::test_support::watchdog::event(41, peak.1 as u64);
    client.shutdown().await.unwrap();
    assert_empty(client);
}

pub(crate) fn assert_wire(mut actual: Vec<Vec<u8>>) {
    let mut expected = Vec::new();
    for id in 0..OPERATIONS {
        match id % 20 {
            0..=11 => expected.push(b"GetTitleText()".to_vec()),
            12..=15 => expected.push(format!("GetSoundlist({0},{0})", id + 1).into_bytes()),
            16..=18 => expected.push(format!("DoSearch(\"m7-{id}\")").into_bytes()),
            _ => expected.extend([
                b"GetRemoteControlVersion()".to_vec(),
                b"GetVersion()".to_vec(),
                b"IsTrial()".to_vec(),
            ]),
        }
    }
    assert_eq!(actual.len(), 1_100);
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
fn m7_workload_scripted_mixed_calls() {
    const CHILD: &str = "SOUNDPAD_M7_SCRIPTED_MIX";
    if crate::test_support::watchdog::child_mode(CHILD).is_none() {
        crate::test_support::watchdog::isolated(
            "client::tests::m7_workload::m7_workload_scripted_mixed_calls",
            (CHILD, "1"),
            std::time::Duration::from_secs(75),
        );
        return;
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            for schedule in M7_SCHEDULES {
                let titles = AtomicUsize::new(0);
                let mock = Arc::new(MockTransport::new().with_responder(move |id, bytes| {
                    parse_response(id, &response(bytes, &titles), &ProtocolLimits::default())
                        .unwrap()
                }));
                let (client, worker, _) =
                    Client::connect_for_abort_test(ClientConfig::default(), mock.clone())
                        .await
                        .unwrap();
                run_mix(&client, schedule).await;
                worker.await.unwrap();
                let snap = mock.snapshot();
                assert_eq!(snap.connect_calls, 1);
                assert_eq!(snap.completed_retires, 1);
                assert_eq!(snap.dropped_sessions, 1);
                assert_eq!(snap.live_or_retiring_sessions, 0);
                assert_wire(
                    snap.sent_commands
                        .into_iter()
                        .map(|(_, bytes)| bytes)
                        .collect(),
                );
            }
        });
}
