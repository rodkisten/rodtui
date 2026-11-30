//! Structured data transformations over serde_json and csv.
//! This baseline deliberately separates native operators from future jaq queries.

use clap::{Args, ValueEnum};
use serde_json::Value;
use std::io::{self, Read};

/// Supported input encodings. JSONL is parsed one record per nonempty line.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Format {
    Json,
    Jsonl,
    Csv,
    Tsv,
}

/// Native data operators use JSON Pointer paths, not jq syntax.
#[derive(Debug, Args)]
pub struct DataArgs {
    /// Read from this file instead of stdin.
    #[arg(long)]
    file: Option<std::path::PathBuf>,
    /// Input encoding.
    #[arg(long, value_enum, default_value = "json")]
    input: Format,
    /// Execute a jq-like query over the decoded record array.
    #[arg(long)]
    query: Option<String>,
    /// Select a JSON Pointer from each record, for example /name.
    #[arg(long)]
    select: Option<String>,
    /// Keep records whose JSON Pointer equals the supplied JSON value.
    #[arg(long, requires = "equals")]
    filter: Option<String>,
    /// JSON value to compare against, for example '"OPEN"' or true.
    #[arg(long, requires = "filter")]
    equals: Option<String>,
    /// Sort records by a JSON Pointer before projection.
    #[arg(long)]
    sort: Option<String>,
    /// Reverse the sorted order.
    #[arg(long, requires = "sort")]
    descending: bool,
    /// Output encoding (JSON array or one JSON value per line).
    #[arg(long, value_enum, default_value = "json")]
    output: Format,
    /// Count the transformed records instead of returning them.
    #[arg(long, conflicts_with = "group_by")]
    count: bool,
    /// Count records by a JSON Pointer after filtering and limiting.
    #[arg(long, conflicts_with_all = ["select", "count"])]
    group_by: Option<String>,
    /// Maximum number of output records.
    #[arg(long)]
    limit: Option<usize>,
}

/// Decode a complete input document into records.
fn decode(source: &str, format: Format) -> io::Result<Vec<Value>> {
    let parse = |text: &str| serde_json::from_str::<Value>(text).map_err(io::Error::other);
    match format {
        Format::Json => match parse(source)? {
            Value::Array(records) => Ok(records),
            value => Ok(vec![value]),
        },
        Format::Jsonl => source
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(parse)
            .collect(),
        Format::Csv => decode_delimited(source, b','),
        Format::Tsv => decode_delimited(source, b'\t'),
    }
}

/// Decode header-based records without guessing numeric or boolean types.
fn decode_delimited(source: &str, delimiter: u8) -> io::Result<Vec<Value>> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .from_reader(source.as_bytes());
    // Own the headers because iterating records mutably borrows the reader.
    let headers = reader.headers().map_err(io::Error::other)?.clone();
    let mut seen = std::collections::HashSet::new();
    for header in &headers {
        if header.is_empty() || !seen.insert(header) {
            return Err(io::Error::other("empty or duplicate column name"));
        }
    }
    reader
        .records()
        .map(|row| {
            let row = row.map_err(io::Error::other)?;
            let object = headers
                .iter()
                .zip(row.iter())
                .map(|(key, value)| (key.to_owned(), Value::String(value.to_owned())))
                .collect::<serde_json::Map<String, Value>>();
            Ok(Value::Object(object))
        })
        .collect()
}

