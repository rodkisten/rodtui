# RodLang benchmarks

Source commit: `395a55b4323042d586e496c7bb66f1ebd4064a15`
Run: https://github.com/rodkisten/rodtui/actions/runs/46878819398

Wall time includes process startup and I/O. Outputs validated as JSON. Median of seven samples.

| Function | Engine | Samples | Median (ms) |
|---|---|---:|---:|
| abs | jaq | 7 | 3.064 |
| abs | jq | 7 | 2.205 |
| abs | rod | 7 | 1.051 |
| default | jaq | 7 | 3.034 |
| default | jq | 7 | 2.164 |
| default | rod | 7 | 1.041 |
| del | jaq | 7 | 2.356 |
| del | jq | 7 | 2.274 |
| del | rod | 7 | 1.098 |
| ends_with | jaq | 7 | 3.086 |
| ends_with | jq | 7 | 2.404 |
| ends_with | rod | 7 | 1.186 |
| entries | jaq | 7 | 2.629 |
| entries | jq | 7 | 2.319 |
| entries | rod | 7 | 1.103 |
| from_entries | jaq | 7 | 3.074 |
| from_entries | jq | 7 | 2.285 |
| from_entries | rod | 7 | 1.031 |
| get | jaq | 7 | 2.322 |
| get | jq | 7 | 2.135 |
| get | rod | 7 | 1.058 |
| has | jaq | 7 | 3.125 |
| has | jq | 7 | 2.203 |
| has | rod | 7 | 1.212 |
| keys | jaq | 7 | 6.684 |
| keys | jq | 7 | 8.032 |
| keys | rod | 7 | 6.057 |
| merge | jaq | 7 | 3.167 |
| merge | jq | 7 | 2.204 |
| merge | rod | 7 | 1.158 |
| omit | jaq | 7 | 2.971 |
| omit | jq | 7 | 2.120 |
| omit | rod | 7 | 1.135 |
| pick | jaq | 7 | 2.009 |
| pick | jq | 7 | 2.164 |
| pick | rod | 7 | 1.087 |
| set | jaq | 7 | 3.066 |
| set | jq | 7 | 2.195 |
| set | rod | 7 | 1.118 |
| starts_with | jaq | 7 | 3.054 |
| starts_with | jq | 7 | 2.358 |
| starts_with | rod | 7 | 1.162 |
| values | jaq | 7 | 17.312 |
| values | jq | 7 | 15.577 |
| values | rod | 7 | 5.362 |
