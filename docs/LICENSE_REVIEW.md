# License and publication review

The intended SDK license is MIT. The design and future implementation are independently authored using the vendor's documented protocol. Use evidence links and paraphrases when documenting behavior.

## Upstream obligations

| Material | Evidence and action |
| --- | --- |
| Leppsoft Java reference and launcher | The RC page links an MIT license with the notice © 2017 Leppsoft. If any upstream material is incorporated as a copy or substantial portion, carry its copyright and permission notice. [RC distribution](https://www.leppsoft.com/soundpad/en/rc/) · [Java sample license](https://www.leppsoft.com/soundpad/files/rc/License.txt) |
| soundpad.js | MIT. The pinned license has a 2023 copyright line without an author field. Preserve its exact notice if copying portions that require it. Attribute the repository in audit references. [Pinned license](https://github.com/Seblor/soundpad.js/blob/613cb933397e5a1d1d5f161f8358638fa3ccf1dc/LICENSE.md) |
| Existing Rust client | MIT with copyright © 2022 Bent Hillerkus in the audited tree. Record it in the source register. Carry the license and notice if reusing substantial portions. [Pinned license](https://github.com/benthillerkus/soundpad-rs/blob/08e7e90c18cee95f76da38daf0db52e899f5a2ef/LICENSE) |
| Soundpad product and assets | Soundpad remains a separately licensed product. A published SDK must leave installation, entitlement and activation to legitimate Soundpad flows. Avoid redistributing installers, binaries, sounds and assets without permission. Use generated test fixtures. [Product license](https://www.leppsoft.com/soundpad/en/legal/license/) · [Distribution FAQ](https://www.leppsoft.com/soundpad/en/help/faq/steam-and-standalone) |

MIT permits commercial use of covered material under its terms, with the required notices. The consumer application may have different licensing for its own code. Dependency review must cover the actual resolved versions, feature sets and notices of normal, build and shipped components, including alternate Apache-2.0 obligations if that license is selected. Record the selected license branch and required attribution from the package artifacts before release. [OSI MIT text](https://opensource.org/license/mit) · [Dependency candidates](DEPENDENCIES.md)

## Package name evidence

On 2026-12-05 the official crates.io index GitHub API returned 404 for the tracked-name paths `so/un/soundpad-sdk`, `so/un/soundpad_sdk`, `so/un/soundpad-rs`, `so/un/soundpad_rs` and `so/un/soundpad`. The same query returned data for the positive control `so/un/soundpad-remote-client`. This establishes absence from the inspected index paths, with no reservation or guarantee of registry acceptance. The existing Rust repository already uses `soundpad-rs` as a project name. Prefer `soundpad-sdk` as a provisional package name and recheck the sparse index, registry behavior, and naming permissions before a release. [Registry index](https://github.com/rust-lang/crates.io-index) · [Published positive control](https://docs.rs/crate/soundpad-remote-client/0.2.0)

## Publication checklist

M1 adds the SDK MIT license with a maintainer-confirmed holder, Rust edition and MSRV, and crate metadata. Keep publishing disabled during development. Before publication the maintainer verifies credentials or approved trusted publishing, registry ownership, package/license metadata, source repository and readme links, compatibility and API documentation, and the exact archive inventory. Confirm the name and authorized publication in M10. Use package listing and a dry run during preparation. Treat credentials as secrets and retain a clean release record. [Cargo publishing](https://doc.rust-lang.org/cargo/reference/publishing.html) · [Cargo manifest](https://doc.rust-lang.org/cargo/reference/manifest.html)

## M1 confirmation

The maintainer confirmed `Copyright (c) 2026 Beater` for the project's [MIT license](../LICENSE). The unpublished package is `soundpad-sdk` 0.1.0 with `publish = false`. The M1 name recheck on 2026-12-05 found 404 responses for the dash and underscore spellings in the official index mirror and confirmed that the existing `soundpad-remote-client` record was accessible. Direct sparse-index access through the web tool was inconclusive. This evidence establishes absence from the inspected index paths. Availability and reservation remain separate. [Official index mirror](https://github.com/rust-lang/crates.io-index)
