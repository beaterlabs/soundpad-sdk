# Platform support

| Platform | Initial target and evidence |
| --- | --- |
| Windows 11 x64 | Native IPC and real-Soundpad compatibility matrix for the current Steam paid, standalone paid, and standalone trial builds. This is the proposed stable-release baseline. |
| Windows ARM64 | Candidate for native verification. Compile when a runner/toolchain is available. Claim runtime support only after a qualified Soundpad run. |
| Windows 10 and older Windows releases | Record any opportunistic evidence. Release support requires a maintained CI/lab target and qualified results. |
| Recent macOS and Linux | Models, codec, portable client surface, and tests compile on native CI runners. Native connect and discovery return `UnsupportedPlatform` without a runtime or OS access. |

Use Cargo target-specific dependencies with Windows modules behind `cfg(windows)`. Keep SDK-facing configuration, models, and errors portable. The OS table proposes SDK support. Vendor installation support and SDK verification have different evidence. [Rust conditional compilation](https://doc.rust-lang.org/reference/conditional-compilation.html) · [Cargo target dependencies](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html) · [Leppsoft installer guidance](https://www.leppsoft.com/soundpad/en/help/manual/install/)

M1 forbade unsafe code at the crate root. M3 established the narrow named-pipe boundary and M6 adds a separate discovery boundary. Portable components retain their unsafe-code restrictions. [ADR 0003](adr/0003-unsafe-win32-boundary.md)

## Distribution, edition, and capability

Record standalone and Steam as independently supplied distribution evidence. Product version, RC version and a successful trial reply are session observations. A successful false trial result reports non-trial status. Process and endpoint status are independent. [Vendor distribution FAQ](https://www.leppsoft.com/soundpad/en/help/faq/steam-and-standalone) · [P12](PROTOCOL.md#open-questions-and-probes)


## Installation discovery and paths

Installation discovery accepts its own platform paths. The [ASCII default for audio insertion](PROTOCOL.md#p03-file-insertion-policy) concerns only paths sent to Soundpad. It does not restrict discovery or the decoding of filenames in structured replies.

The Windows scan reports explicit inputs in caller order, then four logical association observations. This order expresses no preference. Deduplicate only exact decoded path spellings and retain every observation. Different declared distributions on a single spelling conflict. Different association spellings remain distinct, including stale observations. A missing registration means its key or value was absent. An observed path with missing metadata is stale. Access-limited observations are distinct.

| Slot | Logical scope and unnamed value | Evidence and status |
| --- | --- | --- |
| Explicit | Literal absolute caller path and optional distribution | Implemented for staged engineering. Windows drive and file attributes establish advisory validation. |
| HKCU 32 | `Software\Classes\Soundpad\shell\open\command` in the ordinary process-user hive, `KEY_WOW64_32KEY` | **Disabled.** Fixture-backed parsing and provenance. P14 must establish the slot. |
| HKCU 64 | Same key in HKCU, `KEY_WOW64_64KEY` | **Disabled.** P14 must compare logical views and any per-user override. |
| HKLM 32 | Same key in HKLM, `KEY_WOW64_32KEY` | **Disabled.** P14 must establish presence, missing/stale behavior and the writer profile. |
| HKLM 64 | Same key in HKLM, `KEY_WOW64_64KEY` | **Disabled.** P14 must establish view and side-by-side behavior. |

The pinned helper reads the merged HKCR association and shows a quoted executable followed by association arguments. Windows can share the Classes key across both selectors. The view records the requested selector, including aliasing. Steam metadata, inferred roots, impersonated or cross-user scans, and process enumeration remain deferred. [Pinned helper](https://github.com/Seblor/soundpad.js/blob/613cb933397e5a1d1d5f161f8358638fa3ccf1dc/src/functions.ts#L7-L20) · [Microsoft registry sharing](https://learn.microsoft.com/en-us/windows/win32/winprog64/shared-registry-keys)

Accept bounded, properly terminated UTF-16 REG_SZ values. An unquoted executable must itself be the first whitespace-delimited token. Discard balanced suffixes, including association placeholders. Expansion types, bad quoting or UTF-16, embedded NULs, and oversized values get typed outcomes. Paths require an absolute drive and the Soundpad.exe basename. UNC, device and extended prefixes, dot segments, alternate streams and device aliases are rejected. Windows checks the drive mapping and attributes sequentially, stopping at an observed reparse point. Mapped, substituted and unsupported drives remain ambiguous. Independent observations can race with changes. Validation provides no containment, executable identity, authentication or future safety assurance. [Registry strings](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regqueryvalueexw) · [DOS mappings](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-querydosdevicew) · [File attributes](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfileattributesw)

Per scan, allow eight explicit paths plus four association rows, twelve observations and candidates, 4,096 bytes per registration, 259 UTF-16 units and 32 components per path, 66 exact comparisons, 64 KiB charged heap capacity and 16 KiB fixed scratch. Cap retained path bytes at 9,324. A fully enabled scan can submit up to 840 native calls including cleanup and error retrieval. The current production scan submits zero registry calls. The caller owns synchronous blocking work. OS calls have no SDK wall-clock bound or cancellation.
