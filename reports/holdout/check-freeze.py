#!/usr/bin/env python3
"""Check the pre-implementation manifest and exact replayed oracle observations."""

import argparse
import hashlib
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parent
SEAL = "42c76eb3b1417ee550a3dc8263b7f4d336ec8b766b4c5a66c07cc9c0eb83fe90"
SNAPSHOT = "results/reference.json"
SEALED_REFERENCE = ROOT / "sealed-reference.json"


def sha256(contents):
    return hashlib.sha256(contents).hexdigest()


def observations(path):
    evidence = json.loads(path.read_bytes())
    if evidence["schema_version"] != 1:
        raise SystemExit(f"Unexpected reference evidence schema in {path}")
    return evidence["content"]["cases"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compare", type=Path, help="compare a new operational reference snapshot")
    args = parser.parse_args()
    seal = (ROOT / "freeze.sha256").read_bytes()
    if sha256(seal) != SEAL:
        raise SystemExit("The independent manifest differs from the original seal")

    entries = [line.split("  ", 1) for line in seal.decode("ascii").splitlines()]
    expected_names = {"ferrify.toml", "policy.md", SNAPSHOT}
    expected_names.update(
        path.relative_to(ROOT).as_posix() for path in (ROOT / "cases").rglob("*") if path.is_file()
    )
    if len(entries) != len(expected_names) or {name for _, name in entries} != expected_names:
        raise SystemExit("Frozen and local case inventories differ")
    for digest, name in entries:
        path = SEALED_REFERENCE if name == SNAPSHOT else ROOT / name
        if sha256(path.read_bytes()) != digest:
            raise SystemExit(f"Unmatched frozen SHA-256 for {name}")

    sealed = observations(SEALED_REFERENCE)
    if len(sealed) != 22 or len({case["id"] for case in sealed}) != 22:
        raise SystemExit("Unexpected frozen observation count")
    if args.compare and observations(args.compare) != sealed:
        raise SystemExit("Replayed oracle differs from the 22 sealed observations")
    print(f"Verified {len(entries)} frozen digests and {len(sealed)} oracle observations")


if __name__ == "__main__":
    main()
