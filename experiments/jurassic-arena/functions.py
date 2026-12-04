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
    ("regex_test", "rod-42", 'test("\\\\d+")', 'test("\\\\d+")'),
    ("regex_match", "rod-42", 'match("\\\\d+")', 'match("\\\\d+").string'),
    ("regex_match_all", "a1 b22 c333", 'match_all("\\\\d+")', '[match("\\\\d+";"g").string]'),
    ("regex_capture", "2026-12", 'capture("(?<year>\\\\d{4})-(?<month>\\\\d{2})")', 'capture("(?<year>\\\\d{4})-(?<month>\\\\d{2})")'),
    ("regex_replace", "a1 b22", 'regex_replace("\\\\d+", "#")', 'gsub("\\\\d+";"#")'),
    ("regex_split", "a, b,c", 'regex_split(",\\\\s*")', '[splits(",\\\\s*")]'),
    ("math_round", 2.6, "round()", "round"),
    ("math_floor", -2.1, "floor()", "floor"),
    ("math_ceil", -2.9, "ceil()", "ceil"),
    ("math_sqrt", 81, "sqrt()", "sqrt"),
    ("math_pow", 2, "pow(8)", "pow(.;8)"),
    ("math_min", [7,1,9,3], "min()", "min"),
    ("math_max", [7,1,9,3], "max()", "max"),
    ("math_range", 1, "range(10, 2)", "[range(.;10;2)]"),
    ("substring", "🦀éabc", "substring(0, 2)", ".[0:2]"),
    ("index_of", "abcabc", 'index_of("bc")', 'index("bc")'),
    ("last_index_of", "abcabc", 'last_index_of("bc")', 'rindex("bc")'),
    ("repeat", "abc", "repeat(100)", ". * 100"),
    ("trim_start", "  abc ", "trim_start()", 'sub("^ +"; "")'),
    ("trim_end", " abc  ", "trim_end()", 'sub(" +$"; "")'),
    ("chars", "🦀éabc", "chars()", "explode | map([.] | implode)"),
    ("lines", "a\nb", "lines()", 'split("\\n")'),
    ("capitalize", "abc", "capitalize()", '.[0:1] | ascii_upcase + "bc"'),
    ("pad_start", "7", 'pad_start(3,"0")', '"00" + .'),
    ("pad_end", "7", 'pad_end(3,"0")', '. + "00"'),
    ("replace_first", "abcabc", 'replace_first("a","x")', 'sub("a";"x")'),
    ("first", [1,2,3], "first()", ".[0]"),
    ("last", [1,2,3], "last()", ".[-1]"),
    ("at", [1,2,3], "at(1)", ".[1]"),
    ("slice", list(range(10000)), "slice(100, 9000)", ".[100:9000]"),
    ("flatten", [[1,2],[3,[4]]], "flatten()", "flatten(1)"),
    ("compact", [None,False,0,1], "compact()", "map(select(. != null))"),
    ("unique", [3,1,3,2], "unique()", "reduce .[] as $x ([]; if index($x) == null then . + [$x] else . end)"),
    ("chunk", [1,2,3,4,5], "chunk(2)", "[range(0;length;2) as $i | .[$i:$i+2]]"),
    ("zip", [1,2,3], "zip([4,5])", "[[.[0],4],[.[1],5]]"),
    ("concat", [1,2], "concat([3,4])", ". + [3,4]"),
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
