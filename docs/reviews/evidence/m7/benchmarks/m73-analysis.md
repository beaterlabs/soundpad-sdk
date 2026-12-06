# M7.3 matched release benchmarks, Rust 1.100.1

All 64 exact test invocations are represented. Each case has 16 independent executable invocations on each treatment side and 16 same-binary pairs split evenly across M6 and M7. Brackets in the absolute tables give min and max per-run percentiles. The sign interval uses the fourth and thirteenth ordered effects (97.9% nominal coverage under independent continuous pairs). Temporal dependence or uncontrolled host work limits that interpretation.

## native_ping

| Build | p50 µs | p95 µs | p99 µs | Operations/sec |
|---|---:|---:|---:|---:|
| M6 | 31.600 [29.400, 35.600] | 46.250 [40.800, 59.300] | 71.550 [52.200, 114.200] | 29381.467 [25494.140, 32036.496] |
| M7 | 31.100 [29.300, 38.100] | 46.350 [38.500, 62.800] | 71.000 [53.800, 142.800] | 29399.020 [23946.934, 32270.660] |

Median-run p95 change +0.2%. Median paired p95 change -1.8% (-19.1% to +28.4%). Sign interval -6.4% to +14.0%.

| Paired metric | Treatment median (range) | Same-binary control median (range) |
|---|---:|---:|
| p50 | -1.8% (-10.7% to +29.2%) | +0.0% (-12.2% to +9.3%) |
| p95 | -1.8% (-19.1% to +28.4%) | -0.9% (-13.0% to +21.4%) |
| p99 | +2.9% (-38.7% to +81.6%) | +1.2% (-45.7% to +40.7%) |
| Operations/sec | +2.4% (-22.0% to +12.8%) | +0.2% (-9.5% to +14.0%) |

| Stratum | Paired p95 median (range) |
|---|---:|
| M6-then-M7 | +0.7% (-19.1% to +28.4%) |
| M7-then-M6 | -2.7% (-11.5% to +19.7%) |
| M6 same binary | -2.9% (-12.8% to +21.4%) |
| M7 same binary | +0.5% (-13.0% to +15.9%) |

Same-binary pooled control sign interval -12.3% to +7.0%. **Measurement variability for the prior threshold crossing.**

## parse_xml

| Build | p50 µs | p95 µs | p99 µs | Operations/sec |
|---|---:|---:|---:|---:|
| M6 | 57.650 [55.400, 64.400] | 100.950 [79.900, 131.500] | 135.600 [109.500, 211.100] | 15543.315 [12429.756, 16672.030] |
| M7 | 59.450 [58.200, 89.100] | 104.950 [81.600, 134.400] | 142.250 [115.100, 191.000] | 14686.971 [11575.012, 15760.963] |

Median-run p95 change +4.0%. Median paired p95 change +7.6% (-18.7% to +37.4%). Sign interval -15.4% to +27.9%.

| Paired metric | Treatment median (range) | Same-binary control median (range) |
|---|---:|---:|
| p50 | +4.2% (-6.8% to +45.4%) | +0.5% (-8.6% to +5.2%) |
| p95 | +7.6% (-18.7% to +37.4%) | -3.9% (-38.1% to +31.4%) |
| p99 | +9.1% (-36.8% to +51.5%) | -4.2% (-57.7% to +53.9%) |
| Operations/sec | -3.1% (-25.7% to +17.8%) | +1.2% (-8.2% to +19.7%) |

| Stratum | Paired p95 median (range) |
|---|---:|
| M6-then-M7 | +10.4% (-18.7% to +36.1%) |
| M7-then-M6 | +2.8% (-18.6% to +37.4%) |
| M6 same binary | -2.6% (-29.8% to +6.9%) |
| M7 same binary | -6.4% (-38.1% to +31.4%) |

Same-binary pooled control sign interval -9.8% to +3.8%. **Inconclusive evidence.**
