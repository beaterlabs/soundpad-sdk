//! Portable stub transport compiled on non-Windows targets.

#![forbid(unsafe_code)]

use core::future::Future;
use core::pin::Pin;

use crate::error::{TransportError, TransportStage};
use crate::protocol::command::Command;
use crate::transport::policy::{ExchangeResult, TransportConfig};
use crate::transport::{AsyncTransportBackend, CancelSignal, TransportSession};

/// Crate-private portable placeholder returned on non-Windows hosts.
#[derive(Debug)]
pub(crate) struct PipeConnection;

impl PipeConnection {
    pub(crate) fn connect_default(config: TransportConfig) -> Result<Self, TransportError> {
        let _validated = config.validate()?;
        Err(TransportError::UnsupportedPlatform {
            stage: TransportStage::Connect,
        })
    }

    pub(crate) fn exchange(
        &mut self,
        _command: &Command<'_>,
    ) -> Result<ExchangeResult, TransportError> {
        Err(TransportError::UnsupportedPlatform {
            stage: TransportStage::Write,
        })
    }

    pub(crate) fn shutdown(self) -> Result<(), TransportError> {
        Ok(())
    }
}

/// Non-Windows stub backend implementing `AsyncTransportBackend` cleanly.
pub(crate) struct DefaultTransportBackend;

impl DefaultTransportBackend {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl AsyncTransportBackend for DefaultTransportBackend {
    fn connect_with_deadline<'a>(
        &'a self,
        config: &'a TransportConfig,
        _connect_deadline: tokio::time::Instant,
        _cancel: &'a CancelSignal,
    ) -> Pin<Box<dyn Future<Output = Result<Box<dyn TransportSession>, TransportError>> + Send + 'a>>
    {
        Box::pin(async move {
            let _validated = config.validate()?;
            Err(TransportError::UnsupportedPlatform {
                stage: TransportStage::Connect,
            })
        })
    }

    fn wait_until_settled_by(
        &self,
        _deadline: tokio::time::Instant,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + '_>> {
        Box::pin(async { Ok(()) })
    }
}

#[cfg(test)]
mod tests {
    use crate::error::{DeliveryCertainty, TransportError, TransportStage};
    use crate::protocol::command::Command;
    use crate::transport::policy::TransportConfig;

    use super::PipeConnection;

    #[test]
    fn non_windows_connect_returns_unsupported_platform_not_sent() {
        let err = PipeConnection::connect_default(TransportConfig::default_provisional())
            .expect_err("non-Windows connect must return UnsupportedPlatform");
        assert_eq!(
            err,
            TransportError::UnsupportedPlatform {
                stage: TransportStage::Connect,
            }
        );
        assert_eq!(err.delivery_certainty(), DeliveryCertainty::NotSent);
        assert_eq!(
            PipeConnection
                .exchange(&Command::IsAlive)
                .unwrap_err()
                .delivery_certainty(),
            DeliveryCertainty::NotSent
        );
        PipeConnection.shutdown().unwrap();
    }
}
