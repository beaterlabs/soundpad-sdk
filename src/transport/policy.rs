//! Portable transport configuration, deadline arithmetic, and response buffer accounting.

#![forbid(unsafe_code)]

use core::time::Duration;
use std::time::Instant;

use crate::error::{
    DeliveryCertainty, FramingFailureKind, InputError, TransportError, TransportStage,
};
use crate::model::{
    PlayStatus, PlaybackTime, ProductVersion, RecordingPeak, RecordingTime, RemoteControlVersion,
    Volume,
};
use crate::protocol::command::CommandId;
use crate::protocol::limits::ProtocolLimits;
use crate::protocol::response::ParsedResponse;

/// Default local Soundpad Remote Control named-pipe endpoint.
pub(crate) const DEFAULT_PIPE_NAME: &str = r"\\.\pipe\sp_remote_control";

/// Default connect deadline matching `CONNECTION_LIFECYCLE.md`.
pub(crate) const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// Default single-exchange total request deadline matching `CONNECTION_LIFECYCLE.md`.
pub(crate) const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Default bounded caller wait during connection retirement and shutdown.
pub(crate) const DEFAULT_CLEANUP_TIMEOUT: Duration = Duration::from_secs(1);

/// Short channel-delivery scheduling grace added past an operation deadline on
/// the caller side so an owner thread observing timeout/cancellation can deliver
/// its typed failure cleanly without confusing channel grace with `cleanup_timeout`.
pub(crate) const DEFAULT_CHANNEL_DELIVERY_GRACE: Duration = Duration::from_millis(75);

/// Default native fixed read DMA chunk size (bytes).
pub(crate) const DEFAULT_READ_CHUNK_BYTES: usize = 4096;

/// Upper bound on caller-configured timeouts (24 hours) so monotonic deadline
/// arithmetic cannot overflow `Instant` in ordinary operations.
pub(crate) const MAX_CONFIGURED_TIMEOUT: Duration = Duration::from_secs(86_400);

/// Default allocator capacity slack above `max_response_bytes` (one 4 KiB page)
/// distinguishing logical response payload ceiling from allocator size-class rounding.
pub(crate) const DEFAULT_ALLOC_CAPACITY_SLACK: usize = 4096;

/// Maximum finite Win32 timeout in milliseconds (`u32::MAX - 1`), strictly excluding
/// reserved `0xFFFF_FFFF` (`INFINITE` / `NMPWAIT_WAIT_FOREVER`).
pub(crate) const MAX_WIN32_FINITE_TIMEOUT_MS: u32 = u32::MAX - 1;

/// Win32 Security Quality of Service impersonation cap on `CreateFileW`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SecurityQosMode {
    /// `SECURITY_IDENTIFICATION`: server can inspect identity without impersonating.
    Identification,
    /// `SECURITY_ANONYMOUS`: lowest client privilege exposure.
    Anonymous,
}

/// Checked resource, timeout, and security QoS settings for transport connections.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct TransportConfig {
    pub(crate) connect_timeout: Duration,
    pub(crate) request_timeout: Duration,
    pub(crate) cleanup_timeout: Duration,
    pub(crate) read_chunk_bytes: usize,
    pub(crate) limits: ProtocolLimits,
    pub(crate) max_response_capacity_bytes: usize,
    pub(crate) qos: SecurityQosMode,
}

impl TransportConfig {
    pub(crate) const fn default_provisional() -> Self {
        Self {
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            cleanup_timeout: DEFAULT_CLEANUP_TIMEOUT,
            read_chunk_bytes: DEFAULT_READ_CHUNK_BYTES,
            limits: ProtocolLimits::default_provisional(),
            max_response_capacity_bytes: ProtocolLimits::DEFAULT_MAX_RESPONSE_BYTES
                + DEFAULT_ALLOC_CAPACITY_SLACK,
            qos: SecurityQosMode::Identification,
        }
    }

