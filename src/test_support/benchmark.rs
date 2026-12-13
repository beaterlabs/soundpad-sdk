//! Dependency-free measurements of synthetic codec, queue, and native I/O.

use std::future::Future;
use std::hint::black_box;
use std::sync::{Arc, Mutex};
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

use crate::client::tests::mock_transport::MockTransport;
use crate::protocol::{
    command::CommandId,
    limits::ProtocolLimits,
    response::{ParsedResponse, parse_response},
};
use crate::{Client, ClientConfig};

const RUNS: usize = 5;
const SAMPLES: usize = 1_000;
const WARMUP: usize = 32;
const LANES: usize = 16;

fn report(name: &str, run: usize, bytes: usize, mut samples: Vec<Duration>, elapsed: Duration) {
    samples.sort_unstable();
    let count = samples.len();
    assert!(count > 0);
    let quantile = |pct: usize| samples[(pct * count).div_ceil(100) - 1].as_nanos();
    println!(
        "{name} run={run} bytes={bytes} n={count} p50_ns={} p95_ns={} p99_ns={} rate_per_s={:.1}",
        quantile(50),
        quantile(95),
        quantile(99),
        count as f64 / elapsed.as_secs_f64()
    );
}

fn codec(name: &str, id: CommandId, frame: &[u8], count: usize) {
    let limits = ProtocolLimits::default();
    for _ in 0..WARMUP {
        black_box(parse_response(id, black_box(frame), &limits).unwrap());
    }
    for run in 0..RUNS {
        let mut samples = Vec::with_capacity(count);
        let batch = Instant::now();
        for _ in 0..count {
            let start = Instant::now();
            let parsed = parse_response(id, black_box(frame), &limits).unwrap();
            samples.push(start.elapsed());
            black_box(parsed);
        }
        report(name, run + 1, frame.len(), samples, batch.elapsed());
    }
}

