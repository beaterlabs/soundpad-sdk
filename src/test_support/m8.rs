//! The same read-only program runs against a scripted Client and the opt-in integration client.
#![forbid(unsafe_code)]

#[path = "m8/retained.rs"]
pub(crate) mod retained;

use std::time::{Duration, Instant};

use crate::{
    CapabilityQuery, CapabilityQueryStatus, CategoryFields, Client, EndpointStatus, Error,
    Evidence, RemoteControlVersion, SessionEdition, SoundIndex, SoundRange,
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    Identity,
    Pacing,
    Sustained,
    Disposable { sounds: usize },
}

pub(crate) struct Plan {
    profile: &'static str,
    pub(crate) edition: SessionEdition,
    pub(crate) build: String,
    pub(crate) scope: Scope,
    pub(crate) clips: Option<String>,
}

pub(crate) fn valid_corpus(name: &str) -> bool {
    name.strip_prefix("m8-clips-").is_some_and(|tail| {
        tail.len() == 8
            && tail
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    })
}

impl Plan {
    pub(crate) fn from_settings(
        get: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Result<Self, &'static str> {
        let setting = |name: &str| {
            get(name)
                .and_then(|v| v.into_string().ok())
                .ok_or("missing or invalid M8 lab setting")
        };
        let count = get("SOUNDPAD_M8_COUNT");
        let mut plan = Self::parse(
            &setting("SOUNDPAD_M8_PROFILE")?,
            &setting("SOUNDPAD_M8_BUILD")?,
            &setting("SOUNDPAD_M8_SCOPE")?,
            count
                .as_deref()
                .map(|v| v.to_str().ok_or("invalid M8 count"))
                .transpose()?,
        )?;
        let clips = get("SOUNDPAD_M8_CLIPS");
        match (&plan.scope, clips) {
            (
                Scope::Disposable {
                    sounds: 1 | 3 | 1200,
                },
                Some(name),
            ) => {
                let name = name.into_string().map_err(|_| "invalid fixture name")?;
                if !valid_corpus(&name)
                    || (plan.scope == Scope::Disposable { sounds: 1200 }
                        && plan.edition == SessionEdition::Trial)
                {
                    return Err("unsupported corpus or profile");
                }
                plan.clips = Some(name);
            }
            (Scope::Disposable { sounds: 0 }, None) => {}
            (Scope::Disposable { .. }, _) | (_, Some(_)) => {
                return Err("expected a verified M8 fixture for this count only");
            }
            _ => {}
        }
        Ok(plan)
    }

    pub(crate) fn parse(
        profile: &str,
        build: &str,
        scope: &str,
        count: Option<&str>,
    ) -> Result<Self, &'static str> {
        use SessionEdition::{NonTrial, Trial};
        let (profile, edition) = match profile {
            "steam-paid" => ("steam-paid", NonTrial),
            "standalone-paid" => ("standalone-paid", NonTrial),
            "standalone-trial" => ("standalone-trial", Trial),
            _ => return Err("expected an independently identified M8 profile"),
        };
        if build.len() > 64
            || !build.starts_with("4.")
            || build.split('.').count() != 3
            || !build
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err("expected the known 4.x.y build");
        }
        let scope = match (scope, count) {
            ("identity", None) => Scope::Identity,
            ("pacing", None) => Scope::Pacing,
            ("sustained", None) => Scope::Sustained,
            ("disposable", Some(n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                let sounds = n
                    .parse::<usize>()
                    .ok()
                    .filter(|&v| v < 100_000)
                    .ok_or("fixture count outside the XML element budget")?;
                Scope::Disposable { sounds }
            }
            _ => {
                return Err(
                    "expected identity, pacing, sustained, or disposable with an explicit sound count",
                );
            }
        };
        Ok(Self {
            profile,
            edition,
            build: build.to_owned(),
            scope,
            clips: None,
        })
    }
}

#[derive(Debug)]
pub(crate) enum Failure {
    Check(&'static str),
    Query(Error),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Query(error)
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Check(check) => f.write_str(check),
            Self::Query(err) => write!(f, "{err}"),
        }
    }
}

fn require(ok: bool, check: &'static str) -> Result<(), Failure> {
    if ok {
        Ok(())
    } else {
        Err(Failure::Check(check))
    }
}

// All failure paths after connection attempt shutdown, including partial refreshes.
pub(crate) async fn run(client: Client, plan: &Plan) -> Result<(), Failure> {
    let result = verify(&client, plan).await;
    finish(result, client.shutdown().await)
}