    pub(crate) fn validate(self) -> Result<Self, TransportError> {
        let validated_limits = self.limits.validate()?;
        validate_timeout(self.connect_timeout, "connect_timeout")?;
        validate_timeout(self.request_timeout, "request_timeout")?;
        validate_timeout(self.cleanup_timeout, "cleanup_timeout")?;

        if self.read_chunk_bytes == 0 || self.read_chunk_bytes > 64 * 1024 {
            return Err(TransportError::InvalidInput(InputError::NumericRange {
                expected: "1..=65536",
                command: None,
                parameter: "read_chunk_bytes",
            }));
        }

        if self.max_response_capacity_bytes < validated_limits.max_response_bytes {
            return Err(TransportError::InvalidInput(InputError::NumericRange {
                expected: ">= limits.max_response_bytes",
                command: None,
                parameter: "max_response_capacity_bytes",
            }));
        }

        Ok(Self {
            limits: validated_limits,
            ..self
        })
    }
}

const fn validate_timeout(
    duration: Duration,
    parameter: &'static str,
) -> Result<(), TransportError> {
    if duration.is_zero()
        || duration.as_secs() > MAX_CONFIGURED_TIMEOUT.as_secs()
        || (duration.as_secs() == MAX_CONFIGURED_TIMEOUT.as_secs() && duration.subsec_nanos() > 0)
    {
        return Err(TransportError::InvalidInput(InputError::NumericRange {
            expected: "1ns..=86400s",
            command: None,
            parameter,
        }));
    }
    Ok(())
}

/// Computes a monotonic deadline cleanly without silent saturation or overflow.
pub(crate) fn checked_deadline(
    start: Instant,
    duration: Duration,
    stage: TransportStage,
) -> Result<Instant, TransportError> {
    if duration.is_zero() {
        return Err(TransportError::DeadlineExceeded {
            stage,
            certainty: DeliveryCertainty::NotSent,
        });
    }
    start
        .checked_add(duration)
        .ok_or(TransportError::InvalidInput(InputError::NumericRange {
            expected: "non-overflowing Instant + Duration",
            command: None,
            parameter: "deadline",
        }))
}

/// Converts a remaining monotonic deadline to a bounded positive Win32 millisecond
/// timeout strictly within `1..=MAX_WIN32_FINITE_TIMEOUT_MS`.
///
/// - Returns `None` if `now >= deadline` (already expired).
/// - Positive sub-millisecond durations round **up** to `1` ms so callers never
///   pass `0` (`NMPWAIT_USE_DEFAULT_WAIT` in `WaitNamedPipeW` or an instant poll).
/// - Very large durations clamp cleanly to `u32::MAX - 1`, never producing the
///   reserved `INFINITE` (`0xFFFF_FFFF`) / `NMPWAIT_WAIT_FOREVER` value.
pub(crate) fn deadline_to_win32_ms(now: Instant, deadline: Instant) -> Option<u32> {
    if now >= deadline {
        return None;
    }
    let rem = deadline.saturating_duration_since(now);
    let total_ms = rem.as_millis();
    let has_submillisecond_fraction = !rem.subsec_nanos().is_multiple_of(1_000_000);
    let rounded_up = if has_submillisecond_fraction {
        total_ms.saturating_add(1)
    } else {
        total_ms
    };
    let clamped = rounded_up.max(1);
    Some(match u32::try_from(clamped) {
        Ok(ms) if ms <= MAX_WIN32_FINITE_TIMEOUT_MS => ms,
        _ => MAX_WIN32_FINITE_TIMEOUT_MS,
    })
}

/// Sanitized memory and allocation metrics from one transport exchange.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct ExchangeMemoryMetrics {
    pub(crate) request_bytes: usize,
    pub(crate) logical_response_len: usize,
    pub(crate) requested_response_capacity: usize,
    pub(crate) actual_response_capacity: usize,
    pub(crate) peak_response_capacity: usize,
    pub(crate) read_dma_bytes: usize,
}

/// Observed Win32 pipe properties recorded during handshake for probe diagnostics.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PipeObservedInfo {
    pub(crate) pipe_flags: u32,
    pub(crate) server_out_buffer_size: u32,
    pub(crate) server_in_buffer_size: u32,
    pub(crate) max_instances: u32,
    pub(crate) read_mode_flags: u32,
    pub(crate) current_instances: u32,
    pub(crate) read_chunks: usize,
    pub(crate) qos_used: SecurityQosMode,
}