async fn queue_batch(client: &Client, count: usize) -> Duration {
    let start = Instant::now();
    for offset in (0..count).step_by(LANES) {
        let mut callers = Vec::new();
        for _ in 0..(count - offset).min(LANES) {
            let mut ping = Box::pin(client.ping());
            assert!(
                ping.as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
            callers.push(ping);
        }
        for caller in callers {
            caller.await.unwrap();
        }
    }
    start.elapsed()
}

async fn queue() {
    let times = Arc::new(Mutex::new(Vec::with_capacity(SAMPLES)));
    let measured = times.clone();
    let mock = Arc::new(MockTransport::new().with_responder(move |id, _| {
        assert_eq!(id, CommandId::Rc41);
        measured.lock().unwrap().push(Instant::now());
        ParsedResponse::Ack
    }));
    let client = Client::connect_with_backend(ClientConfig::default(), mock)
        .await
        .unwrap();
    queue_batch(&client, WARMUP).await;
    times.lock().unwrap().clear();
    for run in 0..RUNS {
        let mut samples = Vec::with_capacity(SAMPLES);
        let whole = Instant::now();
        for offset in (0..SAMPLES).step_by(LANES) {
            let n = (SAMPLES - offset).min(LANES);
            let admitted = Instant::now();
            queue_batch(&client, n).await;
            samples.extend(times.lock().unwrap().drain(..).map(|t| t - admitted));
        }
        assert_eq!(samples.len(), SAMPLES);
        report(
            "queue_admission_batch_to_responder",
            run + 1,
            b"IsAlive()".len(),
            samples,
            whole.elapsed(),
        );
    }
    client.shutdown().await.unwrap();
}

#[cfg(windows)]
async fn pipe() {
    use crate::transport::windows::{
        engine::TestOwnerHooks, retirement::RetirementCoordinator, tests::fake_server,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    let baseline = fake_server::process_handle_count().unwrap();
    let server = fake_server::spawn_lifecycle_fake_server("m7_benchmark").unwrap();
    let coord = RetirementCoordinator::new();
    let writes = Arc::new(AtomicUsize::new(0));
    let backend = fake_server::TestPipeTransportBackend::new_with_hooks(
        server.pipe_name(),
        coord.clone(),
        TestOwnerHooks {
            write_call_counter: Some(writes.clone()),
            ..TestOwnerHooks::default()
        },
    );
    let (client, worker, _) =
        Client::connect_for_abort_test(ClientConfig::default(), Arc::new(backend))
            .await
            .unwrap();
    let connected = fake_server::process_handle_count().unwrap();
    for _ in 0..WARMUP {
        client.ping().await.unwrap();
    }
    for run in 0..RUNS {
        let mut samples = Vec::with_capacity(SAMPLES);
        let whole = Instant::now();
        for _ in 0..SAMPLES {
            let start = Instant::now();
            client.ping().await.unwrap();
            samples.push(start.elapsed());
        }
        report(
            "native_fake_round_trip",
            run + 1,
            b"IsAlive()".len(),
            samples,
            whole.elapsed(),
        );
    }
    client.shutdown().await.unwrap();
    worker.await.unwrap();
    assert_eq!(coord.snapshot(), Ok((None, None, false)));
    assert_eq!(writes.load(Ordering::Acquire), WARMUP + SAMPLES * RUNS);
    server.stop_and_join();
    fake_server::wait_handle_baseline(baseline);
    println!(
        "native_fake_process_handles baseline={baseline} connected={connected} settled={}",
        fake_server::process_handle_count().unwrap()
    );
}

#[test]
#[ignore = "synthetic performance measurement, run through the sdk benchmark driver"]
fn m7_bench_samples() {
    println!(
        "sdk synthetic benchmark os={} arch={} lanes={LANES} warmup={WARMUP}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    codec("parse_scalar", CommandId::Rc18, b"12345", SAMPLES);
    let mut xml = String::from("<Soundlist>");
    for index in 1..=200 {
        use std::fmt::Write;
        write!(
            xml,
            "<Sound index=\"{index}\" title=\"synthetic fixture\"/>"
        )
        .unwrap();
    }
    xml.push_str("</Soundlist>");
    codec("parse_structured", CommandId::Rc23, xml.as_bytes(), SAMPLES);
    let capacity = ProtocolLimits::DEFAULT_MAX_RESPONSE_BYTES;
    codec(
        "parse_cap_adjacent",
        CommandId::Rc26,
        &vec![b'x'; capacity - 1],
        50,
    );
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            queue().await;
            #[cfg(windows)]
            pipe().await;
        });
}

// One workload per child so process-wide counters have an unambiguous scope.
#[cfg(windows)]
#[test]
#[ignore = "synthetic Windows child for scripts/m8-profile.ps1"]
fn m8_profile() {
    let workload = std::env::var("SOUNDPAD_M8_WORKLOAD").unwrap();
    let parse = |id, frame: &[u8], count| {
        let limits = ProtocolLimits::default();
        for _ in 0..count {
            black_box(parse_response(id, black_box(frame), &limits).unwrap());
        }
    };
    match workload.as_str() {
        "scalar" => parse(CommandId::Rc18, b"12345", 10_000_000),
        "xml" => {
            let mut xml = String::from("<Soundlist>");
            for i in 1..=1200 {
                use std::fmt::Write;
                write!(
                    xml,
                    r#"<Sound index="{i}" title="café 日本語 🎵" artist="" tag="x &amp; y"/>"#
                )
                .unwrap();
            }
            xml.push_str("</Soundlist>");
            assert!(xml.len() > 65_536);
            parse(CommandId::Rc23, xml.as_bytes(), 1000);
        }
        "text" => parse(
            CommandId::Rc26,
            &vec![b'x'; ProtocolLimits::DEFAULT_MAX_RESPONSE_BYTES - 1],
            250,
        ),
        "queue" | "pipe" => {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    if workload == "queue" {
                        for _ in 0..50 {
                            queue().await;
                        }
                    } else {
                        for _ in 0..5 {
                            pipe().await;
                        }
                    }
                });
        }
        _ => panic!("unrecognized synthetic workload"),
    }
    println!("M8 completed {workload}");
}
