//! Run the prebuilt optimized private harness without recursive Cargo.

use std::process::Command;
use std::time::{Duration, Instant};

fn main() {
    let Some(harness) = std::env::var_os("SOUNDPAD_M7_BENCH_HARNESS") else {
        // All-target test jobs also invoke custom bench binaries.
        println!("Use scripts/m7-bench.ps1 to build and run the private benchmark harness.");
        return;
    };
    let mut child = Command::new(harness)
        .args([
            "--ignored",
            "--exact",
            "test_support::benchmark::m7_bench_samples",
            "--nocapture",
        ])
        .spawn()
        .expect("start private benchmark harness");
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                assert!(status.success(), "private benchmark harness failed");
                return;
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => break,
        }
    }
    let _ = child.kill();
    let reap = Instant::now() + Duration::from_secs(5);
    while Instant::now() < reap {
        if matches!(child.try_wait(), Ok(Some(_))) {
            panic!("private benchmark harness exceeded its supervisor budget");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("private benchmark harness reap unconfirmed");
}
