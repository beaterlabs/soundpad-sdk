//! Direct libtest child supervision independent of Tokio and native waits.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, Once, mpsc};
use std::time::{Duration, Instant};

#[cfg(windows)]
pub(crate) const NATIVE_BUDGET: Duration = Duration::from_secs(180);
const POLL: Duration = Duration::from_millis(25);
const REAP_BUDGET: Duration = Duration::from_secs(5);
const EVENT_LIMIT: usize = 256;
const LINE_LIMIT: usize = 256;
const SUPERVISED: &str = "SOUNDPAD_M7_SUPERVISED";

#[derive(Debug, Default)]
struct Trace {
    started: bool,
    completed: bool,
    events: VecDeque<(u16, u64)>,
}

impl Trace {
    fn record(&mut self, line: &[u8]) {
        self.started |= line == b"running 1 test";
        self.completed |= line.starts_with(b"test result: ok. 1 passed; 0 failed; 0 ignored;");
        if let Some((phase, value)) = std::str::from_utf8(line)
            .ok()
            .and_then(|line| line.strip_prefix("M7:"))
            .and_then(|line| line.split_once(':'))
            && let (Ok(phase), Ok(value)) = (phase.parse::<u16>(), value.parse::<u64>())
        {
            if self.events.len() == EVENT_LIMIT {
                self.events.pop_front();
            }
            self.events.push_back((phase, value));
        }
    }
}

pub(crate) fn event(phase: u16, value: u64) {
    let _ = writeln!(std::io::stdout().lock(), "\nM7:{phase}:{value}");
}

pub(crate) fn child_mode(selector: &str) -> Option<OsString> {
    let mode = std::env::var_os(selector)?;
    if std::env::var_os(SUPERVISED).as_deref() == Some("1".as_ref()) {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            std::panic::set_hook(Box::new(|info| {
                if let Some(location) = info.location() {
                    // No panic payload or file path leaves the child.
                    event(
                        900,
                        (u64::from(location.line()) << 32) | u64::from(location.column()),
                    );
                }
            }));
        });
        Some(mode)
    } else {
        None
    }
}

fn read_trace(reader: impl Read, trace: &Mutex<Trace>) -> std::io::Result<()> {
    let mut reader = BufReader::new(reader);
    let mut line = [0; LINE_LIMIT];
    let mut used = 0;
    let mut oversize = false;
    loop {
        let bytes = reader.fill_buf()?;
        if bytes.is_empty() {
            return Ok(());
        }
        let count = bytes.len();
        for &byte in bytes {
            if byte == b'\n' {
                if !oversize {
                    let line = &line[..used];
                    trace
                        .lock()
                        .expect("trace lock")
                        .record(line.strip_suffix(b"\r").unwrap_or(line));
                }
                used = 0;
                oversize = false;
            } else if used < LINE_LIMIT {
                line[used] = byte;
                used += 1;
            } else {
                oversize = true;
            }
        }
        reader.consume(count);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Spawn,
    Capture,
    Wait,
    Timeout,
    Reap,
    Exit(Option<i32>),
    WrongTest,
}

fn wait_until(child: &mut Child, deadline: Instant) -> std::io::Result<Option<ExitStatus>> {
    loop {
        let status = child.try_wait()?;
        let now = Instant::now();
        if let Some(status) = status {
            return Ok((now <= deadline).then_some(status));
        }
        let remaining = deadline.saturating_duration_since(now);
        if remaining.is_zero() {
            return Ok(None);
        }
        std::thread::sleep(remaining.min(POLL));
    }
}

fn stop_and_reap(child: &mut Child) -> Result<(), Failure> {
    // A child may exit between the last poll and kill. Reap is authoritative.
    let _ = child.kill();
    match wait_until(child, Instant::now() + REAP_BUDGET) {
        Ok(Some(_)) => Ok(()),
        _ => Err(Failure::Reap),
    }
}

fn supervise(
    name: &str,
    selector: (&str, &str),
    budget: Duration,
    trace: &Arc<Mutex<Trace>>,
) -> Result<(), Failure> {
    if std::env::var_os(SUPERVISED).as_deref() == Some("1".as_ref()) {
        return Err(Failure::WrongTest);
    }
    let exe = std::env::current_exe().map_err(|_| Failure::Spawn)?;
    let deadline = Instant::now() + budget;
    let mut child = Command::new(exe)
        .env(selector.0, selector.1)
        .env(SUPERVISED, "1")
        .args([
            "--exact",
            name,
            "--nocapture",
            "--test-threads=1",
            "--color=never",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Spawn)?;
    let stdout = child.stdout.take().expect("piped stdout");
    let (tx, rx) = mpsc::sync_channel(1);
    let reader_trace = Arc::clone(trace);
    if std::thread::Builder::new()
        .name("m7-child-trace".into())
        .spawn(move || {
            let _ = tx.send(read_trace(stdout, &reader_trace).is_ok());
        })
        .is_err()
    {
        stop_and_reap(&mut child)?;
        return Err(Failure::Capture);
    }
    let outcome = match wait_until(&mut child, deadline) {
        Ok(Some(status)) if status.success() => Ok(()),
        Ok(Some(status)) => Err(Failure::Exit(status.code())),
        outcome => {
            stop_and_reap(&mut child)?;
            Err(if outcome.is_ok() {
                Failure::Timeout
            } else {
                Failure::Wait
            })
        }
    };
    // Check for EOF boundedly, including if a child accidentally left stdout open.
    let capture = rx.recv_timeout(REAP_BUDGET);
    outcome?;
    if capture != Ok(true) {
        return Err(Failure::Capture);
    }
    let trace = trace.lock().expect("completed trace reader lock");
    if trace.started && trace.completed {
        Ok(())
    } else {
        Err(Failure::WrongTest)
    }
}

pub(crate) fn isolated(name: &str, selector: (&str, &str), budget: Duration) {
    let trace = Arc::new(Mutex::new(Trace::default()));
    if let Err(reason) = supervise(name, selector, budget, &trace) {
        panic!(
            "isolated synthetic test {name}: {reason:?}; trace={:?}",
            trace.try_lock().ok().as_deref()
        );
    }
    if std::env::var_os("SOUNDPAD_M7_TRACE").is_some() {
        println!(
            "isolated synthetic test {name}: {:?}",
            trace.try_lock().ok().as_deref()
        );
    }
}

#[test]
fn m7_watchdog_child_behaviors() {
    match child_mode("SOUNDPAD_M7_WATCHDOG_TEST")
        .as_deref()
        .and_then(|m| m.to_str())
    {
        Some("ok") => {
            event(1, 42);
            for i in 0..1_024 {
                event(2, i);
            }
            println!("{}", "synthetic-private-marker".repeat(1_000));
        }
        Some("panic") => panic!("intentional synthetic child panic marker"),
        Some("stalled_runtime") => tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                event(3, 1);
                loop {
                    std::thread::park();
                }
            }),
        #[cfg(windows)]
        Some("stalled_peer" | "panicking_peer") => {
            let stalled =
                child_mode("SOUNDPAD_M7_WATCHDOG_TEST").as_deref() == Some("stalled_peer".as_ref());
            crate::transport::windows::tests::fake_server::exercise_watchdog_peer(stalled);
        }
        Some("recursive") => {
            let trace = Arc::new(Mutex::new(Trace::default()));
            assert_eq!(
                supervise(
                    "test_support::watchdog::m7_watchdog_child_behaviors",
                    ("SOUNDPAD_M7_WATCHDOG_TEST", "ok"),
                    Duration::from_secs(1),
                    &trace,
                ),
                Err(Failure::WrongTest),
            );
        }
        _ => {}
    }
}

