//! Immutable validated client configuration (`ClientConfig`).

#![forbid(unsafe_code)]

use core::time::Duration;

use crate::error::{DeliveryCertainty, Error, ErrorKind, ErrorStage, InputError};
use crate::protocol::encode::TextEncoding;
use crate::protocol::limits::ProtocolLimits;
use crate::transport::policy::{
    DEFAULT_ALLOC_CAPACITY_SLACK, DEFAULT_CLEANUP_TIMEOUT, DEFAULT_CONNECT_TIMEOUT,
    DEFAULT_READ_CHUNK_BYTES, DEFAULT_REQUEST_TIMEOUT, MAX_CONFIGURED_TIMEOUT, SecurityQosMode,
    TransportConfig,
};

/// Default bounded client queue capacity excluding the single active exchange.
pub(crate) const DEFAULT_MAX_QUEUED_REQUESTS: usize = 32;

/// Upper bound on caller-configured queued/reserved request capacity.
pub(crate) const MAX_CONFIGURED_QUEUED_REQUESTS: usize = 256;

/// Upper bound on caller-configured maximum response payload size (`16 MiB`),
/// matching `ProtocolLimits::DEFAULT_MAX_RESPONSE_BYTES` until larger
/// real-Soundpad response payloads are justified by P04/P10 evidence.
pub(crate) const MAX_CONFIGURED_RESPONSE_BYTES: usize = ProtocolLimits::DEFAULT_MAX_RESPONSE_BYTES;

/// Immutable, validated client settings for [`Client`](crate::Client).
///
/// Use [`ClientConfig::default()`] (or [`ClientConfig::new()`]) for documented
/// provisional lab defaults:
/// - `connect_timeout`: `2s`
/// - `request_timeout`: `5s`
/// - `cleanup_timeout`: `1s`
/// - `max_queued_requests`: `32` (excluding `1` active exchange; combined max
///   retained encoded request payload of `33 * 64 KiB = 2,112 KiB`)
/// - `max_response_bytes`: `16 MiB`
/// - ASCII-only paths for audio file insertion
/// - UTF-8 search terms and category names
///
/// ```
/// use core::time::Duration;
/// use soundpad_sdk::ClientConfig;
///
/// let config = ClientConfig::default()
///     .with_connect_timeout(Duration::from_secs(3))?
///     .with_request_timeout(Duration::from_secs(8))?
///     .with_max_queued_requests(16)?;
///
/// assert_eq!(config.connect_timeout(), Duration::from_secs(3));
/// assert_eq!(config.request_timeout(), Duration::from_secs(8));
/// assert_eq!(config.max_queued_requests(), 16);
/// # Ok::<(), soundpad_sdk::Error>(())
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClientConfig {
    connect_timeout: Duration,
    request_timeout: Duration,
    cleanup_timeout: Duration,
    max_queued_requests: usize,
    max_response_bytes: usize,
    allow_non_ascii_audio_paths: bool,
    pub(super) text_encoding: TextEncoding,
}

impl ClientConfig {
    /// Creates a new configuration initialized with documented lab defaults.
    pub const fn new() -> Self {
        Self {
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            cleanup_timeout: DEFAULT_CLEANUP_TIMEOUT,
            max_queued_requests: DEFAULT_MAX_QUEUED_REQUESTS,
            max_response_bytes: ProtocolLimits::DEFAULT_MAX_RESPONSE_BYTES,
            allow_non_ascii_audio_paths: false,
            text_encoding: TextEncoding::Utf8,
        }
    }

    /// Sets the connection establishment budget (`1ns..=86_400s`).
    ///
    /// Reconnection triggered by a request uses the earlier of `connect_timeout`
    /// and the request's remaining deadline.
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Result<Self, Error> {
        validate_timeout(timeout, "connect_timeout")?;
        self.connect_timeout = timeout;
        Ok(self)
    }

    /// Sets the single monotonic end-to-end budget per request (`1ns..=86_400s`),
    /// measured from queue reservation through queue wait, optional reconnect,
    /// transport I/O, and bounded response parsing.
    pub fn with_request_timeout(mut self, timeout: Duration) -> Result<Self, Error> {
        validate_timeout(timeout, "request_timeout")?;
        self.request_timeout = timeout;
        Ok(self)
    }

    /// Sets the bounded cleanup wait applied during [`Client::shutdown`](crate::Client::shutdown)
    /// and generation retirement (`1ns..=86_400s`).
    pub fn with_cleanup_timeout(mut self, timeout: Duration) -> Result<Self, Error> {
        validate_timeout(timeout, "cleanup_timeout")?;
        self.cleanup_timeout = timeout;
        Ok(self)
    }

    /// Sets the bounded number of queued and reserved requests (`1..=256`),
    /// excluding the single in-flight exchange.
    pub fn with_max_queued_requests(mut self, capacity: usize) -> Result<Self, Error> {
        if capacity == 0 || capacity > MAX_CONFIGURED_QUEUED_REQUESTS {
            return Err(Error::from_config_input(InputError::NumericRange {
                expected: "1..=256",
                command: None,
                parameter: "max_queued_requests",
            }));
        }
        self.max_queued_requests = capacity;
        Ok(self)
    }

