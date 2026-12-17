//! Explicit synthetic list qualification on the dedicated Steam 4.0.35 profile.
#![forbid(unsafe_code)]

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use super::m8;
use soundpad_sdk::*;

#[path = "steam/latin.rs"]
mod latin;
#[path = "steam/scratch.rs"]
mod scratch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    LatinPath,
    ScratchCreate,
    ScratchInspect,
    ScratchRemove,
    Text(Text),
    Grammar(Grammar),
    RemoveControl,
    Ui(Ui),
    MemberC,
    PrependControl,
    Category(CategoryStep),
    UndoFourth,
    RedoFourth,
    Bulk,
    Fourth,
    Duplicate,
    Bmp,
    Plain,
    Singleton,
    AsciiControl,
}

impl Step {
    fn previous(self) -> Option<Self> {
        Some(match self {
            Self::ScratchRemove => Self::ScratchInspect,
            Self::ScratchInspect => Self::ScratchCreate,
            Self::Text(Text::Length) => Self::Text(Text::Punctuation),
            Self::Text(Text::Accent) => Self::Text(Text::Length),
            Self::Text(Text::Close) => Self::Text(Text::Accent),
            Self::RemoveControl => Self::Ui(Ui::SelectRow),
            Self::UndoFourth => Self::Fourth,
            Self::RedoFourth => Self::UndoFourth,
            Self::Bulk => Self::RedoFourth,
            Self::Bmp | Self::Plain => Self::Duplicate,
            Self::Ui(action) => Self::Ui(match action {
                Ui::DefaultCategory => return Some(Self::PrependControl),
                Ui::ScrollTo => Ui::DefaultCategory,
                Ui::ScrollBy => Ui::ScrollTo,
                Ui::Search => Ui::ScrollBy,
                Ui::PreviousHit => Ui::Search,
                Ui::NextHit => Ui::PreviousHit,
                Ui::Reset => Ui::NextHit,
                Ui::PreviousCategory => Ui::Reset,
                Ui::NextCategory => Ui::PreviousCategory,
                Ui::SelectRow => Ui::NextCategory,
            }),
            _ => return None,
        })
    }

    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "latin-path" => Self::LatinPath,
            "create-index-check" => Self::ScratchCreate,
            "inspect-index-check" => Self::ScratchInspect,
            "remove-index-check" => Self::ScratchRemove,
            "term-punctuation" => Self::Text(Text::Punctuation),
            "term-64" => Self::Text(Text::Length),
            "term-accent" => Self::Text(Text::Accent),
            "term-close" => Self::Text(Text::Close),
            "comma" => Self::Grammar(Grammar::Comma),
            "parentheses" => Self::Grammar(Grammar::Parentheses),
            "backslash" => Self::Grammar(Grammar::Backslash),
            "spaces" => Self::Grammar(Grammar::Spaces),
            "length64" => Self::Grammar(Grammar::Length64),
            "length256" => Self::Grammar(Grammar::Length256),
            "remove-control-list-only" => Self::RemoveControl,
            "default-category" => Self::Ui(Ui::DefaultCategory),
            "scroll-to" => Self::Ui(Ui::ScrollTo),
            "scroll-by" => Self::Ui(Ui::ScrollBy),
            "search" => Self::Ui(Ui::Search),
            "previous-hit" => Self::Ui(Ui::PreviousHit),
            "next-hit" => Self::Ui(Ui::NextHit),
            "reset-search" => Self::Ui(Ui::Reset),
            "previous-category" => Self::Ui(Ui::PreviousCategory),
            "next-category" => Self::Ui(Ui::NextCategory),
            "select-row" => Self::Ui(Ui::SelectRow),
            "member-c" => Self::MemberC,
            "prepend-control" => Self::PrependControl,
            "root" => Self::Category(CategoryStep::Root),
            "empty" => Self::Category(CategoryStep::Empty),
            "child" => Self::Category(CategoryStep::Child),
            "undo-fourth" => Self::UndoFourth,
            "redo-fourth" => Self::RedoFourth,
            "append-0005-to-1200" => Self::Bulk,
            "fourth" => Self::Fourth,
            "duplicate" => Self::Duplicate,
            "bmp" => Self::Bmp,
            "plain" => Self::Plain,
            "singleton" => Self::Singleton,
            "ascii-control" => Self::AsciiControl,
            _ => return None,
        })
    }

    fn transition(self) -> (&'static [usize], &'static [usize]) {
        match self {
            Self::LatinPath => (&EXTENDED[..1201], &latin::REQUESTED),
            Self::Text(_)
            | Self::Grammar(_)
            | Self::ScratchCreate
            | Self::ScratchInspect
            | Self::ScratchRemove => (&EXTENDED[..1201], &EXTENDED[..1201]),
            Self::RemoveControl => (&EXTENDED, &EXTENDED[..1201]),
            Self::Ui(_) => (&EXTENDED, &EXTENDED),
            Self::MemberC => (&LARGE, &EXTENDED[..1201]),
            Self::PrependControl => (&EXTENDED[..1201], &EXTENDED),
            Self::Category(_) => (&LARGE, &LARGE),
            Self::UndoFourth => (&[2, 3, 1202, 4], &[2, 3, 1202]),
            Self::RedoFourth => (&[2, 3, 1202], &[2, 3, 1202, 4]),
            Self::Bulk => (&[2, 3, 1202, 4], &LARGE),
            Self::Fourth => (&[2, 3, 1202], &[2, 3, 1202, 4]),
            Self::Duplicate => (&[2], &[2, 3]),
            Self::Bmp => (&[2, 3], &[1201, 2, 3]),
            Self::Plain => (&[2, 3], &[1202, 2, 3]),
            Self::Singleton => (&[], &[1]),
            Self::AsciiControl => (&[], &[2]),
        }
    }
}

