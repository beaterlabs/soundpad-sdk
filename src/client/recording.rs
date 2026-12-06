//! Recording operations on the shared client.
#![forbid(unsafe_code)]

use super::{Client, unexpected_shape};
use crate::Error;
use crate::model::{RecordingPeak, RecordingTime};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::response::ParsedResponse;

impl Client {
    /// Start recording with Soundpad’s default recording action.
    /// Soundpad can play its configured recording notification.
    ///
    /// Requires Remote Control 1.0.0 (RC-09).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn start_recording(&self) -> Result<(), Error> {
        self.execute_ack(Command::StartRecording).await
    }

    /// Ask Soundpad to stop recording.
    ///
    /// Requires Remote Control 1.0.0 (RC-10).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn stop_recording(&self) -> Result<(), Error> {
        self.execute_ack(Command::StopRecording).await
    }

    /// Read the recording position. Negative readings are rejected while idle semantics remain unverified.
    ///
    /// Requires Remote Control 1.0.0 (RC-21).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn recording_position(&self) -> Result<RecordingTime, Error> {
        self.execute(Command::GetRecordingPositionInMs, |reply| match reply {
            ParsedResponse::RecordingTime(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc21.descriptor().wire_name)),
        })
        .await
    }

    /// Read the raw recording peak integer. The unit and idle behavior remain unverified.
    ///
    /// Requires Remote Control 1.0.0 (RC-22).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn recording_peak(&self) -> Result<RecordingPeak, Error> {
        self.execute(Command::GetRecordingPeak, |reply| match reply {
            ParsedResponse::RecordingPeak(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc22.descriptor().wire_name)),
        })
        .await
    }

    /// Start recording the speaker source explicitly.
    /// Soundpad can play its configured notification and can reject the command
    /// while microphone capture is active.
    ///
    /// Requires Remote Control 1.1.0 (RC-47).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn start_recording_speakers(&self) -> Result<(), Error> {
        self.execute_ack(Command::StartRecordingSpeakers).await
    }

    /// Start recording the microphone source explicitly.
    /// Soundpad can play its configured notification and can reject the command
    /// while speaker capture is active.
    ///
    /// Requires Remote Control 1.1.0 (RC-48).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn start_recording_microphone(&self) -> Result<(), Error> {
        self.execute_ack(Command::StartRecordingMicrophone).await
    }
}
