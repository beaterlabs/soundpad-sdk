//! Library operations on the shared client.
#![forbid(unsafe_code)]

use std::path::Path;

use super::{Client, unexpected_shape};
use crate::Error;
use crate::model::{
    CategoryIndex, CategoryPosition, RemovalMode, SoundIndex, SoundList, SoundRange,
};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::response::ParsedResponse;

impl Client {
    /// Read the total sound file count across categories.
    ///
    /// Requires Remote Control 1.0.0 (RC-18).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn sound_file_count(&self) -> Result<u64, Error> {
        self.execute(Command::GetSoundFileCount, |reply| match reply {
            ParsedResponse::UnsignedU64(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc18.descriptor().wire_name)),
        })
        .await
    }

    /// Read the All sounds list in the order returned by Soundpad.
    ///
    /// Requires Remote Control 1.0.0 (RC-23).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn sound_list(&self) -> Result<SoundList, Error> {
        self.execute(Command::GetSoundlist, |reply| match reply {
            ParsedResponse::SoundList(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc23.descriptor().wire_name)),
        })
        .await
    }

    /// Read the All sounds list starting at a one-based global index.
    ///
    /// Requires Remote Control 1.0.0 (RC-24).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn sound_list_from(&self, from: SoundIndex) -> Result<SoundList, Error> {
        self.execute(Command::GetSoundlistFrom(from), |reply| match reply {
            ParsedResponse::SoundList(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc24.descriptor().wire_name)),
        })
        .await
    }

    /// Read an inclusive range of global sound indexes.
    ///
    /// Requires Remote Control 1.0.0 (RC-25).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn sound_list_range(&self, range: SoundRange) -> Result<SoundList, Error> {
        self.execute(Command::GetSoundlistRange(range), |reply| match reply {
            ParsedResponse::SoundList(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc25.descriptor().wire_name)),
        })
        .await
    }

    /// Append a sound from a borrowed, lexically validated Windows path.
    /// The full path must be ASCII by default. Non-ASCII paths risk selecting
    /// another file. See [`ClientConfig::with_verified_utf8_audio_paths`](crate::ClientConfig::with_verified_utf8_audio_paths).
    /// After acknowledgement the entry may take time to appear in the list.
    /// The vendor documents Remote Control sound insertion as unavailable in the trial edition.
    ///
    /// Requires Remote Control 1.0.0 (RC-31).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn add_sound(&self, path: &Path) -> Result<(), Error> {
        self.execute_ack(Command::AddSound { path }).await
    }

    /// Ask Soundpad to insert a file at the supplied index. Check both list orders.
    /// On Steam 4.0.35, index one placed a file first in the category and last
    /// in All sounds. Other builds remain unverified.
    /// The full path must be ASCII by default. Non-ASCII paths risk selecting
    /// another file. See [`ClientConfig::with_verified_utf8_audio_paths`](crate::ClientConfig::with_verified_utf8_audio_paths).
    /// The vendor documents Remote Control sound insertion as unavailable in the trial edition.
    ///
    /// Requires Remote Control 1.0.0 (RC-32).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn insert_sound(&self, path: &Path, index: SoundIndex) -> Result<(), Error> {
        self.execute_ack(Command::AddSoundAt { path, index }).await
    }

    /// Remove selected entries using an explicit removal mode. Disk removal uses Soundpad’s confirmation flow.
    /// The vendor documents this command as unavailable in the trial edition.
    ///
    /// Requires Remote Control 1.0.0 (RC-33).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn remove_selected_entries(&self, mode: RemovalMode) -> Result<(), Error> {
        self.execute_ack(Command::RemoveSelectedEntries(mode)).await
    }

    /// Undo the most recent edit in Soundpad’s shared history.
    ///
    /// Requires Remote Control 1.0.0 (RC-34).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn undo(&self) -> Result<(), Error> {
        self.execute_ack(Command::Undo).await
    }

    /// Redo the most recent undone edit in Soundpad’s shared history.
    ///
    /// Requires Remote Control 1.0.0 (RC-35).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn redo(&self) -> Result<(), Error> {
        self.execute_ack(Command::Redo).await
    }

    /// Ask Soundpad to save the current list. Soundpad may show a save dialog.
    ///
    /// Requires Remote Control 1.0.0 (RC-36).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn save_sound_list(&self) -> Result<(), Error> {
        self.execute_ack(Command::SaveSoundlist).await
    }

    /// Insert a sound at a position inside one category. Insertion endpoints remain provisional.
    /// A path already in the library can acquire another global index. On Steam
    /// 4.0.35 this also increased the total count. That installation acknowledged
    /// a non-ASCII path but listed a different file. The full path must be ASCII
    /// by default. See [`ClientConfig::with_verified_utf8_audio_paths`](crate::ClientConfig::with_verified_utf8_audio_paths).
    /// The vendor documents Remote Control sound insertion as unavailable in the trial edition.
    ///
    /// Requires Remote Control 1.1.0 (RC-46).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn insert_sound_in_category(
        &self,
        path: &Path,
        category: CategoryIndex,
        position: CategoryPosition,
    ) -> Result<(), Error> {
        self.execute_ack(Command::AddSoundInCategory {
            path,
            category,
            position,
        })
        .await
    }
}
