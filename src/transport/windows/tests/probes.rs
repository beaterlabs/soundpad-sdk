//! Opt-in read-only live Soundpad probes (requires explicit authorization).
//!
//! Strictly executes only the verified non-mutating matrix queries permitted
//! in M3 (`IsAlive`, `GetVersion`, `GetRemoteControlVersion`, `IsTrial`) and
//! records pipe mode, framing byte counts, and sanitized versions without
//! altering audio routes, settings, personal libraries, or registry values.

#![forbid(unsafe_code)]

use crate::error::TransportError;
use crate::protocol::command::Command;
use crate::protocol::response::ParsedResponse;
use crate::transport::policy::{SecurityQosMode, TransportConfig};
use crate::transport::windows::engine::PipeConnection;
use crate::transport::windows::retirement::RetirementCoordinator;

fn run_readonly_steam_probe(qos: SecurityQosMode) -> Result<(), TransportError> {
    let mut cfg = TransportConfig::default_provisional();
    cfg.qos = qos;
    let coord = RetirementCoordinator::new();
    // Production endpoint only (`DEFAULT_PIPE_NAME`) — arbitrary endpoint names
    // are restricted strictly to `#[cfg(test)]` fake-pipe tests.
    let mut conn = PipeConnection::connect_with_coordinator(cfg, &coord)?;

    let alive = conn.exchange(&Command::IsAlive)?;
    assert_eq!(alive.parsed, ParsedResponse::Ack);

    let rc = conn.exchange(&Command::GetRemoteControlVersion)?;
    let ver = conn.exchange(&Command::GetVersion)?;
    let trial = conn.exchange(&Command::IsTrial)?;

    // Note: prints ONLY sanitized protocol/pipe metadata, zero user paths or strings.
    println!(
        "LIVE_PROBE qos={qos:?} pipe_flags=0x{:X} server_out_buf={} server_in_buf={} read_mode=0x{:X} instances={} alive_bytes={} rc={:?} rc_bytes={} rc_chunks={} ver={:?} ver_bytes={} trial={:?} trial_bytes={}",
        rc.pipe_info.pipe_flags,
        rc.pipe_info.server_out_buffer_size,
        rc.pipe_info.server_in_buffer_size,
        rc.pipe_info.read_mode_flags,
        rc.pipe_info.current_instances,
        alive.metrics.logical_response_len,
        rc.parsed,
        rc.metrics.logical_response_len,
        rc.pipe_info.read_chunks,
        ver.parsed,
        ver.metrics.logical_response_len,
        trial.parsed,
        trial.metrics.logical_response_len,
    );
    conn.shutdown()?;
    Ok(())
}

#[test]
#[ignore = "Opt-in Tier 2 live probe requiring an authorized running Soundpad instance (baseline SECURITY_IDENTIFICATION QoS)"]
fn live_tier2_readonly_steam_framing_and_version_identification() {
    run_readonly_steam_probe(SecurityQosMode::Identification)
        .expect("baseline SECURITY_IDENTIFICATION QoS probe must connect, exchange all 4 read-only queries, and shut down cleanly");
}

#[test]
#[ignore = "Opt-in Tier 2 live probe requiring an authorized running Soundpad instance (least-privilege SECURITY_ANONYMOUS QoS)"]
fn live_tier2_readonly_steam_framing_and_version_anonymous() {
    run_readonly_steam_probe(SecurityQosMode::Anonymous)
        .expect("SECURITY_ANONYMOUS QoS probe must connect, exchange all 4 read-only queries, and shut down cleanly");
}

#[test]
#[ignore = "Opt-in Tier 2 small-buffer chunked read check (P01) against running Soundpad"]
fn live_tier2_p01_small_read_buffer_checks() {
    for chunk in [1usize, 32usize, 4096usize] {
        let mut cfg = TransportConfig::default_provisional();
        cfg.read_chunk_bytes = chunk;
        let coord = RetirementCoordinator::new();
        let mut conn = PipeConnection::connect_with_coordinator(cfg, &coord).unwrap();
        let r1 = conn.exchange(&Command::GetRemoteControlVersion).unwrap();
        let r2 = conn.exchange(&Command::GetVersion).unwrap();
        println!(
            "P01_CHUNK_TEST chunk_dma={chunk} r1_chunks={} r1_bytes={} r2_chunks={} r2_bytes={}",
            r1.pipe_info.read_chunks,
            r1.metrics.logical_response_len,
            r2.pipe_info.read_chunks,
            r2.metrics.logical_response_len,
        );
        conn.shutdown().unwrap();
    }
}
