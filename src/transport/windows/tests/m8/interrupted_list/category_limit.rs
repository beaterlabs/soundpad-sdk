//! P04/P09 read-only local response-limit experiment. No process interruption.
#![forbid(unsafe_code)]

use super::*;
use crate::transport::policy::DEFAULT_READ_CHUNK_BYTES;
use crate::{CategoryTree, DeliveryCertainty, ErrorStage, ProtocolFailureKind};

pub(super) const CAP: usize = 256 * 1024;

pub(super) fn check(
    result: Result<CategoryTree, crate::Error>,
    reads: usize,
) -> Result<crate::Error, Failure> {
    let loss = result
        .err()
        .ok_or(Failure::Check("category response fit"))?;
    println!("P09 category cap={CAP} read_preparations={reads} loss={loss}");
    if loss.kind() != &ErrorKind::Protocol(ProtocolFailureKind::ResponseTooLarge)
        || loss.command() != Some("GetCategories")
        || loss.stage() != ErrorStage::Read
        || loss.delivery_certainty() != DeliveryCertainty::MayHaveExecuted
        || loss.win32_code().is_some()
        || reads != CAP / DEFAULT_READ_CHUNK_BYTES
    {
        return Err(Failure::Query(loss));
    }
    Ok(loss)
}

#[test]
fn native_category_limit_recovery() {
    for len in [CAP - 1, CAP, CAP + 1, 276_296] {
        let (retired, wait) = mpsc::sync_channel(1);
        let (ready, resume) = tokio::sync::oneshot::channel();
        let server = spawn_fake_server(
            "category_limit",
            ServerPipeSpec {
                out_buffer_bytes: 524_288,
                ..ServerPipeSpec::default()
            },
            move |pipe, cancel, stop, obs| {
                let prefix = "<Categories><Category index=\"1\" icon=\"";
                let suffix = "\"/></Categories>";
                let xml = format!(
                    "{prefix}{}{suffix}",
                    "a".repeat(len - prefix.len() - suffix.len())
                );
                assert_eq!(xml.len(), len);
                let mut serve = |reconnected| {
                    assert!(pipe.accept_overlapped(cancel, 5000).unwrap());
                    let mut exchange = |command: &[u8], reply: &[u8]| {
                        let got = pipe
                            .read_single_message(cancel, 4096, 5000)
                            .unwrap()
                            .unwrap();
                        assert_eq!(got, command);
                        obs.lock().unwrap().received_messages.push(got);
                        pipe.write_single_message(cancel, reply, 5000).unwrap();
                    };
                    if reconnected {
                        exchange(b"GetVersion()", b"4.0.35");
                    }
                    for (request, response) in IDENTITY {
                        exchange(request, response);
                    }
                    if !reconnected {
                        exchange(b"GetPlayStatus()", b"STOPPED");
                        exchange(b"GetRecordingPositionInMs()", b"0");
                    }
                    exchange(b"GetSoundFileCount()", b"1201");
                    if !reconnected {
                        exchange(b"GetCategories(true, true)", xml.as_bytes());
                        if len > CAP {
                            wait.recv_timeout(WAIT).unwrap();
                            pipe.disconnect();
                        }
                    }
                };
                serve(false);
                if len > CAP {
                    ready.send(()).unwrap();
                    serve(true);
                }
                while !stop.load(Ordering::Acquire) {
                    let _ = cancel.wait_bounded(50);
                }
            },
        )
        .unwrap();
        let outcome = runtime().block_on(exercise(
            server.pipe_name(),
            Experiment::CategoryLimit,
            async move {
                retired.try_send(()).is_ok()
                    && matches!(tokio::time::timeout(WAIT, resume).await, Ok(Ok(())))
            },
        ));
        let ledger = server.observation().received_messages;
        server.stop_and_join();
        if len > CAP {
            outcome.unwrap();
            assert_eq!(ledger.len(), 20);
        } else {
            assert!(matches!(
                outcome,
                Err(Failure::Check("category response fit"))
            ));
            assert_eq!(ledger.len(), 11);
        }
        assert_eq!(
            ledger
                .iter()
                .filter(|r| r.as_slice() == b"GetCategories(true, true)")
                .count(),
            1
        );
    }
}

#[test]
#[ignore = "one approved read-only cap experiment on the verified 1201-entry Steam fixture"]
fn member_response_limit() {
    use std::io::Write;
    let setting = |key| std::env::var(key).expect("missing lab setting");
    assert!(setting("SOUNDPAD_M8_PROFILE") == "steam-paid");
    assert!(setting("SOUNDPAD_M8_BUILD") == "4.0.35");
    assert!(setting("SOUNDPAD_M8_SCOPE") == "control-inventory");
    assert!(setting("SOUNDPAD_M8_LAYOUT") == "member");
    assert!(setting("SOUNDPAD_M8_LIMIT") == "category-once");
    let clips = setting("SOUNDPAD_M8_CLIPS");
    assert!(crate::test_support::m8::valid_corpus(&clips));
    for key in [
        "APPROVAL",
        "STEP",
        "COUNT",
        "P09",
        "SCRATCH",
        "SELECTION",
        "SESSION",
        "SEARCH_VIEW",
    ] {
        assert!(std::env::var_os(format!("SOUNDPAD_M8_{key}")).is_none());
    }
    let journal = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("m8-{clips}-category-limit.journal"));
    let mut file = std::fs::File::create_new(journal).expect("spent case or unavailable journal");
    writeln!(file, "reserved category limit {CAP}").unwrap();
    file.sync_all().unwrap();
    let outcome = runtime().block_on(exercise(
        DEFAULT_PIPE_NAME,
        Experiment::CategoryLimit,
        async { true },
    ));
    writeln!(file, "result={outcome:?}").unwrap();
    file.sync_all().unwrap();
    outcome.unwrap();
}
