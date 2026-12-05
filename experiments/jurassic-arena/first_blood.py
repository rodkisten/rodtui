"""Mede primeira linha visível com stdin aberto e prazo limitado."""
import csv
import os
import selectors
import subprocess
import sys
import time
from pathlib import Path

rod = str(Path(sys.argv[1]).resolve())
writer = csv.writer(sys.stdout)
writer.writerow(["engine", "sample", "first_line_ns", "status"])
commands = [
    ("rod", [rod, "-i", "ndjson", "-o", "raw", "-s", "map(.id)"]),
    ("rod_buffered", [rod, "-i", "ndjson", "-o", "raw", "-s", "--buffered", "map(.id)"]),
    ("jq", ["jq", "--unbuffered", "-r", ".id"]),
    ("jaq", ["jaq", "-r", ".id"]),
]
for sample in range(1, 8):
    for engine, command in commands:
        start = time.perf_counter_ns()
        with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            try:
                proc.stdin.write(b'{"id":42}\n')
                proc.stdin.flush()
                output = bytearray()
                deadline = time.monotonic() + 2
                with selectors.DefaultSelector() as selector:
                    selector.register(proc.stdout, selectors.EVENT_READ)
                    while b"\n" not in output:
                        remaining = deadline - time.monotonic()
                        if remaining <= 0 or not selector.select(remaining):
                            break
                        chunk = os.read(proc.stdout.fileno(), 4096)
                        if not chunk:
                            break
                        output.extend(chunk)
                elapsed = time.perf_counter_ns() - start
                # Fecha stdin apenas após observar a saída ou atingir o prazo.
                tail, stderr = proc.communicate(timeout=5)
                if proc.returncode or bytes(output) + tail != b"42\n":
                    raise RuntimeError(f"{engine}: invalid output {stderr!r}")
                visible = b"\n" in output
                writer.writerow([engine, sample, elapsed if visible else "", "visible" if visible else "not_visible_within_2s"])
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
