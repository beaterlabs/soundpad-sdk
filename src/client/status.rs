//! Status operations on the shared client.
#![forbid(unsafe_code)]

use super::{Client, unexpected_shape};
use crate::Error;
use crate::protocol::command::{Command, CommandId};
use crate::protocol::response::ParsedResponse;

impl Client {
    /// Read the main window title. Status-shaped text is rejected as ambiguous.
    ///
    /// Requires Remote Control 1.0.0 (RC-26).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn title_text(&self) -> Result<String, Error> {
        self.execute(Command::GetTitleText, |reply| match reply {
            ParsedResponse::FreeText(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc26.descriptor().wire_name)),
        })
        .await
    }

    /// Read the status bar text. Empty text is valid and status-shaped text is ambiguous.
    ///
    /// Requires Remote Control 1.0.0 (RC-27).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn status_bar_text(&self) -> Result<String, Error> {
        self.execute(Command::GetStatusBarText, |reply| match reply {
            ParsedResponse::FreeText(v) => Ok(v),
            _ => Err(unexpected_shape(CommandId::Rc27.descriptor().wire_name)),
        })
        .await
    }
}