/// Filter before projection, preserving original order and JSON types.
fn transform(mut records: Vec<Value>, args: &DataArgs) -> io::Result<Vec<Value>> {
    // Parse the comparison once rather than allocating a value for every row.
    let expected = args
        .equals
        .as_deref()
        .map(serde_json::from_str::<Value>)
        .transpose()
        .map_err(io::Error::other)?;
    // Stable sorting preserves input order when keys compare equally.
    if let Some(path) = &args.sort {
        records.sort_by(|left, right| {
            let order = compare(left.pointer(path), right.pointer(path));
            if args.descending {
                order.reverse()
            } else {
                order
            }
        });
    }
    let mut result = Vec::new();
    for record in records {
        if result.len() >= args.limit.unwrap_or(usize::MAX) {
            break;
        }
        if let Some(path) = &args.filter {
            if record.pointer(path) != expected.as_ref() {
                continue;
            }
        }
        // A missing projection is an error, not an implicit JSON null.
        let value = match &args.select {
            Some(path) => record.pointer(path).cloned().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("missing pointer: {path}"),
                )
            })?,
            None => record,
        };
        result.push(value);
    }
    Ok(result)
}

/// Compare scalar keys by type and value, with missing keys first.
/// Composite values use their serialized representation for deterministic ordering.
fn compare(left: Option<&Value>, right: Option<&Value>) -> std::cmp::Ordering {
    fn rank(value: Option<&Value>) -> u8 {
        match value {
            None => 0,
            Some(Value::Null) => 1,
            Some(Value::Bool(_)) => 2,
            Some(Value::Number(_)) => 3,
            Some(Value::String(_)) => 4,
            Some(Value::Array(_)) => 5,
            Some(Value::Object(_)) => 6,
        }
    }
    rank(left)
        .cmp(&rank(right))
        .then_with(|| match (left, right) {
            (Some(Value::Number(a)), Some(Value::Number(b))) => {
                // Preserve integer precision whenever both values share an integer representation.
                if let (Some(a), Some(b)) = (a.as_i64(), b.as_i64()) {
                    a.cmp(&b)
                } else if let (Some(a), Some(b)) = (a.as_u64(), b.as_u64()) {
                    a.cmp(&b)
                } else {
                    a.as_f64()
                        .unwrap_or_default()
                        .total_cmp(&b.as_f64().unwrap_or_default())
                }
            }
            (Some(Value::String(a)), Some(Value::String(b))) => a.cmp(b),
            (Some(Value::Bool(a)), Some(Value::Bool(b))) => a.cmp(b),
            (Some(a), Some(b)) => a.to_string().cmp(&b.to_string()),
            _ => std::cmp::Ordering::Equal,
        })
}

/// Read, transform and serialize records as a JSON array for shell pipelines.
pub fn run(args: &DataArgs) -> io::Result<Vec<u8>> {
    // Bound the buffered baseline to 16 MiB; true streaming is a later operator.
    const LIMIT: u64 = 16 * 1024 * 1024;
    let reader: Box<dyn Read> = match &args.file {
        Some(path) => Box::new(std::fs::File::open(path)?),
        None => Box::new(io::stdin()),
    };
    let mut source = String::new();
    reader.take(LIMIT + 1).read_to_string(&mut source)?;
    if source.len() as u64 > LIMIT {
        return Err(io::Error::other("input exceeds 16 MiB"));
    }
    let records = decode(&source, args.input)?;
    let records = match &args.query {
        Some(query) => query_records(records, query)?,
        None => records,
    };
    let records = transform(records, args)?;
    encode(summarize(records, args)?, args.output)
}