pub(super) fn finish(
    result: Result<(), Failure>,
    cleanup: Result<(), Error>,
) -> Result<(), Failure> {
    if let (Err(_), Err(err)) = (&result, &cleanup) {
        eprintln!("M8 shutdown also failed: {err}");
    }
    result.and(cleanup.map_err(Failure::Query))
}

pub(crate) async fn verify(client: &Client, plan: &Plan) -> Result<(), Failure> {
    let refresh = client
        .refresh_capabilities()
        .await
        .map_err(|_| Failure::Check("P12 refresh failed"))?;
    for query in [
        CapabilityQuery::RemoteControlVersion,
        CapabilityQuery::ProductVersion,
        CapabilityQuery::Trial,
    ] {
        match refresh.query_status(query) {
            CapabilityQueryStatus::Observed => {}
            CapabilityQueryStatus::Failed(err) => return Err(Failure::Query(err.clone())),
            _ => return Err(Failure::Check("P12 incomplete identity")),
        }
    }
    let snapshot = refresh.snapshot();
    let Evidence::Observed(rc) = snapshot.remote_control_version() else {
        return Err(Failure::Check("P12 ambiguous RC version"));
    };
    require(
        rc >= RemoteControlVersion::new(1, 1, 2),
        "P12 older RC version",
    )?;
    require(
        matches!(snapshot.product_version(), Evidence::Observed(v) if v.as_str() == plan.build),
        "I-29 build mismatch",
    )?;
    require(
        snapshot.edition() == Evidence::Observed(plan.edition),
        "I-58 edition mismatch",
    )?;
    client.ping().await?;
    require(
        client.endpoint_status() == EndpointStatus::Reachable,
        "I-41 endpoint",
    )?;
    require(
        client.remote_control_version().await? == rc,
        "I-30 inconsistent RC",
    )?;
    require(
        client.product_version().await?.as_str() == plan.build,
        "I-29 inconsistent product",
    )?;
    require(
        client.is_trial().await? == (plan.edition == SessionEdition::Trial),
        "I-58 inconsistent flag",
    )?;
    println!(
        "M8 profile={} build={} rc={rc} edition={:?} scope={:?}",
        plan.profile, plan.build, plan.edition, plan.scope
    );
    match plan.scope {
        Scope::Identity => {}
        Scope::Pacing => pacing(client, &plan.build, rc).await?,
        Scope::Sustained => sustained(client, plan, rc).await?,
        Scope::Disposable { sounds } => disposable(client, sounds, plan.clips.as_deref()).await?,
    }
    require(
        client.is_current_capability_snapshot(snapshot),
        "session replaced during qualification",
    )
}

async fn pacing(client: &Client, build: &str, rc: RemoteControlVersion) -> Result<(), Failure> {
    let second = client.clone();
    for gap in [0, 1, 10] {
        let start = Instant::now();
        for i in 0..24 {
            if i != 0 && gap != 0 {
                tokio::time::sleep(Duration::from_millis(gap)).await;
            }
            if i % 2 == 0 {
                require(
                    client.product_version().await?.as_str() == build,
                    "P08 product attribution",
                )?;
            } else {
                require(
                    second.remote_control_version().await? == rc,
                    "P08 RC attribution",
                )?;
            }
        }
        println!(
            "P08 gap_ms={gap} calls=24 elapsed_us={}",
            start.elapsed().as_micros()
        );
    }
    Ok(())
}

async fn sustained(client: &Client, plan: &Plan, rc: RemoteControlVersion) -> Result<(), Failure> {
    let start = Instant::now();
    for batch in 0..250 {
        if batch != 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        sustained_batch(client, plan, rc).await?;
    }
    println!(
        "P08 shared calls=1000 elapsed_us={}",
        start.elapsed().as_micros()
    );
    Ok(())
}

// Both the paced lab run and the isolated native regression use these four callers.
pub(crate) async fn sustained_batch(
    client: &Client,
    plan: &Plan,
    rc: RemoteControlVersion,
) -> Result<(), Failure> {
    let mut tasks = tokio::task::JoinSet::new();
    let caller = client.clone();
    tasks.spawn(async move { caller.ping().await.map(|_| true) });
    let caller = client.clone();
    let build = plan.build.clone();
    tasks.spawn(async move { caller.product_version().await.map(|v| v.as_str() == build) });
    let caller = client.clone();
    tasks.spawn(async move { caller.remote_control_version().await.map(|v| v == rc) });
    let caller = client.clone();
    let trial = plan.edition == SessionEdition::Trial;
    tasks.spawn(async move { caller.is_trial().await.map(|v| v == trial) });
    while let Some(result) = tasks.join_next().await {
        require(
            result.map_err(|_| Failure::Check("P08 caller lost"))??,
            "P08 unexpected reply",
        )?;
    }
    Ok(())
}