const LARGE: [usize; 1200] = {
    let mut rows = [0; 1200];
    rows[0] = 2;
    rows[1] = 3;
    rows[2] = 1202;
    let mut i = 3;
    while i < rows.len() {
        rows[i] = i + 1;
        i += 1;
    }
    rows
};

const EXTENDED: [usize; 1202] = {
    let mut rows = [0; 1202];
    let mut i = 0;
    while i < LARGE.len() {
        rows[i] = LARGE[i];
        i += 1;
    }
    rows[1200] = 3;
    rows[1201] = 1202;
    rows
};

// Path equality can hide a mixed separator in the wire expectation on Windows.
fn corpus_root(clips: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(clips)
}

#[test]
fn retained_urls_use_exact_native_separators() {
    let clips = "m8-clips-abcdefgh";
    let root = corpus_root(clips);
    let base = env!("CARGO_MANIFEST_DIR");
    let sep = std::path::MAIN_SEPARATOR;
    let expected = format!("{base}{sep}target{sep}{clips}");
    assert!(root.to_str() == Some(expected.as_str()));
    if cfg!(windows) {
        let mixed = Path::new(base).join(format!("target/{clips}"));
        assert!(mixed == root && mixed.as_os_str() != root.as_os_str());
        let first = file(&root, latin::ALTERNATE[0]);
        let exact = format!(r"{expected}\set 2\duplicate.wav");
        assert!(first.to_str() == Some(exact.as_str()));
    }
}

fn file(root: &Path, row: usize) -> PathBuf {
    if matches!(row, latin::LONG | latin::SHORT) {
        return latin::file_name(root, row);
    }
    if matches!(row, 1201 | 1202) {
        return root
            .with_file_name(format!(
                "{}-controls",
                root.file_name().unwrap().to_str().unwrap()
            ))
            .join(if row == 1201 {
                "café 日本語.wav"
            } else {
                "control.wav"
            });
    }
    if (4..=1200).contains(&row) {
        return root.join("bulk").join(format!("clip-{row:04}.wav"));
    }
    root.join(match row {
        1 => "set 1\\café 日本語 🎵.wav",
        2 => "set 2\\duplicate.wav",
        3 => "set 3\\duplicate.wav",
        _ => unreachable!(),
    })
}

type Result<T> = std::result::Result<T, String>;

fn ensure(valid: bool, reason: &'static str) -> Result<()> {
    valid.then_some(()).ok_or_else(|| reason.into())
}

fn note(journal: &mut File, message: &str) -> Result<()> {
    writeln!(journal, "{message}")
        .and_then(|_| journal.sync_all())
        .map_err(|_| "journal failure".into())
}

fn reservation(step: Step, clips: &str, session: u64) -> String {
    format!("reserved {step:?} {clips} {session}")
}

fn follows(step: Step, clips: &str, session: u64, record: &str) -> bool {
    step.previous().is_some_and(|prior| {
        let header = reservation(prior, clips, session);
        if let Step::Text(action) = prior {
            // A legacy acknowledgement without the prior-view attestation
            // cannot advance a search sequence, even after a new observation.
            return record
                == format!(
                    "{header}\nview attestation {}\nsubmitting once\nacknowledged\nOk(())\n",
                    action.before()
                );
        }
        if step == Step::ScratchRemove {
            return record == format!("{header}\nverified empty root 13\nOk(())\n");
        }
        // The historical creation acknowledged once but the fixture expected
        // an explicit type. This specific receipt permits only a fresh read.
        if step == Step::ScratchInspect
            && record
                == format!(
                    "{header}\nsubmitting once\nacknowledged\nErr(\"unsafe scratch target\")\n"
                )
        {
            return true;
        }
        record == format!("{header}\nsubmitting once\nacknowledged\nOk(())\n")
    })
}

async fn inventory(client: &Client, root: &Path, rows: &[usize]) -> Result<SoundList> {
    ensure(
        client.sound_file_count().await.map_err(redacted)? == rows.len() as u64,
        "count mismatch",
    )?;
    let list = client.sound_list().await.map_err(redacted)?;
    ensure(list.sounds().len() == rows.len(), "list length mismatch")?;
    for (i, (item, row)) in list.sounds().iter().zip(rows).enumerate() {
        let path = file(root, *row);
        ensure(
            item.index().get() as usize == i + 1
                && item.url_text().is_some()
                && item.url_text() == path.to_str()
                && item.title().is_some()
                && item.title() == path.file_stem().and_then(|f| f.to_str()),
            "unexpected sound identity",
        )?;
    }
    Ok(list)
}

fn settled(before: usize, expected: usize, observed: u64) -> Result<bool> {
    if observed == expected as u64 {
        Ok(true)
    } else if observed == before as u64 {
        Ok(false)
    } else {
        Err("unexpected intermediate count".into())
    }
}

