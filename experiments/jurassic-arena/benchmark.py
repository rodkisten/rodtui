"""Benchmark de processos reais, com validação byte a byte antes da medição."""
import csv
import hashlib
import json
import random
import shutil
import subprocess
import sys
import time
import tempfile
from pathlib import Path

rod = str(Path(sys.argv[1]).resolve())
rng = random.Random(42)
samples = 7
writer = csv.writer(sys.stdout)
writer.writerow(["case", "engine", "records", "sample", "elapsed_ns", "input_bytes", "output_sha256", "peak_rss_kib"])

def execute(command, data):
    # Inclui startup, leitura, processamento e escrita; exclui geração dos dados.
    # GNU time mede o pico RSS do processo filho, não o Python que gera fixtures.
    with tempfile.TemporaryDirectory() as directory:
        report = Path(directory) / "rss"
        start = time.perf_counter_ns()
        result = subprocess.run(
            ["/usr/bin/time", "-f", "%M", "-o", str(report), "--", *command],
            input=data,
            capture_output=True,
            check=False,
            timeout=120,
        )
        elapsed = time.perf_counter_ns() - start
        if result.returncode != 0:
            raise RuntimeError(
                f"{command[0]} exited with {result.returncode}: "
                f"{result.stderr.decode(errors='replace')}"
            )
        return result.stdout, elapsed, int(report.read_text().strip())

def measure(case, count, data, expected, commands):
    # Não aceita resultados incorretos nem ferramentas ausentes silenciosamente.
    for engine, command in commands:
        actual, _, _ = execute(command, data)
        if actual != expected:
            raise RuntimeError(f"{case}/{engine}: output mismatch")
    for sample in range(1, samples + 1):
        order = commands.copy()
        rng.shuffle(order)
        for engine, command in order:
            actual, elapsed, rss = execute(command, data)
            if actual != expected:
                raise RuntimeError(f"{case}/{engine}: output mismatch")
            writer.writerow([case, engine, count, sample, elapsed, len(data), hashlib.sha256(actual).hexdigest(), rss])
            sys.stdout.flush()

for tool in ["awk", "gawk", "sed", "jq", "jaq", "nu"]:
    if not shutil.which(tool):
        raise RuntimeError(f"Required competitor missing: {tool}")

for count in [1, 1000, 100000, 1000000]:
    rows = [{"n": i % 100, "id": i} for i in range(count)]
    data = b"".join((json.dumps(row, separators=(",", ":")) + "\n").encode() for row in rows)
    expected = b"".join(f"{row['id']}\n".encode() for row in rows if row["n"] >= 50)
    measure("ndjson_filter_project", count, data, expected, [
        ("rod", [rod, "-i", "ndjson", "-o", "raw", "-s", "filter(.n >= 50) |> map(.id)"]),
        ("rod_buffered", [rod, "-i", "ndjson", "-o", "raw", "-s", "--buffered", "filter(.n >= 50) |> map(.id)"]),
        ("jq", ["jq", "-r", "select(.n >= 50) | .id"]),
        ("jaq", ["jaq", "-r", "select(.n >= 50) | .id"]),
        ("nu", ["nu", "--no-config-file", "--stdin", "-c", "let output = ($in | lines | each {|line| $line | from json} | where n >= 50 | each {|row| $row.id | into string} | str join (char nl)); if ($output | is-empty) { print --no-newline \"\" } else { print --no-newline ($output + (char nl)) }"]),
    ])
    text = b"".join(f"{'keep' if i % 2 else 'drop'} {i}\n".encode() for i in range(count))
    expected = b"".join(f"keep {i}\n".encode() for i in range(count) if i % 2)
    measure("text_filter", count, text, expected, [
        ("rod", [rod, "-i", "text", "-o", "raw", "-s", 'filter(contains(.line, "keep ")) |> map(.line)']),
        ("rod_buffered", [rod, "-i", "text", "-o", "raw", "-s", "--buffered", 'filter(contains(.line, "keep ")) |> map(.line)']),
        ("awk", ["awk", "/^keep /"]),
        ("gawk", ["gawk", "/^keep /"]),
        ("sed", ["sed", "-n", "/^keep /p"]),
        ("nu", ["nu", "--no-config-file", "--stdin", "-c", "let output = ($in | lines | where {|line| $line | str starts-with \"keep \"} | str join (char nl)); if ($output | is-empty) { print --no-newline \"\" } else { print --no-newline ($output + (char nl)) }"]),
    ])

    # Agregações inteiras evitam divergências de arredondamento entre engines.
    for operation in ["sum", "count"]:
        expected = f"{sum(row['n'] for row in rows) if operation == 'sum' else count}\n".encode()
        expression = "map(.n) |> sum()" if operation == "sum" else "count()"
        reducer = "reduce inputs as $row (0; . + $row.n)" if operation == "sum" else "reduce inputs as $row (0; . + 1)"
        measure("ndjson_" + operation, count, data, expected, [
            ("rod", [rod, "-i", "ndjson", "-o", "raw", "-s", expression]),
            ("jq", ["jq", "-n", "-r", reducer]),
            ("jaq", ["jaq", "-n", "-r", reducer]),
        ])
    numbers = b"".join(f"{i % 100}\n".encode() for i in range(count))
    expected = f"{sum(i % 100 for i in range(count))}\n".encode()
    measure("text_sum", count, numbers, expected, [
        ("rod", [rod, "-i", "text", "-o", "raw", "-s", "map(int(.line)) |> sum()"]),
        ("awk", ["awk", "{total += $1} END {print total+0}"]),
        ("gawk", ["gawk", "{total += $1} END {print total+0}"]),
    ])