/// Redacted transport outcome carrying typed parsed reply plus boundary metrics.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ExchangeResult {
    pub(crate) command_id: CommandId,
    pub(crate) parsed: ParsedResponse,
    pub(crate) metrics: ExchangeMemoryMetrics,
    pub(crate) pipe_info: PipeObservedInfo,
}

/// Helper distinguishing logical bytes, requested capacity, actual allocator
/// capacity, and native read chunk buffer size while preventing implicit OOM growth.
pub(crate) struct ResponseAccumulator {
    buf: Vec<u8>,
    max_response_bytes: usize,
    max_response_capacity_bytes: usize,
    read_dma_bytes: usize,
    requested_capacity: usize,
    peak_capacity: usize,
}

impl ResponseAccumulator {
    pub(crate) const fn new(
        max_response_bytes: usize,
        max_response_capacity_bytes: usize,
        read_dma_bytes: usize,
    ) -> Self {
        Self {
            buf: Vec::new(),
            max_response_bytes,
            max_response_capacity_bytes,
            read_dma_bytes,
            requested_capacity: 0,
            peak_capacity: 0,
        }
    }

    pub(crate) fn logical_len(&self) -> usize {
        self.buf.len()
    }

    pub(crate) fn actual_capacity(&self) -> usize {
        self.buf.capacity()
    }

    pub(crate) fn requested_capacity(&self) -> usize {
        self.requested_capacity
    }

    pub(crate) fn peak_capacity(&self) -> usize {
        self.peak_capacity
    }