// Acknowledgement can precede commit. Poll only the count, never replay an edit.
async fn observe_count(client: &Client, before: usize, after: usize) -> Result<()> {
    let start = std::time::Instant::now();
    for poll in 1..=50 {
        let count = client.sound_file_count().await.map_err(redacted)?;
        if settled(before, after, count)? {
            println!(
                "count={count} polls={poll} elapsed_us={}",
                start.elapsed().as_micros()
            );
            return Ok(());
        }
        if start.elapsed().as_secs() >= 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("acknowledged effect not observed".into())
}

fn redacted(e: Error) -> String {
    format!("{e} certainty={:?}", e.delivery_certainty())
}

async fn execute(client: &Client, step: Step, root: &Path, journal: &mut File) -> Result<()> {
    let refresh = client
        .refresh_capabilities()
        .await
        .map_err(|_| "refresh failed")?;
    let identity = refresh.snapshot();
    ensure(
        identity.remote_control_version() == Evidence::Observed(RemoteControlVersion::new(1, 1, 2))
            && matches!(identity.product_version(), Evidence::Observed(v) if v.as_str() == "4.0.35")
            && identity.edition() == Evidence::Observed(SessionEdition::NonTrial),
        "identity mismatch",
    )?;
    let (before, after) = step.transition();
    let current = inventory(client, root, before).await?;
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
    )?;
    if !matches!(
        step,
        Step::ScratchCreate
            | Step::ScratchInspect
            | Step::ScratchRemove
            | Step::Text(_)
            | Step::LatinPath
    ) {
        note(journal, "submitting once")?;
    }
    match step {
        Step::LatinPath => {
            return latin::insert(client, root, identity, &current, journal).await;
        }
        Step::ScratchCreate | Step::ScratchInspect | Step::ScratchRemove => {
            return scratch::run(client, step, identity, root, &current, journal).await;
        }
        Step::Grammar(variant) => {
            let tree = client
                .categories(CategoryFields::WITH_SOUNDS)
                .await
                .map_err(redacted)?;
            verify_members(&tree, current.sounds())?;
            let before = client
                .categories(CategoryFields::METADATA_ONLY)
                .await
                .map_err(redacted)?;
            let name = variant.name();
            ensure(
                !before.categories().any(|c| c.name() == Some(name.as_str())),
                "existing probe",
            )?;
            ensure(
                client.is_current_capability_snapshot(identity),
                "session changed",
            )?;
            client
                .add_category(&name, CategoryParent::Root)
                .await
                .map_err(redacted)?;
            note(journal, "acknowledged")?;
            observe_category(client, &name, CategoryParent::Root, before).await?;
            Ok(())
        }
        Step::RemoveControl => {
            let tree = client
                .categories(CategoryFields::WITH_SOUNDS)
                .await
                .map_err(redacted)?;
            verify_members(&tree, current.sounds())?;
            ensure(
                client.is_current_capability_snapshot(identity),
                "session changed",
            )?;
            client.remove_selected_entries(RemovalMode::ListOnly).await
        }
        Step::Text(action) => {
            let tree = client
                .categories(CategoryFields::WITH_SOUNDS)
                .await
                .map_err(redacted)?;
            verify_members(&tree, current.sounds())?;
            ensure(
                client.is_current_capability_snapshot(identity),
                "session changed",
            )?;
            note(journal, &format!("view attestation {}", action.before()))?;
            note(journal, "submitting once")?;
            match action.term() {
                Some(term) => client.search(&term).await,
                None => client.reset_search().await,
            }
        }
        Step::Ui(action) => {
            let tree = client
                .categories(CategoryFields::WITH_SOUNDS)
                .await
                .map_err(redacted)?;
            verify_members(&tree, current.sounds())?;
            let default = tree
                .categories()
                .find(|node| node.index().get() == 2)
                .ok_or("missing default category")?;
            ensure(
                default
                    .sounds()
                    .present()
                    .is_some_and(|entries| entries.len() == 1200),
                "wrong default category",
            )?;
            ensure(
                client.is_current_capability_snapshot(identity),
                "session changed",
            )?;
            action.apply(client, default.index()).await
        }
        Step::MemberC | Step::PrependControl => {
            let tree = client
                .categories(CategoryFields::WITH_SOUNDS)
                .await
                .map_err(redacted)?;
            let child = subset(&tree)?;
            let prior = &current.sounds()[1200..];
            ensure(
                child.sounds().present().unwrap_or_default() == prior,
                "wrong subset contents",
            )?;
            ensure(
                client.is_current_capability_snapshot(identity),
                "session changed",
            )?;
            let index = child.index();
            let row = *after.last().ok_or("missing planned member")?;
            client
                .insert_sound_in_category(
                    &file(root, row),
                    index,
                    CategoryPosition::try_new(1).map_err(redacted)?,
                )
                .await
        }
        Step::Category(action) => {
            action.apply(client, identity, journal).await?;
            Ok(())
        }
        Step::UndoFourth => client.undo().await,
        Step::RedoFourth => client.redo().await,
        Step::Bulk => {
            let start = std::time::Instant::now();
            for row in 5..=1200 {
                ensure(
                    start.elapsed().as_secs() < 180
                        && client.is_current_capability_snapshot(identity)
                        && client.play_status().await.map_err(redacted)? == PlayStatus::Stopped
                        && client
                            .recording_position()
                            .await
                            .map_err(redacted)?
                            .as_duration()
                            .is_zero()
                        && client.sound_file_count().await.map_err(redacted)? == row as u64 - 1
                        && client.is_current_capability_snapshot(identity),
                    "bulk precondition changed",
                )?;
                let path = file(root, row);
                note(journal, &format!("submitting row {row}"))?;
                client.add_sound(&path).await.map_err(redacted)?;
                note(journal, &format!("acknowledged row {row}"))?;
                observe_count(client, row - 1, row).await?;
                let index = SoundIndex::try_new(row as i32).map_err(redacted)?;
                let range = SoundRange::try_new(index, index).map_err(redacted)?;
                let part = client.sound_list_range(range).await.map_err(redacted)?;
                ensure(
                    matches!(part.sounds(), [item] if item.index() == index
                    && item.url_text().is_some() && item.url_text() == path.to_str()
                    && item.title() == path.file_stem().and_then(|s| s.to_str())),
                    "bulk entry mismatch",
                )?;
                note(journal, &format!("verified row {row}"))?;
            }
            println!("bulk elapsed_ms={}", start.elapsed().as_millis());
            Ok(())
        }
        Step::Fourth => client.add_sound(&file(root, 4)).await,
        Step::Duplicate => client.add_sound(&file(root, 3)).await,
        Step::Bmp | Step::Plain => {
            client
                .insert_sound(
                    &file(root, after[0]),
                    SoundIndex::try_new(1).map_err(redacted)?,
                )
                .await
        }
        Step::Singleton => client.add_sound(&file(root, 1)).await,
        Step::AsciiControl => client.add_sound(&file(root, 2)).await,
    }
    .map_err(redacted)?;
    if !matches!(step, Step::Category(_) | Step::Grammar(_)) {
        note(journal, "acknowledged")?;
    }
    observe_count(client, before.len(), after.len()).await?;
    let updated = inventory(client, root, after).await?;
    if matches!(
        step,
        Step::MemberC
            | Step::PrependControl
            | Step::RemoveControl
            | Step::Ui(_)
            | Step::Grammar(_)
            | Step::Text(_)
    ) {
        let tree = client
            .categories(CategoryFields::WITH_SOUNDS)
            .await
            .map_err(redacted)?;
        verify_members(&tree, updated.sounds())?;
    }
    ensure(
        client.play_status().await.map_err(redacted)? == PlayStatus::Stopped
            && client
                .recording_position()
                .await
                .map_err(redacted)?
                .as_duration()
                .is_zero()
            && client.is_current_capability_snapshot(identity),
        "session or activity changed",
    )
}