async fn disposable(client: &Client, expected: usize, clips: Option<&str>) -> Result<(), Failure> {
    require(
        client.sound_file_count().await? == expected as u64,
        "I-18 fixture count",
    )?;
    let list = client.sound_list().await?;
    let all = list.sounds();
    if let Some(clips) = clips {
        verify_manifest_order(all, clips, expected)?;
    }
    require(
        all.len() == expected
            && all
                .iter()
                .enumerate()
                .all(|(i, s)| s.index().get() as usize == i + 1),
        "I-23 list count or order",
    )?;
    let status = client.play_status().await?;
    require(
        status == crate::PlayStatus::Stopped,
        "P07 playback not stopped",
    )?;
    let position = client.playback_position().await?;
    let duration = client.playback_duration().await?;
    let recording = client.recording_position().await?;
    require(recording.as_duration().is_zero(), "P07 recording not idle")?;
    let peak = client.recording_peak().await?;
    let volume = client.volume().await?;
    let muted = client.is_muted().await?;
    let title_bytes = client.title_text().await?.len();
    let bar_bytes = client.status_bar_text().await?.len();
    println!(
        "P07 status={status:?} position_ms={} duration_ms={} recording_ms={} peak={} volume={} muted={muted} title_bytes={title_bytes} bar_bytes={bar_bytes}",
        position.as_duration().as_millis(),
        duration.as_duration().as_millis(),
        recording.as_duration().as_millis(),
        peak.raw(),
        volume.get()
    );
    let two = SoundIndex::try_new(2)?;
    require(
        client.sound_list_from(two).await?.sounds() == all.get(1..).unwrap_or_default(),
        "I-24 suffix",
    )?;
    for last in [2, 3] {
        let range = SoundRange::try_new(two, SoundIndex::try_new(last)?)?;
        let reply = client.sound_list_range(range).await?;
        require(
            reply.sounds() == all.get(1..expected.min(last as usize)).unwrap_or_default(),
            "I-25 inclusive range",
        )?;
    }
    let mut selected = None;
    let mut root_count = None;
    let mut selected_identity = None;
    let mut selected_icon = None;
    let mut selected_members = None;
    for fields in [
        CategoryFields::METADATA_ONLY,
        CategoryFields::WITH_SOUNDS,
        CategoryFields::WITH_ICONS,
        CategoryFields::WITH_SOUNDS_AND_ICONS,
    ] {
        let tree = client.categories(fields).await?;
        let mut roots = tree.categories();
        let count = roots.len();
        require(
            *root_count.get_or_insert(count) == count,
            "P10 changed root count",
        )?;
        let root = if clips.is_some() && expected >= 3 {
            nested_child(&tree, fields, all)?
        } else {
            roots
                .next()
                .ok_or(Failure::Check("I-53 no category fixture"))?
        };
        let index = *selected.get_or_insert(root.index());
        require(root.index() == index, "I-53 unstable root")?;
        let identity = selected_identity.get_or_insert_with(|| {
            (
                root.name().map(str::to_owned),
                root.category_type_raw(),
                root.hidden(),
            )
        });
        require(
            (identity.0.as_deref(), identity.1, identity.2)
                == (root.name(), root.category_type_raw(), root.hidden()),
            "P10 changed category metadata",
        )?;
        if expected <= 1 {
            let members = root.sounds().present();
            require(
                members.is_none_or(|sounds| sounds.is_empty() || sounds == all),
                "P10 unexpected membership",
            )?;
            // With at most one verified sound, presence and length identify the full slice.
            if fields.with_sounds() {
                let shape = members.map(<[_]>::len);
                require(
                    *selected_members.get_or_insert(shape) == shape,
                    "P10 changed membership",
                )?;
            }
        }
        if fields.with_icons() {
            let icon = root.icon_text().present();
            require(
                selected_icon
                    .get_or_insert_with(|| icon.map(str::to_owned))
                    .as_deref()
                    == icon,
                "P10 changed icon",
            )?;
        }
        let single = client.category(index, fields).await?;
        let category = single.as_view();
        require(
            category.index() == index
                && category.name() == root.name()
                && category.category_type_raw() == root.category_type_raw()
                && category.hidden() == root.hidden(),
            "I-54 inconsistent category",
        )?;
        for view in [root, category] {
            require(
                view.sounds().was_requested() == fields.with_sounds()
                    && view.icon_text().was_requested() == fields.with_icons(),
                "P10 category intent",
            )?;
        }
        require(
            root.sounds().present() == category.sounds().present()
                && root.icon_text().present() == category.icon_text().present(),
            "P10 inconsistent category fields",
        )?;
        println!(
            "P10 roots={count} sounds_requested={} icon_requested={} sounds_present={} icon_present={} icon_state={}",
            fields.with_sounds(),
            fields.with_icons(),
            root.sounds().present().is_some(),
            root.icon_text().present().is_some(),
            match root.icon_text().present() {
                None => "absent",
                Some("") => "empty",
                Some(_) => "nonempty",
            }
        );
    }
    client.ping().await?;
    Ok(())
}

