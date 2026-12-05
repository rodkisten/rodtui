//! Allocation-profiling harness for the standalone Rod query engine.
//!
//! This binary intentionally lives outside the production package. DHAT wraps
//! the global allocator and therefore must never change the allocator used by
//! the normal `rod` executable.

#[path = "../../../src/lang_query.rs"]
mod query;

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn execute(scenario: &str) -> std::io::Result<i32> {
    match scenario {
        "ndjson_filter_project" => query::query_with_buffer(
            "filter(.n >= 50) |> map(.id)",
            None,
            "ndjson",
            "raw",
            false,
            true,
            true,
        ),
        "ndjson_sum" => query::query_with_buffer(
            "map(.n) |> sum()",
            None,
            "ndjson",
            "raw",
            false,
            true,
            true,
        ),
        "text_filter" => query::query_with_buffer(
            r#"filter(contains(.line, "keep ")) |> map(.line)"#,
            None,
            "text",
            "raw",
            false,
            true,
            true,
        ),
        other => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("unknown heap-hunter scenario: {other}"),
        )),
    }
}

fn main() -> std::process::ExitCode {
    // Testing mode keeps allocation accounting enabled without writing a
    // dhat-heap.json file for every benchmark subprocess.
    let _profiler = dhat::Profiler::builder()
        .testing()
        .trim_backtraces(Some(4))
        .build();

    let Some(scenario) = std::env::args().nth(1) else {
        eprintln!("usage: rodlang-heap-hunter <scenario>");
        return std::process::ExitCode::from(2);
    };

    let result = execute(&scenario);
    let stats = dhat::HeapStats::get();

    eprintln!(
        "ROD_HEAP scenario={scenario} total_blocks={} total_bytes={} curr_blocks={} curr_bytes={} max_blocks={} max_bytes={}",
        stats.total_blocks,
        stats.total_bytes,
        stats.curr_blocks,
        stats.curr_bytes,
        stats.max_blocks,
        stats.max_bytes,
    );

    match result {
        Ok(status) => std::process::ExitCode::from(status as u8),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("heap-hunter: {error}");
            std::process::ExitCode::from(2)
        }
    }
}
