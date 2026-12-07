# Corrected Windows fixture qualification

The independent source review confirmed that the new hook runs only in test builds and sends to a bounded channel without blocking the native owner. The fixture waits for Windows to report a pending read before triggering shutdown or dropping the runtime. The fake peer still verifies the exact wire request separately. The control case forces peer receipt before read submission and proves that a valid read cancellation can finish without either pending or drain notification.

| Locked offline gate | Rust 1.100.1 | Rust 1.88.0 |
| --- | ---: | ---: |
| `m7_prolonged` filter | 4 passed | 4 passed |
| T28 pre-submit and commit boundary | Passed | Passed |
| Exact corrected cleanup test with early and late phase markers | 24 of 24 | 24 of 24 |
| Lifecycle filter | 55 passed, 1 ignored | 55 passed, 1 ignored |
| Transport filter | 46 passed, 3 ignored | 46 passed, 3 ignored |
| All targets and features | 248 library and 8 integration passed | 248 library and 8 integration passed |
| Doctests | 3 passed | 3 passed |
| Interlocked campaign authorization and supervisor suite | 19 passed | 19 passed |

Metadata, check, Clippy with warnings denied, Rustdoc, and offline package verification also passed on both compilers. The package inventory remains at 77 entries. Pinned formatting passed.

The first local Python invocation on each toolchain rejected its artifacts before issuing any test grants. The validation runner had built an interlocked binary and then rebuilt the ordinary test executable into the same target path. Running the marker test by itself confirmed the ordinary image had replaced the interlocked image. Both suite runs passed after building into separate target directories. No case contacted Soundpad.

The original hosted failure remains retained separately. Historical L48, L49, and `t17` attribution, macOS qualification, and existing release gates remain open.
