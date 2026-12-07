# Steam paid restored fixture observations

The read-only scope ran on Steam paid build 25351065, product 4.0.35, RC 1.1.2 and SDK revision `0e01bc0beded8a2b31eb31a5291e98e9c4cd1a57`. Of 26 slots, 18 passed, one prerequisite was blocked and seven dependent slots were quarantined. One extra recovery audit passed. All 20 actual children settled. The original I-26, I-31, I-39 and I-40 failure evidence remains intact. [Plan](approved.json) · [Summary](summary.json) · [128-subcase register](catalog-disposition.json)

Both toolchains reported the same observations:

- I-26 returned a valid eight-byte title containing the fixed product marker and no `m8-fixture` marker. The renamed-fixture case remains open.
- I-21 and I-22 decoded zero position and peak readings. These are read-only observations with capture state unspecified.
- I-53 returned a one-node category tree for all four flag combinations. No projection returned sound entries. The two projections requesting icons each exposed one icon field. Nested categories, populated sound collections and large responses remain open.
- I-54 found no category with a generated-sound entry. The recovery audit passed, the remaining populated-category variants were quarantined, and unrelated work continued. [Blocked receipt](first-failure.json) · [Recovery audit](audit-09.json)

The ordered three-clip baseline, stopped playback, unmuted state and volume 100 passed the opening and closing audits on both toolchains. The media manifest and hashes matched afterwards. A 1,200-clip fixture was generated and verified in scratch for future large-response work. [Fixture preparation](fixture-preparation.json)

Both toolchains passed locked offline Clippy, 249 library tests, nine integration tests, three doctests and 33 Python launcher checks. Independent review verified the authorization scope, foreign-path rejection and the quarantine/recovery rules before live execution. The bundle contains sanitized receipts and counts. [Checksums](SHA256SUMS)
