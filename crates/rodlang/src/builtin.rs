//! Registro central das funções nativas da RodLang.
//!
//! Esta é a fonte de verdade para nomes, famílias, aridade e contratos
//! apresentados ao usuário. Runtime, type checker, diagnósticos e futuras
//! integrações de autocomplete consultam o mesmo catálogo.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Scalar,
    Collection,
    Keyed,
    Pipeline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Any,
    Int,
    Float,
    Number,
    String,
    Bool,
    Array,
    Object,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Int => "int",
            Self::Float => "float",
            Self::Number => "number",
            Self::String => "string",
            Self::Bool => "bool",
            Self::Array => "array",
            Self::Object => "object",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Param {
    pub name: &'static str,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy)]
pub struct Signature {
    pub name: &'static str,
    pub family: Family,
    pub params: &'static [Param],
    pub returns: Kind,
}

macro_rules! p {
    ($name:literal, $kind:ident) => {
        Param {
            name: $name,
            kind: Kind::$kind,
        }
    };
}

pub const ALL: &[Signature] = &[
    Signature {
        name: "int",
        family: Family::Scalar,
        params: &[p!("input", Any)],
        returns: Kind::Int,
    },
    Signature {
        name: "float",
        family: Family::Scalar,
        params: &[p!("input", Any)],
        returns: Kind::Float,
    },
    Signature {
        name: "trim",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "upper",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "lower",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "length",
        family: Family::Scalar,
        params: &[p!("input", Any)],
        returns: Kind::Int,
    },
    Signature {
        name: "keys",
        family: Family::Scalar,
        params: &[p!("input", Object)],
        returns: Kind::Array,
    },
    Signature {
        name: "values",
        family: Family::Scalar,
        params: &[p!("input", Object)],
        returns: Kind::Array,
    },
    Signature {
        name: "type",
        family: Family::Scalar,
        params: &[p!("input", Any)],
        returns: Kind::String,
    },
    Signature {
        name: "abs",
        family: Family::Scalar,
        params: &[p!("input", Number)],
        returns: Kind::Any,
    },
    Signature {
        name: "entries",
        family: Family::Scalar,
        params: &[p!("input", Object)],
        returns: Kind::Array,
    },
    Signature {
        name: "from_entries",
        family: Family::Scalar,
        params: &[p!("input", Array)],
        returns: Kind::Object,
    },
    Signature {
        name: "trim_start",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "trim_end",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "chars",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::Array,
    },
    Signature {
        name: "lines",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::Array,
    },
    Signature {
        name: "capitalize",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "split",
        family: Family::Scalar,
        params: &[p!("input", String), p!("separator", String)],
        returns: Kind::Array,
    },
    Signature {
        name: "join",
        family: Family::Scalar,
        params: &[p!("input", Array), p!("separator", String)],
        returns: Kind::String,
    },
    Signature {
        name: "contains",
        family: Family::Scalar,
        params: &[p!("input", Any), p!("needle", Any)],
        returns: Kind::Bool,
    },
    Signature {
        name: "starts_with",
        family: Family::Scalar,
        params: &[p!("input", String), p!("prefix", String)],
        returns: Kind::Bool,
    },
    Signature {
        name: "ends_with",
        family: Family::Scalar,
        params: &[p!("input", String), p!("suffix", String)],
        returns: Kind::Bool,
    },
    Signature {
        name: "has",
        family: Family::Scalar,
        params: &[p!("input", Any), p!("key", Any)],
        returns: Kind::Bool,
    },
    Signature {
        name: "get",
        family: Family::Scalar,
        params: &[p!("input", Any), p!("key", Any)],
        returns: Kind::Any,
    },
    Signature {
        name: "default",
        family: Family::Scalar,
        params: &[p!("input", Any), p!("fallback", Any)],
        returns: Kind::Any,
    },
    Signature {
        name: "pick",
        family: Family::Scalar,
        params: &[p!("input", Object), p!("keys", Array)],
        returns: Kind::Object,
    },
    Signature {
        name: "omit",
        family: Family::Scalar,
        params: &[p!("input", Object), p!("keys", Array)],
        returns: Kind::Object,
    },
    Signature {
        name: "merge",
        family: Family::Scalar,
        params: &[p!("input", Object), p!("other", Object)],
        returns: Kind::Object,
    },
    Signature {
        name: "del",
        family: Family::Scalar,
        params: &[p!("input", Object), p!("key", String)],
        returns: Kind::Object,
    },
    Signature {
        name: "index_of",
        family: Family::Scalar,
        params: &[p!("input", String), p!("needle", String)],
        returns: Kind::Int,
    },
    Signature {
        name: "last_index_of",
        family: Family::Scalar,
        params: &[p!("input", String), p!("needle", String)],
        returns: Kind::Int,
    },
    Signature {
        name: "repeat",
        family: Family::Scalar,
        params: &[p!("input", String), p!("count", Int)],
        returns: Kind::String,
    },
    Signature {
        name: "replace",
        family: Family::Scalar,
        params: &[p!("input", String), p!("from", String), p!("to", String)],
        returns: Kind::String,
    },
    Signature {
        name: "set",
        family: Family::Scalar,
        params: &[p!("input", Object), p!("key", String), p!("value", Any)],
        returns: Kind::Object,
    },
    Signature {
        name: "substring",
        family: Family::Scalar,
        params: &[p!("input", String), p!("start", Int), p!("end", Int)],
        returns: Kind::String,
    },
    Signature {
        name: "pad_start",
        family: Family::Scalar,
        params: &[p!("input", String), p!("width", Int), p!("fill", String)],
        returns: Kind::String,
    },
    Signature {
        name: "pad_end",
        family: Family::Scalar,
        params: &[p!("input", String), p!("width", Int), p!("fill", String)],
        returns: Kind::String,
    },
    Signature {
        name: "replace_first",
        family: Family::Scalar,
        params: &[p!("input", String), p!("from", String), p!("to", String)],
        returns: Kind::String,
    },
    Signature {
        name: "test",
        family: Family::Scalar,
        params: &[p!("input", String), p!("pattern", String)],
        returns: Kind::Bool,
    },
    Signature {
        name: "match",
        family: Family::Scalar,
        params: &[p!("input", String), p!("pattern", String)],
        returns: Kind::Any,
    },
    Signature {
        name: "match_all",
        family: Family::Scalar,
        params: &[p!("input", String), p!("pattern", String)],
        returns: Kind::Array,
    },
    Signature {
        name: "capture",
        family: Family::Scalar,
        params: &[p!("input", String), p!("pattern", String)],
        returns: Kind::Any,
    },
    Signature {
        name: "regex_replace",
        family: Family::Scalar,
        params: &[
            p!("input", String),
            p!("pattern", String),
            p!("replacement", String),
        ],
        returns: Kind::String,
    },
    Signature {
        name: "regex_split",
        family: Family::Scalar,
        params: &[p!("input", String), p!("pattern", String)],
        returns: Kind::Array,
    },
    Signature {
        name: "snake_case",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "camel_case",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "pascal_case",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "kebab_case",
        family: Family::Scalar,
        params: &[p!("input", String)],
        returns: Kind::String,
    },
    Signature {
        name: "round",
        family: Family::Scalar,
        params: &[p!("input", Number)],
        returns: Kind::Int,
    },
    Signature {
        name: "floor",
        family: Family::Scalar,
        params: &[p!("input", Number)],
        returns: Kind::Int,
    },
    Signature {
        name: "ceil",
        family: Family::Scalar,
        params: &[p!("input", Number)],
        returns: Kind::Int,
    },
    Signature {
        name: "trunc",
        family: Family::Scalar,
        params: &[p!("input", Number)],
        returns: Kind::Int,
    },
    Signature {
        name: "sqrt",
        family: Family::Scalar,
        params: &[p!("input", Number)],
        returns: Kind::Float,
    },
    Signature {
        name: "pow",
        family: Family::Scalar,
        params: &[p!("input", Number), p!("exponent", Number)],
        returns: Kind::Float,
    },
    Signature {
        name: "log",
        family: Family::Scalar,
        params: &[p!("input", Number), p!("base", Number)],
        returns: Kind::Float,
    },
    Signature {
        name: "clamp",
        family: Family::Scalar,
        params: &[
            p!("input", Number),
            p!("minimum", Number),
            p!("maximum", Number),
        ],
        returns: Kind::Number,
    },
    Signature {
        name: "range",
        family: Family::Scalar,
        params: &[p!("input", Int), p!("end", Int), p!("step", Int)],
        returns: Kind::Array,
    },
    Signature {
        name: "sum",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Any,
    },
    Signature {
        name: "avg",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Any,
    },
    Signature {
        name: "count",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Int,
    },
    Signature {
        name: "reverse",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Array,
    },
    Signature {
        name: "first",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Any,
    },
    Signature {
        name: "last",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Any,
    },
    Signature {
        name: "flatten",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Array,
    },
    Signature {
        name: "unique",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Array,
    },
    Signature {
        name: "compact",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Array,
    },
    Signature {
        name: "take",
        family: Family::Collection,
        params: &[p!("input", Array), p!("count", Int)],
        returns: Kind::Array,
    },
    Signature {
        name: "skip",
        family: Family::Collection,
        params: &[p!("input", Array), p!("count", Int)],
        returns: Kind::Array,
    },
    Signature {
        name: "at",
        family: Family::Collection,
        params: &[p!("input", Array), p!("index", Int)],
        returns: Kind::Any,
    },
    Signature {
        name: "chunk",
        family: Family::Collection,
        params: &[p!("input", Array), p!("size", Int)],
        returns: Kind::Array,
    },
    Signature {
        name: "join_by",
        family: Family::Collection,
        params: &[p!("input", Array), p!("other", Array), p!("field", String)],
        returns: Kind::Array,
    },
    Signature {
        name: "left_join_by",
        family: Family::Collection,
        params: &[p!("input", Array), p!("other", Array), p!("field", String)],
        returns: Kind::Array,
    },
    Signature {
        name: "zip",
        family: Family::Collection,
        params: &[p!("input", Array), p!("other", Array)],
        returns: Kind::Array,
    },
    Signature {
        name: "concat",
        family: Family::Collection,
        params: &[p!("input", Array), p!("other", Array)],
        returns: Kind::Array,
    },
    Signature {
        name: "slice",
        family: Family::Collection,
        params: &[p!("input", Array), p!("start", Int), p!("end", Int)],
        returns: Kind::Array,
    },
    Signature {
        name: "min",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Any,
    },
    Signature {
        name: "max",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Any,
    },
    Signature {
        name: "median",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Float,
    },
    Signature {
        name: "variance",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Float,
    },
    Signature {
        name: "stddev",
        family: Family::Collection,
        params: &[p!("input", Array)],
        returns: Kind::Float,
    },
    Signature {
        name: "percentile",
        family: Family::Collection,
        params: &[p!("input", Array), p!("p", Number)],
        returns: Kind::Float,
    },
    Signature {
        name: "sort_by",
        family: Family::Keyed,
        params: &[p!("input", Array), p!("key", Any)],
        returns: Kind::Array,
    },
    Signature {
        name: "index_by",
        family: Family::Keyed,
        params: &[p!("input", Array), p!("key", String)],
        returns: Kind::Object,
    },
    Signature {
        name: "group_by",
        family: Family::Keyed,
        params: &[p!("input", Array), p!("key", Any)],
        returns: Kind::Array,
    },
    Signature {
        name: "unique_by",
        family: Family::Keyed,
        params: &[p!("input", Array), p!("key", Any)],
        returns: Kind::Array,
    },
    Signature {
        name: "count_by",
        family: Family::Keyed,
        params: &[p!("input", Array), p!("key", Any)],
        returns: Kind::Array,
    },
    Signature {
        name: "filter",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("predicate", Bool)],
        returns: Kind::Array,
    },
    Signature {
        name: "find",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("predicate", Bool)],
        returns: Kind::Any,
    },
    Signature {
        name: "find_index",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("predicate", Bool)],
        returns: Kind::Int,
    },
    Signature {
        name: "some",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("predicate", Bool)],
        returns: Kind::Bool,
    },
    Signature {
        name: "every",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("predicate", Bool)],
        returns: Kind::Bool,
    },
    Signature {
        name: "partition",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("predicate", Bool)],
        returns: Kind::Array,
    },
    Signature {
        name: "reduce",
        family: Family::Pipeline,
        params: &[
            p!("input", Array),
            p!("expression", Any),
            p!("initial", Any),
        ],
        returns: Kind::Any,
    },
    Signature {
        name: "scan",
        family: Family::Pipeline,
        params: &[
            p!("input", Array),
            p!("expression", Any),
            p!("initial", Any),
        ],
        returns: Kind::Array,
    },
    Signature {
        name: "flat_map",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("expression", Array)],
        returns: Kind::Array,
    },
    Signature {
        name: "map",
        family: Family::Pipeline,
        params: &[p!("input", Array), p!("expression", Any)],
        returns: Kind::Array,
    },
];

