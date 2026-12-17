//! Offline one-case interlock. There is deliberately no Soundpad dispatcher here.
#![forbid(unsafe_code)]

use std::{fs::File, io::Write, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Ui,
    Edit,
    Save,
    Level,
    Play,
    Capture,
}

fn group(id: u8) -> Option<Group> {
    Some(match id {
        11..=17 | 49..=51 => Group::Ui,
        31..=35 | 45..=46 | 52 => Group::Edit,
        36 => Group::Save,
        39..=40 => Group::Level,
        1..=8 | 42..=44 | 55..=57 => Group::Play,
        9..=10 | 47..=48 => Group::Capture,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Activity {
    Stopped,
    Playing,
    Paused,
    Recording,
}

fn valid_start(id: u8, state: Activity) -> bool {
    use Activity::*;
    match id {
        3..=5 => state == Playing,
        6 => matches!(state, Playing | Paused),
        7 | 8 => state == Paused,
        10 => state == Recording,
        _ => state == Stopped,
    }
}

// Digests of independently supplied, canonical records. Never print the records.
#[derive(Clone, Copy, PartialEq, Eq)]
struct AudioSetup {
    // IDs in route order: S render, S capture, M render, M capture.
    endpoints: [[u8; 32]; 4],
    topology: [u8; 32],
    calibration: [u8; 32],
}

impl AudioSetup {
    fn complete(self) -> bool {
        self.topology != [0; 32]
            && self.calibration != [0; 32]
            && self
                .endpoints
                .iter()
                .enumerate()
                .all(|(i, id)| *id != [0; 32] && !self.endpoints[..i].contains(id))
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Case {
    id: u8,
    revision: [u8; 20],
    profile: &'static str,
    build: [u16; 3],
    rc: [u16; 3],
    trial: bool,
    session: u64,
    manifest: [u8; 32],
    baseline: [u8; 32],
    restore: [u8; 32],
    arguments: [u8; 32],
    start: Activity,
    save_destination: Option<[u8; 32]>,
    audio: Option<AudioSetup>,
}

const MANIFEST: [u8; 32] = [
    0x93, 0xe9, 0x92, 0xa0, 0x77, 0xd5, 0xa8, 0xb2, 0x5c, 0x7e, 0xa9, 0xd3, 0xb3, 0xc8, 0x2f, 0x7e,
    0xba, 0x18, 0x60, 0x14, 0x27, 0x2e, 0xdc, 0x14, 0x02, 0x4d, 0x07, 0xad, 0x21, 0xf3, 0x93, 0x0b,
];

struct Grant<'a> {
    directory: &'a Path,
    terms: &'a Terms,
}

struct Terms {
    case: Case,
    group: Group,
    expires: u64,
}

#[derive(Clone, Copy)]
struct Conditions {
    disposable: bool,
    isolated: bool,
    safe_stop: bool,
    synthetic_input: bool,
    scratch: bool,
    restored_in_rehearsal: bool,
    observed: bool,
    sync_off: bool,
    save_target_verified: bool,
    hard_capture_limit: bool,
    // A later low count alone cannot clear an unresolved stop.
    soundpad_handles: Option<u32>,
    prior_stop: bool,
    level_and_mute_observed: bool,
    play_history_verified: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Journal,
    Unauthorized,
    Prerequisite,
    Rejected,
    Uncertain,
    Effect,
    Restoration,
}

// A trusted operator supplies one private run directory per approval. Creating
// the marker before preflight also blocks re-entry after interruption or panic.
fn attempt(
    directory: &Path,
    approval: Option<&Grant<'_>>,
    observed: &Case,
    now: u64,
    lab: Conditions,
    once: impl FnOnce() -> Result<(), Stop>,
) -> Result<(), Stop> {
    // The caller cannot redirect the marker or replenish a spent grant.
    let fixed = approval.map_or(directory, |g| g.directory);
    let mut marker = File::create_new(fixed.join("attempt")).map_err(|_| Stop::Journal)?;
    let mut record = |line: &str| {
        writeln!(marker, "{line}")
            .and_then(|_| marker.sync_all())
            .map_err(|_| Stop::Journal)
    };
    record("reserved")?;
    let outcome = (|| {
        if fixed != directory {
            return Err(Stop::Unauthorized);
        }
        let grant = approval.ok_or(Stop::Unauthorized)?.terms;
        if grant.expires <= now
            || observed != &grant.case
            || group(observed.id) != Some(grant.group)
        {
            return Err(Stop::Unauthorized);
        }
        let trial = match observed.profile {
            "steam-paid" | "standalone-paid" => false,
            "standalone-trial" => true,
            _ => return Err(Stop::Prerequisite),
        };
        if observed.build[0] != 4
            || observed.rc < [1, 1, 2]
            || observed.trial != trial
            || (trial && matches!(observed.id, 31..=33 | 46))
            || observed.session == 0
            || observed.revision == [0; 20]
            || observed.manifest != MANIFEST
            || [observed.baseline, observed.restore, observed.arguments].contains(&[0; 32])
            || !lab.disposable
            || !lab.restored_in_rehearsal
            || !lab.observed
            || !lab.sync_off
            || lab.prior_stop
            || (observed.profile == "steam-paid" && !matches!(lab.soundpad_handles, Some(1..=845)))
            || !valid_start(observed.id, observed.start)
            || (observed.id != 36 && observed.save_destination.is_some())
            || match grant.group {
                Group::Level | Group::Play | Group::Capture => {
                    !observed.audio.is_some_and(AudioSetup::complete)
                }
                _ => observed.audio.is_some(),
            }
        {
            return Err(Stop::Prerequisite);
        }
        let ready = match grant.group {
            Group::Ui => true,
            Group::Edit => lab.scratch,
            Group::Save => {
                lab.scratch
                    && lab.save_target_verified
                    && lab.safe_stop
                    && observed
                        .save_destination
                        .is_some_and(|digest| digest != [0; 32])
            }
            Group::Level => lab.isolated && lab.safe_stop && lab.level_and_mute_observed,
            Group::Play => {
                lab.isolated
                    && lab.safe_stop
                    && lab.level_and_mute_observed
                    && (!matches!(observed.id, 43 | 44) || lab.play_history_verified)
            }
            Group::Capture => {
                lab.isolated
                    && lab.safe_stop
                    && lab.level_and_mute_observed
                    && lab.synthetic_input
                    && lab.scratch
                    && lab.hard_capture_limit
            }
        };
        if !ready {
            return Err(Stop::Prerequisite);
        }
        record(&format!("I-{:02} reserved once", observed.id))?;
        once()
    })();
    let saved = record(&format!("{outcome:?}"));
    outcome.and(saved)
}

fn rehearsal(id: u8) -> (Terms, Conditions) {
    let case = Case {
        id,
        revision: [1; 20],
        profile: "steam-paid",
        build: [4, 0, 35],
        rc: [1, 1, 2],
        trial: false,
        session: 1,
        manifest: MANIFEST,
        baseline: [2; 32],
        restore: [3; 32],
        arguments: [4; 32],
        start: match id {
            3..=6 => Activity::Playing,
            7 | 8 => Activity::Paused,
            10 => Activity::Recording,
            _ => Activity::Stopped,
        },
        save_destination: (id == 36).then_some([5; 32]),
        audio: match group(id).unwrap() {
            Group::Level | Group::Play | Group::Capture => Some(AudioSetup {
                endpoints: [[6; 32], [7; 32], [8; 32], [9; 32]],
                topology: [10; 32],
                calibration: [11; 32],
            }),
            _ => None,
        },
    };
    (
        Terms {
            case,
            group: group(id).unwrap(),
            expires: 20,
        },
        Conditions {
            disposable: true,
            isolated: true,
            safe_stop: true,
            synthetic_input: true,
            scratch: true,
            restored_in_rehearsal: true,
            observed: true,
            sync_off: true,
            save_target_verified: true,
            hard_capture_limit: true,
            soundpad_handles: Some(845),
            prior_stop: false,
            level_and_mute_observed: true,
            play_history_verified: true,
        },
    )
}

fn with_journal(test: impl FnOnce(&Path)) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "m8-offline-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&root).unwrap();
    test(&root);
    std::fs::remove_file(root.join("attempt")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn register_covers_every_mutation_once_and_no_queries() {
    let mut seen = [false; 59];
    for row in include_str!("../../docs/M8_MUTATIONS.md")
        .lines()
        .filter(|s| s.starts_with("| I-"))
    {
        let fields: Vec<_> = row.split('|').map(str::trim).collect();
        assert_eq!(fields.len(), 6);
        assert!(!fields[3].is_empty() && !fields[4].is_empty());
        let id: u8 = fields[1][2..].parse().unwrap();
        assert_eq!(fields[1], format!("I-{id:02}"));
        assert_eq!(
            fields[2].to_lowercase(),
            format!("{:?}", group(id).unwrap()).to_lowercase()
        );
        assert!(!std::mem::replace(&mut seen[id as usize], true));
        let (grant, lab) = rehearsal(id);
        with_journal(|dir| {
            let permit = Grant {
                directory: dir,
                terms: &grant,
            };
            let mut calls = 0;
            attempt(dir, Some(&permit), &grant.case, 10, lab, || {
                calls += 1;
                Ok(())
            })
            .unwrap();
            assert_eq!(calls, 1);
            let other = dir.join("alternate");
            std::fs::create_dir(&other).unwrap();
            assert_eq!(
                attempt(
                    &other,
                    Some(&permit),
                    &grant.case,
                    10,
                    lab,
                    || unreachable!()
                ),
                Err(Stop::Journal)
            );
            std::fs::remove_dir(other).unwrap();
            assert_eq!(
                attempt(dir, Some(&permit), &grant.case, 10, lab, || unreachable!()),
                Err(Stop::Journal)
            );
        });
    }
    assert_eq!(seen.iter().filter(|&&v| v).count(), 39);
    for row in include_str!("../../docs/API_COVERAGE.md")
        .lines()
        .filter(|s| s.starts_with("| RC-"))
    {
        let fields: Vec<_> = row.split('|').map(str::trim).collect();
        let id: usize = fields[1][3..].parse().unwrap();
        assert_eq!(seen[id], fields[7] == "M");
        assert_eq!(group(id as u8).is_some(), seen[id]);
    }
}

#[test]
fn missing_expired_drifted_and_unsafe_cases_never_dispatch() {
    let blocked = |grant: Option<&Terms>, observed: &Case, now, lab| {
        with_journal(|dir| {
            let permit = grant.map(|terms| Grant {
                directory: dir,
                terms,
            });
            assert!(matches!(
                attempt(dir, permit.as_ref(), observed, now, lab, || unreachable!()),
                Err(Stop::Unauthorized | Stop::Prerequisite)
            ));
            assert_eq!(
                attempt(dir, permit.as_ref(), observed, now, lab, || unreachable!()),
                Err(Stop::Journal)
            );
        });
    };
    let (g, lab) = rehearsal(31);
    blocked(None, &g.case, 10, lab);
    blocked(Some(&g), &g.case, 20, lab);
    for change in 0..11 {
        let mut observed = g.case.clone();
        match change {
            0 => observed.revision[0] ^= 1,
            1 => observed.profile = "standalone-paid",
            2 => observed.build[2] += 1,
            3 => observed.rc[2] += 1,
            4 => observed.trial = true,
            5 => observed.session += 1,
            6 => observed.manifest[0] ^= 1,
            7 => observed.baseline[0] ^= 1,
            8 => observed.restore[0] ^= 1,
            9 => observed.arguments[0] ^= 1,
            _ => observed.id = 32,
        }
        blocked(Some(&g), &observed, 10, lab);
    }
    for id in [31, 32, 33, 46] {
        let (mut denied, lab) = rehearsal(id);
        denied.case.trial = true;
        denied.case.profile = "standalone-trial";
        blocked(Some(&denied), &denied.case, 10, lab);
    }
    for (id, missing) in [
        (
            11,
            Conditions {
                disposable: false,
                ..lab
            },
        ),
        (
            11,
            Conditions {
                restored_in_rehearsal: false,
                ..lab
            },
        ),
        (
            31,
            Conditions {
                scratch: false,
                ..lab
            },
        ),
        (
            36,
            Conditions {
                scratch: false,
                ..lab
            },
        ),
        (
            39,
            Conditions {
                isolated: false,
                ..lab
            },
        ),
        (
            1,
            Conditions {
                safe_stop: false,
                ..lab
            },
        ),
        (
            48,
            Conditions {
                synthetic_input: false,
                ..lab
            },
        ),
    ] {
        let (grant, _) = rehearsal(id);
        blocked(Some(&grant), &grant.case, 10, missing);
    }
}

#[test]
fn all_profiles_enforce_trial_and_isolation_before_one_synthetic_effect() {
    // The independent matrix enumerates trial restrictions separately from the interlock.
    let mut results = [0; 3];
    for (slot, profile) in ["steam-paid", "standalone-paid", "standalone-trial"]
        .into_iter()
        .enumerate()
    {
        for row in include_str!("../../docs/API_COVERAGE.md")
            .lines()
            .filter(|r| r.starts_with("| RC-"))
        {
            let fields: Vec<_> = row.split('|').map(str::trim).collect();
            if fields[7] != "M" {
                continue;
            }
            let id = fields[1][3..].parse().unwrap();
            let (mut terms, lab) = rehearsal(id);
            terms.case.profile = profile;
            terms.case.trial = slot == 2;
            let prohibited = slot == 2 && fields[8] == "F";
            let check = |conditions, allowed| {
                with_journal(|dir| {
                    let grant = Grant {
                        directory: dir,
                        terms: &terms,
                    };
                    let mut called = false;
                    let result = attempt(dir, Some(&grant), &terms.case, 10, conditions, || {
                        called = true;
                        Ok(())
                    });
                    assert_eq!(called, allowed);
                    assert_eq!(
                        result,
                        if allowed {
                            Ok(())
                        } else {
                            Err(Stop::Prerequisite)
                        }
                    );
                });
            };
            check(lab, !prohibited);
            results[slot] += usize::from(!prohibited);
            check(
                Conditions {
                    observed: false,
                    ..lab
                },
                false,
            );
            check(
                Conditions {
                    sync_off: false,
                    ..lab
                },
                false,
            );
            if matches!(id, 9 | 10 | 47 | 48) {
                check(
                    Conditions {
                        hard_capture_limit: false,
                        ..lab
                    },
                    false,
                );
            }
            if id == 36 {
                check(
                    Conditions {
                        save_target_verified: false,
                        ..lab
                    },
                    false,
                );
                check(
                    Conditions {
                        safe_stop: false,
                        ..lab
                    },
                    false,
                );
            }
        }
    }
    assert_eq!(results, [39, 39, 35]);
}

#[test]
fn remaining_steam_cases_stop_on_resource_or_activity_drift() {
    use Activity::*;
    // Independent schedule for the 20 unattempted audio forms plus saved-copy I-36. I-06 has two starts.
    let groups: &[(Activity, &[u8])] = &[
        (
            Stopped,
            &[1, 2, 9, 36, 39, 40, 42, 43, 44, 47, 48, 55, 56, 57],
        ),
        (Playing, &[3, 4, 5, 6]),
        (Paused, &[6, 7, 8]),
        (Recording, &[10]),
    ];
    for &(start, ids) in groups {
        for &id in ids {
            let (mut terms, lab) = rehearsal(id);
            terms.case.start = start;
            let check = |observed: &Case, conditions, expected| {
                with_journal(|dir| {
                    let permit = Grant {
                        directory: dir,
                        terms: &terms,
                    };
                    let mut calls = 0;
                    let result = attempt(dir, Some(&permit), observed, 10, conditions, || {
                        calls += 1;
                        Ok(())
                    });
                    assert_eq!(result, expected);
                    assert_eq!(calls, usize::from(expected.is_ok()));
                    // Even a fresh, otherwise eligible observation must not reuse the case.
                    assert_eq!(
                        attempt(dir, Some(&permit), &terms.case, 10, lab, || unreachable!()),
                        Err(Stop::Journal)
                    );
                });
            };
            let case = &terms.case;
            check(case, lab, Ok(()));
            for handles in [None, Some(0), Some(846), Some(1016)] {
                check(
                    case,
                    Conditions {
                        soundpad_handles: handles,
                        ..lab
                    },
                    Err(Stop::Prerequisite),
                );
            }
            check(
                case,
                Conditions {
                    soundpad_handles: Some(700),
                    prior_stop: true,
                    ..lab
                },
                Err(Stop::Prerequisite),
            );
            let mut changed = case.clone();
            changed.start = if start == Stopped { Playing } else { Stopped };
            check(&changed, lab, Err(Stop::Unauthorized));
            if id == 6 {
                // Both directions are valid, but they require different approvals.
                changed.start = if start == Playing { Paused } else { Playing };
                check(&changed, lab, Err(Stop::Unauthorized));
            }
            if id == 36 {
                let mut other = case.clone();
                other.save_destination = Some([6; 32]);
                check(&other, lab, Err(Stop::Unauthorized));
            } else {
                check(
                    case,
                    Conditions {
                        level_and_mute_observed: false,
                        ..lab
                    },
                    Err(Stop::Prerequisite),
                );
                check(
                    case,
                    Conditions {
                        isolated: false,
                        ..lab
                    },
                    Err(Stop::Prerequisite),
                );
            }
            if matches!(id, 43 | 44) {
                check(
                    case,
                    Conditions {
                        play_history_verified: false,
                        ..lab
                    },
                    Err(Stop::Prerequisite),
                );
            }
            // Even matching terms cannot authorize the wrong start state.
            for state in [Stopped, Playing, Paused, Recording] {
                if groups
                    .iter()
                    .any(|(s, cases)| *s == state && cases.contains(&id))
                {
                    continue;
                }
                terms.case.start = state;
                with_journal(|dir| {
                    let grant = Grant {
                        directory: dir,
                        terms: &terms,
                    };
                    assert_eq!(
                        attempt(dir, Some(&grant), &terms.case, 10, lab, || unreachable!()),
                        Err(Stop::Prerequisite)
                    );
                });
            }
        }
    }
}

#[test]
fn every_audio_approval_requires_the_same_complete_isolation_evidence() {
    let mut seen = std::collections::BTreeSet::new();
    for row in include_str!("../../docs/M8_MUTATIONS.md")
        .split_once("## Isolated audio qualification")
        .unwrap()
        .1
        .lines()
        .filter(|row| row.starts_with("| ") && row.contains("I-"))
    {
        let mut fields = row.split('|').skip(1).map(str::trim);
        let expected = match fields.next().unwrap() {
            "Levels" => Group::Level,
            "Playback selectors" | "Playback state and history" => Group::Play,
            "Capture" => Group::Capture,
            _ => panic!("unexpected approval group"),
        };
        for label in fields.next().unwrap().split(", ") {
            let id = label.strip_prefix("I-").unwrap().parse::<u8>().unwrap();
            assert!(seen.insert(id));
            let (terms, lab) = rehearsal(id);
            assert_eq!(terms.group, expected);
            let check = |audio, matching| {
                let mut observed = terms.case.clone();
                observed.audio = audio;
                let mut approved = terms.case.clone();
                let reason = if matching {
                    approved.audio = audio;
                    Stop::Prerequisite
                } else {
                    Stop::Unauthorized
                };
                let approval = Terms {
                    case: approved,
                    ..terms
                };
                with_journal(|dir| {
                    let grant = Grant {
                        directory: dir,
                        terms: &approval,
                    };
                    let run = || attempt(dir, Some(&grant), &observed, 10, lab, || unreachable!());
                    assert_eq!(run(), Err(reason));
                    assert_eq!(run(), Err(Stop::Journal));
                });
            };
            let setup = terms.case.audio.unwrap();
            check(None, true);
            for i in 0..4 {
                let mut changed = setup;
                changed.endpoints[i] = [0; 32];
                check(Some(changed), true);
                changed.endpoints[i] = setup.endpoints[(i + 1) % 4];
                check(Some(changed), true);
                changed.endpoints[i] = [12; 32];
                check(Some(changed), false);
            }
            let mut swapped = setup;
            swapped.endpoints.swap(1, 3);
            check(Some(swapped), false);
            for value in [[0; 32], [12; 32]] {
                check(
                    Some(AudioSetup {
                        topology: value,
                        ..setup
                    }),
                    value == [0; 32],
                );
                check(
                    Some(AudioSetup {
                        calibration: value,
                        ..setup
                    }),
                    value == [0; 32],
                );
            }
        }
    }
    assert_eq!(seen.len(), 20);
}

#[test]
fn save_as_evidence_alone_cannot_authorize_sdk_save() {
    for (id, destination) in [(36, None), (36, Some([0; 32])), (39, Some([5; 32]))] {
        let (mut terms, lab) = rehearsal(id);
        terms.case.save_destination = destination;
        with_journal(|dir| {
            let grant = Grant {
                directory: dir,
                terms: &terms,
            };
            assert_eq!(
                attempt(dir, Some(&grant), &terms.case, 10, lab, || unreachable!()),
                Err(Stop::Prerequisite)
            );
        });
    }
}

#[test]
fn save_destination_drift_blocks_dispatch_and_effect_failure_spends_the_grant() {
    let (terms, lab) = rehearsal(36);
    let replacement = [6; 32];
    with_journal(|dir| {
        let grant = Grant {
            directory: dir,
            terms: &terms,
        };
        let mut observed = terms.case.clone();
        observed.save_destination = Some(replacement);
        assert_eq!(
            attempt(dir, Some(&grant), &observed, 10, lab, || unreachable!()),
            Err(Stop::Unauthorized)
        );
    });
    with_journal(|dir| {
        let grant = Grant {
            directory: dir,
            terms: &terms,
        };
        let mut submissions = 0;
        let result = attempt(dir, Some(&grant), &terms.case, 10, lab, || {
            submissions += 1;
            // An acknowledged Save changed file identity. No replay or implicit Load.
            Err(Stop::Effect)
        });
        assert_eq!(result, Err(Stop::Effect));
        assert_eq!(submissions, 1);
        assert_eq!(
            attempt(dir, Some(&grant), &terms.case, 11, lab, || unreachable!()),
            Err(Stop::Journal)
        );
        assert!(
            std::fs::read_to_string(dir.join("attempt"))
                .unwrap()
                .ends_with("I-36 reserved once\nErr(Effect)\n")
        );
    });
}

#[test]
fn first_failure_is_retained_and_no_attempt_is_replayed() {
    let (grant, lab) = rehearsal(31);
    for stop in [
        Stop::Rejected,
        Stop::Uncertain,
        Stop::Effect,
        Stop::Restoration,
    ] {
        with_journal(|dir| {
            let permit = Grant {
                directory: dir,
                terms: &grant,
            };
            let run = |result| attempt(dir, Some(&permit), &grant.case, 10, lab, || result);
            assert_eq!(run(Err(stop)), Err(stop));
            assert_eq!(run(Ok(())), Err(Stop::Journal));
            assert!(
                std::fs::read_to_string(dir.join("attempt"))
                    .unwrap()
                    .ends_with(&format!("Err({stop:?})\n"))
            );
        });
    }
}
