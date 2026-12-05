# Soundpad Remote Control API coverage

Inventory verified against the vendor-linked Java RC 1.1.2 source on 2026-12-05. There are **53 distinct wire names and 58 argument forms**. The section counts are 41 forms in 1.0.0, 13 in 1.1.0, one in 1.1.1, and three in 1.1.2. `DoAddSound` recurs across versions. The date and upstream pins are in [research](RESEARCH.md#source-register). Proposed methods and modeled values are preview names. [Official Java reference](https://www.leppsoft.com/soundpad/files/rc/SoundpadRemoteControl.java)

## Matrix conventions

- The minimum is the reference's RC version for that form. Parameter names are descriptive. Types reflect the Java reference and SDK encoding assumptions. `string` is a quoted wire argument and `bool` uses lowercase literals. A product version does not replace the RC minimum.
- Every Rust method is async and returns `Result<T, Error>` with the listed success type. Row-level errors below supplement common typed availability, deadline, delivery, OS, unsupported-capability, and server-status errors. `ack` means a status reply expected to indicate success. Exact status delimiters, reply sentinels, and escaping are pending [protocol probes](PROTOCOL.md#open-questions-and-probes).
- Error markers are **B** app state or operation rejected, **I** unavailable index or invalid range, **X** invalid string or path, **N** malformed or out-of-range number or flag, **D** malformed XML or resource budget exceeded, **E** malformed or unknown enum/version, and **T** invalid or ambiguous free text. Group these as applicable under [error handling](ERROR_HANDLING.md), without assuming command-specific numeric codes.
- **M** changes visible state or can trigger an action. Reissue only when proven unsent or after the caller reconciles the outcome. **Q** is a read-only query the caller can reissue as a new observation. The SDK automatically replays neither class.
- Trial **P** means evaluate against the play limit, **A** the list-size limit, and **U** no command-specific restriction found. U requires the same edition test as any other form. Free Remote Control availability starts at Soundpad 4.0.0. [Vendor download](https://www.leppsoft.com/soundpad/download/) · [Vendor changelog](https://www.leppsoft.com/soundpad/en/changelog/)
- Upstream **L** means the Java and pinned JS sources encode that wire form. **p** marks the existing Rust typed play wrapper and **g** its typed list wrapper with different casing. Raw send APIs are not explicit coverage. [Upstream audit](UPSTREAM_AUDIT.md)
- Each **U-nn** asserts exact bytes against independently authored reference-derived fixtures, parses the listed success shape, and rejects the listed failure variants where applicable. Exercise argument limits and sentinel values for the row and a fake transport status response. Each **I-nn** asserts the row's fixture outcome on the release matrix, with **Pnn** fixing the shared procedure. [Testing](TESTING.md#unit-and-command-coverage)

## Wire forms

| ID | Min RC | Wire form and types | Purpose | Proposed Rust method and success | Reply and errors | State/retry | Trial | Upstream | Tests | Integration scenario |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| RC-01 | 1.0.0 | `DoPlaySound(index: i32)` | Play by global index with default routing | `play_sound(SoundIndex) → ()` | ack, I | M | P | L, p | U-01, I-01 | P10/P12 play distinct global index 2 |
| RC-02 | 1.0.0 | `DoPlaySound(index: i32, speakers: bool, mic: bool)` | Play global index on selected lines | `play_sound_on(SoundIndex, OutputLines) → ()` | ack, I | M | P | L | U-02, I-02 | P11/P12 check speakers-only and microphone-only routing |
| RC-03 | 1.0.0 | `DoPlayPreviousSound()` | Play prior list sound with inherited routing | `play_previous_sound() → ()` | ack, B | M | P | L | U-03, I-03 | P11/P12 start middle sound and observe prior clip and routing |
| RC-04 | 1.0.0 | `DoPlayNextSound()` | Play next list sound with inherited routing | `play_next_sound() → ()` | ack, B | M | P | L | U-04, I-04 | P11/P12 start middle sound and observe following clip and routing |
| RC-05 | 1.0.0 | `DoStopSound()` | Stop playback | `stop_sound() → ()` | ack, B | M | U | L | U-05, I-05 | P11 stop an active clip, verify stopped state |
| RC-06 | 1.0.0 | `DoTogglePause()` | Toggle playback pause | `toggle_pause() → ()` | ack, B | M | U | L | U-06, I-06 | P11 verify active → paused → active |
| RC-07 | 1.0.0 | `DoJumpMs(delta: i32)` | Jump relative to current time in milliseconds | `jump_by(MillisecondOffset) → ()` | ack, B | M | U | L | U-07, I-07 | P11 apply -100 ms and +100 ms on a paused clip |
| RC-08 | 1.0.0 | `DoSeekMs(time: i32)` | Seek to an absolute position in milliseconds | `seek_to(SeekPosition) → ()` | ack, B | M | U | L | U-08, I-08 | P11 verify position at zero and a positive offset, record negative behavior |
| RC-09 | 1.0.0 | `DoStartRecording()` | Start recording using the default action | `start_recording() → ()` | ack, B | M | U | L | U-09, I-09 | P11 start with a synthetic signal and observe position |
| RC-10 | 1.0.0 | `DoStopRecording()` | Stop recording | `stop_recording() → ()` | ack, B | M | U | L | U-10, I-10 | P11 stop active recording and verify stopped state |
| RC-11 | 1.0.0 | `DoSearch(term: string)` | Highlight matching sounds using instant search | `search(&str) → ()` | ack, X | M | U | L | U-11, I-11 | P03/P05 search a Unicode term and check highlights |
| RC-12 | 1.0.0 | `DoResetSearch()` | Close search panel | `reset_search() → ()` | ack | M | U | L | U-12, I-12 | P11 open search, reset, and verify panel closes |
| RC-13 | 1.0.0 | `DoSelectPreviousHit()` | Select previous match with wrap | `select_previous_hit() → ()` | ack, B | M | U | L | U-13, I-13 | P11 start on first of two matches and verify wrap |
| RC-14 | 1.0.0 | `DoSelectNextHit()` | Select next match with wrap | `select_next_hit() → ()` | ack, B | M | U | L | U-14, I-14 | P11 start on last match and verify wrap |
| RC-15 | 1.0.0 | `DoSelectIndex(row: i32)` | Select visible category row | `select_row(SoundRow) → ()` | ack, I | M | U | L | U-15, I-15 | P10/P11 distinguish row 2 from global index 2 |
| RC-16 | 1.0.0 | `DoScrollBy(rows: i32)` | Scroll relatively by signed row count | `scroll_by(i32) → ()` | ack, B | M | U | L | U-16, I-16 | P11 scroll -2 and +2 in a long list |
| RC-17 | 1.0.0 | `DoScrollTo(row: i32)` | Scroll to a particular row | `scroll_to(SoundRow) → ()` | ack, I | M | U | L | U-17, I-17 | P11 verify first row and record out-of-range behavior |
| RC-18 | 1.0.0 | `GetSoundFileCount()` | Count sounds across all categories | `sound_file_count() → u64` | decimal, N | Q | U | L | U-18, I-18 | P10 compare total when viewing a smaller category |
| RC-19 | 1.0.0 | `GetPlaybackPositionInMs()` | Get current playback position | `playback_position() → PlaybackTime` | decimal ms, N | Q | U | L | U-19, I-19 | P07/P11 compare idle and paused position after seek |
| RC-20 | 1.0.0 | `GetPlaybackDurationInMs()` | Get duration of current clip | `playback_duration() → PlaybackTime` | decimal ms, N | Q | U | L | U-20, I-20 | P07/P11 compare idle and known clip duration |
| RC-21 | 1.0.0 | `GetRecordingPositionInMs()` | Get recording position | `recording_position() → RecordingTime` | decimal ms, N | Q | U | L | U-21, I-21 | P07/P11 compare idle and active capture |
| RC-22 | 1.0.0 | `GetRecordingPeak()` | Get current recording peak | `recording_peak() → RecordingPeak` | decimal, N | Q | U | L | U-22, I-22 | P07/P11 compare silence, synthetic signal, and idle capture |
| RC-23 | 1.0.0 | `GetSoundlist()` | Read All sounds list | `sound_list() → SoundList` | XML, D | Q | U | L, g | U-23, I-23 | P04/P10 compare empty, singleton, and large lists |
| RC-24 | 1.0.0 | `GetSoundlist(from: i32)` | Read list from one-based start | `sound_list_from(SoundIndex) → SoundList` | XML, D, I | Q | U | L | U-24, I-24 | P10 start at 2 and verify first and last returned entries |
| RC-25 | 1.0.0 | `GetSoundlist(from: i32, through: i32)` | Read inclusive sound range | `sound_list_range(SoundRange) → SoundList` | XML, D, I | Q | U | L | U-25, I-25 | P10 test 2 through 3 and singleton 2 through 2 |
| RC-26 | 1.0.0 | `GetTitleText()` | Get main window title | `title_text() → String` | text, T | Q | U | L | U-26, I-26 | P07 reproduce changed title and log free-text/status distinction |
| RC-27 | 1.0.0 | `GetStatusBarText()` | Get status bar text | `status_bar_text() → String` | text, T | Q | U | L | U-27, I-27 | P07 capture empty and activity-dependent status text |
| RC-28 | 1.0.0 | `GetPlayStatus()` | Get playback state | `play_status() → PlayStatus` | enum, E | Q | U | L | U-28, I-28 | P07/P11 capture stopped, playing, paused and seeking when observable |
| RC-29 | 1.0.0 | `GetVersion()` | Get Soundpad product version | `product_version() → ProductVersion` | version text, E | Q | U | L | U-29, I-29 | P12 compare with About and distribution metadata |
| RC-30 | 1.0.0 | `GetRemoteControlVersion()` | Get server RC version | `remote_control_version() → RemoteControlVersion` | version text, E | Q | U | L | U-30, I-30 | P12 distinguish reported RC version from product version |
| RC-31 | 1.0.0 | `DoAddSound(path: string)` | Append a local audio file | `add_sound(&Path) → ()` | ack, X, B | M | A | L | U-31, I-31 | P03/P12 add a spaced Unicode path, check last entry and trial limit |
| RC-32 | 1.0.0 | `DoAddSound(path: string, index: i32)` | Insert a file at the supplied list index | `insert_sound(&Path, SoundIndex) → ()` | ack, X, I | M | A | L | U-32, I-32 | P10/P12 insert before a known list item and compare order |
| RC-33 | 1.0.0 | `DoRemoveSelectedEntries(on_disk: bool)` | Remove selected entries with a documented confirmation for disk deletion | `remove_selected_entries(RemovalMode) → ()` | ack, B | M | U | L | U-33, I-33 | P11 verify list-only removal and confirmation timing and outcome with disposable files |
| RC-34 | 1.0.0 | `DoUndo()` | Undo the last edit | `undo() → ()` | ack, B | M | U | L | U-34, I-34 | P11 add a dummy entry then verify undo removes it |
| RC-35 | 1.0.0 | `DoRedo()` | Redo the last undone edit | `redo() → ()` | ack, B | M | U | L | U-35, I-35 | P11 redo an undone add and verify list contents |
| RC-36 | 1.0.0 | `DoSaveSoundlist()` | Save list, possibly through a dialog | `save_sound_list() → ()` | ack, B | M | U | L | U-36, I-36 | P11 exercise saved and never-saved lists in scratch storage |
| RC-37 | 1.0.0 | `GetVolume()` | Get speaker volume on the 0–100 scale | `volume() → Volume` | decimal, N | Q | U | L | U-37, I-37 | P11 compare after setting 0, 37 and 100 |
| RC-38 | 1.0.0 | `IsMuted()` | Report speaker mute or zero volume | `is_muted() → bool` | numeric flag (1 means true, false value open), N | Q | U | L | U-38, I-38 | P07/P11 check both explicit mute and zero-volume case |
| RC-39 | 1.0.0 | `SetVolume(level: i32)` | Set speaker volume | `set_volume(Volume) → ()` | ack, B | M | U | L | U-39, I-39 | P11 set both valid endpoints and compare observed volume |
| RC-40 | 1.0.0 | `DoToggleMute()` | Toggle speaker mute | `toggle_mute() → ()` | ack, B | M | U | L | U-40, I-40 | P11 toggle twice at nonzero volume and verify states |
| RC-41 | 1.0.0 | `IsAlive()` | Check responsiveness of Remote Control | `ping() → ()` | ack | Q | U | L | U-41, I-41 | P02 check responsive instance and then pipe absence |
| RC-42 | 1.1.0 | `DoPlaySelectedSound()` | Play selected sound | `play_selected_sound() → ()` | ack, B | M | P | L | U-42, I-42 | P11/P12 select a distinct clip and verify playback |
| RC-43 | 1.1.0 | `DoPlayCurrentSoundAgain()` | Replay current sound | `play_current_sound_again() → ()` | ack, B | M | P | L | U-43, I-43 | P11/P12 play A and verify replay uses A |
| RC-44 | 1.1.0 | `DoPlayPreviouslyPlayedSound()` | Play the previously played sound | `play_previously_played_sound() → ()` | ack, B | M | P | L | U-44, I-44 | P11/P12 play A then B and verify return to A |
| RC-45 | 1.1.0 | `DoAddCategory(name: string, parent: i32)` | Append a root or child category | `add_category(&str, CategoryParent) → ()` | ack, X, I | M | U | L | U-45, I-45 | P05/P10 test sentinel -1 and an existing parent |
| RC-46 | 1.1.0 | `DoAddSound(path: string, category: i32, position: i32)` | Insert a file at a category position | `insert_sound_in_category(&Path, CategoryIndex, CategoryPosition) → ()` | ack, X, I | M | A | L | U-46, I-46 | P10/P12 insert a file in a populated category and verify order |
| RC-47 | 1.1.0 | `DoStartRecordingSpeakers()` | Start speaker recording | `start_recording_speakers() → ()` | ack, B | M | U | L | U-47, I-47 | P11 capture synthetic speaker audio and check conflicting capture |
| RC-48 | 1.1.0 | `DoStartRecordingMicrophone()` | Start microphone recording | `start_recording_microphone() → ()` | ack, B | M | U | L | U-48, I-48 | P11 capture a test input and check conflicting capture |
| RC-49 | 1.1.0 | `DoSelectCategory(category: i32)` | Select category by index | `select_category(CategoryIndex) → ()` | ack, I | M | U | L | U-49, I-49 | P10/P11 select a nested category and verify focus |
| RC-50 | 1.1.0 | `DoSelectPreviousCategory()` | Select previous category | `select_previous_category() → ()` | ack, B | M | U | L | U-50, I-50 | P10/P11 move from middle category to its predecessor |
| RC-51 | 1.1.0 | `DoSelectNextCategory()` | Select next category | `select_next_category() → ()` | ack, B | M | U | L | U-51, I-51 | P10/P11 move from middle category to its successor |
| RC-52 | 1.1.0 | `DoRemoveCategory(category: i32)` | Remove category by index | `remove_category(CategoryIndex) → ()` | ack, I, B | M | U | L | U-52, I-52 | P10/P11 remove a scratch category and inspect contained sounds |
| RC-53 | 1.1.0 | `GetCategories(with_sounds: bool, with_icons: bool)` | Get category tree with requested data | `categories(CategoryFields) → CategoryTree` | XML, D | Q | U | L | U-53, I-53 | P04/P10 test all four flag combinations with nested categories |
| RC-54 | 1.1.0 | `GetCategory(category: i32, with_sounds: bool, with_icons: bool)` | Get one category by index with requested data | `category(CategoryIndex, CategoryFields) → Category` | XML, D, I | Q | U | L | U-54, I-54 | P10 test nested category and both optional fields |
| RC-55 | 1.1.1 | `DoPlaySoundFromCategory(category: i32, position: i32, speakers: bool, mic: bool)` | Play sound by position in named or current category | `play_sound_from_category(CategorySelector, CategoryPosition, OutputLines) → ()` | ack, I, B | M | P | L | U-55, I-55 | P10/P12 play position 2 by explicit category and sentinel -1 |
| RC-56 | 1.1.2 | `DoPlayRandomSound(speakers: bool, mic: bool)` | Play a random sound from any category | `play_random_sound(OutputLines) → ()` | ack, B | M | P | L | U-56, I-56 | P11/P12 verify a valid clip and the requested line |
| RC-57 | 1.1.2 | `DoPlayRandomSoundFromCategory(category: i32, speakers: bool, mic: bool)` | Play a random sound from named or current category | `play_random_sound_from_category(CategorySelector, OutputLines) → ()` | ack, I, B | M | P | L | U-57, I-57 | P10/P12 test explicit and current category with disjoint clips |
| RC-58 | 1.1.2 | `IsTrial()` | Report whether Soundpad runs as trial | `is_trial() → bool` | numeric flag (1 means true, false value open), N | Q | U | L | U-58, I-58 | P12 compare with authorized paid and standard trial instances |

## Wrapper conveniences

Java `init`, `uninit`, exact-version `isCompatible`, the default list-only removal wrapper, and the one-argument root-category wrapper do not add wire forms. JS's JSON views, connection and process helpers, polling, and custom driver also sit outside the wire inventory. The Rust client proposes structured wrappers over the existing forms. [Official Java reference](https://www.leppsoft.com/soundpad/files/rc/SoundpadRemoteControl.java) · [Upstream audit](UPSTREAM_AUDIT.md)

## M2 implementation and test traceability

M2 provides crate-private (`pub(crate)`) typed command variants (`Command`), static descriptors (`COMMAND_DESCRIPTORS`), zero-allocation preflight checks, bounded command encoding, and command-specific response parsing for all **58 wire forms** (`RC-01`..`RC-58`, **53 unique wire names**). Public async `Client` methods (`play_sound`, etc.) and real-Soundpad integration cases (`I-01`..`I-58`) are **not** implemented in M2 and remain pending M3–M8.

| Coverage slice | M2 evidence status | Pending real-Soundpad probe dependency |
| --- | --- | --- |
| `U-01`..`U-58` wire encoding & descriptors | **Verified** against independently authored reference-derived fixtures in `src/protocol/tests/encoding.rs` and `src/protocol/tests/descriptors.rs` (including `U-25` `GetSoundlist(from,to)` no-space delimiter). | P03/P05 for quoted punctuation/Unicode server acceptance; P13 for casing tolerance. |
| `U-01`..`U-17`, `U-31`..`U-36`, `U-39`..`U-52`, `U-55`..`U-57` (40 `Ack` responses) | **Verified** on unit fixtures (`R-200`, `R-404`, invalid tokens) in `src/protocol/tests/response.rs`. | P07 for server error suffixes; P11/P12 for runtime side effects and trial denials. |
| `U-18`, `U-28`, `U-29`, `U-30`, `U-37` (`GetSoundFileCount`, `GetPlayStatus`, `GetVersion`, `GetRemoteControlVersion`, `GetVolume`) | **Verified** on unit fixtures for documented domains, overflow rejection, and unknown-state rejection (`src/protocol/tests/response.rs`). | P07/P12 for real build version strings, pause/seek transitions, and error codes. |
| `U-19`..`U-22`, `U-26`, `U-27`, `U-38`, `U-58` (time, peak, free text, numeric flags) | **Provisional unit coverage** (`src/protocol/tests/response.rs`): empty text and non-status `'R'` text preserved; status-shaped text flagged `AmbiguousResponse`; non-1 flags other than provisional `"0"` rejected; negative times rejected. | **Blocked on P07/P12** for idle sentinels, false flag representation, peak scale, and status/text collisions. |
| `U-23`..`U-25`, `U-53`, `U-54` (`GetSoundlist*`, `GetCategories`, `GetCategory`) | **Provisional XML parser & resource-limit coverage** (`src/protocol/tests/xml.rs`): bounded parsing, empty/singleton/nested/optional vs. empty fields, DTD/entity/duplicate rejection, and memory/deadline caps verified on synthetic fixtures. | **Blocked on P10** for live Soundpad 4.x XML attribute schemas, icon shapes, and `GetCategory` wrapper confirmation. |
| `I-01`..`I-58` real-Soundpad integration | **Pending** (not executed in M2; no Windows transport implemented). | Requires M3–M8 Windows harness and licensed/trial Soundpad instances. |
