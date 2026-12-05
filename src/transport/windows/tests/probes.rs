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
use crate::transport::policy::{DEFAULT_PIPE_NAME, SecurityQosMode, TransportConfig};
use crate::transport::windows::engine::PipeConnection;
use crate::transport::windows::retirement::RetirementCoordinator;

#[test]
#[ignore = "Opt-in Tier 2 live probe requiring an authorized running Soundpad instance"]
fn live_tier2_readonly_steam_framing_and_version_probes() {
    for qos in [SecurityQosMode::Identification, SecurityQosMode::Anonymous] {
        let mut cfg = TransportConfig::default_provisional();
        cfg.qos = qos;
        let coord = RetirementCoordinator::new();
        match PipeConnection::connect_with_coordinator(DEFAULT_PIPE_NAME, cfg, &coord) {
            Ok(mut conn) => {
                let alive = conn.exchange(&Command::IsAlive).expect("IsAlive failed");
                assert_eq!(alive.parsed, ParsedResponse::Ack);

                let rc = conn
                    .exchange(&Command::GetRemoteControlVersion)
                    .expect("GetRemoteControlVersion failed");
                let ver = conn
                    .exchange(&Command::GetVersion)
                    .expect("GetVersion failed");
                let trial = conn.exchange(&Command::IsTrial).expect("IsTrial failed");

                // Note: prints ONLY sanitized protocol/pipe metadata, zero user paths or strings.
                println!(
                    "LIVE_PROBE qos={qos:?} pipe_flags=0x{:X} server_out_buf={} server_in_buf={} read_mode=0x{:X} instances={} rc={:?} rc_bytes={} ver={:?} ver_bytes={} trial={:?} trial_bytes={}",
                    rc.pipe_info.pipe_flags,
                    rc.pipe_info.server_out_buffer_size,
                    rc.pipe_info.server_in_buffer_size,
                    rc.pipe_info.read_mode_flags,
                    rc.pipe_info.current_instances,
                    rc.parsed,
                    rc.metrics.logical_response_len,
                    ver.parsed,
                    ver.metrics.logical_response_len,
                    trial.parsed,
                    trial.metrics.logical_response_len,
                );
                conn.shutdown().expect("clean shutdown");
            }
            Err(err) => {
                println!("LIVE_PROBE_OPEN_ERROR qos={qos:?} err={err:?}");
                if matches!(qos, SecurityQosMode::Identification) {
                    panic!("failed to connect with baseline SECURITY_IDENTIFICATION QoS: {err}");
                }
            }
        }
    }
}

#[test]
#[ignore = "Opt-in Tier 2 small-buffer chunked read check (P01) against running Soundpad"]
fn live_tier2_p01_small_read_buffer_checks() {
    for chunk in [1usize, 32usize, 4096usize] {
        let mut cfg = TransportConfig::default_provisional();
        cfg.read_chunk_bytes = chunk;
        let coord = RetirementCoordinator::new();
        let mut conn =
            PipeConnection::connect_with_coordinator(DEFAULT_PIPE_NAME, cfg, &coord).unwrap();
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

#[allow(dead_code)]
fn _type_anchor(_: TransportError) {}
