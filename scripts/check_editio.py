"""Audit the recorded browser samples and independently measure a production Web build."""
import argparse
import gzip
import json
import math
from pathlib import Path
from statistics import median


def gate(key, value, limit):
    if not math.isfinite(value) or not 0 < value <= limit:
        raise SystemExit(f"{key} outside budget: {value} (limit {limit})")
    print(f"{key}: {value} <= {limit}")


def audit(dist, measurements, web):
    samples = json.loads(measurements.read_bytes())
    paired = json.loads(web.read_bytes())
    final = samples["editio"]
    if not (samples["legacy"]["browser"] == final["browser"] == paired["browser"]):
        raise SystemExit("Baseline and candidate must use the same browser")
    for key, count, limit in [("cold", 5, 230), ("warm", 5, 125), ("short", 12, 60),
                              ("long", 12, 85), ("heap", 7, 9000000)]:
        for group in (samples["legacy"], final):
            values = group[key]
            if len(values) != count or any(not math.isfinite(v) or v <= 0 for v in values):
                raise SystemExit("Invalid or missing samples for " + key)
        gate(key, final[key][-1] if key == "heap" else median(final[key]), limit)
    tail = final["heap"][-3:]
    if max(tail) - min(tail) > 2_000_000:
        raise SystemExit("Heap growth above budget")
    gate("new", final["new"], 450)
    gate("parallel", paired["parallel_ms"], 120)
    gate("month", paired["month_ms"], 180)
    for size, limit in [("1000", 1500), ("10000", 5000)]:
        row = samples["scale"][size]
        gate("search " + size, row["search"], limit)
        gate("opening " + size, row["opening"], 450)
        gate("month " + size, row["month"], 180)
    files = {p.relative_to(dist).as_posix(): p.read_bytes() for p in dist.rglob("*") if p.is_file()}
    for name in ("sw.js", "index.html", "icon-192.png", "icon-512.png", "manifest.webmanifest"):
        if not files.get(name):
            raise SystemExit("Missing shell resource " + name)
    for component in ("index", "Writer", "Studio", "Reading"):
        if not any(k.startswith("assets/" + component + "-") and k.endswith(".js") for k in files):
            raise SystemExit("Missing separate chunk " + component)
    total = sum(len(gzip.compress(payload, mtime=0)) for payload in files.values())
    gate("Web bytes", sum(map(len, files.values())), 700000)
    gate("Web gzip bytes", total, 196115)
    print("gzip change vs v0.4.2:", total - samples["legacy"]["gzip"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dist", type=Path)
    parser.add_argument("--measurements", type=Path, default=Path("docs/editio/performance.json"))
    parser.add_argument("--web", type=Path, default=Path("docs/editio/web.json"))
    args = parser.parse_args()
    audit(args.dist, args.measurements, args.web)
