"""Measure Rod streaming allocation volume and live-heap peaks with DHAT."""

import csv
import hashlib
import json
import random
import re
import subprocess
import sys
import time
from pathlib import Path

binary = str(Path(sys.argv[1]).resolve())
samples = 3
counts = [1, 1000, 10000]
rng = random.Random(20261202)

stats_re = re.compile(
    rb"ROD_HEAP scenario=(?P<scenario>\S+) "
    rb"total_blocks=(?P<total_blocks>\d+) "
    rb"total_bytes=(?P<total_bytes>\d+) "
    rb"curr_blocks=(?P<curr_blocks>\d+) "
    rb"curr_bytes=(?P<curr_bytes>\d+) "
    rb"max_blocks=(?P<max_blocks>\d+) "
    rb"max_bytes=(?P<max_bytes>\d+)"
)

writer = csv.writer(sys.stdout)
writer.writerow(
    [
        "case",
        "records",
        "sample",
        "elapsed_ns_profiled",
        "total_blocks",
        "total_bytes",
        "curr_blocks",
        "curr_bytes",
        "max_blocks",
        "max_bytes",
        "bytes_per_record",
        "blocks_per_record",
        "output_sha256",
    ]
)


def fixture(case: str, count: int) -> tuple[bytes, bytes]:
    if case in {"ndjson_filter_project", "ndjson_sum"}:
        rows = [{"n": i % 100, "id": i} for i in range(count)]
        data = b"".join(
            (json.dumps(row, separators=(",", ":")) + "\n").encode() for row in rows
        )
        if case == "ndjson_filter_project":
            expected = b"".join(
                f"{row['id']}\n".encode() for row in rows if row["n"] >= 50
            )
        else:
            expected = f"{sum(row['n'] for row in rows)}\n".encode()
        return data, expected

    if case == "text_filter":
        data = b"".join(
            f"{'keep' if i % 2 else 'drop'} {i}\n".encode() for i in range(count)
        )
        expected = b"".join(
            f"keep {i}\n".encode() for i in range(count) if i % 2
        )
        return data, expected

    raise RuntimeError(f"Unknown case: {case}")


def execute(case: str, count: int) -> list[int | str]:
    data, expected = fixture(case, count)
    start = time.perf_counter_ns()
    result = subprocess.run(
        [binary, case],
        input=data,
        capture_output=True,
        check=False,
        timeout=120,
    )
    elapsed = time.perf_counter_ns() - start

    if result.returncode != 0:
        raise RuntimeError(
            f"{case}/{count}: exited {result.returncode}: "
            f"{result.stderr.decode(errors='replace')}"
        )
    if result.stdout != expected:
        raise RuntimeError(
            f"{case}/{count}: output mismatch "
            f"{result.stdout[:200]!r} != {expected[:200]!r}"
        )

    match = stats_re.search(result.stderr)
    if match is None:
        raise RuntimeError(
            f"{case}/{count}: missing ROD_HEAP marker: "
            f"{result.stderr.decode(errors='replace')}"
        )

    stats = {key: int(value) for key, value in match.groupdict().items() if key != "scenario"}
    return [
        elapsed,
        stats["total_blocks"],
        stats["total_bytes"],
        stats["curr_blocks"],
        stats["curr_bytes"],
        stats["max_blocks"],
        stats["max_bytes"],
        stats["total_bytes"] / count,
        stats["total_blocks"] / count,
        hashlib.sha256(result.stdout).hexdigest(),
    ]


cases = ["ndjson_filter_project", "ndjson_sum", "text_filter"]

# Validate every fixture once before timed/profiled samples.
for case in cases:
    for count in counts:
        execute(case, count)

for sample in range(1, samples + 1):
    order = [(case, count) for case in cases for count in counts]
    rng.shuffle(order)
    for case, count in order:
        writer.writerow([case, count, sample, *execute(case, count)])
        sys.stdout.flush()
