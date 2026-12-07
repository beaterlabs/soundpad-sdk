//! Typed case dispatcher and disposable-library checks.

#![allow(dead_code, reason = "the live adapter is selected only on Windows")]

use soundpad_sdk::{
    CategoryFields, CategoryIndex, CategoryParent, CategoryPosition, CategorySelector,
    CategoryView, Client, Error, MillisecondOffset, OutputLines, PlayStatus, RemovalMode,
    SeekPosition, SoundIndex, SoundList, SoundRange, SoundRow, Volume,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SCENARIOS: &str = include_str!("../fixtures/m8-scenarios.tsv");
const ANCHOR: &str = "01-anchor.wav";
const BASELINE: [&str; 3] = [ANCHOR, "02-middle.wav", "03-final.wav"];
const INSERT: &str = "04-insert café 日本語 😀.wav";

#[derive(Clone, Copy)]
struct Scenario<'a> {
    number: u8,
    subcase: &'a str,
    mutation: bool,
}

fn select(case: &str, subcase: &str, effect: &str) -> Option<Scenario<'static>> {
    for row in SCENARIOS.lines().skip(1) {
        let mut fields = row.split('\t');
        let id = fields.next()?;
        let variant = fields.next()?;
        let mode = fields.next()?;
        let setup = fields.next()?;
        if (id, variant, mode, setup) == (case, subcase, effect, "fixture") {
            return Some(Scenario {
                number: id.strip_prefix("I-")?.parse().ok()?,
                subcase: variant,
                mutation: mode == "mutation",
            });
        }
    }
    None
}

#[derive(Debug)]
enum Failed {
    Sdk(Error),
    Append(&'static str, Error, bool),
    Precondition,
    NoFixtureCategory,
    Observation,
}

impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        Self::Sdk(error)
    }
}

type Result<T> = std::result::Result<T, Failed>;

fn require(value: bool) -> Result<()> {
    if value {
        Ok(())
    } else {
        Err(Failed::Observation)
    }
}

struct Fixture {
    root: PathBuf,
    resolved: PathBuf,
    category_prefix: String,
}

impl Fixture {
    fn open(id: &str) -> Result<Self> {
        let root = std::env::var_os("SOUNDPAD_M8_FIXTURE_ROOT")
            .map(PathBuf::from)
            .ok_or(Failed::Precondition)?;
        let expected = format!("m8-fixture-{id}");
        if !root.is_absolute() || root.file_name().and_then(|name| name.to_str()) != Some(&expected)
        {
            return Err(Failed::Precondition);
        }
        let resolved = root.canonicalize().map_err(|_| Failed::Precondition)?;
        if resolved.file_name().and_then(|name| name.to_str()) != Some(&expected) {
            return Err(Failed::Precondition);
        }
        let fixture = Self {
            root,
            resolved,
            category_prefix: format!("M8-fixture-{id}-"),
        };
        fixture.local_file(ANCHOR)?;
        Ok(fixture)
    }

    fn local_file(&self, name: &str) -> Result<PathBuf> {
        let file = self.root.join(name);
        if file.canonicalize().map_err(|_| Failed::Precondition)? != self.resolved.join(name)
            || !file.is_file()
        {
            return Err(Failed::Precondition);
        }
        Ok(file)
    }

    fn names(&self, list: &SoundList) -> Result<Vec<String>> {
        list.sounds().iter().map(|sound| self.name(sound)).collect()
    }

    fn owns_category(&self, view: CategoryView<'_>) -> bool {
        view.name()
            .is_some_and(|name| name.starts_with(&self.category_prefix))
    }

    fn name(&self, sound: &soundpad_sdk::Sound) -> Result<String> {
        let path = decode_url(sound.url_text().ok_or(Failed::Precondition)?);
        let name = fixture_leaf(&path, &self.root, &self.resolved).ok_or(Failed::Precondition)?;
        if path.canonicalize().map_err(|_| Failed::Precondition)? != self.resolved.join(name) {
            return Err(Failed::Precondition);
        }
        Ok(name.to_owned())
    }
}

fn fixture_leaf<'a>(path: &'a Path, root: &Path, resolved: &Path) -> Option<&'a str> {
    let parent = path.parent()?;
    if parent != root && parent != resolved {
        return None;
    }
    path.file_name()?.to_str().filter(|name| media_name(name))
}

fn media_name(name: &str) -> bool {
    matches!(name, ANCHOR | "02-middle.wav" | "03-final.wav" | INSERT)
        || name
            .strip_prefix("large-")
            .and_then(|s| s.strip_suffix(".wav"))
            .is_some_and(|s| {
                s.len() == 4
                    && s.bytes().all(|b| b.is_ascii_digit())
                    && s.parse::<u16>().is_ok_and(|n| (1..=1200).contains(&n))
            })
}

