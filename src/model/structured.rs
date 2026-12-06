//! Owned structured replies and allocation-free borrowed category views.
#![forbid(unsafe_code)]

use core::fmt;

use super::{CategoryFields, CategoryIndex, SoundIndex};

/// One sound entry returned by Soundpad. Its index can become stale as the list changes.
///
/// This provisional model retains the parser's recognized fields. Missing
/// text is `None` and an explicitly empty attribute is `Some("")`.
/// `Clone` deep-copies the owned text outside the SDK's per-exchange budget.
#[derive(Clone, PartialEq, Eq)]
pub struct Sound(SoundParts);

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SoundParts {
    pub(crate) index: SoundIndex,
    pub(crate) url: Option<String>,
    pub(crate) artist: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) duration: Option<String>,
    pub(crate) added_on: Option<String>,
    pub(crate) color: Option<String>,
    pub(crate) tag: Option<String>,
    pub(crate) last_played_on: Option<String>,
    pub(crate) play_count: Option<u64>,
}

impl Sound {
    pub(crate) fn from_parts(parts: SoundParts) -> Self {
        Self(parts)
    }

    /// Returns the reported mutable global sound index.
    pub const fn index(&self) -> SoundIndex {
        self.0.index
    }

    /// URL text returned by Soundpad.
    pub fn url_text(&self) -> Option<&str> {
        self.0.url.as_deref()
    }

    /// Artist text.
    pub fn artist(&self) -> Option<&str> {
        self.0.artist.as_deref()
    }

    /// Title text.
    pub fn title(&self) -> Option<&str> {
        self.0.title.as_deref()
    }

    /// Opaque duration text.
    pub fn duration_text(&self) -> Option<&str> {
        self.0.duration.as_deref()
    }

    /// Opaque added-on timestamp text.
    pub fn added_on_text(&self) -> Option<&str> {
        self.0.added_on.as_deref()
    }

    /// Opaque color text.
    pub fn color_text(&self) -> Option<&str> {
        self.0.color.as_deref()
    }

    /// Opaque tag text.
    pub fn tag_text(&self) -> Option<&str> {
        self.0.tag.as_deref()
    }

    /// Opaque last-played timestamp text.
    pub fn last_played_on_text(&self) -> Option<&str> {
        self.0.last_played_on.as_deref()
    }

    /// Returns the play count when the reply contains it.
    pub const fn play_count(&self) -> Option<u64> {
        self.0.play_count
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound").finish_non_exhaustive()
    }
}

/// Ordered sound list returned by Soundpad.
///
/// `Clone` deep-copies all entries and their text. Caller copies are outside
/// the SDK's per-exchange budget.
#[derive(Clone, PartialEq, Eq)]
pub struct SoundList(Vec<Sound>);

impl SoundList {
    pub(crate) fn from_parsed(sounds: Vec<Sound>) -> Self {
        Self(sounds)
    }

    /// Returns the entries in wire order.
    pub fn sounds(&self) -> &[Sound] {
        &self.0
    }
}

impl fmt::Debug for SoundList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoundList")
            .field("len", &self.0.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CategoryNode {
    pub(crate) index: CategoryIndex,
    pub(crate) name: Option<String>,
    pub(crate) category_type: Option<i32>,
    pub(crate) hidden: Option<bool>,
    pub(crate) icon: Option<String>,
    pub(crate) sounds: Option<Vec<Sound>>,
    pub(crate) subcategories: Vec<CategoryNode>,
}

impl fmt::Debug for CategoryNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CategoryNode")
            .field("sounds_present", &self.sounds.is_some())
            .field("icon_present", &self.icon.is_some())
            .field("children", &self.subcategories.len())
            .finish_non_exhaustive()
    }
}

/// One category returned by Soundpad, with its original field request.
///
/// This is a provisional pre-release response model. `Clone` deep-copies the
/// owned tree outside the SDK's per-exchange budget.
#[derive(Clone, PartialEq, Eq)]
pub struct Category {
    node: CategoryNode,
    requested: CategoryFields,
}

impl Category {
    pub(crate) fn from_parsed(node: CategoryNode, requested: CategoryFields) -> Self {
        Self { node, requested }
    }