    /// Appends a verified chunk strictly within `[0..=max_response_bytes]` and
    /// `[0..=max_response_capacity_bytes]`, computing `try_reserve_exact` relative
    /// to `self.buf.len()` and never permitting unintended `extend_from_slice` growth.
    pub(crate) fn push_chunk(&mut self, chunk: &[u8]) -> Result<(), TransportError> {
        let Some(needed_len) = self.buf.len().checked_add(chunk.len()) else {
            self.release();
            return Err(TransportError::Framing {
                stage: TransportStage::Read,
                kind: FramingFailureKind::ResponseTooLarge,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        };

        if needed_len > self.max_response_bytes {
            self.release();
            return Err(TransportError::Framing {
                stage: TransportStage::Read,
                kind: FramingFailureKind::ResponseTooLarge,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }

        if needed_len > self.buf.capacity() {
            let min_chunk_base = self.read_dma_bytes.max(1);
            let doubled = self.buf.capacity().max(min_chunk_base).saturating_mul(2);
            let target_cap = needed_len.max(doubled).min(self.max_response_bytes);

            // `Vec::try_reserve_exact(additional)` accepts `additional` elements
            // beyond `self.buf.len()`, NOT beyond `self.buf.capacity()`.
            let Some(additional) = target_cap.checked_sub(self.buf.len()) else {
                self.release();
                return Err(TransportError::Framing {
                    stage: TransportStage::Read,
                    kind: FramingFailureKind::AllocationBudgetExceeded,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            };

            self.requested_capacity = target_cap;
            if self.buf.try_reserve_exact(additional).is_err() {
                self.release();
                return Err(TransportError::Framing {
                    stage: TransportStage::Read,
                    kind: FramingFailureKind::AllocationFailed,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }

            let actual_cap = self.buf.capacity();
            if actual_cap > self.peak_capacity {
                self.peak_capacity = actual_cap;
            }
            if actual_cap > self.max_response_capacity_bytes {
                self.release();
                return Err(TransportError::Framing {
                    stage: TransportStage::Read,
                    kind: FramingFailureKind::AllocationBudgetExceeded,
                    win32_code: None,
                    certainty: DeliveryCertainty::MayHaveExecuted,
                });
            }
        }

        // Verify spare capacity matches `chunk.len()` before copying so
        // `extend_from_slice` cannot trigger a hidden infallible growth allocation.
        if self
            .buf
            .capacity()
            .checked_sub(self.buf.len())
            .is_none_or(|spare| spare < chunk.len())
        {
            self.release();
            return Err(TransportError::Framing {
                stage: TransportStage::Read,
                kind: FramingFailureKind::AllocationBudgetExceeded,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            });
        }

        self.buf.extend_from_slice(chunk);
        Ok(())
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub(crate) fn release(&mut self) {
        self.buf.clear();
        self.buf.shrink_to_fit();
    }
}

/// Portable verification of model/protocol response touch-points referenced across
/// M3 and future client stages (keeps `ResponseShape` models aligned).
#[allow(dead_code)]
fn _preserve_model_types_shape_check(
    _: PlayStatus,
    _: PlaybackTime,
    _: ProductVersion,
    _: RecordingPeak,
    _: RecordingTime,
    _: RemoteControlVersion,
    _: Volume,
) {
}

#[cfg(test)]
mod tests {
    use core::time::Duration;
    use std::time::Instant;

    use crate::error::{
        AvailabilityKind, DeliveryCertainty, FrameDisposition, FramingFailureKind, InputError,
        ProtocolError, TransportError, TransportStage,
    };

    use super::{
        MAX_CONFIGURED_TIMEOUT, MAX_WIN32_FINITE_TIMEOUT_MS, ResponseAccumulator, TransportConfig,
        checked_deadline, deadline_to_win32_ms,
    };

    #[test]
    fn deadline_to_win32_ms_enforces_boundary_rules() {
        let now = Instant::now();

        // Already expired (equal or in the past)
        assert_eq!(deadline_to_win32_ms(now, now), None);
        if let Some(past) = now.checked_sub(Duration::from_millis(5)) {
            assert_eq!(deadline_to_win32_ms(now, past), None);
        }

        // Sub-millisecond positive durations must round UP to 1 ms, never 0
        assert_eq!(
            deadline_to_win32_ms(now, now + Duration::from_nanos(1)),
            Some(1)
        );
        assert_eq!(
            deadline_to_win32_ms(now, now + Duration::from_micros(999)),
            Some(1)
        );
        assert_eq!(
            deadline_to_win32_ms(now, now + Duration::from_millis(1)),
            Some(1)
        );
        assert_eq!(
            deadline_to_win32_ms(
                now,
                now + Duration::from_millis(1) + Duration::from_nanos(1)
            ),
            Some(2)
        );
        assert_eq!(
            deadline_to_win32_ms(now, now + Duration::from_millis(50)),
            Some(50)
        );

        // Large finite bounds must clamp strictly below INFINITE (0xFFFF_FFFF)
        let huge = Duration::from_millis(u64::from(u32::MAX) + 5000);
        if let Some(large_deadline) = now.checked_add(huge) {
            assert_eq!(
                deadline_to_win32_ms(now, large_deadline),
                Some(MAX_WIN32_FINITE_TIMEOUT_MS)
            );
            assert_ne!(deadline_to_win32_ms(now, large_deadline), Some(u32::MAX));
            assert_ne!(deadline_to_win32_ms(now, large_deadline), Some(0));
        }

        // Config validation rejects zero and overflowing durations cleanly (incl. L-06 86400s + 1ns)
        let mut cfg = TransportConfig::default_provisional();
        cfg.connect_timeout = Duration::ZERO;
        assert!(cfg.validate().is_err());
        cfg.connect_timeout = MAX_CONFIGURED_TIMEOUT + Duration::from_nanos(1);
        assert!(cfg.validate().is_err());
        cfg.connect_timeout = MAX_CONFIGURED_TIMEOUT;
        assert!(cfg.validate().is_ok());
        assert_ne!(
            super::SecurityQosMode::Identification,
            super::SecurityQosMode::Anonymous
        );

        assert!(matches!(
            checked_deadline(now, Duration::ZERO, TransportStage::Connect),
            Err(TransportError::DeadlineExceeded {
                stage: TransportStage::Connect,
                certainty: DeliveryCertainty::NotSent,
            })
        ));
    }

    #[test]
    fn response_accumulator_distinguishes_logical_len_requested_and_actual_capacity() {
        let mut acc = ResponseAccumulator::new(100, 108, 16);
        // Push 16 bytes when capacity == 0; doubled = 32 <= max 100 -> reserves >= 32
        acc.push_chunk(&[b'a'; 16]).unwrap();
        assert_eq!(acc.logical_len(), 16);
        assert_eq!(acc.requested_capacity(), 32);
        assert!(acc.actual_capacity() >= 32);
        assert!(acc.actual_capacity() <= 108);

        // Push up to exact logical cap (100 bytes)
        acc.push_chunk(&[b'b'; 84]).unwrap();
        assert_eq!(acc.logical_len(), 100);
        assert_eq!(acc.as_slice().len(), 100);
        assert!(acc.requested_capacity() <= 100);
        assert!(acc.peak_capacity() >= 100);

        // One extra byte exceeds max_response_bytes cleanly with MayHaveExecuted
        let err = acc.push_chunk(&[b'c'; 1]).unwrap_err();
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::MayHaveExecuted);
        assert!(err.invalidates_connection());
        assert_eq!(acc.logical_len(), 0);

        // Strict allocator ceiling rejection (capacity ceiling intentionally tiny via strict equality)
        let mut tight = ResponseAccumulator::new(64, 64, 64);
        // Exact 64 bytes: if system allocator rounds past 64, returns AllocationBudgetExceeded;
        // if system allocator supplies exactly 64, push_chunk succeeds with zero overshoot.
        match tight.push_chunk(&[b'x'; 64]) {
            Ok(()) => assert_eq!(tight.actual_capacity(), 64),
            Err(TransportError::Framing {
                kind: FramingFailureKind::AllocationBudgetExceeded,
                certainty: DeliveryCertainty::MayHaveExecuted,
                ..
            }) => {}
            Err(other) => panic!("unexpected outcome: {other:?}"),
        }
    }

    #[test]
    fn transport_errors_are_strictly_redacted() {
        assert_eq!(super::DEFAULT_PIPE_NAME, r"\\.\pipe\sp_remote_control");
        assert_eq!(
            super::DEFAULT_CHANNEL_DELIVERY_GRACE,
            Duration::from_millis(75)
        );
        assert!(super::DEFAULT_CHANNEL_DELIVERY_GRACE < super::DEFAULT_CLEANUP_TIMEOUT);
        let secret_pipe = r"\\.\pipe\sp_remote_control_secret_user_clip.wav";
        let _ = secret_pipe;
        let samples = [
            TransportError::InvalidInput(InputError::RequestTooLarge {
                encoded_bytes: 70_000,
                max_bytes: 65_536,
                command: "DoSearch",
            }),
            TransportError::UnsupportedPlatform {
                stage: TransportStage::Connect,
            },
            TransportError::Unavailable {
                stage: TransportStage::Connect,
                kind: AvailabilityKind::AccessDenied,
                win32_code: Some(5),
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Unavailable {
                stage: TransportStage::Connect,
                kind: AvailabilityKind::Absent,
                win32_code: Some(2),
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Unavailable {
                stage: TransportStage::Connect,
                kind: AvailabilityKind::Busy,
                win32_code: Some(231),
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Unavailable {
                stage: TransportStage::PipeSetup,
                kind: AvailabilityKind::UnsupportedPipeMode,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Unavailable {
                stage: TransportStage::PreflightPeek,
                kind: AvailabilityKind::ServerClosed,
                win32_code: Some(109),
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::DeadlineExceeded {
                stage: TransportStage::Write,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Cancelled {
                stage: TransportStage::Read,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Io {
                stage: TransportStage::Read,
                win32_code: Some(109),
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Framing {
                stage: TransportStage::Coordination,
                kind: FramingFailureKind::UnexpectedUnsolicitedMessage,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Framing {
                stage: TransportStage::Read,
                kind: FramingFailureKind::IncompleteMessage,
                win32_code: Some(109),
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Framing {
                stage: TransportStage::Write,
                kind: FramingFailureKind::ShortWrite,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Framing {
                stage: TransportStage::Read,
                kind: FramingFailureKind::InvalidByteCount,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Framing {
                stage: TransportStage::Cleanup,
                kind: FramingFailureKind::OwnerThreadPanicked,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Framing {
                stage: TransportStage::Cleanup,
                kind: FramingFailureKind::CompletionUncertain,
                win32_code: Some(6),
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Framing {
                stage: TransportStage::Coordination,
                kind: FramingFailureKind::CoordinatorPoisoned,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Framing {
                stage: TransportStage::Coordination,
                kind: FramingFailureKind::PreviousGenerationRetiring,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Framing {
                stage: TransportStage::Coordination,
                kind: FramingFailureKind::ActiveGenerationBusy,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Framing {
                stage: TransportStage::Coordination,
                kind: FramingFailureKind::GenerationExhausted,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Framing {
                stage: TransportStage::Connect,
                kind: FramingFailureKind::ThreadSpawnFailed,
                win32_code: Some(8),
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Framing {
                stage: TransportStage::Connect,
                kind: FramingFailureKind::HandshakeDisconnected,
                win32_code: None,
                certainty: DeliveryCertainty::NotSent,
            },
            TransportError::Framing {
                stage: TransportStage::Cleanup,
                kind: FramingFailureKind::CleanupTimedOut,
                win32_code: None,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Framing {
                stage: TransportStage::Read,
                kind: FramingFailureKind::UnexpectedWaitFailure,
                win32_code: Some(6),
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Protocol {
                error: ProtocolError::AmbiguousResponse {
                    command: "GetTitleText",
                },
                disposition: FrameDisposition::CompleteFrame,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::Protocol {
                error: ProtocolError::AmbiguousResponse {
                    command: "GetTitleText",
                },
                disposition: FrameDisposition::InvalidateConnection,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
            TransportError::DeadlineExceeded {
                stage: TransportStage::Parse,
                certainty: DeliveryCertainty::MayHaveExecuted,
            },
        ];

        for err in samples {
            let dbg = format!("{err:?}");
            let disp = format!("{err}");
            assert!(!dbg.contains("sp_remote_control"));
            assert!(!disp.contains("sp_remote_control"));
            assert!(!dbg.contains("secret"));
            assert!(!disp.contains("secret"));
            let _ = err.delivery_certainty();
            let _ = err.invalidates_connection();
        }

        // Complete malformed frame keeps connection reusable; Framing corruption invalidates.
        let complete_malformed = TransportError::Protocol {
            error: ProtocolError::AmbiguousResponse {
                command: "GetTitleText",
            },
            disposition: FrameDisposition::CompleteFrame,
            certainty: DeliveryCertainty::MayHaveExecuted,
        };
        assert!(!complete_malformed.invalidates_connection());
        let corrupted = TransportError::Protocol {
            error: ProtocolError::AmbiguousResponse {
                command: "GetTitleText",
            },
            disposition: FrameDisposition::InvalidateConnection,
            certainty: DeliveryCertainty::MayHaveExecuted,
        };
        assert!(corrupted.invalidates_connection());

        // Construct ExchangeResult/metrics/pipe_info cleanly in portable tests
        let result = super::ExchangeResult {
            command_id: crate::protocol::command::CommandId::Rc41,
            parsed: crate::protocol::response::ParsedResponse::Ack,
            metrics: super::ExchangeMemoryMetrics {
                request_bytes: 9,
                logical_response_len: 5,
                requested_response_capacity: 64,
                actual_response_capacity: 64,
                peak_response_capacity: 64,
                read_dma_bytes: 64,
            },
            pipe_info: super::PipeObservedInfo {
                pipe_flags: 4,
                server_out_buffer_size: 4096,
                server_in_buffer_size: 4096,
                max_instances: 1,
                read_mode_flags: 2,
                current_instances: 1,
                read_chunks: 1,
                qos_used: super::SecurityQosMode::Identification,
            },
        };
        assert_eq!(result.command_id, crate::protocol::command::CommandId::Rc41);
        assert_eq!(
            result.parsed,
            crate::protocol::response::ParsedResponse::Ack
        );
        assert_eq!(result.metrics.request_bytes, 9);
        assert_eq!(result.metrics.logical_response_len, 5);
        assert_eq!(result.metrics.requested_response_capacity, 64);
        assert_eq!(result.metrics.actual_response_capacity, 64);
        assert_eq!(result.metrics.peak_response_capacity, 64);
        assert_eq!(result.metrics.read_dma_bytes, 64);
        assert_eq!(result.pipe_info.pipe_flags, 4);
        assert_eq!(result.pipe_info.server_out_buffer_size, 4096);
        assert_eq!(result.pipe_info.server_in_buffer_size, 4096);
        assert_eq!(result.pipe_info.max_instances, 1);
        assert_eq!(result.pipe_info.read_mode_flags, 2);
        assert_eq!(result.pipe_info.current_instances, 1);
        assert_eq!(result.pipe_info.read_chunks, 1);
        assert_eq!(
            result.pipe_info.qos_used,
            super::SecurityQosMode::Identification
        );
    }
}