    /// Sets the maximum accepted wire response frame size in bytes (`1..=16_777_216`).
    pub fn with_max_response_bytes(mut self, max_bytes: usize) -> Result<Self, Error> {
        if max_bytes == 0 || max_bytes > MAX_CONFIGURED_RESPONSE_BYTES {
            return Err(Error::from_config_input(InputError::NumericRange {
                expected: "1..=16777216",
                command: None,
                parameter: "max_response_bytes",
            }));
        }
        self.max_response_bytes = max_bytes;
        Ok(self)
    }

    /// Send search terms and new category names in strict Windows-1252.
    ///
    /// Only opt in after independently verifying that encoding on every peer
    /// this client and its clones may reach, including after reconnect. An
    /// incorrect choice can corrupt names or change search results. Neither
    /// the system locale nor a successful acknowledgement proves compatibility.
    /// Unrepresentable text fails locally. No substitution or retry occurs.
    /// This leaves audio paths and strict UTF-8 reply decoding unchanged.
    #[must_use]
    pub const fn with_verified_windows_1252_text(mut self) -> Self {
        self.text_encoding = TextEncoding::Windows1252;
        self
    }

    /// Whether search and category creation use Windows-1252. Defaults to false.
    pub const fn uses_windows_1252_text(&self) -> bool {
        matches!(self.text_encoding, TextEncoding::Windows1252)
    }

    /// Allow non-ASCII audio paths after independently verifying UTF-8 request handling.
    ///
    /// **Risk of adding the wrong file.** A peer can acknowledge a UTF-8 path
    /// while selecting a different file. Only opt in if every possible peer
    /// for this client, including after reconnect, has been verified. All clones
    /// share the setting. Product versions and UTF-8 replies are insufficient.
    ///
    /// This disables only the ASCII check on the three file insertion methods.
    /// The SDK still validates paths and sends UTF-8 without conversion or retry.
    #[must_use]
    pub const fn with_verified_utf8_audio_paths(mut self) -> Self {
        self.allow_non_ascii_audio_paths = true;
        self
    }

    /// Whether the caller opted in to non-ASCII audio paths. Defaults to false.
    pub const fn allows_non_ascii_audio_paths(&self) -> bool {
        self.allow_non_ascii_audio_paths
    }

    /// Returns the configured pipe connection establishment timeout.
    pub const fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    /// Returns the configured end-to-end per-request timeout.
    pub const fn request_timeout(&self) -> Duration {
        self.request_timeout
    }

    /// Returns the configured bounded cleanup timeout for retirement and shutdown.
    pub const fn cleanup_timeout(&self) -> Duration {
        self.cleanup_timeout
    }

    /// Returns the bounded queued and reserved request capacity (excluding `1` active exchange).
    pub const fn max_queued_requests(&self) -> usize {
        self.max_queued_requests
    }

    /// Returns the configured maximum accepted response frame size in bytes.
    pub const fn max_response_bytes(&self) -> usize {
        self.max_response_bytes
    }

    pub(crate) fn validate(&self) -> Result<(), Error> {
        validate_timeout(self.connect_timeout, "connect_timeout")?;
        validate_timeout(self.request_timeout, "request_timeout")?;
        validate_timeout(self.cleanup_timeout, "cleanup_timeout")?;
        if self.max_queued_requests == 0
            || self.max_queued_requests > MAX_CONFIGURED_QUEUED_REQUESTS
        {
            return Err(Error::from_config_input(InputError::NumericRange {
                expected: "1..=256",
                command: None,
                parameter: "max_queued_requests",
            }));
        }
        if self.max_response_bytes == 0 || self.max_response_bytes > MAX_CONFIGURED_RESPONSE_BYTES {
            return Err(Error::from_config_input(InputError::NumericRange {
                expected: "1..=16777216",
                command: None,
                parameter: "max_response_bytes",
            }));
        }
        let _ = self.to_transport_config()?;
        Ok(())
    }

    pub(crate) fn to_transport_config(self) -> Result<TransportConfig, Error> {
        let mut limits = ProtocolLimits::default_provisional();
        limits.max_response_bytes = self.max_response_bytes;
        let max_response_capacity_bytes = self
            .max_response_bytes
            .checked_add(DEFAULT_ALLOC_CAPACITY_SLACK)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidConfig,
                    DeliveryCertainty::NotSent,
                    ErrorStage::Configuration,
                    None,
                    None,
                )
            })?;
        TransportConfig {
            connect_timeout: self.connect_timeout,
            request_timeout: self.request_timeout,
            cleanup_timeout: self.cleanup_timeout,
            read_chunk_bytes: DEFAULT_READ_CHUNK_BYTES,
            limits,
            max_response_capacity_bytes,
            qos: SecurityQosMode::Identification,
        }
        .validate()
        .map_err(|_err| {
            Error::new(
                ErrorKind::InvalidConfig,
                DeliveryCertainty::NotSent,
                ErrorStage::Configuration,
                None,
                None,
            )
        })
    }
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_timeout(duration: Duration, parameter: &'static str) -> Result<(), Error> {
    if duration.is_zero()
        || duration.as_secs() > MAX_CONFIGURED_TIMEOUT.as_secs()
        || (duration.as_secs() == MAX_CONFIGURED_TIMEOUT.as_secs() && duration.subsec_nanos() > 0)
    {
        return Err(Error::from_config_input(InputError::NumericRange {
            expected: "1ns..=86400s",
            command: None,
            parameter,
        }));
    }
    Ok(())
}
