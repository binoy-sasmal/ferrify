#!/usr/bin/env python3
"""Generate and verify the deterministic Ferrify csv-diff benchmark CSVs."""

import csv
import hashlib
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"
LOCK = ROOT / "workloads.lock.json"
SEED = 8021
FIELDS = ("id", "name", "region", "volume", "group", "note", "day", "active")
WORKLOADS = (("unchanged-1k", 1_000, False), ("mixed-10k", 10_000, True), ("mixed-100k", 100_000, True))


def values(row_id, changed=False):
    digest = hashlib.sha256(f"{SEED}:{row_id}".encode("ascii")).hexdigest()
    region = ("Europe", "Asia", "Africa", "Americas")[int(digest[0], 16) % 4]
    note = ('quoted, "value"', "Göteborg", "東京", "")[int(digest[1], 16) % 4]
    day = 1 + int(digest[2:4], 16) % 28
    return (
        row_id, f"record-{digest[:12]}", region, int(digest[4:8], 16) + changed,
        f"group-{digest[8:10]}", note, f"2024-06-{day:02d}", digest[10] < "8",
    )


def write_rows(path, rows):
    with path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(FIELDS)
        writer.writerows(rows)
    with path.open("rb") as handle:
        return {"bytes": path.stat().st_size, "sha256": hashlib.file_digest(handle, "sha256").hexdigest()}


def after_rows(count, mixed):
    for row_id in range(count):
        if not mixed or row_id % 100 != 1:
            yield values(row_id, mixed and row_id % 100 in (2, 3))
    if mixed:
        for row_id in range(count, count + count // 100):
            yield values(row_id)


def main():
    DATA.mkdir(exist_ok=True)
    evidence = {"generator_version": 1, "seed": SEED, "columns": list(FIELDS), "workloads": {}}
    for name, count, mixed in WORKLOADS:
        before = write_rows(DATA / f"{name}-before.csv", (values(i) for i in range(count)))
        after = write_rows(DATA / f"{name}-after.csv", after_rows(count, mixed))
        changes = count // 100 if mixed else 0
        evidence["workloads"][name] = {
            "before": before, "after": after, "rows_per_file": count,
            "added": changes, "removed": changes, "updated": 2 * changes,
        }
    manifest = json.dumps(evidence, indent=2, ensure_ascii=False) + "\n"
    if manifest != LOCK.read_text(encoding="utf-8"):
        raise SystemExit("Generated benchmark workloads differ from workloads.lock.json")
    (DATA / "manifest.json").write_text(manifest, encoding="utf-8", newline="\n")
    print(f"Reproduced {len(WORKLOADS)} frozen workload pairs in {DATA}")


if __name__ == "__main__":
    main()
