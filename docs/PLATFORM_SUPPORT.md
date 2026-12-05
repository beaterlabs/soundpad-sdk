# Platform support

| Platform | Initial target and evidence |
| --- | --- |
| Windows 11 x64 | Native IPC and real-Soundpad compatibility matrix for the current Steam paid, standalone paid, and standalone trial builds. This is the proposed stable-release baseline. |
| Windows ARM64 | Candidate for native verification. Compile when a runner/toolchain is available. Claim runtime support only after a qualified Soundpad run. |
| Windows 10 and older Windows releases | Record any opportunistic evidence. Release support requires a maintained CI/lab target and qualified results. |
| Recent macOS and Linux | Models, codec, portable client surface, and tests compile on native CI runners. Native connect and discovery return `UnsupportedPlatform` without a runtime or OS access. |

Use Cargo target-specific dependencies with Windows modules behind `cfg(windows)`. Keep SDK-facing configuration, models, and errors portable. The OS table proposes SDK support. Vendor installation support and SDK verification have different evidence. [Rust conditional compilation](https://doc.rust-lang.org/reference/conditional-compilation.html) · [Cargo target dependencies](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html) · [Leppsoft installer guidance](https://www.leppsoft.com/soundpad/en/help/manual/install/)

The M1 crate currently forbids unsafe code at its root. Before relaxing this policy, identify the smallest private `cfg(windows)` FFI boundary, make every unsafe operation's safety contract explicit, preserve the prohibition for portable code, and require independent review and native resource-lifetime tests. Backend selection remains governed by the approved [framing ADR](adr/0002-response-framing.md).

## Distribution, edition, and capability

Record standalone and Steam as distribution evidence. Confirm trial or paid status with `IsTrial()` when the RC version supports it and compare the observed build with product metadata. Paid entitlement belongs to the installed distribution. A missing pipe is an availability observation, and an absent capability query response is unknown. Keep version and capability snapshots bound to the current connection generation. Record optional historical tests in a separate evidence row. [Leppsoft Steam and standalone FAQ](https://www.leppsoft.com/soundpad/en/help/faq/steam-and-standalone) · [Protocol P12](PROTOCOL.md#open-questions-and-probes)

## Installation discovery and paths

- M6 discovery returns zero or more installation candidates with source, path, distribution evidence and validation status. Begin with the observed Soundpad file association and a caller-supplied absolute path. Inspect per-user and machine registrations and the supported registry views where relevant. Treat Steam metadata and alternative roots as additional sources only after P14 verifies their format. Preserve competing candidates and their provenance.
- Use read-only Windows registry and filesystem APIs. Parse registration command lines as data and extract candidate paths with a tested parser. Check absolute location, expected executable basename and file metadata. Report stale, conflicting, and access-limited entries. A valid candidate path is evidence for discovery, with no implication about a running instance or an authenticated pipe.
- The initial command path policy accepts explicit absolute drive-letter syntax verified by P05/P14. Reject relative, UNC, device and unverified extended-prefix paths, DOS device components, alternate stream syntax, unsupported quoted characters, embedded NUL and invalid Unicode. Preserve ordinary backslashes and convert without loss to the verified wire encoding. This lexical check cannot determine whether a drive maps to a remote share or a path traverses a reparse point. The caller is responsible for the location and trust of the supplied filename. [Windows path rules](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file) · [GetDriveTypeW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getdrivetypew)
- Registry and local filesystem checks can change after inspection. Keep this API advisory and report discovery errors without hiding a usable candidate. Avoid privileged execution and redact candidate paths in diagnostic output.

See the [upstream audit](UPSTREAM_AUDIT.md) for observed association, Steam URI, and process helpers. The SDK plan covers discovery and capability reporting. [Windows pipe security](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)
