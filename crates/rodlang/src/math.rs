//! Numeric helpers and statistics for RodLang.
//!
//! Scalar operations keep integer identity when the mathematical result is an
//! integer operation. Statistical functions return floats because interpolation
//! and population moments are inherently continuous.

use crate::eval::{EvalError, Value};
use std::cmp::Ordering;

const MAX_RANGE_ITEMS: usize = 1_000_000;

pub fn scalar(name: &str) -> bool {
    matches!(
        name,
        "round"
            | "floor"
            | "ceil"
            | "trunc"
            | "sqrt"
            | "pow"
            | "log"
            | "clamp"
            | "range"
    )
}

pub fn collection(name: &str) -> bool {
    matches!(
        name,
        "min" | "max" | "median" | "variance" | "stddev" | "percentile"
    )
}

fn as_f64(value: &Value) -> Result<f64, EvalError> {
    match value {
        Value::Int(value) => Ok(*value as f64),
        Value::Float(value) if value.is_finite() => Ok(*value),
        _ => Err(EvalError::InvalidOperands),
    }
}

fn finite(value: f64) -> Result<Value, EvalError> {
    if value.is_finite() {
        Ok(Value::Float(value))
    } else {
        Err(EvalError::Overflow)
    }
}

fn float_to_int(value: f64) -> Result<Value, EvalError> {
    // 2^63 is exactly representable and is the first f64 value above i64::MAX.
    const I64_MAX_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;
    if !value.is_finite()
        || value < i64::MIN as f64
        || value >= I64_MAX_EXCLUSIVE
    {
        return Err(EvalError::Overflow);
    }
    Ok(Value::Int(value as i64))
}

fn cmp_int_float(integer: i64, float: f64) -> Ordering {
    const I64_MAX_EXCLUSIVE: f64 = 9_223_372_036_854_775_808.0;

    if float < i64::MIN as f64 {
        return Ordering::Greater;
    }
    if float >= I64_MAX_EXCLUSIVE {
        return Ordering::Less;
    }

    let integral = float.trunc() as i64;
    match integer.cmp(&integral) {
        Ordering::Equal if float.fract() > 0.0 => Ordering::Less,
        Ordering::Equal if float.fract() < 0.0 => Ordering::Greater,
        ordering => ordering,
    }
}

fn cmp_numeric(left: &Value, right: &Value) -> Result<Ordering, EvalError> {
    match (left, right) {
        (Value::Int(left), Value::Int(right)) => Ok(left.cmp(right)),
        (Value::Float(left), Value::Float(right)) if left.is_finite() && right.is_finite() => {
            left.partial_cmp(right).ok_or(EvalError::InvalidOperands)
        }
        (Value::Int(left), Value::Float(right)) if right.is_finite() => {
            Ok(cmp_int_float(*left, *right))
        }
        (Value::Float(left), Value::Int(right)) if left.is_finite() => {
            Ok(cmp_int_float(*right, *left).reverse())
        }
        _ => Err(EvalError::InvalidOperands),
    }
}

