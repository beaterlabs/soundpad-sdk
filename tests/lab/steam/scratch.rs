//! I-52 has a single eligible target. Never derive the removal index from a search.
#![forbid(unsafe_code)]

use super::*;

const NAME: &str = "M8-index-check";
const INDEX: i32 = 13;
const ROOTS: [i32; 10] = [1, 2, 3, 4, 7, 8, 9, 10, 11, 12];
const FIELDS: CategoryFields = CategoryFields::WITH_SOUNDS_AND_ICONS;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Node<'a> {
    index: i32,
    name: Option<&'a str>,
    kind: Option<i32>,
    hidden: Option<bool>,
    sounds: Option<&'a [Sound]>,
    icon: Option<&'a str>,
    children: usize,
}

impl<'a> From<CategoryView<'a>> for Node<'a> {
    fn from(node: CategoryView<'a>) -> Self {
        Self {
            index: node.index().get(),
            name: node.name(),
            kind: node.category_type_raw(),
            hidden: node.hidden(),
            sounds: node.sounds().present(),
            icon: node.icon_text().present(),
            children: node.subcategories().len(),
        }
    }
}

fn empty_target(node: Node<'_>) -> bool {
    node.index == INDEX
        && node.name == Some(NAME)
        && node.kind.is_none()
        && node.hidden.is_none()
        && node.sounds.is_none()
        && node.children == 0
}

pub(super) fn validate(tree: &CategoryTree, sounds: &[Sound], present: bool) -> Result<()> {
    verify_members(tree, sounds)?;
    ensure(
        tree.categories().len() == ROOTS.len() + usize::from(present),
        "root count drift",
    )?;
    for (node, index) in tree.categories().zip(ROOTS) {
        let base = Node::from(node);
        ensure(
            base.index == index
                && base.name != Some(NAME)
                && base.children == if index == 4 { 2 } else { 0 },
            "root drift",
        )?;
        if index == 2 {
            let ordered = [&sounds[2..3], &sounds[..2], &sounds[3..1200]];
            ensure(
                base.sounds
                    .is_some_and(|s| s.iter().eq(ordered.into_iter().flatten())),
                "default drift",
            )?;
        } else {
            ensure(base.sounds.is_none(), "unexpected root members")?;
        }
    }
    if present {
        ensure(
            tree.categories()
                .last()
                .is_some_and(|v| empty_target(v.into())),
            "unsafe scratch target",
        )?;
    }
    Ok(())
}

// Both inputs have passed validate, which fixes the root order and limits depth.
fn unchanged(before: &CategoryTree, after: &CategoryTree) -> bool {
    before
        .categories()
        .zip(after.categories())
        .take(ROOTS.len())
        .all(|(a, b)| {
            Node::from(a) == Node::from(b)
                && a.subcategories()
                    .map(Node::from)
                    .eq(b.subcategories().map(Node::from))
        })
}

pub(super) async fn idle(client: &Client, identity: &CapabilitySnapshot) -> Result<()> {
    ensure(
        client.play_status().await.map_err(redacted)? == PlayStatus::Stopped
            && client
                .recording_position()
                .await
                .map_err(redacted)?
                .as_duration()
                .is_zero()
            && client.is_current_capability_snapshot(identity),
        "active or changed session",
    )
}

pub(super) async fn run(
    client: &Client,
    step: Step,
    identity: &CapabilitySnapshot,
    root: &Path,
    original: &SoundList,
    journal: &mut File,
) -> Result<()> {
    let present = match step {
        Step::ScratchCreate => false,
        Step::ScratchInspect | Step::ScratchRemove => true,
        _ => return Err("wrong scratch case".into()),
    };
    let index = CategoryIndex::try_new(INDEX).map_err(redacted)?;
    let before = client.categories(FIELDS).await.map_err(redacted)?;
    validate(&before, original.sounds(), present)?;
    if present {
        let direct = client.category(index, FIELDS).await.map_err(redacted)?;
        ensure(
            before.categories().last().map(Node::from) == Some(direct.as_view().into()),
            "direct target drift",
        )?;
    }
    idle(client, identity).await?;
    if step == Step::ScratchInspect {
        return note(journal, "verified empty root 13");
    }
    let remove = step == Step::ScratchRemove;
    note(journal, "submitting once")?;
    if remove {
        client.remove_category(index).await.map_err(redacted)?;
    } else {
        client
            .add_category(NAME, CategoryParent::Root)
            .await
            .map_err(redacted)?;
    }
    note(journal, "acknowledged")?;
    for _ in 0..30 {
        let after = client.categories(FIELDS).await.map_err(redacted)?;
        if after == before {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            continue;
        }
        validate(&after, original.sounds(), !remove)?;
        ensure(unchanged(&before, &after), "existing categories changed")?;
        if remove {
            let stale = client
                .category(index, FIELDS)
                .await
                .err()
                .ok_or("stale category resolved")?;
            note(journal, &redacted(stale.clone()))?;
            ensure(
                matches!(stale.kind(), ErrorKind::Application(s) if s.code() == 204)
                    && stale.stage() == ErrorStage::Parse
                    && stale.command() == Some("GetCategory")
                    && stale.delivery_certainty() == DeliveryCertainty::MayHaveExecuted,
                "unexpected stale response",
            )?;
        }
        let list = inventory(client, root, step.transition().1).await?;
        ensure(list == *original, "library changed")?;
        return idle(client, identity).await;
    }
    Err("no scratch effect observed".into())
}

