//! P03. Only the requested file can be sent. The alternate is a read-only oracle.
#![forbid(unsafe_code)]

use super::*;

pub(super) const LONG: usize = 1203;
pub(super) const SHORT: usize = 1204;

const fn layout(row: usize) -> [usize; 1202] {
    let mut rows = EXTENDED;
    rows[1201] = row;
    rows
}

pub(super) const REQUESTED: [usize; 1202] = layout(LONG);
pub(super) const ALTERNATE: [usize; 1202] = layout(SHORT);

pub(super) fn file_name(root: &Path, row: usize) -> PathBuf {
    let mut folder = root.as_os_str().to_owned();
    folder.push("-latin");
    PathBuf::from(folder).join(match row {
        LONG => "M8-é.wav",
        SHORT => "M8-\u{c3}\u{a9}.wav",
        _ => unreachable!(),
    })
}

async fn target(client: &Client, list: &SoundList) -> Result<CategoryIndex> {
    let fields = CategoryFields::WITH_SOUNDS_AND_ICONS;
    let tree = client.categories(fields).await.map_err(redacted)?;
    scratch::validate(&tree, list.sounds(), false)?;
    let child = subset(&tree)?;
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
            && view.icon_text().present() == child.icon_text().present()
            && view.subcategories().len() == 0,
        "direct subset mismatch",
    )?;
    Ok(child.index())
}

pub(super) async fn insert(
    client: &Client,
    root: &Path,
    identity: &CapabilitySnapshot,
    before: &SoundList,
    journal: &mut File,
) -> Result<()> {
    ensure(
        root.to_str().is_some_and(str::is_ascii) && before.sounds().len() == 1201,
        "unexpected path prefix or inventory",
    )?;
    let path = file_name(root, LONG);
    let index = target(client, before).await?;
    let position = CategoryPosition::try_new(1).map_err(redacted)?;
    scratch::idle(client, identity).await?;
    note(journal, "submitting once")?;
    client
        .insert_sound_in_category(&path, index, position)
        .await
        .map_err(redacted)?;
    note(journal, "acknowledged")?;
    observe_count(client, 1201, 1202).await?;
    let after = inventory(client, root, &REQUESTED).await?;
    ensure(
        &after.sounds()[..1201] == before.sounds()
            && after.sounds()[1201].duration_text() == Some("0:08"),
        "existing entries or new clip duration changed",
    )?;
    target(client, &after).await?;
    scratch::idle(client, identity).await
}

#[test]
fn pair_has_one_submittable_path_and_two_distinct_expectations() {
    let step = Step::parse("latin-path").unwrap();
    assert_eq!(step, Step::LatinPath);
    let (initial, result) = step.transition();
    assert_eq!(initial, &EXTENDED[..1201]);
    assert_eq!(result, REQUESTED);
    assert_eq!(initial, &REQUESTED[..1201]);
    assert_eq!(initial, &ALTERNATE[..1201]);
    let root = Path::new("clips");
    let sent = file(root, result[1201]);
    let other = file(root, ALTERNATE[1201]);
    assert_eq!(sent.parent(), Some(Path::new("clips-latin")));
    assert_eq!(sent.parent(), other.parent());
    assert_eq!(
        sent.file_name().unwrap().to_str().unwrap().as_bytes(),
        b"M8-\xc3\xa9.wav"
    );
    assert_eq!(
        other.file_name().unwrap().to_str().unwrap().as_bytes(),
        b"M8-\xc3\x83\xc2\xa9.wav"
    );
    assert!(Step::parse("latin-alternate").is_none());
    assert!(Step::parse("latin-requested").is_none());
    let parse = |token: Option<&str>, stale: Option<&str>| {
        authorize(|key| {
            Some(
                match key {
                    "SOUNDPAD_M8_PROFILE" => "steam-paid",
                    "SOUNDPAD_M8_BUILD" => "4.0.35",
                    "SOUNDPAD_M8_SCOPE" => "synthetic-list-only",
                    "SOUNDPAD_M8_APPROVAL" => "dedicated-steam-4.0.35-no-audio",
                    "SOUNDPAD_M8_CLIPS" => "m8-clips-abcd0000",
                    "SOUNDPAD_M8_SESSION" => "123",
                    "SOUNDPAD_M8_STEP" => "latin-path",
                    "SOUNDPAD_M8_P03" => token?,
                    other if Some(other) == stale => "stale",
                    _ => return None,
                }
                .into(),
            )
        })
    };
    let grant = Some("verified-pair-subset-6-first-once");
    assert_eq!(parse(grant, None).unwrap().step, step);
    assert!(parse(None, None).is_err());
    assert!(parse(Some("alternate"), None).is_err());
    for key in [
        "SEARCH_VIEW",
        "SELECTION",
        "SCRATCH",
        "P09",
        "LIMIT",
        "LAYOUT",
        "COUNT",
    ] {
        assert!(parse(grant, Some(&format!("SOUNDPAD_M8_{key}"))).is_err());
    }
}