fn decode_url(value: &str) -> PathBuf {
    let Some(url) = value.strip_prefix("file:///") else {
        return PathBuf::from(value);
    };
    let mut bytes = Vec::with_capacity(url.len());
    let mut remaining = url.as_bytes();
    while let Some((&first, rest)) = remaining.split_first() {
        if first == b'%'
            && rest.len() >= 2
            && let Ok(hex) = std::str::from_utf8(&rest[..2])
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            bytes.push(byte);
            remaining = &rest[2..];
        } else {
            bytes.push(first);
            remaining = rest;
        }
    }
    PathBuf::from(String::from_utf8(bytes).unwrap_or_default())
}

fn fields(subcase: &str) -> CategoryFields {
    CategoryFields::new(
        matches!(subcase, "sounds" | "both"),
        matches!(subcase, "icons" | "both" | "large-icons"),
    )
}

fn lines(subcase: &str) -> OutputLines {
    match subcase.rsplit('-').next().unwrap_or(subcase) {
        "microphone" => OutputLines::MICROPHONE,
        "both" => OutputLines::BOTH,
        _ => OutputLines::SPEAKERS,
    }
}

fn categories_count<'a>(views: impl Iterator<Item = CategoryView<'a>>) -> usize {
    views
        .map(|view| 1 + categories_count(view.subcategories()))
        .sum()
}

fn check_category(
    view: CategoryView<'_>,
    requested: CategoryFields,
    fixture: &Fixture,
) -> Result<()> {
    require(view.sounds().was_requested() == requested.with_sounds())?;
    require(view.icon_text().was_requested() == requested.with_icons())?;
    if fixture.owns_category(view) && requested.with_sounds() {
        require(
            view.sounds()
                .present()
                .is_some_and(|sounds| !sounds.is_empty()),
        )?;
    }
    if fixture.owns_category(view) && requested.with_icons() {
        require(
            view.icon_text()
                .present()
                .is_some_and(|icon| !icon.is_empty()),
        )?;
    }
    for child in view.subcategories() {
        check_category(child, requested, fixture)?;
    }
    Ok(())
}

fn same_category_outline(left: CategoryView<'_>, right: CategoryView<'_>) -> bool {
    left.index() == right.index()
        && left.name() == right.name()
        && left.category_type_raw() == right.category_type_raw()
        && left.hidden() == right.hidden()
        && left.subcategories().len() == right.subcategories().len()
        && left
            .subcategories()
            .zip(right.subcategories())
            .all(|(a, b)| same_category_outline(a, b))
}

fn generated_category<'a>(
    views: impl Iterator<Item = CategoryView<'a>>,
    fixture: &Fixture,
) -> Option<CategoryView<'a>> {
    for view in views {
        if view.sounds().present().is_some_and(|sounds| {
            !sounds.is_empty()
                && sounds.iter().all(|sound| {
                    fixture
                        .name(sound)
                        .is_ok_and(|name| BASELINE.contains(&name.as_str()))
                })
        }) {
            return Some(view);
        }
        if let Some(found) = generated_category(view.subcategories(), fixture) {
            return Some(found);
        }
    }
    None
}

fn category_by_index<'a>(
    mut views: impl Iterator<Item = CategoryView<'a>>,
    index: CategoryIndex,
) -> Option<CategoryView<'a>> {
    views.find_map(|view| {
        if view.index() == index {
            Some(view)
        } else {
            category_by_index(view.subcategories(), index)
        }
    })
}

fn projection_counts(view: CategoryView<'_>, fixture: &Fixture) -> Result<(usize, usize, usize)> {
    let mut counts = (1, 0, usize::from(view.icon_text().present().is_some()));
    if let Some(sounds) = view.sounds().present() {
        for sound in sounds {
            if !BASELINE.contains(&fixture.name(sound)?.as_str()) {
                return Err(Failed::Precondition);
            }
        }
        counts.1 = sounds.len();
    }
    for child in view.subcategories() {
        let (categories, sounds, icons) = projection_counts(child, fixture)?;
        counts.0 += categories;
        counts.1 += sounds;
        counts.2 += icons;
    }
    Ok(counts)
}