pub fn signature(name: &str) -> Option<&'static Signature> {
    ALL.iter().find(|signature| signature.name == name)
}

pub fn arity(name: &str, family: Family) -> Option<usize> {
    signature(name)
        .filter(|signature| signature.family == family)
        .map(|signature| signature.params.len())
}

pub fn names() -> impl Iterator<Item = &'static str> {
    ALL.iter().map(|signature| signature.name)
}

fn value_kind(value: &crate::eval::Value) -> &'static str {
    use crate::eval::Value;
    match value {
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::Bool(_) => "bool",
        Value::String(_) => "string",
        Value::Null => "null",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn accepts_value(kind: Kind, value: &crate::eval::Value) -> bool {
    use crate::eval::Value;
    match kind {
        Kind::Any => true,
        Kind::Int => matches!(value, Value::Int(_)),
        Kind::Float => matches!(value, Value::Float(_)),
        Kind::Number => matches!(value, Value::Int(_) | Value::Float(_)),
        Kind::String => matches!(value, Value::String(_)),
        Kind::Bool => matches!(value, Value::Bool(_)),
        Kind::Array => matches!(value, Value::Array(_)),
        Kind::Object => matches!(value, Value::Object(_)),
    }
}

pub fn validate_values(
    name: &str,
    args: &[crate::eval::Value],
) -> Result<(), crate::eval::EvalError> {
    let Some(signature) = signature(name) else {
        return Ok(());
    };
    if args.len() != signature.params.len() {
        let visible = signature.params.len().saturating_sub(1);
        return Err(crate::eval::EvalError::InvalidCall(format!(
            "{name} expects {visible} explicit arguments, received {}. Use {}",
            args.len().saturating_sub(1),
            display(name).unwrap_or_else(|| name.to_owned())
        )));
    }
    for (value, parameter) in args.iter().zip(signature.params) {
        if !accepts_value(parameter.kind, value) {
            return Err(crate::eval::EvalError::InvalidCall(format!(
                "{name}: {} expects {}, received {}. Use {}",
                parameter.name,
                parameter.kind.label(),
                value_kind(value),
                display(name).unwrap_or_else(|| name.to_owned())
            )));
        }
    }
    Ok(())
}

pub fn display(name: &str) -> Option<String> {
    let signature = signature(name)?;
    let args = signature
        .params
        .iter()
        .skip(1)
        .map(|param| format!("{}: {}", param.name, param.kind.label()))
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "{}({}) -> {}",
        signature.name,
        args,
        signature.returns.label()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_user_facing_signatures_without_implicit_input() {
        assert_eq!(
            display("pad_start").as_deref(),
            Some("pad_start(width: int, fill: string) -> string")
        );
        assert_eq!(
            display("chunk").as_deref(),
            Some("chunk(size: int) -> array")
        );
    }

    #[test]
    fn names_are_unique() {
        let mut names = std::collections::BTreeSet::new();
        assert!(ALL.iter().all(|signature| names.insert(signature.name)));
    }
}