fn verify_clips(clips: &str, pair: bool) -> Result<()> {
    let mode = if pair {
        "--verify-latin-pair"
    } else {
        "--verify-controls"
    };
    ensure(
        std::process::Command::new("python")
            .args(["-I", "scripts/m8-fixtures.py", mode, clips])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|_| "fixture verifier unavailable")?
            .success(),
        "fixture verification failed",
    )
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum CategoryStep {
    Root,
    Empty,
    Child,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Grammar {
    Comma,
    Parentheses,
    Backslash,
    Spaces,
    Length64,
    Length256,
}

impl Grammar {
    fn name(self) -> String {
        match self {
            Self::Comma => "M8,comma".into(),
            Self::Parentheses => "M8(parentheses)".into(),
            Self::Backslash => r"M8\slash".into(),
            Self::Spaces => " M8 spaces ".into(),
            Self::Length64 => format!("M8-{}", "a".repeat(61)),
            Self::Length256 => format!("M8-{}", "b".repeat(253)),
        }
    }
}

fn subset(tree: &CategoryTree) -> Result<CategoryView<'_>> {
    let mut parents = tree.categories().filter(|n| n.name() == Some("M8 € café"));
    let parent = parents.next().ok_or("missing Unicode root")?;
    ensure(parents.next().is_none(), "ambiguous Unicode root")?;
    let mut children = parent.subcategories();
    let empty = children.next().ok_or("missing empty control")?;
    let child = children.next().ok_or("missing subset")?;
    ensure(
        children.next().is_none()
            && parent.index().get() == 4
            && empty.index().get() == 5
            && child.index().get() == 6
            && empty.subcategories().len() == 0
            && child.subcategories().len() == 0
            && empty.name() == Some("Empty")
            && empty.sounds().present().is_none()
            && child.name() == Some("Subset"),
        "unexpected control layout",
    )?;
    Ok(child)
}

fn verify_members(tree: &CategoryTree, sounds: &[Sound]) -> Result<()> {
    let selected = subset(tree)?;
    let members = selected
        .sounds()
        .present()
        .ok_or("missing subset members")?;
    ensure(
        (1201..=1202).contains(&sounds.len()) && members.iter().eq(sounds[1200..].iter().rev()),
        "subset order or identity",
    )
}

impl CategoryStep {
    fn name(self) -> &'static str {
        match self {
            Self::Root => "M8 café",
            Self::Empty => "Empty",
            Self::Child => "Subset",
        }
    }

    fn parent(self, tree: &CategoryTree) -> Result<CategoryParent> {
        if self == Self::Root {
            ensure(tree.categories().len() == 2, "unexpected root count")?;
            return Ok(CategoryParent::Root);
        }
        let mut roots = tree.categories().filter(|n| n.name() == Some("M8 € café"));
        let parent = roots.next().ok_or("missing parent")?;
        ensure(roots.next().is_none(), "ambiguous parent")?;
        let names = parent.subcategories().map(|c| c.name()).collect::<Vec<_>>();
        ensure(
            match self {
                Self::Empty => names.is_empty(),
                Self::Child => names == [Some(Self::Empty.name())],
                Self::Root => false,
            },
            "unexpected children",
        )?;
        Ok(CategoryParent::Index(parent.index()))
    }

    async fn apply(
        self,
        client: &Client,
        identity: &CapabilitySnapshot,
        journal: &mut File,
    ) -> Result<()> {
        let before = client
            .categories(CategoryFields::METADATA_ONLY)
            .await
            .map_err(redacted)?;
        let parent = self.parent(&before)?;
        ensure(
            !before.categories().any(|n| n.name() == Some(self.name())),
            "name collision",
        )?;
        ensure(
            client.is_current_capability_snapshot(identity),
            "session changed",
        )?;
        client
            .add_category(self.name(), parent)
            .await
            .map_err(redacted)?;
        note(journal, "acknowledged")?;
        observe_category(client, self.name(), parent, before).await
    }
}