async fn inspect_category_projection(c: &Client, s: Scenario<'_>, f: &Fixture) -> Result<()> {
    let variant = s
        .subcase
        .strip_prefix("campaign-category-")
        .ok_or(Failed::Precondition)?;
    let requested = fields(variant);
    let (mut categories, mut sounds, mut icons) = (0, 0, 0);
    if s.number == 53 {
        let actual = c.categories(requested).await?;
        if requested != CategoryFields::METADATA_ONLY {
            let metadata = c.categories(CategoryFields::METADATA_ONLY).await?;
            require(
                actual.categories().len() == metadata.categories().len()
                    && actual
                        .categories()
                        .zip(metadata.categories())
                        .all(|(a, b)| same_category_outline(a, b)),
            )?;
        }
        for view in actual.categories() {
            let (nodes, entries, fields) = projection_counts(view, f)?;
            categories += nodes;
            sounds += entries;
            icons += fields;
        }
    } else {
        let candidates = c.categories(CategoryFields::new(true, false)).await?;
        let expected =
            generated_category(candidates.categories(), f).ok_or(Failed::NoFixtureCategory)?;
        let reply = c.category(expected.index(), requested).await?;
        let actual = reply.as_view();
        require(same_category_outline(actual, expected))?;
        if requested.with_sounds() {
            require(actual.sounds().present() == expected.sounds().present())?;
        }
        if requested.with_icons() {
            let icons = c.categories(requested).await?;
            let expected = category_by_index(icons.categories(), expected.index())
                .ok_or(Failed::Observation)?;
            require(actual.icon_text().present() == expected.icon_text().present())?;
        }
        (categories, sounds, icons) = projection_counts(actual, f)?;
    }
    println!("M8_MEASURE category_count {categories}");
    println!("M8_MEASURE category_sound_entries {sounds}");
    println!("M8_MEASURE category_icon_fields {icons}");
    Ok(())
}

async fn inspect_sparse_category(c: &Client, subcase: &str, f: &Fixture) -> Result<()> {
    let variant = subcase
        .strip_prefix("campaign-sparse-")
        .ok_or(Failed::Precondition)?;
    let requested = fields(variant);
    let baseline = c.categories(CategoryFields::new(true, true)).await?;
    let mut roots = baseline.categories();
    let known = roots.next().ok_or(Failed::Precondition)?;
    if roots.len() != 0 || projection_counts(known, f)? != (1, 0, 1) {
        return Err(Failed::Precondition);
    }
    let projected = c.categories(requested).await?;
    let mut roots = projected.categories();
    let expected = roots.next().ok_or(Failed::Observation)?;
    require(roots.len() == 0 && same_category_outline(known, expected))?;
    let counts = projection_counts(expected, f)?;
    require(counts == (1, 0, usize::from(requested.with_icons())))?;
    let reply = c.category(expected.index(), requested).await?;
    let actual = reply.as_view();
    require(
        same_category_outline(actual, expected)
            && actual.sounds().present() == expected.sounds().present()
            && actual.icon_text().present() == expected.icon_text().present(),
    )?;
    let (categories, sounds, icons) = projection_counts(actual, f)?;
    println!("M8_MEASURE category_count {categories}");
    println!("M8_MEASURE category_sound_entries {sounds}");
    println!("M8_MEASURE category_icon_fields {icons}");
    Ok(())
}

trait FixtureVolume {
    async fn read_play_status(&self) -> Result<PlayStatus>;
    async fn write_volume(&self, value: Volume) -> Result<()>;
    async fn read_volume(&self) -> Result<Volume>;
    async fn muted(&self) -> Result<bool>;
    async fn toggle_mute(&self) -> Result<()>;
}

impl FixtureVolume for Client {
    async fn read_play_status(&self) -> Result<PlayStatus> {
        Ok(self.play_status().await?)
    }

    async fn write_volume(&self, value: Volume) -> Result<()> {
        Ok(self.set_volume(value).await?)
    }

    async fn read_volume(&self) -> Result<Volume> {
        Ok(self.volume().await?)
    }

    async fn muted(&self) -> Result<bool> {
        Ok(self.is_muted().await?)
    }

    async fn toggle_mute(&self) -> Result<()> {
        Ok(Client::toggle_mute(self).await?)
    }
}

async fn set_fixture_volume(client: &impl FixtureVolume, target: u8) -> Result<()> {
    if client.read_play_status().await? != PlayStatus::Stopped {
        return Err(Failed::Precondition);
    }
    let volume = Volume::try_new(target)?;
    client.write_volume(volume).await?;
    require(client.read_volume().await? == volume)
}

async fn verify_volume_after_ack(
    client: &impl FixtureVolume,
    expected: Volume,
    step: &'static str,
) -> Result<()> {
    println!("M8_VOLUME_ACK {step}");
    let volume = client.read_volume().await?;
    println!("M8_MEASURE volume_after_{step} {}", volume.get());
    require(volume == expected)?;
    let muted = client.muted().await?;
    println!("M8_MEASURE muted_after_{step} {}", u8::from(muted));
    require(!muted)
}

async fn reversible_volume(client: &impl FixtureVolume, expected: Volume) -> Result<()> {
    let before = client.read_volume().await?;
    let target = Volume::try_new(37)?;
    if before != expected
        || before.get() == 0
        || before == target
        || client.muted().await?
        || client.read_play_status().await? != PlayStatus::Stopped
    {
        return Err(Failed::Precondition);
    }
    client.write_volume(target).await?;
    verify_volume_after_ack(client, target, "set").await?;
    client.write_volume(before).await?;
    verify_volume_after_ack(client, before, "restore").await?;
    let stopped = client.read_play_status().await? == PlayStatus::Stopped;
    println!("M8_MEASURE stopped_after_restore {}", u8::from(stopped));
    require(stopped)?;
    Ok(())
}

