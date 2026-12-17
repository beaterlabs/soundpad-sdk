//! Categories operations on the shared client.
#![forbid(unsafe_code)]

use super::{Client, unexpected_shape};
use crate::Error;
use crate::model::{Category, CategoryFields, CategoryIndex, CategoryParent, CategoryTree};
use crate::protocol::command::{Command, CommandId};
use crate::protocol::response::ParsedResponse;

impl Client {
    /// Add a category with a nonempty validated name at the root or under an existing category.
    /// Check the stored name before relying on it. Steam 4.0.35 acknowledged
    /// a UTF-8 name that appeared corrupted and shortened a 256-character
    /// ASCII name to 200 characters in testing.
    ///
    /// Requires Remote Control 1.1.0 (RC-45).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn add_category(&self, name: &str, parent: CategoryParent) -> Result<(), Error> {
        self.execute_ack(Command::AddCategory { name, parent })
            .await
    }

    /// Select a category by its current index.
    ///
    /// Requires Remote Control 1.1.0 (RC-49).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn select_category(&self, category: CategoryIndex) -> Result<(), Error> {
        self.execute_ack(Command::SelectCategory(category)).await
    }

    /// Move selection to the previous category.
    ///
    /// Requires Remote Control 1.1.0 (RC-50).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn select_previous_category(&self) -> Result<(), Error> {
        self.execute_ack(Command::SelectPreviousCategory).await
    }

    /// Move selection to the next category.
    ///
    /// Requires Remote Control 1.1.0 (RC-51).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn select_next_category(&self) -> Result<(), Error> {
        self.execute_ack(Command::SelectNextCategory).await
    }

    /// Ask Soundpad to remove a category. The acknowledgement alone does not establish the outcome for its sounds.
    ///
    /// Requires Remote Control 1.1.0 (RC-52).
    ///
    /// # Errors
    /// Validation, admission, transport, or reply failures return a typed [`Error`].
    /// An acknowledgement does not establish completion of a dialog or observable
    /// effect. Reconcile possible execution before explicitly reissuing.
    pub async fn remove_category(&self, category: CategoryIndex) -> Result<(), Error> {
        self.execute_ack(Command::RemoveCategory(category)).await
    }

    /// Read the category tree with explicitly requested optional fields.
    ///
    /// Requires Remote Control 1.1.0 (RC-53).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn categories(&self, fields: CategoryFields) -> Result<CategoryTree, Error> {
        self.execute(Command::GetCategories(fields), move |reply| match reply {
            ParsedResponse::CategoryTree(v) => Ok(CategoryTree::from_parsed(v, fields)),
            _ => Err(unexpected_shape(CommandId::Rc53.descriptor().wire_name)),
        })
        .await
    }

    /// Read one category and preserve observed field presence independently of requested fields.
    ///
    /// Requires Remote Control 1.1.0 (RC-54).
    ///
    /// # Errors
    /// Admission, transport, or invalid replies return a typed [`Error`].
    pub async fn category(
        &self,
        category: CategoryIndex,
        fields: CategoryFields,
    ) -> Result<Category, Error> {
        self.execute(
            Command::GetCategory { category, fields },
            move |reply| match reply {
                ParsedResponse::Category(v) => Ok(Category::from_parsed(v, fields)),
                _ => Err(unexpected_shape(CommandId::Rc54.descriptor().wire_name)),
            },
        )
        .await
    }
}