async fn observe_category(
    client: &Client,
    name: &str,
    parent: CategoryParent,
    before: CategoryTree,
) -> Result<()> {
    for _ in 0..30 {
        let tree = client
            .categories(CategoryFields::METADATA_ONLY)
            .await
            .map_err(redacted)?;
        let found = match parent.as_index() {
            None => tree.categories().filter(|n| n.name() == Some(name)).count(),
            Some(index) => tree
                .categories()
                .find(|n| n.index() == index)
                .ok_or("missing parent after creation")?
                .subcategories()
                .filter(|n| n.name() == Some(name))
                .count(),
        };
        if found == 1 {
            if parent == CategoryParent::Root {
                ensure(
                    tree.categories().len() == before.categories().len() + 1,
                    "wrong root count",
                )?;
            }
            if let Some(index) = parent.as_index() {
                let previous = before
                    .categories()
                    .find(|n| n.index() == index)
                    .ok_or("unknown parent")?;
                let updated = tree
                    .categories()
                    .find(|n| n.index() == index)
                    .ok_or("lost parent")?;
                ensure(
                    tree.categories().len() == before.categories().len()
                        && updated.name() == previous.name()
                        && updated.subcategories().len() == previous.subcategories().len() + 1
                        && updated.subcategories().last().and_then(|n| n.name()) == Some(name)
                        && previous
                            .subcategories()
                            .zip(updated.subcategories())
                            .all(|(a, b)| a.index() == b.index() && a.name() == b.name()),
                    "unexpected sibling change",
                )?;
            }
            ensure(
                before
                    .categories()
                    .zip(tree.categories())
                    .all(|(a, b)| a.index() == b.index() && a.name() == b.name()),
                "root drift",
            )?;
            return Ok(());
        }
        ensure(found == 0 && tree == before, "unexpected category change")?;
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    Err("no category effect observed".into())
}

struct Authorization {
    step: Step,
    clips: String,
    session: u64,
}

fn authorize(get: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<Authorization> {
    let read = |name: &str| {
        get(name)
            .and_then(|s| s.into_string().ok())
            .ok_or("missing dedicated lab setting")
    };
    ensure(
        read("SOUNDPAD_M8_PROFILE")? == "steam-paid"
            && read("SOUNDPAD_M8_BUILD")? == "4.0.35"
            && read("SOUNDPAD_M8_SCOPE")? == "synthetic-list-only"
            && read("SOUNDPAD_M8_APPROVAL")? == "dedicated-steam-4.0.35-no-audio"
            && get("SOUNDPAD_M8_COUNT").is_none()
            && get("SOUNDPAD_M8_LAYOUT").is_none()
            && get("SOUNDPAD_M8_LIMIT").is_none()
            && get("SOUNDPAD_M8_P09").is_none(),
        "scope mismatch",
    )?;
    let step = Step::parse(&read("SOUNDPAD_M8_STEP")?).ok_or("unknown step")?;
    if step == Step::LatinPath {
        ensure(
            read("SOUNDPAD_M8_P03")? == "verified-pair-subset-6-first-once",
            "missing P03 preflight",
        )?;
    } else {
        ensure(get("SOUNDPAD_M8_P03").is_none(), "stale P03 preflight")?;
    }
    if let Step::Text(action) = step {
        ensure(
            read("SOUNDPAD_M8_SEARCH_VIEW")? == action.before(),
            "missing independent UI observation",
        )?;
    } else {
        ensure(
            get("SOUNDPAD_M8_SEARCH_VIEW").is_none(),
            "stale search view",
        )?;
    }
    match step {
        Step::ScratchCreate | Step::ScratchInspect | Step::ScratchRemove => {
            let expected = match step {
                Step::ScratchCreate => "create-new-root-once",
                Step::ScratchInspect => "independent-xml-matched-root-13",
                _ => "remove-verified-empty-root-13-once",
            };
            ensure(
                read("SOUNDPAD_M8_SCRATCH")? == expected,
                "wrong scratch grant",
            )?;
        }
        _ => ensure(get("SOUNDPAD_M8_SCRATCH").is_none(), "stale scratch grant")?,
    }
    if step == Step::RemoveControl {
        ensure(
            read("SOUNDPAD_M8_SELECTION")? == "subset-first-1202-only",
            "independent selection evidence missing",
        )?;
    } else {
        ensure(
            get("SOUNDPAD_M8_SELECTION").is_none(),
            "stale selection evidence",
        )?;
    }
    let raw = read("SOUNDPAD_M8_SESSION")?;
    let session = raw.parse::<u64>().map_err(|_| "invalid session")?;
    ensure(session > 0 && session.to_string() == raw, "invalid session")?;
    let clips = read("SOUNDPAD_M8_CLIPS")?;
    ensure(m8::valid_corpus(&clips), "invalid corpus")?;
    Ok(Authorization {
        step,
        clips,
        session,
    })
}

#[test]
#[ignore = "one explicit authorized operation on the dedicated Steam disposable library"]
fn disposable_step() -> Result<()> {
    ensure(cfg!(windows), "Windows lab required")?;
    let Authorization {
        step,
        clips,
        session,
    } = authorize(|name| std::env::var_os(name))?;
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let root = corpus_root(&clips);
    let marker = |action| target.join(format!("m8-{clips}-{action:?}.journal"));
    let mut journal =
        File::create_new(marker(step)).map_err(|_| "spent step or unavailable journal")?;
    note(&mut journal, &reservation(step, &clips, session))?;
    let mut run = || -> Result<()> {
        let check_prior = |step: Step| -> Result<()> {
            let Some(prior) = step.previous() else {
                return Ok(());
            };
            let mut record = String::new();
            File::open(marker(prior))
                .and_then(|file| file.take(512).read_to_string(&mut record))
                .map_err(|_| "missing prior receipt")?;
            ensure(
                follows(step, &clips, session, &record),
                "prior step incomplete or changed",
            )
        };
        check_prior(step)?;
        if step == Step::ScratchRemove {
            check_prior(Step::ScratchInspect)?;
        }
        verify_clips(&clips, step == Step::LatinPath)?;
        let first = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| "runtime unavailable")?
            .block_on(async {
                let client = Client::connect().await.map_err(redacted)?;
                let first = execute(&client, step, &root, &mut journal).await;
                let close = client.shutdown().await.map_err(redacted);
                if let Err(error) = &close {
                    eprintln!("shutdown failed {error}");
                }
                first.and(close)
            });
        let verification = verify_clips(&clips, step == Step::LatinPath);
        if verification.is_err() {
            eprintln!("post-run fixture verification failed");
        }
        first.and(verification)
    };
    let result = run();
    let saved = note(&mut journal, &format!("{result:?}"));
    result.and(saved)
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Text {
    Punctuation,
    Length,
    Accent,
    Close,
}

impl Text {
    // Observation tokens are single-case operator attestations. Never send them.
    fn before(self) -> &'static str {
        match self {
            Self::Punctuation => "visibly-closed",
            Self::Length => "punctuation-exact",
            Self::Accent => "64-exact",
            Self::Close => "accent-exact",
        }
    }

    fn term(self) -> Option<String> {
        match self {
            Self::Punctuation => Some("M8,(q)".into()),
            Self::Length => Some(format!("M8-{}", "x".repeat(61))),
            Self::Accent => Some("M8-é".into()),
            Self::Close => None,
        }
    }
}

#[test]
fn search_controls_are_ordered_and_use_only_fixed_inputs() {
    let mut previous = None;
    for (name, action, text) in [
        (
            "term-punctuation",
            Text::Punctuation,
            Some("M8,(q)".to_owned()),
        ),
        (
            "term-64",
            Text::Length,
            Some(format!("M8-{}", "x".repeat(61))),
        ),
        ("term-accent", Text::Accent, Some("M8-\u{e9}".into())),
        ("term-close", Text::Close, None),
    ] {
        let step = Step::parse(name).unwrap();
        assert_eq!(step, Step::Text(action));
        assert_eq!(step.previous(), previous);
        if let Some(prior @ Step::Text(before)) = previous {
            let header = reservation(prior, "clips", 123);
            let sent = "submitting once\nacknowledged\nOk(())\n";
            let prior_view = before.before();
            let good = format!("{header}\nview attestation {prior_view}\n{sent}");
            assert!(follows(step, "clips", 123, &good));
            assert!(!follows(step, "clips", 124, &good));
            for blocked in [
                format!("{header}\n{sent}"),
                good.replace(prior_view, "unobserved"),
                good.replace("acknowledged\n", ""),
                good.replace("Ok(())", "Err(failed)"),
            ] {
                assert!(!follows(step, "clips", 123, &blocked));
            }
        }
        assert_eq!(step.transition(), (&EXTENDED[..1201], &EXTENDED[..1201]));
        assert_eq!(action.term(), text);
        let parse = |view: Option<&str>| {
            authorize(|key| {
                Some(
                    match key {
                        "SOUNDPAD_M8_PROFILE" => "steam-paid",
                        "SOUNDPAD_M8_BUILD" => "4.0.35",
                        "SOUNDPAD_M8_SCOPE" => "synthetic-list-only",
                        "SOUNDPAD_M8_APPROVAL" => "dedicated-steam-4.0.35-no-audio",
                        "SOUNDPAD_M8_SESSION" => "123",
                        "SOUNDPAD_M8_CLIPS" => "m8-clips-abcd0000",
                        "SOUNDPAD_M8_STEP" => name,
                        "SOUNDPAD_M8_SEARCH_VIEW" => view?,
                        _ => return None,
                    }
                    .into(),
                )
            })
        };
        assert_eq!(parse(Some(action.before())).unwrap().step, step);
        assert!(parse(None).is_err());
        assert!(parse(Some("unknown")).is_err());
        assert!(parse(Some("closed")).is_err());
        assert!(parse(Some("accent-observed")).is_err());
        previous = Some(step);
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Ui {
    DefaultCategory,
    ScrollTo,
    ScrollBy,
    Search,
    PreviousHit,
    NextHit,
    Reset,
    PreviousCategory,
    NextCategory,
    SelectRow,
}

impl Ui {
    async fn apply(
        self,
        client: &Client,
        default: CategoryIndex,
    ) -> std::result::Result<(), Error> {
        match self {
            Self::DefaultCategory => client.select_category(default).await,
            Self::ScrollTo => client.scroll_to(SoundRow::try_new(100)?).await,
            Self::ScrollBy => client.scroll_by(2).await,
            Self::Search => client.search("duplicate").await,
            Self::PreviousHit => client.select_previous_hit().await,
            Self::NextHit => client.select_next_hit().await,
            Self::Reset => client.reset_search().await,
            Self::PreviousCategory => client.select_previous_category().await,
            Self::NextCategory => client.select_next_category().await,
            Self::SelectRow => client.select_row(SoundRow::try_new(1)?).await,
        }
    }
}

async fn inspect(client: &Client, root: &Path, rows: &[usize], plan: &m8::Plan) -> Result<()> {
    m8::verify(client, plan).await.map_err(|e| e.to_string())?;
    let identity = client.capability_snapshot().ok_or("missing identity")?;
    let retained = rows == latin::ALTERNATE;
    if retained {
        ensure(
            identity.remote_control_version()
                == Evidence::Observed(RemoteControlVersion::new(1, 1, 2)),
            "retained RC drift",
        )?;
        scratch::idle(client, &identity).await?;
    }
    let list = inventory(client, root, rows).await?;
    let all = list.sounds();
    let mut category_order: Vec<_> = all.iter().take(1200).collect();
    if rows.starts_with(&[2, 3, 1202]) {
        category_order[..3].rotate_right(1);
    }
    for (i, sound) in all.iter().enumerate() {
        ensure(
            sound.artist() == Some("")
                && sound.tag_text() == sound.title()
                && sound.last_played_on_text() == Some("")
                && sound.play_count() == Some(0)
                && sound.added_on_text().is_some_and(|s| !s.is_empty())
                && sound.color_text().is_none(),
            "metadata changed",
        )?;
        if !(3..1200).contains(&i) && rows[i] != latin::SHORT {
            ensure(sound.duration_text() == Some("0:08"), "unexpected duration")?;
        } else {
            ensure(
                sound.duration_text() == Some("0:00"),
                "unexpected short duration",
            )?;
        }
    }
    let two = SoundIndex::try_new(2).map_err(redacted)?;
    let suffix = client.sound_list_from(two).await.map_err(redacted)?;
    ensure(suffix.sounds() == &all[1..], "suffix mismatch")?;
    for end in [2, 3] {
        let range = SoundRange::try_new(two, SoundIndex::try_new(end).map_err(redacted)?)
            .map_err(redacted)?;
        let part = client.sound_list_range(range).await.map_err(redacted)?;
        ensure(
            part.sounds() == &all[1..all.len().min(end as usize)],
            "range mismatch",
        )?;
    }
    let mut projection = m8::retained::Projection::default();
    if retained {
        m8::retained::ranges(client, all)
            .await
            .map_err(|e| e.to_string())?;
    }
    for fields in [
        CategoryFields::METADATA_ONLY,
        CategoryFields::WITH_SOUNDS,
        CategoryFields::WITH_ICONS,
        CategoryFields::WITH_SOUNDS_AND_ICONS,
    ] {
        let tree = client.categories(fields).await.map_err(redacted)?;
        if retained {
            verify_retained_names(&tree)?;
            projection
                .check(client, fields, &tree, all)
                .await
                .map_err(|e| e.to_string())?;
        }
        if rows.len() > 1200 {
            let child = subset(&tree)?;
            if fields.with_sounds() {
                verify_members(&tree, all)?;
            }
            let direct = client
                .category(child.index(), fields)
                .await
                .map_err(redacted)?;
            let view = direct.as_view();
            ensure(
                view.index() == child.index()
                    && view.name() == child.name()
                    && view.category_type_raw() == child.category_type_raw()
                    && view.hidden() == child.hidden()
                    && view.sounds().present() == child.sounds().present()
                    && view.icon_text().present() == child.icon_text().present(),
                "direct subset mismatch",
            )?;
        }
        for index in [1, 2] {
            let node = tree
                .categories()
                .find(|n| n.index().get() == index)
                .ok_or("missing baseline category")?;
            let direct = client
                .category(node.index(), fields)
                .await
                .map_err(redacted)?;
            let view = direct.as_view();
            ensure(
                node.index() == view.index()
                    && node.name() == view.name()
                    && node.category_type_raw() == view.category_type_raw()
                    && node.hidden() == view.hidden()
                    && node.sounds().present() == view.sounds().present()
                    && node.icon_text().present() == view.icon_text().present(),
                "category drift",
            )?;
            if fields.with_sounds() {
                ensure(
                    if index == 1 {
                        node.sounds().present().is_none()
                    } else {
                        node.sounds()
                            .present()
                            .is_some_and(|items| items.iter().eq(category_order.iter().copied()))
                    },
                    "category membership mismatch",
                )?;
            }
        }
    }
    ensure(
        client.sound_file_count().await.map_err(redacted)? == rows.len() as u64,
        "final count",
    )?;
    if retained {
        scratch::idle(client, &identity).await?;
        println!("P10 retained tail, parent and all four category projections matched");
    }
    println!(
        "verified {} entries, metadata, suffix, ranges and both baseline categories",
        rows.len()
    );
    Ok(())
}

fn verify_retained_names(tree: &CategoryTree) -> Result<()> {
    subset(tree)?;
    let truncated = Grammar::Length256.name();
    let expected = [
        "M8 cafÃ©".to_owned(),
        "M8 € café".to_owned(),
        Grammar::Comma.name(),
        Grammar::Parentheses.name(),
        Grammar::Backslash.name(),
        Grammar::Length64.name(),
        truncated.chars().take(200).collect(),
        Grammar::Spaces.name(),
    ];
    ensure(
        tree.categories()
            .skip(2)
            .map(|root| root.name())
            .eq(expected.iter().map(|name| Some(name.as_str()))),
        "retained root name drift",
    )
}

#[test]
#[ignore = "read-only comparison on explicitly identified synthetic controls"]
fn control_inventory() -> Result<()> {
    let get = |name| std::env::var(name).map_err(|_| "missing control setting");
    ensure(
        cfg!(windows)
            && get("SOUNDPAD_M8_SCOPE")? == "control-inventory"
            && get("SOUNDPAD_M8_PROFILE")? == "steam-paid"
            && get("SOUNDPAD_M8_BUILD")? == "4.0.35",
        "wrong control session",
    )?;
    let rows: &[usize] = match get("SOUNDPAD_M8_LAYOUT")?.as_str() {
        "b" => &[2],
        "bc" => &[2, 3],
        "bmp" => &[1201, 2, 3],
        "plain" => &[1202, 2, 3],
        "category-first" => &[2, 3, 1202],
        "four" => &[2, 3, 1202, 4],
        "large" => &LARGE,
        "member" => &EXTENDED[..1201],
        "nested" => &EXTENDED,
        "latin-requested" => &latin::REQUESTED,
        "latin-alternate" => &latin::ALTERNATE,
        _ => return Err("unsupported layout".into()),
    };
    let clips = get("SOUNDPAD_M8_CLIPS")?;
    ensure(m8::valid_corpus(&clips), "invalid corpus")?;
    let pair = rows == latin::REQUESTED || rows == latin::ALTERNATE;
    if pair {
        for key in [
            "STEP",
            "APPROVAL",
            "P03",
            "P09",
            "SEARCH_VIEW",
            "SELECTION",
            "SCRATCH",
            "LIMIT",
            "SESSION",
            "COUNT",
        ] {
            ensure(
                std::env::var_os(format!("SOUNDPAD_M8_{key}")).is_none(),
                "mixed P03 settings",
            )?;
        }
    }
    verify_clips(&clips, pair)?;
    let root = corpus_root(&clips);
    let plan = m8::Plan::parse("steam-paid", "4.0.35", "identity", None)?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "runtime unavailable")?
        .block_on(async {
            let client = Client::connect().await.map_err(redacted)?;
            let result = inspect(&client, &root, rows, &plan).await;
            let shutdown = client.shutdown().await.map_err(redacted);
            if let (Err(_), Err(error)) = (&result, &shutdown) {
                eprintln!("inventory shutdown also failed: {error}");
            }
            result.and(shutdown)
        })
}

#[test]
fn only_known_list_edits_and_exact_transitions() {
    assert_eq!(Grammar::Length64.name().len(), 64);
    assert_eq!(Grammar::Length256.name().len(), 256);
    assert_eq!(
        Step::RemoveControl.previous(),
        Some(Step::Ui(Ui::SelectRow))
    );
    assert_eq!(
        Step::RemoveControl.transition().1,
        Step::MemberC.transition().1
    );
    assert_eq!(Step::Fourth.transition().1, Step::UndoFourth.transition().0);
    assert_eq!(
        Step::UndoFourth.transition().1,
        Step::RedoFourth.transition().0
    );
    assert_eq!(Step::RedoFourth.transition().1, Step::Bulk.transition().0);
    assert_eq!(&LARGE[..4], Step::Bulk.transition().0);
    assert!(LARGE[3..].iter().copied().eq(4..=1200));
    assert_eq!(
        Step::MemberC.transition().1,
        Step::PrependControl.transition().0
    );
    assert_eq!(&EXTENDED[..1200], &LARGE);
    assert_eq!(&EXTENDED[1200..], &[3, 1202]);
    assert_ne!(Step::Plain.transition().1, Step::Fourth.transition().0);
    assert!(!settled(0, 1, 0).unwrap());
    assert!(settled(0, 1, 1).unwrap());
    assert!(settled(0, 1, 2).is_err());
    for rejected in [
        "",
        "play",
        "remove",
        "save",
        "start",
        "record",
        "add",
        "singleton ",
    ] {
        assert!(Step::parse(rejected).is_none());
    }
    assert_eq!(Step::Singleton.transition(), (&[][..], &[1][..]));
    assert_eq!(Step::AsciiControl.transition(), (&[][..], &[2][..]));
    assert_eq!(
        Step::AsciiControl.transition().1,
        Step::Duplicate.transition().0
    );
    assert_eq!(Step::Duplicate.transition().1, Step::Plain.transition().0);
    assert_eq!(Step::Fourth.transition(), Step::RedoFourth.transition());
    let complete = "reserved UndoFourth clips 1\nsubmitting once\nacknowledged\nOk(())\n";
    assert!(follows(Step::RedoFourth, "clips", 1, complete));
    assert!(!follows(Step::RedoFourth, "clips", 2, complete));
    assert!(!follows(Step::RedoFourth, "other", 1, complete));
    assert!(!follows(Step::Fourth, "clips", 1, complete));
    for record in [
        "",
        "reserved UndoFourth clips 1\n",
        "reserved UndoFourth clips 1\nsubmitting once\n",
        "reserved UndoFourth clips 1\nsubmitting once\nacknowledged\nErr(uncertain)\n",
    ] {
        assert!(!follows(Step::RedoFourth, "clips", 1, record));
    }
}

#[test]
fn dedicated_approval_is_narrow_and_selection_is_single_purpose() {
    let base = [
        ("SOUNDPAD_M8_PROFILE", "steam-paid"),
        ("SOUNDPAD_M8_BUILD", "4.0.35"),
        ("SOUNDPAD_M8_SCOPE", "synthetic-list-only"),
        ("SOUNDPAD_M8_APPROVAL", "dedicated-steam-4.0.35-no-audio"),
        ("SOUNDPAD_M8_CLIPS", "m8-clips-1234_m8a"),
        ("SOUNDPAD_M8_SESSION", "1"),
        ("SOUNDPAD_M8_STEP", "remove-control-list-only"),
        ("SOUNDPAD_M8_SELECTION", "subset-first-1202-only"),
    ];
    let parse = |key: &str, value: Option<&str>| {
        authorize(|k| {
            if k == key {
                value.map(Into::into)
            } else {
                base.iter()
                    .find(|(name, _)| k == *name)
                    .map(|(_, v)| (*v).into())
            }
        })
    };
    assert_eq!(parse("", None).unwrap().step, Step::RemoveControl);
    for (key, _) in base {
        assert!(parse(key, None).is_err());
        assert!(parse(key, Some("")).is_err());
    }
    for (key, value) in [
        ("PROFILE", "standalone-paid"),
        ("BUILD", "4.0.36"),
        ("CLIPS", "m8-clips-../clips"),
        ("SESSION", "0"),
        ("SESSION", "01"),
        ("SESSION", "+1"),
        ("LIMIT", "category-once"),
        ("P03", "verified-pair-subset-6-first-once"),
        ("P09", "operator-stop-and-restart"),
        ("SEARCH_VIEW", "punctuation-exact"),
        ("SCRATCH", "remove-verified-empty-root-13-once"),
        ("STEP", "remove-from-disk"),
        ("STEP", "duplicate"),
        ("SELECTION", "subset"),
        ("LAYOUT", "member"),
        ("COUNT", "1202"),
    ] {
        assert!(parse(&format!("SOUNDPAD_M8_{key}"), Some(value)).is_err());
    }
    let mut prior = Step::PrependControl;
    for name in [
        "default-category",
        "scroll-to",
        "scroll-by",
        "search",
        "previous-hit",
        "next-hit",
        "reset-search",
        "previous-category",
        "next-category",
        "select-row",
        "remove-control-list-only",
    ] {
        let next = Step::parse(name).unwrap();
        assert_eq!(next.previous(), Some(prior));
        assert_eq!(next.transition().0, prior.transition().1);
        prior = next;
    }
}
