# Security policy

## M7 synthetic harness boundaries

Synthetic peer tests use unique local pipe names and existing private native APIs. Fixtures cover unsolicited, fragmented, invalid, oversized, or withheld frames and faults around submission. Timeouts supervise direct test children independently of Tokio. Their structured traces contain numeric phases, typed result codes and counts. They discard command payloads, response bytes, paths and panic text. Timeout containment and native retirement are separate checks. Registry fixture inputs are synthetic, and the four production association sources remain unqualified. These tests preserve the documented SQOS policy and the endpoint trust limitations below.

## Reporting

Report SDK vulnerabilities privately to the maintainer. If available on the hosted repository, use GitHub Private Vulnerability Reporting. Verify and document an active private reporting route before public release. Include the affected revision, OS, Soundpad version and edition, impact, and a minimal sanitized demonstration. Report Soundpad product issues through Leppsoft's support channel. [Leppsoft contact](https://www.leppsoft.com/soundpad/en/contact/)

## Trust and limits

- Open the documented local pipe with the required access and explicit `SECURITY_SQOS_PRESENT`. Qualify `SECURITY_ANONYMOUS` if compatible and cap impersonation at `SECURITY_IDENTIFICATION`. Treat peer data as untrusted. A local pipe name and a plausible version reply do not authenticate its server. [CreateFileW security QoS](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew) · [Named-pipe impersonation](https://learn.microsoft.com/en-us/windows/win32/ipc/impersonating-a-named-pipe-client)
- Encode typed commands centrally. Reject NUL, controls, and unverified quoting forms. Use checked numeric conversions and validate request byte lengths before admission. Follow the [local-path policy](docs/PLATFORM_SUPPORT.md#installation-discovery-and-paths).
- Keep audio insertion paths ASCII by default. [One peer listed a different file](docs/M8_LIVE.md#wrong-file-insertion) after acknowledging a UTF-8 request. Verify the listed identity before relying on an edit. The explicit UTF-8 exception requires independent verification of every possible peer, including replacements. It provides no filesystem containment or endpoint authentication.
- Enforce request and response byte limits, queue capacity (`32` queued/reserved slots plus `1` active exchange default, max `256`), deadlines, and XML depth, node, attribute, and field limits. Forbid DTDs and external entities. Parse complete frames and enforce the verified encoding policy.
- Redact paths, titles, searches, category names, icons, raw commands and responses, pipe paths, localized OS strings, and account details in public `Error` and `Client` `Debug`/`Display` and ensure `Error::source()` returns `None`. Use command identifiers, lengths, timings, sanitized status codes, and safe error metadata. Keep raw captures local, access-controlled, and out of Git. [Error handling](docs/ERROR_HANDLING.md)
- Structured results and their borrowed views redact private fields in `Debug`. Public accessors and successful text queries intentionally hand response data to callers. Treat that data as private and untrusted when logging or presenting it. [Structured results](docs/PUBLIC_API.md#structured-results)
- Treat installation records as untrusted candidate data. Use read-only discovery with no shell invocation, automatic launch, or elevation. Review FFI pointer lifetimes, handle ownership, and completion after cancellation. [Platform support](docs/PLATFORM_SUPPORT.md) · [Framing ADR](docs/adr/0002-response-framing.md)
- Review RustSec advisories and the resolved dependency graph at dependency changes and release. Record findings and remediation in the release evidence. [RustSec](https://rustsec.org/)

Preserve Soundpad's edition restrictions. Use licensed instances for paid behavior and standard trial flows for trial behavior.

## M6 discovery and capability evidence

Treat association data and path metadata as untrusted. Production registry slots remain disabled and report `SourceUnqualified`. Discovery never invokes a shell, expands executable strings, or traverses descendants of an observed reparse point. Paths, drive mappings, permissions and attributes can race with observations. The SDK performs no containment, signature, identity or entitlement check. Path and version accessors can reveal private information. Default SDK diagnostics emit no raw registry, path or server payloads.

Capability evidence applies to one established pipe. A successful exchange establishes observed local reachability. Dispatch denies documented prerequisites only with consistent relevant evidence. The read-only native discovery boundary stays outside the pipe engine. [ADR 0003](docs/adr/0003-unsafe-win32-boundary.md)
