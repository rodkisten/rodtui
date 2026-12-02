"""Mede o custo basal de processo antes de otimizar dependências ou linkagem."""

import csv
import hashlib
import random
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

rod = Path(sys.argv[1]).resolve()
samples = 15
rng = random.Random(20261202)
time_bin = Path("/usr/bin/time")

if not rod.is_file():
    raise RuntimeError(f"Rod binary not found: {rod}")
if not time_bin.is_file():
    raise RuntimeError("GNU time is required at /usr/bin/time")

def resolve_binary(name: str) -> Path | None:
    path = shutil.which(name)
    return Path(path).resolve() if path else None

engines = {
    "rod": rod,
    "jq": resolve_binary("jq"),
    "jaq": resolve_binary("jaq"),
}

engines = {name: path for name, path in engines.items() if path is not None}

def command_for(engine: str, case: str) -> list[str]:
    executable = str(engines[engine])
    if case == "version":
        return [executable, "--version"]
    if engine == "rod":
        return [executable, "-i", "ndjson", "-o", "raw", "-s", "map(.id)"]
    return [executable, "-r", ".id"]

def execute(command: list[str], data: bytes, expected: bytes | None) -> tuple[bytes, int, int]:
    # O cronômetro inclui startup, parsing de argumentos, processamento e saída.
    # GNU time mede o pico RSS do processo medido; não representa heap isolado.
    with tempfile.TemporaryDirectory() as directory:
        report = Path(directory) / "rss"
        start = time.perf_counter_ns()
        result = subprocess.run(
            [str(time_bin), "-f", "%M", "-o", str(report), "--", *command],
            input=data,
            capture_output=True,
            timeout=10,
            check=False,
        )
        elapsed = time.perf_counter_ns() - start
        if result.returncode != 0:
            raise RuntimeError(
                f"{command[0]} exited with {result.returncode}: {result.stderr.decode(errors='replace')}"
            )
        if expected is not None and result.stdout != expected:
            raise RuntimeError(
                f"{command[0]} output mismatch: {result.stdout!r} != {expected!r}"
            )
        rss = int(report.read_text().strip())
        return result.stdout, elapsed, rss

cases = {
    "version": (b"", None),
    "single_ndjson": (b'{"id":42}\n', b"42\n"),
}

writer = csv.writer(sys.stdout)
writer.writerow(
    [
        "case",
        "engine",
        "sample",
        "elapsed_ns",
        "peak_rss_kib",
        "binary_bytes",
        "output_sha256",
    ]
)

for case, (data, expected) in cases.items():
    # Valida cada engine antes de coletar amostras cronometradas.
    for engine in engines:
        execute(command_for(engine, case), data, expected)

    for sample in range(1, samples + 1):
        order = list(engines)
        rng.shuffle(order)
        for engine in order:
            output, elapsed, rss = execute(command_for(engine, case), data, expected)
            writer.writerow(
                [
                    case,
                    engine,
                    sample,
                    elapsed,
                    rss,
                    engines[engine].stat().st_size,
                    hashlib.sha256(output).hexdigest(),
                ]
            )
            sys.stdout.flush()
