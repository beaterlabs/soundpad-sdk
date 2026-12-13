//! Selection operations on the shared client.
#![forbid(unsafe_code)]

use super::Client;
use crate::Error;
use crate::model::SoundRow;
use crate::protocol::command::Command;

impl Client {
    /// Highlight matching sounds using instant search. The term is borrowed and validated before admission.
    /// Non-ASCII search terms remain unqualified. Other text commands exhibited
    /// encoding problems on Steam 4.0.35.
    ///
    /// Requires Remote Control 1.0.0 (RC-11).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn search(&self, term: &str) -> Result<(), Error> {
        self.execute_ack(Command::Search { term }).await
    }

    /// Ask Soundpad to close the search panel.
    ///
    /// Requires Remote Control 1.0.0 (RC-12).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn reset_search(&self) -> Result<(), Error> {
        self.execute_ack(Command::ResetSearch).await
    }

    /// Move selection to the previous search match.
    ///
    /// Requires Remote Control 1.0.0 (RC-13).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn select_previous_hit(&self) -> Result<(), Error> {
        self.execute_ack(Command::SelectPreviousHit).await
    }

    /// Move selection to the next search match.
    ///
    /// Requires Remote Control 1.0.0 (RC-14).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn select_next_hit(&self) -> Result<(), Error> {
        self.execute_ack(Command::SelectNextHit).await
    }

    /// Select a visible row in the current category.
    ///
    /// Requires Remote Control 1.0.0 (RC-15).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn select_row(&self, row: SoundRow) -> Result<(), Error> {
        self.execute_ack(Command::SelectRow(row)).await
    }

    /// Scroll the sound list by a signed number of rows.
    ///
    /// Requires Remote Control 1.0.0 (RC-16).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn scroll_by(&self, rows: i32) -> Result<(), Error> {
        self.execute_ack(Command::ScrollBy(rows)).await
    }

    /// Scroll to a visible row in the current category.
    ///
    /// Requires Remote Control 1.0.0 (RC-17).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn scroll_to(&self, row: SoundRow) -> Result<(), Error> {
        self.execute_ack(Command::ScrollTo(row)).await
    }
}