pub fn scalar_call(name: &str, args: &[Value]) -> Result<Value, EvalError> {
    use Value::*;

    match (name, args) {
        ("round", [Int(value)])
        | ("floor", [Int(value)])
        | ("ceil", [Int(value)])
        | ("trunc", [Int(value)]) => Ok(Int(*value)),

        ("round", [Float(value)]) => float_to_int(value.round()),
        ("floor", [Float(value)]) => float_to_int(value.floor()),
        ("ceil", [Float(value)]) => float_to_int(value.ceil()),
        ("trunc", [Float(value)]) => float_to_int(value.trunc()),

        ("sqrt", [value]) => {
            let value = as_f64(value)?;
            if value < 0.0 {
                return Err(EvalError::InvalidCall("sqrt: input must be non-negative".into()));
            }
            finite(value.sqrt())
        }
        ("pow", [base, exponent]) => {
            let base = as_f64(base)?;
            let exponent = as_f64(exponent)?;
            let result = base.powf(exponent);
            if result.is_nan() {
                return Err(EvalError::InvalidOperands);
            }
            finite(result)
        }
        ("log", [value, base]) => {
            let value = as_f64(value)?;
            let base = as_f64(base)?;
            if value <= 0.0 || base <= 0.0 || base == 1.0 {
                return Err(EvalError::InvalidCall("log: input and base must be positive, and base must not equal 1".into()));
            }
            finite(value.log(base))
        }
        ("clamp", [value, minimum, maximum]) => {
            if cmp_numeric(minimum, maximum)? == Ordering::Greater {
                return Err(EvalError::InvalidCall(
                    "clamp: minimum must be <= maximum".into(),
                ));
            }
            if cmp_numeric(value, minimum)? == Ordering::Less {
                Ok(minimum.clone())
            } else if cmp_numeric(value, maximum)? == Ordering::Greater {
                Ok(maximum.clone())
            } else {
                Ok(value.clone())
            }
        }
        ("range", [Int(start), Int(end), Int(step)]) => {
            if *step == 0 {
                return Err(EvalError::InvalidCall(
                    "range: step must not be zero".into(),
                ));
            }

            let ascending = *step > 0;
            let mut current = *start;
            let mut output = Vec::new();

            while if ascending { current < *end } else { current > *end } {
                if output.len() >= MAX_RANGE_ITEMS {
                    return Err(EvalError::Overflow);
                }
                output.push(Int(current));
                current = current.checked_add(*step).ok_or(EvalError::Overflow)?;
            }

            Ok(Array(output))
        }
        _ => Err(EvalError::InvalidCall(format!(
            "Invalid arguments for {name}"
        ))),
    }
}

fn numeric_values(items: &[Value]) -> Result<Vec<f64>, EvalError> {
    items.iter().map(as_f64).collect()
}

fn percentile_sorted(sorted: &[f64], percentile: f64) -> Result<Value, EvalError> {
    if sorted.is_empty() {
        return Ok(Value::Null);
    }
    if !(0.0..=100.0).contains(&percentile) || !percentile.is_finite() {
        return Err(EvalError::InvalidCall(
            "percentile: p must be between 0 and 100".into(),
        ));
    }

    let position = (sorted.len() - 1) as f64 * percentile / 100.0;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;

    let value = if lower == upper {
        sorted[lower]
    } else {
        let weight = position - lower as f64;
        sorted[lower] + (sorted[upper] - sorted[lower]) * weight
    };
    finite(value)
}

fn population_variance(items: &[Value]) -> Result<Value, EvalError> {
    if items.is_empty() {
        return Ok(Value::Null);
    }

    // Welford's online algorithm is stable and does not require a second copy.
    let mut count = 0.0;
    let mut mean = 0.0;
    let mut m2 = 0.0;

    for item in items {
        let value = as_f64(item)?;
        count += 1.0;
        let delta = value - mean;
        mean += delta / count;
        let delta2 = value - mean;
        m2 += delta * delta2;
    }

    finite(m2 / count)
}

