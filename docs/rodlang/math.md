# Math Wonderland

RodLang exposes numeric and statistical helpers as ordinary typed functions. In a pipeline, the value on the left is the implicit first argument, so:

```text
2 |> pow(8)
```

is equivalent to the full call shape `pow(2, 8)`.

## Scalar math

| Function | Result | Notes |
| --- | --- | --- |
| `round()` | int | Nearest integer; half values round away from zero |
| `floor()` | int | Greatest integer less than or equal to input |
| `ceil()` | int | Smallest integer greater than or equal to input |
| `trunc()` | int | Drops the fractional part toward zero |
| `sqrt()` | float | Input must be >= 0 |
| `pow(exponent)` | float | Fractional exponents are supported when the result is real |
| `log(base)` | float | Value > 0, base > 0, base != 1 |
| `clamp(minimum, maximum)` | number | Preserves the chosen input/bound numeric type |
| `range(end, step)` | array<int> | Start is the pipeline input; end is exclusive |

`range` accepts positive or negative steps. A zero step is invalid. A single call is capped at 1,000,000 generated items.

Examples:

```sh
echo '2.6' | rod 'round()'
echo '81' | rod 'sqrt()'
echo '2' | rod 'pow(8)'
echo '1000' | rod 'log(10)'
echo '12.5' | rod 'clamp(0, 10)'
echo '1' | rod 'range(10, 2)'
```

The last expression returns:

```json
[1,3,5,7,9]
```

## Collection statistics

All collection functions below require numeric arrays. Mixed integers and floats are accepted.

| Function | Result | Empty array |
| --- | --- | --- |
| `min()` | original numeric value | `null` |
| `max()` | original numeric value | `null` |
| `median()` | float | `null` |
| `variance()` | float | `null` |
| `stddev()` | float | `null` |
| `percentile(p)` | float | `null` |

`variance()` is **population variance**, dividing by N rather than N-1. `stddev()` is the square root of that population variance.

`percentile(p)` accepts `p` from 0 through 100 inclusive. It sorts the numeric values and uses linear interpolation at position:

```text
(len - 1) * p / 100
```

Therefore:

```sh
echo '[1,2,3,4]' | rod 'median()'
# 2.5

echo '[1,2,3,4]' | rod 'variance()'
# 1.25

echo '[1,2,3,4]' | rod 'percentile(25)'
# 1.75
```

## Numeric precision

`min()`, `max()` and `clamp()` compare mixed integer/float values without first converting every integer to `f64`, avoiding accidental ordering changes around large 64-bit integers.

Statistical functions intentionally compute in `f64`, since interpolation, mean and moments produce continuous values. Extremely large integers above the exact `f64` integer range may therefore lose low-order precision inside statistical calculations.

Non-finite numeric results are rejected rather than emitted as invalid JSON.

## Limits and errors

- `sqrt` rejects negative inputs.
- `log` rejects non-positive values, non-positive bases and base 1.
- `clamp` rejects minimum > maximum.
- `range` rejects step 0 and more than 1,000,000 generated items.
- `percentile` rejects values outside 0–100.
- Numeric overflow/non-finite results use the normal RodLang diagnostics.

Run the complete example set with:

```sh
bash examples/rodlang/math-wonderland.sh
```
