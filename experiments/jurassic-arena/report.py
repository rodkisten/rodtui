"""Publica medianas reais; nunca preenche resultados ausentes."""
import csv
import os
import statistics
from collections import defaultdict
from pathlib import Path

groups = defaultdict(list)
with open("functions.csv", newline="") as source:
    for row in csv.DictReader(source):
        groups[row["case"], row["engine"]].append(int(row["elapsed_ns"]))
lines = ["# RodLang benchmarks", "", f"Source commit: `{os.environ['GITHUB_SHA']}`", f"Run: https://github.com/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{os.environ['GITHUB_RUN_ID']}", "", "Wall time includes process startup and I/O. Outputs validated as JSON. Median of seven samples.", "", "| Function | Engine | Samples | Median (ms) |", "|---|---|---:|---:|"]
for (case, engine), values in sorted(groups.items()):
    if len(values) != 7:
        raise RuntimeError(f"Incomplete samples: {case}/{engine}")
    lines.append(f"| {case} | {engine} | {len(values)} | {statistics.median(values)/1e6:.3f} |")
Path("benchmarks.md").write_text("\n".join(lines) + "\n")