// Expected corpus values come from the independently verified generator, never
// from an SDK response. Compare text literally without following returned paths.
pub(crate) fn verify_manifest_order(
    all: &[crate::Sound],
    clips: &str,
    count: usize,
) -> Result<(), Failure> {
    require(all.len() == count, "P04 manifest count")?;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(clips);
    for (offset, sound) in all.iter().enumerate() {
        let i = offset + 1;
        let path = match i {
            1 => root.join("set 1").join("café 日本語 🎵.wav"),
            2 | 3 => root.join(format!("set {i}")).join("duplicate.wav"),
            _ => root.join("bulk").join(format!("clip-{i:04}.wav")),
        };
        let path_text = path
            .to_str()
            .ok_or(Failure::Check("P03 unrepresentable lab path"))?;
        require(
            sound.index().get() as usize == i
                && sound.url_text() == Some(path_text)
                && sound.title().is_some()
                && sound.title() == path.file_stem().and_then(|v| v.to_str()),
            "P03/P04 manifest path, title or order",
        )?;
    }
    // Aggregate only. Never print vendor text, dates or URL values.
    for (name, field) in [
        (
            "artist",
            crate::Sound::artist as fn(&crate::Sound) -> Option<&str>,
        ),
        ("tag", crate::Sound::tag_text),
        ("duration", crate::Sound::duration_text),
        ("added", crate::Sound::added_on_text),
        ("last_played", crate::Sound::last_played_on_text),
        ("color", crate::Sound::color_text),
    ] {
        let mut totals = [0; 3];
        for sound in all {
            totals[match field(sound) {
                None => 0,
                Some("") => 1,
                Some(_) => 2,
            }] += 1;
        }
        println!("P10 {name} absent_empty_nonempty={totals:?}");
    }
    let mut plays = [0; 3];
    for sound in all {
        plays[match sound.play_count() {
            None => 0,
            Some(0) => 1,
            Some(_) => 2,
        }] += 1;
    }
    println!("P10 play_count absent_zero_positive={plays:?}");
    Ok(())
}

fn nested_child<'a>(
    tree: &'a crate::CategoryTree,
    fields: CategoryFields,
    all: &[crate::Sound],
) -> Result<crate::CategoryView<'a>, Failure> {
    let mut parents = tree.categories().filter(|c| c.name() == Some("M8 café"));
    let parent = parents.next().ok_or(Failure::Check("P10 missing parent"))?;
    let mut children = parent.subcategories();
    let empty = children
        .next()
        .ok_or(Failure::Check("P10 missing empty child"))?;
    let child = children
        .next()
        .ok_or(Failure::Check("P10 missing populated child"))?;
    require(
        parents.next().is_none()
            && children.next().is_none()
            && empty.name() == Some("Empty")
            && child.name() == Some("子 🎵")
            && empty.index() != child.index()
            && empty.index() != parent.index()
            && child.index() != parent.index()
            && empty.subcategories().len() == 0
            && child.subcategories().len() == 0
            && empty
                .sounds()
                .present()
                .is_none_or(|sounds| sounds.is_empty()),
        "P10 nested layout",
    )?;
    if fields.with_sounds() {
        let sounds = child
            .sounds()
            .present()
            .ok_or(Failure::Check("P10 missing child sounds"))?;
        require(
            sounds.len() == 2 && all.len() >= 3 && sounds[0] == all[2] && sounds[1] == all[0],
            "P10 nested identity or order",
        )?;
    }
    if fields.with_icons() {
        require(
            child
                .icon_text()
                .present()
                .is_some_and(|icon| !icon.is_empty()),
            "P10 missing configured icon",
        )?;
    }
    Ok(child)
}
