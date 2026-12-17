//! P04/P10 checks specific to the independently observed 1,202-entry Steam layout.
#![forbid(unsafe_code)]

use super::{Failure, require};
use crate::{CategoryFields, CategoryTree, CategoryView, Client, Sound, SoundIndex, SoundRange};

pub(crate) async fn ranges(client: &Client, all: &[Sound]) -> Result<(), Failure> {
    require(all.len() == 1202, "P10 retained count")?;
    for (first, last, expected) in [
        (1, Some(1202), all),
        (1200, None, &all[1199..]),
        (1200, Some(1202), &all[1199..]),
        (1201, Some(1201), &all[1200..1201]),
        (1202, None, &all[1201..]),
        (1202, Some(1202), &all[1201..]),
        (1203, None, &all[1202..]),
        (1203, Some(1203), &all[1202..]),
        (1201, Some(1203), &all[1200..]),
    ] {
        let from = SoundIndex::try_new(first)?;
        let list = match last {
            None => client.sound_list_from(from).await?,
            Some(end) => {
                let range = SoundRange::try_new(from, SoundIndex::try_new(end)?)?;
                client.sound_list_range(range).await?
            }
        };
        require(list.sounds() == expected, "P10 retained range mismatch")?;
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
struct Metadata {
    name: Option<String>,
    kind: Option<i32>,
    hidden: Option<bool>,
}

// Store only bounded metadata and opaque icons across requests, never the large trees.
#[derive(Default)]
pub(crate) struct Projection {
    metadata: Option<Vec<Metadata>>,
    icons: Option<Vec<String>>,
}

impl Projection {
    pub(crate) async fn check(
        &mut self,
        client: &Client,
        fields: CategoryFields,
        tree: &CategoryTree,
        all: &[Sound],
    ) -> Result<(), Failure> {
        require(
            all.len() == 1202 && tree.categories().len() == 10,
            "P10 layout",
        )?;
        let parent = tree
            .categories()
            .nth(3)
            .ok_or(Failure::Check("P10 missing parent"))?;
        let nodes = tree
            .categories()
            .take(4)
            .chain(parent.subcategories())
            .chain(tree.categories().skip(4));
        let mut metadata = Vec::new();
        let mut icons = Vec::new();
        for (offset, node) in nodes.enumerate() {
            let index = node.index().get();
            require(
                offset < 12
                    && index == offset as i32 + 1
                    && node.subcategories().len() == if index == 4 { 2 } else { 0 },
                "P10 category order or depth",
            )?;
            let sounds = node.sounds();
            let icon = node.icon_text();
            require(
                sounds.was_requested() == fields.with_sounds()
                    && icon.was_requested() == fields.with_icons(),
                "P10 field intent",
            )?;
            let members_match = match (fields.with_sounds(), index) {
                (true, 2) => sounds.present().is_some_and(|s| {
                    s.iter()
                        .eq([&all[2..3], &all[..2], &all[3..1200]].into_iter().flatten())
                }),
                (true, 6) => sounds
                    .present()
                    .is_some_and(|s| s.iter().eq(all[1200..].iter().rev())),
                _ => sounds.present().is_none(),
            };
            require(members_match, "P10 retained members")?;
            match (fields.with_icons(), icon.present()) {
                (true, Some(value)) if !value.is_empty() => icons.push(value.to_owned()),
                (false, None) => {}
                _ => return Err(Failure::Check("P10 retained icon presence")),
            }
            metadata.push(Metadata {
                name: node.name().map(str::to_owned),
                kind: node.category_type_raw(),
                hidden: node.hidden(),
            });
        }
        require(
            metadata.len() == 12 && parent.index().get() == 4,
            "P10 parent index",
        )?;
        if let Some(first) = &self.metadata {
            require(*first == metadata, "P10 category metadata changed")?;
        } else {
            self.metadata = Some(metadata);
        }
        if fields.with_icons() {
            if let Some(first) = &self.icons {
                require(*first == icons, "P10 category icon changed")?;
            } else {
                self.icons = Some(icons);
            }
        }
        let reply = client.category(parent.index(), fields).await?;
        let direct = reply.as_view();
        require(
            same_node(parent, direct)
                && direct.subcategories().len() == 2
                && parent
                    .subcategories()
                    .zip(direct.subcategories())
                    .all(|(a, b)| same_node(a, b) && b.subcategories().len() == 0),
            "P10 direct parent or child mismatch",
        )
    }
}

fn same_node(a: CategoryView<'_>, b: CategoryView<'_>) -> bool {
    a.index() == b.index()
        && a.name() == b.name()
        && a.category_type_raw() == b.category_type_raw()
        && a.hidden() == b.hidden()
        && a.sounds().was_requested() == b.sounds().was_requested()
        && a.sounds().present() == b.sounds().present()
        && a.icon_text().was_requested() == b.icon_text().was_requested()
        && a.icon_text().present() == b.icon_text().present()
}