pub fn collection_call(name: &str, args: Vec<Value>) -> Result<Value, EvalError> {
    let mut args = args.into_iter();
    let Some(Value::Array(items)) = args.next() else {
        return Err(EvalError::InvalidOperands);
    };

    match name {
        "min" | "max" => {
            let mut iter = items.into_iter();
            let Some(mut best) = iter.next() else {
                return Ok(Value::Null);
            };
            if !matches!(best, Value::Int(_) | Value::Float(_)) {
                return Err(EvalError::InvalidOperands);
            }

            for item in iter {
                let ordering = cmp_numeric(&item, &best)?;
                let replace = if name == "min" {
                    ordering == Ordering::Less
                } else {
                    ordering == Ordering::Greater
                };
                if replace {
                    best = item;
                }
            }
            Ok(best)
        }
        "median" => {
            if items.is_empty() {
                return Ok(Value::Null);
            }
            let mut values = numeric_values(&items)?;
            values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(Ordering::Equal));
            percentile_sorted(&values, 50.0)
        }
        "variance" => population_variance(&items),
        "stddev" => match population_variance(&items)? {
            Value::Null => Ok(Value::Null),
            Value::Float(value) => finite(value.sqrt()),
            _ => unreachable!("population variance returns null or float"),
        },
        "percentile" => {
            let Some(percentile) = args.next() else {
                return Err(EvalError::InvalidOperands);
            };
            if items.is_empty() {
                return Ok(Value::Null);
            }
            let percentile = as_f64(&percentile)?;
            let mut values = numeric_values(&items)?;
            values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(Ordering::Equal));
            percentile_sorted(&values, percentile)
        }
        _ => Err(EvalError::InvalidOperands),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_rounding_and_domains() {
        assert_eq!(scalar_call("round", &[Value::Float(2.6)]), Ok(Value::Int(3)));
        assert_eq!(scalar_call("floor", &[Value::Float(-2.1)]), Ok(Value::Int(-3)));
        assert_eq!(scalar_call("ceil", &[Value::Float(-2.9)]), Ok(Value::Int(-2)));
        assert_eq!(scalar_call("trunc", &[Value::Float(-2.9)]), Ok(Value::Int(-2)));
        assert_eq!(scalar_call("sqrt", &[Value::Int(81)]), Ok(Value::Float(9.0)));
        assert!(scalar_call("sqrt", &[Value::Int(-1)]).is_err());
        assert!(scalar_call("log", &[Value::Int(10), Value::Int(1)]).is_err());
    }

    #[test]
    fn power_clamp_and_range() {
        assert_eq!(
            scalar_call("pow", &[Value::Int(2), Value::Int(8)]),
            Ok(Value::Float(256.0))
        );
        assert_eq!(
            scalar_call(
                "clamp",
                &[Value::Float(12.5), Value::Int(0), Value::Int(10)]
            ),
            Ok(Value::Int(10))
        );
        assert_eq!(
            scalar_call(
                "range",
                &[Value::Int(1), Value::Int(8), Value::Int(2)]
            ),
            Ok(Value::Array(vec![
                Value::Int(1),
                Value::Int(3),
                Value::Int(5),
                Value::Int(7),
            ]))
        );
        assert_eq!(
            scalar_call(
                "range",
                &[Value::Int(5), Value::Int(-1), Value::Int(-2)]
            ),
            Ok(Value::Array(vec![
                Value::Int(5),
                Value::Int(3),
                Value::Int(1),
            ]))
        );
        assert!(scalar_call(
            "range",
            &[Value::Int(1), Value::Int(8), Value::Int(0)]
        )
        .is_err());
    }

    #[test]
    fn statistics_are_population_based() {
        let data = || {
            Value::Array(vec![
                Value::Int(1),
                Value::Int(2),
                Value::Int(3),
                Value::Int(4),
            ])
        };

        assert_eq!(
            collection_call("min", vec![data()]),
            Ok(Value::Int(1))
        );
        assert_eq!(
            collection_call("max", vec![data()]),
            Ok(Value::Int(4))
        );
        assert_eq!(
            collection_call("median", vec![data()]),
            Ok(Value::Float(2.5))
        );
        assert_eq!(
            collection_call("variance", vec![data()]),
            Ok(Value::Float(1.25))
        );
        assert_eq!(
            collection_call("stddev", vec![data()]),
            Ok(Value::Float(1.25_f64.sqrt()))
        );
        assert_eq!(
            collection_call(
                "percentile",
                vec![data(), Value::Int(25)]
            ),
            Ok(Value::Float(1.75))
        );
    }

    #[test]
    fn empty_statistics_are_null() {
        let empty = || Value::Array(vec![]);
        for name in ["min", "max", "median", "variance", "stddev"] {
            assert_eq!(collection_call(name, vec![empty()]), Ok(Value::Null));
        }
        assert_eq!(
            collection_call("percentile", vec![empty(), Value::Int(90)]),
            Ok(Value::Null)
        );
    }
}
