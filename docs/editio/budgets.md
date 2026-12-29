# Editio performance budgets · frozen before implementation

Windows x64, Node 22.24.0, Chromium 161.0.8219.4, 1366×768. Use tests/benchmark.py with production dist on loopback. Record every sample. Compare medians of five fresh contexts then warm navigation and twelve key presses to two animation frames. Heap is collected after GC, initially then after six groups of 50 key presses over at least a minute. Longer soak testing is separate. Measure browser navigation, not OS boot. v0.4.2 opens Editor immediately. It lacks a schedule, edition index, split edition editor, full text search and offline storage, so those baselines are not applicable.

| Metric                                        | v0.4.2 baseline |                                 v0.5.0 gate |
| --------------------------------------------- | --------------: | ------------------------------------------: |
| cold / warm ms                                |    138.8 / 66.6 |                                   230 / 125 |
| short / 100k character input ms               |    33.35 / 50.0 |                                     60 / 85 |
| final live JS heap, bytes                     |         4645584 | 9000000 and last 3 samples spread ≤ 2000000 |
| all dist files, gzip bytes                    |          140082 |                                      196115 |
| Windows x64 portable ZIP bytes                |        11523920 |                                    13828704 |
| offline shell bytes                           |             N/A |                                      700000 |
| new or first open / month / parallel input ms |             N/A |                             450 / 180 / 120 |
| 1000 / 10000 edition text search ms           |             N/A |                                 1500 / 5000 |

Budgets allow lazy routes, offline assets, revision control and a second editor. Investigate material increases even under these limits. Record failures without discarding outliers or tuning thresholds. Independent review is required for justified increases.
