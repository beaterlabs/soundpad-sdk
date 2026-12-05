# Changelog

## Unreleased

- Establish the unpublished `soundpad-sdk` 0.1.0 library package under the MIT license.
- Pin Rust 1.100.1 for development and declare Rust 1.88.0 as the minimum supported release.
- Configure native CI for Windows, macOS, and Linux plus locked dependency checks with cargo-deny 0.22.3.
- Implement the crate-private (`pub(crate)`) M2 portable protocol layer: typed commands and descriptors for all 58 wire forms (`53` unique names), validated models, non-allocating preflight checks, bounded command serialization, command-specific response parsing, bounded `quick-xml` (`0.42.0`) parsing with aggregate memory and cooperative deadline checks, redacted errors, and unit/property (`proptest` `1.12.0`) suites.