/// Compile an embedded jaq filter and collect its output as native records.
fn query_records(records: Vec<Value>, query: &str) -> io::Result<Vec<Value>> {
    use jaq_core::{
        data,
        load::{Arena, File, Loader},
        unwrap_valr, Compiler, Ctx, Vars,
    };
    use jaq_json::{read, Val};

    // The arena owns parsed modules for the duration of compilation.
    let arena = Arena::default();
    let loader = Loader::new(
        jaq_core::defs()
            .chain(jaq_std::defs())
            .chain(jaq_json::defs()),
    );
    let modules = loader
        .load(
            &arena,
            File {
                code: query,
                path: (),
            },
        )
        .map_err(|_| io::Error::other("invalid jaq query syntax"))?;
    let filter = Compiler::default()
        .with_funs(
            jaq_core::funs()
                .chain(jaq_std::funs())
                .chain(jaq_json::funs()),
        )
        .compile(modules)
        .map_err(|_| io::Error::other("jaq query compilation failed"))?;
    // Bridge through JSON bytes to preserve the public serde_json contract.
    let encoded = serde_json::to_vec(&Value::Array(records)).map_err(io::Error::other)?;
    let input = read::parse_single(encoded.as_slice())
        .map_err(|_| io::Error::other("jaq input parsing failed"))?;
    let ctx = Ctx::<data::JustLut<Val>>::new(&filter.lut, Vars::new([]));
    let mut result = Vec::new();
    // An array input makes map, sort_by and group_by available for every format.
    for output in filter.id.run((ctx, input)).map(unwrap_valr) {
        let output = output.map_err(|_| io::Error::other("jaq query execution failed"))?;
        let value: Value = serde_json::from_str(&output.to_string()).map_err(io::Error::other)?;
        match value {
            Value::Array(values) => result.extend(values),
            value => result.push(value),
        }
        if result.len() > 100_000 {
            return Err(io::Error::other("jaq output exceeds 100000 records"));
        }
    }
    Ok(result)
}

/// Aggregate the transformed records without coercing group keys to strings.
fn summarize(records: Vec<Value>, args: &DataArgs) -> io::Result<Vec<Value>> {
    if args.count {
        return Ok(vec![serde_json::json!({ "count": records.len() })]);
    }
    let Some(path) = &args.group_by else {
        return Ok(records);
    };
    // Canonical JSON keys give deterministic ordering and retain the original key type.
    let mut groups = std::collections::BTreeMap::<String, (Value, usize)>::new();
    for record in records {
        let key = record.pointer(path).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("missing group pointer: {path}"),
            )
        })?;
        let encoded = serde_json::to_string(key).map_err(io::Error::other)?;
        groups.entry(encoded).or_insert_with(|| (key.clone(), 0)).1 += 1;
    }
    Ok(groups
        .into_values()
        .map(|(key, count)| serde_json::json!({ "key": key, "count": count }))
        .collect())
}

/// Serialize complete records without mixing diagnostic text into stdout.
fn encode(records: Vec<Value>, format: Format) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    match format {
        Format::Json => {
            serde_json::to_writer(&mut bytes, &records).map_err(io::Error::other)?;
            bytes.push(b'\n');
        }
        Format::Csv => return encode_delimited(records, b','),
        Format::Tsv => return encode_delimited(records, b'\t'),
        Format::Jsonl => {
            for record in records {
                serde_json::to_writer(&mut bytes, &record).map_err(io::Error::other)?;
                bytes.push(b'\n');
            }
        }
    }
    Ok(bytes)
}

