# M7.3 matched performance protocol

This protocol is fixed before collecting M7.3 measurements. It covers native fake-pipe ping and the 200-row structured XML parse at Rust 1.100.1 on Windows x86-64. The existing M7.2 benchmark source, private mock, fake-server helpers and test entry point are retained in the two detached comparison worktrees. The two cases use the original 32 warm-up calls or parses and 1,000 timed observations per executable invocation. The full fixed harness runs each time to retain case ordering and warm-up context. Other cases are recorded as secondary observations. Optimized test binaries are prebuilt with the same compiler, flags, locked graph and profile in separate target directories.

## Budget and assignment

Run 16 four-invocation blocks with one M6/M7 treatment pair and one same-binary control pair in each. This is 64 exact test executions, 16 paired effects and 16 paired controls per case. In each successive set of four blocks, run:

| Block pattern | First pair | Second pair |
|---|---|---|
| 1 | M6 then M7 | M6 then M6, labeled in treatment order |
| 2 | M6 then M6, labels reversed | M7 then M6 |
| 3 | M7 then M6 | M7 then M7, labels reversed |
| 4 | M7 then M7, labeled in treatment order | M6 then M7 |

This balances both treatment orders, controls by binary, and the placement of the control pair. Run one executable at a time, on the same physical Windows machine, with the same fixture path and fixed inherited CPU affinity of four available logical processors. Use normal priority and a 250 ms quiet interval before each invocation. Record host, compiler, affinity and binary hashes. Verify no build-tool processes are active before starting and check each child reports the expected affinity. Use bounded independent process waits. Stop the campaign for a failed, missing or timed-out invocation, retain every completed sample and the failed log, and classify the incomplete comparison as inconclusive. There are no replacements or additional rounds in this protocol.

## Decision rules

Use each run's nearest-rank p50, p95 and p99 as printed by the shared harness. Calculate the percentage change in p95 within each pair as candidate divided by baseline minus one. Give both the median of paired changes and the difference in median run p95s, each order separately, all paired observations, and absolute median and run range for each percentile. Summarize controls for the M6 and M7 binaries separately and combined. For 16 pairs use the fourth and thirteenth sorted changes as a conservative 97.9% sign-based interval for the median under independent, continuous paired effects. Report adjacent host drift or interval caveats. Controls are not pooled into the treatment estimate.

The greater-than-15% p95 review gate stays in force. Classify a confirmed regression at the gate only if the treatment interval lies above +15%, the median-run comparison and both treatment-order medians exceed +15%, and the controls do not show a comparable systematic positive shift. Classify the prior threshold crossing as measurement variability when the treatment interval lies within the -15% to +15% review band, aggregate and both order medians are under the threshold, and the central control interval overlaps the central treatment interval. Otherwise classify the case as inconclusive. Distinguish absent support for a threshold crossing from evidence of identical latency. Prior series remain a separate body of evidence and retain all reported flags. No criterion changes after viewing the new data.
