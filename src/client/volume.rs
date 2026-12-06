//! Volume operations on the shared client.
#![forbid(unsafe_code)]

use super::{Client, unexpected_shape};
use crate::Error;
use crate::model::Volume;
use crate::protocol::command::{Command, CommandId};
use crate::protocol::response::ParsedResponse;

impl Client {
    /// Read the speaker volume on the 0–100 scale.
    ///
    /// Requires Remote Control 1.0.0 (RC-37).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn volume(&self) -> Result<Volume, Error> {
        self.execute(Command::GetVolume, |reply| match reply {
            ParsedResponse::Volume(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc37.descriptor().wire_name)),
        })
        .await
    }

    /// Ask whether the speakers are muted or their volume is zero.
    /// Values other than the accepted numeric flags are rejected.
    ///
    /// Requires Remote Control 1.0.0 (RC-38).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn is_muted(&self) -> Result<bool, Error> {
        self.execute(Command::IsMuted, |reply| match reply {
            ParsedResponse::Flag(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc38.descriptor().wire_name)),
        })
        .await
    }

    /// Set the speaker volume on the 0–100 scale.
    ///
    /// Requires Remote Control 1.0.0 (RC-39).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn set_volume(&self, volume: Volume) -> Result<(), Error> {
        self.execute_ack(Command::SetVolume(volume)).await
    }

    /// Toggle Soundpad’s speaker mute state.
    ///
    /// Requires Remote Control 1.0.0 (RC-40).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn toggle_mute(&self) -> Result<(), Error> {
        self.execute_ack(Command::ToggleMute).await
    }
}
