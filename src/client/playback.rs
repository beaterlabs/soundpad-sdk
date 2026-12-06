//! Playback operations on the shared client.
#![forbid(unsafe_code)]

use super::{Client, unexpected_shape};
use crate::Error;
use crate::model::{
    CategoryPosition, CategorySelector, MillisecondOffset, OutputLines, PlayStatus, PlaybackTime,
    SeekPosition, SoundIndex,
};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::response::ParsedResponse;

impl Client {
    /// Play a sound by global index using Soundpad’s default routing.
    ///
    /// Requires Remote Control 1.0.0 (RC-01).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_sound(&self, index: SoundIndex) -> Result<(), Error> {
        self.execute_ack(Command::PlaySound(index)).await
    }

    /// Play a sound by global index on the selected output lines.
    ///
    /// Requires Remote Control 1.0.0 (RC-02).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_sound_on(&self, index: SoundIndex, lines: OutputLines) -> Result<(), Error> {
        self.execute_ack(Command::PlaySoundOn { index, lines })
            .await
    }

    /// Play the previous list sound using Soundpad’s inherited routing.
    ///
    /// Requires Remote Control 1.0.0 (RC-03).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_previous_sound(&self) -> Result<(), Error> {
        self.execute_ack(Command::PlayPreviousSound).await
    }

    /// Play the next list sound using Soundpad’s inherited routing.
    ///
    /// Requires Remote Control 1.0.0 (RC-04).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_next_sound(&self) -> Result<(), Error> {
        self.execute_ack(Command::PlayNextSound).await
    }

    /// Ask Soundpad to stop playback.
    ///
    /// Requires Remote Control 1.0.0 (RC-05).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn stop_sound(&self) -> Result<(), Error> {
        self.execute_ack(Command::StopSound).await
    }

    /// Toggle the current playback pause state.
    ///
    /// Requires Remote Control 1.0.0 (RC-06).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn toggle_pause(&self) -> Result<(), Error> {
        self.execute_ack(Command::TogglePause).await
    }

    /// Jump relative to the current playback position by signed milliseconds.
    ///
    /// Requires Remote Control 1.0.0 (RC-07).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn jump_by(&self, offset: MillisecondOffset) -> Result<(), Error> {
        self.execute_ack(Command::JumpMs(offset)).await
    }

    /// Seek to an absolute nonnegative position in milliseconds.
    ///
    /// Requires Remote Control 1.0.0 (RC-08).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn seek_to(&self, position: SeekPosition) -> Result<(), Error> {
        self.execute_ack(Command::SeekMs(position)).await
    }

    /// Read the current playback position. Negative readings are rejected while idle semantics remain unverified.
    ///
    /// Requires Remote Control 1.0.0 (RC-19).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn playback_position(&self) -> Result<PlaybackTime, Error> {
        self.execute(Command::GetPlaybackPositionInMs, |reply| match reply {
            ParsedResponse::PlaybackTime(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc19.descriptor().wire_name)),
        })
        .await
    }

    /// Read the current playback duration. Negative readings are rejected while idle semantics remain unverified.
    ///
    /// Requires Remote Control 1.0.0 (RC-20).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn playback_duration(&self) -> Result<PlaybackTime, Error> {
        self.execute(Command::GetPlaybackDurationInMs, |reply| match reply {
            ParsedResponse::PlaybackTime(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc20.descriptor().wire_name)),
        })
        .await
    }

    /// Read the playback state. Unknown states are reported as protocol errors.
    ///
    /// Requires Remote Control 1.0.0 (RC-28).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn play_status(&self) -> Result<PlayStatus, Error> {
        self.execute(Command::GetPlayStatus, |reply| match reply {
            ParsedResponse::PlayStatus(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc28.descriptor().wire_name)),
        })
        .await
    }

    /// Play the currently selected sound.
    ///
    /// Requires Remote Control 1.1.0 (RC-42).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_selected_sound(&self) -> Result<(), Error> {
        self.execute_ack(Command::PlaySelectedSound).await
    }

    /// Play the current sound again.
    ///
    /// Requires Remote Control 1.1.0 (RC-43).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_current_sound_again(&self) -> Result<(), Error> {
        self.execute_ack(Command::PlayCurrentSoundAgain).await
    }

    /// Play the previously played sound from Soundpad’s playback history.
    ///
    /// Requires Remote Control 1.1.0 (RC-44).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_previously_played_sound(&self) -> Result<(), Error> {
        self.execute_ack(Command::PlayPreviouslyPlayedSound).await
    }

    /// Play a sound at a position in the current or an explicit category, on the selected lines.
    ///
    /// Requires Remote Control 1.1.1 (RC-55).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_sound_from_category(
        &self,
        category: CategorySelector,
        position: CategoryPosition,
        lines: OutputLines,
    ) -> Result<(), Error> {
        self.execute_ack(Command::PlaySoundFromCategory {
            category,
            position,
            lines,
        })
        .await
    }

    /// Ask Soundpad to play a random sound on the selected lines.
    ///
    /// Requires Remote Control 1.1.2 (RC-56).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_random_sound(&self, lines: OutputLines) -> Result<(), Error> {
        self.execute_ack(Command::PlayRandomSound(lines)).await
    }

    /// Ask Soundpad to play a random sound from the current or an explicit category.
    ///
    /// Requires Remote Control 1.1.2 (RC-57).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn play_random_sound_from_category(
        &self,
        category: CategorySelector,
        lines: OutputLines,
    ) -> Result<(), Error> {
        self.execute_ack(Command::PlayRandomSoundFromCategory { category, lines })
            .await
    }
}
