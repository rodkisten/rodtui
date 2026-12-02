"""Compara funções materializadas com semântica equivalente."""
import csv
import json
import subprocess
import sys
import time
import random
from pathlib import Path

rod = str(Path(sys.argv[1]).resolve())
writer = csv.writer(sys.stdout)
writer.writerow(["case", "engine", "sample", "elapsed_ns"])
rng = random.Random(42)
cases = [
    ("entries", {"a": 1, "b": 2}, "entries()", "to_entries"),
    ("from_entries", [{"key": "a", "value": 1}], "from_entries()", "from_entries"),
    ("pick", {"a": 1, "b": 2}, 'pick(["a"])', '{a}'),
    ("omit", {"a": 1, "b": 2}, 'omit(["a"])', 'del(.a)'),
    ("merge", {"a": 1}, 'merge({"b":2})', '. + {b:2}'),
    ("set", {"a": 1}, 'set("a", 2)', '.a = 2'),
    ("del", {"a": 1, "b": 2}, 'del("a")', 'del(.a)'),
    ("keys", {f"k{i:05}": i for i in range(10000)}, "keys()", "keys"),
    ("values", {f"k{i:05}": i for i in range(10000)}, "values()", "[to_entries[].value]"),
    ("has", {"a": None}, 'has("a")', 'has("a")'),
    ("get", {"a": 42}, 'get("a")', '.a'),
    ("default", None, "default(42)", ". // 42"),
    ("abs", -42, "abs()", "abs"),
    ("starts_with", "abc" * 10000, 'starts_with("abc")', 'startswith("abc")'),
    ("ends_with", "abc" * 10000, 'ends_with("abc")', 'endswith("abc")'),
]
for case, value, expression, jq in cases:
    data = json.dumps(value).encode()
    commands = [("rod", [rod, "-i", "json", "-o", "json", "-c", expression]), ("jq", ["jq", "-c", jq]), ("jaq", ["jaq", "-c", jq])]
    expected = json.loads(subprocess.run(commands[1][1], input=data, capture_output=True, check=True, timeout=30).stdout)
    for sample in range(1, 8):
        rng.shuffle(commands)
        for engine, command in commands:
            start = time.perf_counter_ns()
            result = subprocess.run(command, input=data, capture_output=True, check=True, timeout=30)
            elapsed = time.perf_counter_ns() - start
            if json.loads(result.stdout) != expected:
                raise RuntimeError(f"{case}/{engine}: output mismatch")
            writer.writerow([case, engine, sample, elapsed])
