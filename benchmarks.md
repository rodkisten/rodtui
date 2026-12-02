# RodLang benchmarks

Source commit: `909dcd8098bbc449dabece1d539bb2af5428f7e0`
Run: https://github.com/rodkisten/rodtui/actions/runs/46878138699

Wall time includes process startup and I/O. Outputs validated as JSON. Median of seven samples.

| Function | Engine | Samples | Median (ms) |
|---|---|---:|---:|
| abs | jaq | 7 | 3.440 |
| abs | jq | 7 | 2.767 |
| abs | rod | 7 | 1.329 |
| default | jaq | 7 | 3.436 |
| default | jq | 7 | 2.743 |
| default | rod | 7 | 1.347 |
| ends_with | jaq | 7 | 3.993 |
| ends_with | jq | 7 | 3.008 |
| ends_with | rod | 7 | 1.768 |
| get | jaq | 7 | 3.462 |
| get | jq | 7 | 2.707 |
| get | rod | 7 | 1.337 |
| has | jaq | 7 | 3.605 |
| has | jq | 7 | 2.768 |
| has | rod | 7 | 1.417 |
| keys | jaq | 7 | 8.146 |
| keys | jq | 7 | 10.190 |
| keys | rod | 7 | 7.880 |
| starts_with | jaq | 7 | 3.571 |
| starts_with | jq | 7 | 2.964 |
| starts_with | rod | 7 | 1.367 |
| values | jaq | 7 | 23.272 |
| values | jq | 7 | 19.187 |
| values | rod | 7 | 7.432 |
