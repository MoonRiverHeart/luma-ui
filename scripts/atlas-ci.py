"""Run the high-DPI workload on the Linux builder and report its observed budget."""
import csv
import os
from pathlib import Path
import resource
import subprocess

report = Path("target/atlas-2x.csv")
with report.open("w") as output:
    subprocess.run(
        ["target/release/examples/atlas", "--bench", "--scale", "2", "--frames", "120"],
        stdout=output, check=True,
    )

peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1024
with report.open(newline="") as source:
    rows = list(csv.DictReader(source))
if not rows or any(int(r["invalid"]) or int(r["frames"]) != 120 for r in rows):
    raise SystemExit("Incomplete Atlas benchmark")

total = sum(int(r["frames"]) for r in rows)
late = sum(int(r["over_5ms"]) for r in rows)
with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
    print("## Atlas · 2560 × 1680 · offscreen CPU rendering\n", file=summary)
    print(f"Peak RSS {peak:.1f} MiB · {late} of {total} frames over 5 ms\n", file=summary)
    print("| Control | Avg FPS | Min FPS | P95 ms | Max ms | Over 5 ms |", file=summary)
    print("|---|---:|---:|---:|---:|---:|", file=summary)
    for row in rows:
        print("| {control} | {avg_fps} | {min_fps} | {p95_ms} | {max_ms} | {over_5ms} |"
              .format(**row), file=summary)
if late:
    print(f"::warning::{late} of {total} Atlas frames exceeded 5 ms on this shared runner.")