    /// Borrows the category and retains the request context for its descendants.
    pub fn as_view(&self) -> CategoryView<'_> {
        CategoryView {
            node: &self.node,
            requested: self.requested,
        }
    }
}

impl fmt::Debug for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Category")
            .field("requested", &self.requested)
            .finish_non_exhaustive()
    }
}

/// Ordered category tree and the field selection used to request it.
///
/// This is a provisional pre-release response model. `Clone` deep-copies the
/// tree outside the SDK's per-exchange budget.
#[derive(Clone, PartialEq, Eq)]
pub struct CategoryTree {
    nodes: Vec<CategoryNode>,
    requested: CategoryFields,
}

impl CategoryTree {
    pub(crate) fn from_parsed(nodes: Vec<CategoryNode>, requested: CategoryFields) -> Self {
        Self { nodes, requested }
    }

    /// Borrows top-level categories in wire order without allocating.
    pub fn categories(&self) -> impl ExactSizeIterator<Item = CategoryView<'_>> + '_ {
        let requested = self.requested;
        self.nodes
            .iter()
            .map(move |node| CategoryView { node, requested })
    }
}

impl fmt::Debug for CategoryTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CategoryTree")
            .field("roots", &self.nodes.len())
            .field("requested", &self.requested)
            .finish()
    }
}

/// Allocation-free view of a category with its original field selection.
#[derive(Clone, Copy)]
pub struct CategoryView<'a> {
    node: &'a CategoryNode,
    requested: CategoryFields,
}

impl<'a> CategoryView<'a> {
    /// Returns the reported, mutable category index.
    pub const fn index(&self) -> CategoryIndex {
        self.node.index
    }

    /// Returns the observed category name, including an explicitly empty value.
    pub fn name(&self) -> Option<&'a str> {
        self.node.name.as_deref()
    }

    /// Returns the raw category type integer. Its meaning remains provisional.
    pub const fn category_type_raw(&self) -> Option<i32> {
        self.node.category_type
    }

    /// Returns the hidden flag if the reply contains it.
    pub const fn hidden(&self) -> Option<bool> {
        self.node.hidden
    }

    /// Returns sound-field intent and any observed entries, in wire order.
    ///
    /// Without direct sound children the current parser leaves presence
    /// unknown. It does not turn a requested field into an empty collection.
    pub fn sounds(&self) -> CategoryField<'a, [Sound]> {
        CategoryField {
            requested: self.requested.with_sounds(),
            value: self.node.sounds.as_deref(),
        }
    }

    /// Returns icon-field intent and opaque encoded text when present.
    pub fn icon_text(&self) -> CategoryField<'a, str> {
        CategoryField {
            requested: self.requested.with_icons(),
            value: self.node.icon.as_deref(),
        }
    }

    /// Borrows the immediate child categories in wire order.
    pub fn subcategories(&self) -> impl ExactSizeIterator<Item = CategoryView<'a>> + 'a {
        let requested = self.requested;
        self.node
            .subcategories
            .iter()
            .map(move |node| CategoryView { node, requested })
    }
}

impl fmt::Debug for CategoryView<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CategoryView")
            .field("requested", &self.requested)
            .field("children", &self.node.subcategories.len())
            .finish_non_exhaustive()
    }
}

/// Request intent and observed presence for one optional category field.
///
/// An unrequested field may still be present. `None` indicates the reply
/// did not establish a value, including when the field was requested.
pub struct CategoryField<'a, T: ?Sized> {
    requested: bool,
    value: Option<&'a T>,
}

impl<T: ?Sized> Copy for CategoryField<'_, T> {}

impl<T: ?Sized> Clone for CategoryField<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, T: ?Sized> CategoryField<'a, T> {
    /// Returns the flag selected by the caller for this field.
    pub const fn was_requested(&self) -> bool {
        self.requested
    }

    /// Returns the value established by the reply, independently of intent.
    /// A present empty value requires evidence of that representation.
    pub const fn present(&self) -> Option<&'a T> {
        self.value
    }
}

impl<T: ?Sized> fmt::Debug for CategoryField<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CategoryField")
            .field("requested", &self.requested)
            .field("present", &self.value.is_some())
            .finish()
    }
}