/// Encode object records using the union of their keys as deterministic headers.
fn encode_delimited(records: Vec<Value>, delimiter: u8) -> io::Result<Vec<u8>> {
    let mut columns = std::collections::BTreeSet::new();
    for record in &records {
        let object = record
            .as_object()
            .ok_or_else(|| io::Error::other("CSV/TSV output requires object records"))?;
        columns.extend(object.keys().cloned());
    }
    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .from_writer(Vec::new());
    if !columns.is_empty() {
        writer
            .write_record(columns.iter())
            .map_err(io::Error::other)?;
        for record in &records {
            // Strings remain literal; other JSON types use their JSON representation.
            let fields = columns.iter().map(|key| match record.get(key) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(value)) => value.clone(),
                Some(value) => value.to_string(),
            });
            writer.write_record(fields).map_err(io::Error::other)?;
        }
    }
    writer.into_inner().map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// JSONL preserves record order and numeric types.
    #[test]
    fn decodes_jsonl() {
        assert_eq!(
            decode("1\n\n2\n", Format::Jsonl).unwrap(),
            vec![serde_json::json!(1), serde_json::json!(2)]
        );
    }

    /// Filtering precedes projection and output limiting.
    #[test]
    fn filters_and_projects() {
        let args = DataArgs {
            file: None,
            input: Format::Json,
            query: None,
            select: Some("/name".into()),
            filter: Some("/active".into()),
            equals: Some("true".into()),
            sort: None,
            descending: false,
            output: Format::Json,
            count: false,
            group_by: None,
            limit: Some(1),
        };
        let records = decode(
            r#"[{"name":"a","active":false},{"name":"b","active":true}]"#,
            Format::Json,
        )
        .unwrap();
        assert_eq!(
            transform(records, &args).unwrap(),
            vec![serde_json::json!("b")]
        );
    }

    /// Exercise the public parser so flag defaults and conflicts are covered.
    #[derive(clap::Parser)]
    struct TestCli {
        #[command(flatten)]
        data: DataArgs,
    }

    #[test]
    fn sorts_numbers_before_limiting() {
        use clap::Parser;
        let args = TestCli::parse_from([
            "data",
            "--sort",
            "/cpu",
            "--descending",
            "--select",
            "/cpu",
            "--limit",
            "2",
        ])
        .data;
        let records = decode(r#"[{"cpu":2},{"cpu":10},{"cpu":5}]"#, Format::Json).unwrap();
        assert_eq!(
            transform(records, &args).unwrap(),
            vec![serde_json::json!(10), serde_json::json!(5)]
        );
    }

    #[test]
    fn groups_typed_keys() {
        use clap::Parser;
        let args = TestCli::parse_from(["data", "--group-by", "/state"]).data;
        let records = decode(
            r#"[{"state":true},{"state":"true"},{"state":true}]"#,
            Format::Json,
        )
        .unwrap();
        let groups = summarize(records, &args).unwrap();
        assert_eq!(
            groups,
            vec![
                serde_json::json!({"key":"true","count":1}),
                serde_json::json!({"key":true,"count":2}),
            ]
        );
    }

    #[test]
    fn counts_empty_input() {
        use clap::Parser;
        let args = TestCli::parse_from(["data", "--count"]).data;
        assert_eq!(
            summarize(vec![], &args).unwrap(),
            vec![serde_json::json!({"count":0})]
        );
    }

    #[test]
    fn encodes_jsonl() {
        assert_eq!(
            encode(
                vec![serde_json::json!(1), serde_json::json!(2)],
                Format::Jsonl
            )
            .unwrap(),
            b"1\n2\n"
        );
    }

    /// Quoted commas and leading zeroes survive decoding.
    #[test]
    fn decodes_csv() {
        let rows = decode("id,name\n007,\"Doe, Jane\"\n", Format::Csv).unwrap();
        assert_eq!(
            rows,
            vec![serde_json::json!({"id":"007","name":"Doe, Jane"})]
        );
    }

    /// TSV uses tabs and preserves empty cells.
    #[test]
    fn decodes_tsv() {
        let rows = decode("id\tname\n1\t\n", Format::Tsv).unwrap();
        assert_eq!(rows, vec![serde_json::json!({"id":"1","name":""})]);
    }

    #[test]
    fn rejects_duplicate_headers() {
        assert!(decode("id,id\n1,2\n", Format::Csv).is_err());
    }

    #[test]
    fn encodes_csv_quotes() {
        let rows = vec![serde_json::json!({"name":"Doe, Jane"})];
        assert_eq!(encode(rows, Format::Csv).unwrap(), b"name\n\"Doe, Jane\"\n");
    }

    /// Array-valued queries feed native operators without an extra nesting level.
    #[test]
    fn queries_records() {
        let rows = vec![
            serde_json::json!({"name":"a","active":true}),
            serde_json::json!({"name":"b","active":false}),
        ];
        assert_eq!(
            query_records(rows, "map(select(.active) | .name)").unwrap(),
            vec![serde_json::json!("a")]
        );
    }

    #[test]
    fn rejects_invalid_query() {
        assert!(query_records(vec![], "map(").is_err());
    }
}