#[test]
fn only_the_new_empty_leaf_is_eligible() {
    let leaf = Node {
        index: INDEX,
        name: Some(NAME),
        kind: None,
        hidden: None,
        sounds: None,
        icon: None,
        children: 0,
    };
    assert!(empty_target(leaf));
    for other in [
        Node { index: 12, ..leaf },
        Node {
            name: Some("M8-index-check "),
            ..leaf
        },
        Node { name: None, ..leaf },
        Node {
            children: 1,
            ..leaf
        },
        Node {
            sounds: Some(&[]),
            ..leaf
        },
        Node {
            kind: Some(0),
            ..leaf
        },
        Node {
            hidden: Some(false),
            ..leaf
        },
        Node {
            kind: Some(1),
            ..leaf
        },
        Node {
            hidden: Some(true),
            ..leaf
        },
    ] {
        assert!(!empty_target(other));
    }
}

#[test]
fn removal_requires_its_own_grant_and_verified_creation_in_this_session() {
    let create = Step::ScratchCreate;
    let inspect = Step::ScratchInspect;
    let remove = Step::ScratchRemove;
    let receipt = format!(
        "{}\nsubmitting once\nacknowledged\nOk(())\n",
        reservation(create, "clips", 123)
    );
    assert!(follows(inspect, "clips", 123, &receipt));
    assert!(!follows(remove, "clips", 123, &receipt));
    let historical = receipt.replace("Ok(())", "Err(\"unsafe scratch target\")");
    assert!(follows(inspect, "clips", 123, &historical));
    assert!(!follows(inspect, "clips", 124, &historical));
    assert!(!follows(remove, "clips", 123, &historical));
    let checked = format!(
        "{}\nverified empty root 13\nOk(())\n",
        reservation(inspect, "clips", 123)
    );
    assert!(follows(remove, "clips", 123, &checked));
    assert!(!follows(remove, "clips", 124, &checked));
    assert!(!follows(remove, "clips2", 123, &checked));
    assert!(!follows(
        remove,
        "clips",
        123,
        &checked.replace("Ok(())", "Err(failed)")
    ));
    assert!(!follows(
        inspect,
        "clips",
        123,
        &receipt.replace("Ok(())", "Err(failed)")
    ));
    assert!(!follows(
        inspect,
        "clips",
        123,
        &receipt.replace("acknowledged\n", "")
    ));
    assert_eq!(create.transition().1, remove.transition().0);
    let parse = |step: &str, grant: Option<&str>| {
        authorize(|key| {
            Some(
                match key {
                    "SOUNDPAD_M8_PROFILE" => "steam-paid",
                    "SOUNDPAD_M8_BUILD" => "4.0.35",
                    "SOUNDPAD_M8_SCOPE" => "synthetic-list-only",
                    "SOUNDPAD_M8_APPROVAL" => "dedicated-steam-4.0.35-no-audio",
                    "SOUNDPAD_M8_SESSION" => "123",
                    "SOUNDPAD_M8_CLIPS" => "m8-clips-abcd0000",
                    "SOUNDPAD_M8_STEP" => step,
                    "SOUNDPAD_M8_SCRATCH" => grant?,
                    _ => return None,
                }
                .into(),
            )
        })
    };
    for (step, grant, expected) in [
        ("create-index-check", "create-new-root-once", create),
        (
            "inspect-index-check",
            "independent-xml-matched-root-13",
            inspect,
        ),
        (
            "remove-index-check",
            "remove-verified-empty-root-13-once",
            remove,
        ),
    ] {
        assert_eq!(parse(step, Some(grant)).unwrap().step, expected);
        assert!(parse(step, None).is_err());
        for other in [
            "create-index-check",
            "inspect-index-check",
            "remove-index-check",
            "root",
            "remove-control-list-only",
        ] {
            if other != step {
                assert!(parse(other, Some(grant)).is_err());
            }
        }
    }
}