async fn reversible_mute(client: &impl FixtureVolume) -> Result<()> {
    if client.read_volume().await?.get() != 100
        || client.muted().await?
        || client.read_play_status().await? != PlayStatus::Stopped
    {
        return Err(Failed::Precondition);
    }
    for (expected, step) in [(true, "set"), (false, "restore")] {
        client.toggle_mute().await?;
        println!("M8_MUTE_ACK {step}");
        let muted = client.muted().await?;
        println!("M8_MEASURE mute_after_{step} {}", u8::from(muted));
        require(muted == expected)?;
        let volume = client.read_volume().await?.get();
        println!("M8_MEASURE mute_volume_after_{step} {volume}");
        require(volume == 100)?;
        let stopped = client.read_play_status().await? == PlayStatus::Stopped;
        println!("M8_MEASURE mute_stopped_after_{step} {}", u8::from(stopped));
        require(stopped)?;
    }
    Ok(())
}

async fn media_count(c: &Client, f: &Fixture) -> Result<usize> {
    Ok(f.names(&c.sound_list().await?)?.len())
}

fn check_sound_list_count(subcase: &str, actual: usize) -> Result<()> {
    let expected = match subcase {
        "empty" => 0,
        "singleton" => 1,
        "normal" => 3,
        "large" => 1200,
        _ => return Err(Failed::Precondition),
    };
    println!("M8_MEASURE sound_count {actual}");
    require(actual == expected)
}

