//! Opt-in read-only live Soundpad probes (requires explicit authorization).
//!
//! Strictly executes only the verified non-mutating matrix queries permitted
//! in M3 (`IsAlive`, `GetVersion`, `GetRemoteControlVersion`, `IsTrial`) and
//! records pipe mode, framing byte counts, and sanitized versions without
//! altering audio routes, settings, personal libraries, or registry values.

#![forbid(unsafe_code)]

use crate::protocol::command::Command;
use crate::protocol::response::ParsedResponse;
use crate::transport::policy::{SecurityQosMode, TransportConfig};
use crate::transport::windows::engine::PipeConnection;
use crate::transport::windows::retirement::RetirementCoordinator;

use crate::test_support::live_gate::{self, Case};

fn approved_rc(reply: &ParsedResponse) -> bool {
    matches!(reply, ParsedResponse::RemoteControlVersion(value) if value.to_string() == live_gate::STEAM_RC)
}

fn approved_product(reply: &ParsedResponse) -> bool {
    matches!(reply, ParsedResponse::ProductVersion(value) if value.as_str() == live_gate::STEAM_PRODUCT)
}

fn run_readonly_steam_probe(qos: SecurityQosMode) -> Result<(), &'static str> {
    let mut cfg = TransportConfig::default_provisional();
    cfg.qos = qos;
    let coord = RetirementCoordinator::new();
    println!("M8_CONNECT");
    let mut conn = PipeConnection::connect_with_coordinator(cfg, &coord).map_err(|_| "connect")?;

    let result = (|| {
        let alive = conn.exchange(&Command::IsAlive).map_err(|_| "ping")?;
        if alive.parsed != ParsedResponse::Ack {
            return Err("ping_mismatch");
        }
        let rc = conn
            .exchange(&Command::GetRemoteControlVersion)
            .map_err(|_| "rc_version")?;
        if !approved_rc(&rc.parsed) {
            return Err("rc_mismatch");
        }
        let ver = conn
            .exchange(&Command::GetVersion)
            .map_err(|_| "product_version")?;
        if !approved_product(&ver.parsed) {
            return Err("product_mismatch");
        }
        let trial = conn
            .exchange(&Command::IsTrial)
            .map_err(|_| "trial_status")?;
        if trial.parsed != ParsedResponse::Flag(false) {
            return Err("trial_mismatch");
        }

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
        Ok(())
    })();
    conn.shutdown().map_err(|_| "shutdown")?;
    println!("M8_SETTLEMENT confirmed");
    result
}

#[test]
#[ignore = "Opt-in Tier 2 live probe requiring an authorized running Soundpad instance (baseline SECURITY_IDENTIFICATION QoS)"]
fn live_tier2_readonly_steam_framing_and_version_identification() {
    live_gate::require(Case::LegacyIdentification);
    run_readonly_steam_probe(SecurityQosMode::Identification)
        .unwrap_or_else(|reason| panic!("M8_CASE_FAILED {reason}"));
}

#[test]
#[ignore = "Opt-in Tier 2 live probe requiring an authorized running Soundpad instance (least-privilege SECURITY_ANONYMOUS QoS)"]
fn live_tier2_readonly_steam_framing_and_version_anonymous() {
    live_gate::require(Case::LegacyAnonymous);
    run_readonly_steam_probe(SecurityQosMode::Anonymous)
        .unwrap_or_else(|reason| panic!("M8_CASE_FAILED {reason}"));
}

#[test]
#[ignore = "Opt-in Tier 2 small-buffer chunked read check (P01) against running Soundpad"]
fn live_tier2_p01_small_read_buffer_checks() {
    live_gate::require(Case::LegacyVersionFraming);
    for chunk in [1usize, 32usize, 4096usize] {
        let mut cfg = TransportConfig::default_provisional();
        cfg.read_chunk_bytes = chunk;
        let coord = RetirementCoordinator::new();
        println!("M8_CONNECT");
        let mut conn = PipeConnection::connect_with_coordinator(cfg, &coord)
            .unwrap_or_else(|_| panic!("M8_CASE_FAILED connect"));
        let result = (|| {
            let r1 = conn
                .exchange(&Command::GetRemoteControlVersion)
                .map_err(|_| "rc_version")?;
            if !approved_rc(&r1.parsed) {
                return Err("rc_mismatch");
            }
            let r2 = conn
                .exchange(&Command::GetVersion)
                .map_err(|_| "product_version")?;
            if !approved_product(&r2.parsed) {
                return Err("product_mismatch");
            }
            println!(
                "P01_CHUNK_TEST chunk_dma={chunk} r1_chunks={} r1_bytes={} r2_chunks={} r2_bytes={}",
                r1.pipe_info.read_chunks,
                r1.metrics.logical_response_len,
                r2.pipe_info.read_chunks,
                r2.metrics.logical_response_len,
            );
            Ok(())
        })();
        conn.shutdown()
            .unwrap_or_else(|_| panic!("M8_CASE_FAILED shutdown"));
        if let Err(reason) = result {
            println!("M8_SETTLEMENT confirmed");
            panic!("M8_CASE_FAILED {reason}");
        }
    }
    println!("M8_SETTLEMENT confirmed");
}