#[test]
fn m7_watchdog_checks_exact_selection_output_exit_and_reap() {
    const ENV: &str = "SOUNDPAD_M7_WATCHDOG_TEST";
    const TEST: &str = "test_support::watchdog::m7_watchdog_child_behaviors";
    let trace = Arc::new(Mutex::new(Trace::default()));
    let budget = Duration::from_secs(10);
    assert_eq!(supervise(TEST, (ENV, "ok"), budget, &trace), Ok(()));
    let observed = trace.lock().unwrap();
    assert_eq!(observed.events.len(), EVENT_LIMIT);
    assert_eq!(observed.events.back(), Some(&(2, 1_023)));
    assert!(!format!("{observed:?}").contains("synthetic-private-marker"));
    drop(observed);
    let trace = Arc::new(Mutex::new(Trace::default()));
    assert_eq!(
        supervise("m7_missing_child", (ENV, "ok"), budget, &trace),
        Err(Failure::WrongTest)
    );
    assert!(matches!(
        supervise(TEST, (ENV, "panic"), budget, &trace),
        Err(Failure::Exit(_))
    ));
    assert!(
        trace
            .lock()
            .unwrap()
            .events
            .iter()
            .any(|(phase, _)| *phase == 900)
    );
    let trace = Arc::new(Mutex::new(Trace::default()));
    assert_eq!(
        supervise(
            TEST,
            (ENV, "stalled_runtime"),
            Duration::from_secs(2),
            &trace
        ),
        Err(Failure::Timeout)
    );
    assert_eq!(trace.lock().unwrap().events.front(), Some(&(3, 1)));

    let trace = Arc::new(Mutex::new(Trace::default()));
    assert_eq!(supervise(TEST, (ENV, "recursive"), budget, &trace), Ok(()));
    #[cfg(windows)]
    {
        let trace = Arc::new(Mutex::new(Trace::default()));
        assert_eq!(
            supervise(TEST, (ENV, "stalled_peer"), Duration::from_secs(2), &trace),
            Err(Failure::Timeout)
        );
        assert_eq!(
            trace.lock().unwrap().events,
            VecDeque::from([(3, 2), (3, 3)])
        );
        let trace = Arc::new(Mutex::new(Trace::default()));
        assert!(matches!(
            supervise(TEST, (ENV, "panicking_peer"), budget, &trace),
            Err(Failure::Exit(_))
        ));
        assert_eq!(
            trace
                .lock()
                .unwrap()
                .events
                .iter()
                .filter(|(phase, _)| *phase == 900)
                .count(),
            2
        );
    }
}

#[test]
fn m7_watchdog_never_accepts_a_late_observation() {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "m7_nonexistent"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    assert!(
        wait_until(&mut child, Instant::now() + Duration::from_secs(5))
            .unwrap()
            .is_some()
    );
    assert!(
        wait_until(&mut child, Instant::now() - Duration::from_millis(1))
            .unwrap()
            .is_none()
    );
}