async fn burst_record(c: &Client, number: u8) -> Result<()> {
    match number {
        47 => c.start_recording_speakers().await?,
        48 => c.start_recording_microphone().await?,
        _ => c.start_recording().await?,
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    let position = c.recording_position().await;
    // Stop once even if the observation fails, since capture has started.
    c.stop_recording().await?;
    require(position?.as_duration() > Duration::ZERO)
}

async fn run(
    c: &Client,
    s: Scenario<'_>,
    f: &Fixture,
    campaign: bool,
    campaign_volume: Option<Volume>,
) -> Result<()> {
    let before = c.sound_list().await.map_err(|error| {
        if s.number == 31 {
            Failed::Append("baseline-read", error, false)
        } else {
            Failed::Sdk(error)
        }
    })?;
    let names = f.names(&before)?;
    if (campaign || s.subcase == "campaign-baseline") && names != BASELINE {
        return Err(Failed::Precondition);
    }
    if s.mutation && !names.iter().any(|name| name == ANCHOR) {
        return Err(Failed::Precondition);
    }
    let n = names.len();
    let index = SoundIndex::try_new(2)?;
    let category = CategoryIndex::try_new(1)?;
    let position = CategoryPosition::try_new(2)?;
    let selected = if s.subcase.starts_with("current-") {
        CategorySelector::Current
    } else {
        CategorySelector::Index(category)
    };
    let v = s.subcase;
    if matches!(s.number, 53 | 54) && v.starts_with("campaign-category-") {
        return inspect_category_projection(c, s, f).await;
    }
    if s.number == 54 && v.starts_with("campaign-sparse-") {
        return inspect_sparse_category(c, v, f).await;
    }
    if matches!(s.number, 46 | 49 | 52 | 54 | 55 | 57) || (s.number == 45 && v == "child") {
        let target = c.category(category, CategoryFields::METADATA_ONLY).await?;
        if !f.owns_category(target.as_view()) {
            return Err(Failed::Precondition);
        }
    }
    // The match is deliberately on matrix form IDs. Each arm uses the
    // corresponding public wrapper rather than a raw protocol escape hatch.
    match s.number {
        1 => c.play_sound(index).await?,
        2 => c.play_sound_on(index, lines(v)).await?,
        3 => c.play_previous_sound().await?,
        4 => c.play_next_sound().await?,
        5 => {
            c.stop_sound().await?;
            require(c.play_status().await? == PlayStatus::Stopped)?;
        }
        6 => {
            c.toggle_pause().await?;
            require(
                c.play_status().await?
                    == if v == "pause" {
                        PlayStatus::Paused
                    } else {
                        PlayStatus::Playing
                    },
            )?;
        }
        7 => {
            let before = c.playback_position().await?.as_duration();
            c.jump_by(MillisecondOffset::from_millis(if v == "forward" {
                100
            } else {
                -100
            }))
            .await?;
            let after = c.playback_position().await?.as_duration();
            require(if v == "forward" {
                after > before
            } else {
                after < before
            })?;
        }
        8 => {
            let ms = if v == "zero" { 0 } else { 500 };
            c.seek_to(SeekPosition::try_from_millis(ms)?).await?;
            require(
                c.playback_position()
                    .await?
                    .as_duration()
                    .as_millis()
                    .abs_diff(ms as u128)
                    <= 100,
            )?;
        }
        9 | 47 | 48 => burst_record(c, s.number).await?,
        10 => c.stop_recording().await?,
        11 => {
            c.search(match v {
                "comma" => "middle,final",
                "parentheses" => "(middle)",
                "spaces" => " middle ",
                "backslash" => r"middle\final",
                _ => "café 日本語",
            })
            .await?
        }
        12 => c.reset_search().await?,
        13 => c.select_previous_hit().await?,
        14 => c.select_next_hit().await?,
        15 => c.select_row(SoundRow::try_new(2)?).await?,
        16 => c.scroll_by(if v == "up" { -2 } else { 2 }).await?,
        17 => {
            if v == "invalid" {
                match c.scroll_to(SoundRow::try_new(i32::MAX)?).await {
                    Err(error) if error.application_code().is_some() => (),
                    Err(error) => return Err(error.into()),
                    Ok(()) => return Err(Failed::Observation),
                }
            } else {
                c.scroll_to(SoundRow::try_new(0)?).await?;
            }
        }
        18 => require(c.sound_file_count().await? == n as u64)?,
        19 => {
            let millis = c.playback_position().await?.as_duration().as_millis();
            if v == "paused" {
                require(millis.abs_diff(500) <= 100)?;
            }
            println!("M8_MEASURE position_ms {millis}");
        }
        20 => {
            let millis = c.playback_duration().await?.as_duration().as_millis();
            if v == "active" {
                require(millis == 5000)?;
            }
            println!("M8_MEASURE duration_ms {millis}");
        }
        21 => {
            let millis = c.recording_position().await?.as_duration().as_millis();
            if v == "campaign-position-observation" {
                println!(
                    "M8_MEASURE recording_position_nonzero {}",
                    u8::from(millis != 0)
                );
            } else {
                println!("M8_MEASURE capture_ms {millis}");
            }
        }
        22 => {
            let peak = c.recording_peak().await?.raw();
            if v == "campaign-peak-observation" {
                println!("M8_MEASURE recording_peak_nonzero {}", u8::from(peak != 0));
            } else {
                println!("M8_MEASURE capture_peak {peak}");
            }
        }
        23 if v == "campaign-baseline" => {
            require(c.sound_file_count().await? == 3)?;
            check_sound_list_count("normal", n)?;
        }
        23 => check_sound_list_count(v, n)?,
        24 => {
            let part = c.sound_list_from(index).await?;
            require(n >= 2 && f.names(&part)? == names[1..])?;
        }
        25 => {
            let end = if v == "singleton" { 2 } else { 3 };
            let part = c
                .sound_list_range(SoundRange::try_new(index, SoundIndex::try_new(end)?)?)
                .await?;
            require(n >= end as usize && f.names(&part)? == names[1..end as usize])?;
        }
        26 => {
            let title = c.title_text().await?;
            println!("M8_MEASURE title_length {}", title.len());
            let fixture_marker = title.contains("m8-fixture");
            println!(
                "M8_MEASURE title_fixture_marker {}",
                u8::from(fixture_marker)
            );
            if v == "fixture-title" {
                require(fixture_marker)?;
            } else {
                require(!title.is_empty())?;
                println!(
                    "M8_MEASURE title_product_marker {}",
                    u8::from(title.contains("Soundpad"))
                );
            }
        }
        27 => {
            let status = c.status_bar_text().await?;
            println!("M8_MEASURE status_length {}", status.len());
        }
        28 => {
            let expected = match v {
                "playing" => PlayStatus::Playing,
                "paused" => PlayStatus::Paused,
                "seeking" => PlayStatus::Seeking,
                _ => PlayStatus::Stopped,
            };
            require(c.play_status().await? == expected)?;
        }
        31 | 32 | 46 => {
            if names.iter().any(|name| name == INSERT) {
                return Err(Failed::Precondition);
            }
            let path = f.local_file(INSERT)?;
            match s.number {
                31 => c.add_sound(&path).await.map_err(|error| {
                    let sent = error.may_have_executed();
                    Failed::Append("append", error, sent)
                })?,
                32 => c.insert_sound(&path, index).await?,
                _ => {
                    c.insert_sound_in_category(&path, category, position)
                        .await?
                }
            }
            let after = c.sound_list().await.map_err(|error| {
                if s.number == 31 {
                    Failed::Append("post-append-read", error, true)
                } else {
                    Failed::Sdk(error)
                }
            })?;
            let after = f.names(&after)?;
            require(
                after.len() == n + 1
                    && after.iter().any(|name| name == INSERT)
                    && (s.number != 32 || after.get(1).is_some_and(|name| name == INSERT)),
            )?;
            if s.number == 46 {
                let entry = c
                    .category(category, CategoryFields::new(true, false))
                    .await?;
                let sounds = entry
                    .as_view()
                    .sounds()
                    .present()
                    .ok_or(Failed::Observation)?;
                require(f.name(sounds.get(1).ok_or(Failed::Observation)?)? == INSERT)?;
            }
        }
        33 => {
            if n < 2 {
                return Err(Failed::Precondition);
            }
            c.remove_selected_entries(if v == "disk-confirmation" {
                RemovalMode::ListAndDiskWithConfirmation
            } else {
                RemovalMode::ListOnly
            })
            .await?;
            // A modal disk confirmation requires the operator; it is not clicked here.
            if v == "list-only" {
                require(media_count(c, f).await? < n)?;
            }
        }
        34 => {
            c.undo().await?;
            require(f.names(&c.sound_list().await?)? != names)?;
        }
        35 => {
            c.redo().await?;
            require(f.names(&c.sound_list().await?)? != names)?;
        }
        36 => {
            if v == "saved" && f.local_file("m8-fixture.spl").is_err() {
                return Err(Failed::Precondition);
            }
            c.save_sound_list().await?;
        }
        37 if v == "campaign-volume-baseline" => {
            let before = c.volume().await?.get();
            if before == 0
                || before == 37
                || c.is_muted().await?
                || c.play_status().await? != PlayStatus::Stopped
            {
                return Err(Failed::Precondition);
            }
            println!("M8_MEASURE volume_before {before}");
        }
        37 if v == "campaign-audit" => {
            require(
                c.sound_file_count().await? == 3
                    && c.play_status().await? == PlayStatus::Stopped
                    && !c.is_muted().await?
                    && c.volume().await?.get() == 100,
            )?;
            println!("M8_MEASURE volume_before 100");
        }
        37 => require(c.volume().await?.get() == level(v))?,
        38 if v == "unmuted-baseline" => {
            require(
                !c.is_muted().await?
                    && c.volume().await?.get() == 100
                    && c.play_status().await? == PlayStatus::Stopped,
            )?;
        }
        38 => require(c.is_muted().await?)?,
        39 if v == "campaign-restore-mid" => {
            let expected = campaign_volume.ok_or(Failed::Precondition)?;
            reversible_volume(c, expected).await?;
            let baseline_matches = f.names(&c.sound_list().await?)? == BASELINE;
            println!(
                "M8_MEASURE library_after_restore {}",
                u8::from(baseline_matches)
            );
            require(baseline_matches)?;
            println!("M8_RESTORATION volume");
        }
        39 => {
            set_fixture_volume(c, level(v)).await?;
        }
        40 if v == "campaign-mute-round-trip" => {
            reversible_mute(c).await?;
            let fixture_matches = f.names(&c.sound_list().await?)? == BASELINE;
            println!(
                "M8_MEASURE mute_library_after_restore {}",
                u8::from(fixture_matches)
            );
            require(fixture_matches)?;
            println!("M8_RESTORATION mute");
        }
        40 => {
            let before = c.is_muted().await?;
            if before != (v == "unmute") {
                return Err(Failed::Precondition);
            }
            c.toggle_mute().await?;
            require(c.is_muted().await? != before)?;
        }
        42 => c.play_selected_sound().await?,
        43 => c.play_current_sound_again().await?,
        44 => c.play_previously_played_sound().await?,
        45 | 52 => {
            let before = categories_count(
                c.categories(CategoryFields::METADATA_ONLY)
                    .await?
                    .categories(),
            );
            if s.number == 45 {
                c.add_category(
                    &format!("{}new", f.category_prefix),
                    if v == "root" {
                        CategoryParent::Root
                    } else {
                        CategoryParent::Index(category)
                    },
                )
                .await?;
            } else {
                let target = c.category(category, CategoryFields::METADATA_ONLY).await?;
                if !f.owns_category(target.as_view()) {
                    return Err(Failed::Precondition);
                }
                c.remove_category(category).await?;
            }
            let after = categories_count(
                c.categories(CategoryFields::METADATA_ONLY)
                    .await?
                    .categories(),
            );
            require(if s.number == 45 {
                after == before + 1
            } else {
                after < before
            })?;
        }
        49 => c.select_category(category).await?,
        50 => c.select_previous_category().await?,
        51 => c.select_next_category().await?,
        53 => {
            let requested = fields(v);
            let tree = c.categories(requested).await?;
            require(tree.categories().any(|view| {
                f.owns_category(view) && view.subcategories().any(|child| f.owns_category(child))
            }))?;
            for view in tree.categories() {
                check_category(view, requested, f)?;
            }
            println!(
                "M8_MEASURE category_count {}",
                categories_count(tree.categories())
            );
        }
        54 => {
            let requested = fields(v);
            let entry = c.category(category, requested).await?;
            let view = entry.as_view();
            require(view.index() == category && f.owns_category(view))?;
            check_category(view, requested, f)?;
        }
        55 => {
            c.play_sound_from_category(selected, position, lines(v))
                .await?
        }
        56 => c.play_random_sound(lines(v)).await?,
        57 => {
            c.play_random_sound_from_category(selected, lines(v))
                .await?
        }
        _ => return Err(Failed::Precondition),
    }
    Ok(())
}

#[test]
fn fixture_volume_checks_its_precondition_and_observes_without_replay() {
    use std::cell::{Cell, RefCell};

    struct Script {
        playback: PlayStatus,
        volume: Cell<Volume>,
        reflect_write: bool,
        muted: Cell<bool>,
        steps: RefCell<Vec<&'static str>>,
    }

    impl FixtureVolume for Script {
        async fn read_play_status(&self) -> Result<PlayStatus> {
            self.steps.borrow_mut().push("status");
            Ok(self.playback)
        }

        async fn write_volume(&self, value: Volume) -> Result<()> {
            self.steps.borrow_mut().push("set");
            if self.reflect_write {
                self.volume.set(value);
            }
            Ok(())
        }

        async fn read_volume(&self) -> Result<Volume> {
            self.steps.borrow_mut().push("read");
            Ok(self.volume.get())
        }

        async fn muted(&self) -> Result<bool> {
            Ok(self.muted.get())
        }

        async fn toggle_mute(&self) -> Result<()> {
            self.steps.borrow_mut().push("toggle");
            if self.reflect_write {
                self.muted.set(!self.muted.get());
            }
            Ok(())
        }
    }

    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    for (playback, reflect_write, expected) in [
        (PlayStatus::Playing, false, &["status"][..]),
        (PlayStatus::Stopped, false, &["status", "set", "read"][..]),
        (PlayStatus::Stopped, true, &["status", "set", "read"][..]),
    ] {
        let script = Script {
            playback,
            volume: Cell::new(Volume::try_new(0).unwrap()),
            reflect_write,
            muted: Cell::new(false),
            steps: RefCell::new(Vec::new()),
        };
        assert_eq!(
            rt.block_on(set_fixture_volume(&script, 37)).is_ok(),
            reflect_write
        );
        assert_eq!(script.steps.into_inner(), expected);
    }
    for reflect_write in [false, true] {
        let script = Script {
            playback: PlayStatus::Stopped,
            volume: Cell::new(Volume::try_new(21).unwrap()),
            reflect_write,
            muted: Cell::new(false),
            steps: RefCell::new(Vec::new()),
        };
        assert_eq!(
            rt.block_on(reversible_volume(&script, Volume::try_new(21).unwrap()))
                .is_ok(),
            reflect_write
        );
        assert_eq!(script.volume.get().get(), 21);
        let writes = script
            .steps
            .into_inner()
            .iter()
            .filter(|&&step| step == "set")
            .count();
        assert_eq!(writes, if reflect_write { 2 } else { 1 });
    }
    for (playback, reflect_write, toggles) in [
        (PlayStatus::Playing, true, 0),
        (PlayStatus::Stopped, false, 1),
        (PlayStatus::Stopped, true, 2),
    ] {
        let script = Script {
            playback,
            volume: Cell::new(Volume::try_new(100).unwrap()),
            reflect_write,
            muted: Cell::new(false),
            steps: RefCell::new(Vec::new()),
        };
        assert_eq!(rt.block_on(reversible_mute(&script)).is_ok(), toggles == 2);
        assert!(!script.muted.get());
        assert_eq!(
            script
                .steps
                .into_inner()
                .iter()
                .filter(|&&step| step == "toggle")
                .count(),
            toggles
        );
    }
}

fn level(subcase: &str) -> u8 {
    match subcase {
        "zero" => 0,
        "maximum" => 100,
        _ => 37,
    }
}

#[test]
fn fixture_sound_list_count_keeps_each_subcase_expectation() {
    for (subcase, count) in [
        ("empty", 0),
        ("singleton", 1),
        ("normal", 3),
        ("large", 1200),
    ] {
        assert!(check_sound_list_count(subcase, count).is_ok());
        assert!(matches!(
            check_sound_list_count(subcase, count + 1),
            Err(Failed::Observation)
        ));
    }
    assert!(matches!(
        check_sound_list_count("unknown", 3),
        Err(Failed::Precondition)
    ));
}

pub(super) fn live(selector: &str, effect: &str) {
    let (case, subcase, id) = crate::live_gate::require_fixture(selector, effect);
    let scenario = select(&case, &subcase, effect)
        .unwrap_or_else(|| panic!("M8_GATE_DENIED fixture_case_unavailable"));
    let campaign = std::env::var("SOUNDPAD_M8_CAMPAIGN_BASELINE").is_ok_and(|scope| {
        scope.len() == 64
            && scope
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    });
    assert!(
        campaign || !scenario.subcase.starts_with("campaign-"),
        "M8_GATE_DENIED campaign_permit_required"
    );
    let campaign_volume = if scenario.subcase == "campaign-restore-mid" {
        Some(
            std::env::var("SOUNDPAD_M8_EXPECTED_VOLUME")
                .ok()
                .and_then(|value| value.parse().ok())
                .filter(|value| (1..=100).contains(value) && *value != 37)
                .and_then(|value| Volume::try_new(value).ok())
                .unwrap_or_else(|| panic!("M8_GATE_DENIED campaign_volume_baseline_unavailable")),
        )
    } else {
        None
    };
    let fixture =
        Fixture::open(&id).unwrap_or_else(|_| panic!("M8_GATE_DENIED fixture_path_invalid"));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap_or_else(|_| panic!("M8_CASE_FAILED runtime"));
    rt.block_on(async {
        println!("M8_CONNECT");
        let client = Client::connect()
            .await
            .unwrap_or_else(|_| panic!("M8_CASE_FAILED connect"));
        let result = run(&client, scenario, &fixture, campaign, campaign_volume).await;
        if client.shutdown().await.is_err() {
            report_case_error(&result, scenario.mutation);
            panic!("M8_CASE_FAILED shutdown");
        }
        println!("M8_SETTLEMENT confirmed");
        match result {
            Ok(()) => println!("M8_FIXTURE_RESULT {case} {subcase}"),
            Err(Failed::Sdk(_) | Failed::Append(..)) => {
                report_case_error(&result, scenario.mutation);
                panic!("M8_CASE_FAILED query");
            }
            Err(Failed::Precondition) => panic!("M8_CASE_FAILED fixture_precondition"),
            Err(Failed::NoFixtureCategory) => panic!("M8_CASE_FAILED no_fixture_category"),
            Err(Failed::Observation) => {
                if scenario.mutation {
                    println!("M8_DELIVERY possibly-executed");
                }
                panic!("M8_CASE_FAILED observation_mismatch");
            }
        }
    });
}

fn report_error(error: &Error, mutation: bool) {
    // A failed observation can follow an already acknowledged mutation.
    let certainty = if mutation || error.may_have_executed() {
        "possibly-executed"
    } else {
        "not-sent"
    };
    println!("M8_DELIVERY {certainty}");
}

fn report_case_error(result: &Result<()>, mutation: bool) {
    if let Err(Failed::Append(step, error, dispatched)) = result {
        let status = error.application_code().unwrap_or(0);
        let native = error.win32_code().unwrap_or(0);
        println!(
            "M8_APPEND_ERROR {step}|{}|{:?}|{:?}|{:?}|{status}|{native}",
            error.command().unwrap_or("none"),
            error.stage(),
            error.delivery_certainty(),
            error.kind(),
        );
        println!(
            "M8_DELIVERY {}",
            if *dispatched {
                "possibly-executed"
            } else {
                "not-sent"
            }
        );
    } else if let Err(Failed::Sdk(error)) = result {
        if !mutation && let soundpad_sdk::ErrorKind::Protocol(kind) = error.kind() {
            use soundpad_sdk::ProtocolFailureKind;
            if *kind == ProtocolFailureKind::UnknownValue {
                println!("M8_UNKNOWN_READ {}", error.command().unwrap_or("none"));
            }
            println!(
                "M8_READ_PROTOCOL {:?}|{}",
                kind,
                error.command().unwrap_or("none")
            );
        }
        if !mutation && let Some(code) = error.application_code() {
            println!(
                "M8_READ_APPLICATION {code}|{}",
                error.command().unwrap_or("none")
            );
        }
        report_error(error, mutation);
    }
}

#[test]
fn fixture_catalog_exact_effect_and_media_policy() {
    let mut forms = std::collections::BTreeSet::new();
    let mut variants = std::collections::BTreeSet::new();
    for row in SCENARIOS.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        assert_eq!(fields.len(), 5);
        forms.insert(fields[0]);
        assert!(variants.insert((fields[0], fields[1])));
        let selected = select(fields[0], fields[1], fields[2]);
        assert_eq!(selected.is_some(), fields[3] == "fixture");
        assert!(select(fields[0], fields[1], "unspecified").is_none());
    }
    assert_eq!(forms.len(), 58);
    assert!(media_name(INSERT) && media_name("large-1200.wav"));
    assert!(!media_name("../01-anchor.wav") && !media_name("large-1201.wav"));
    assert_eq!(
        decode_url("file:///C:/fixture/caf%C3%A9.wav"),
        PathBuf::from("C:/fixture/café.wav")
    );
}

#[test]
fn fixture_lookup_rejects_foreign_paths_before_filesystem_access() {
    let root = Path::new("scratch/fixture");
    let resolved = Path::new("resolved/fixture");
    assert_eq!(
        fixture_leaf(&root.join(ANCHOR), root, resolved),
        Some(ANCHOR)
    );
    assert_eq!(
        fixture_leaf(&resolved.join(ANCHOR), root, resolved),
        Some(ANCHOR)
    );
    for path in [
        r"\\server\share\01-anchor.wav",
        "scratch/sibling/01-anchor.wav",
        "scratch/fixture/../fixture/01-anchor.wav",
        "scratch/fixture/other.wav",
    ] {
        assert_eq!(fixture_leaf(Path::new(path), root, resolved), None);
    }
}
