#!/usr/bin/env python3
"""Verify the frozen public csv-diff oracle observations from a fresh checkout."""

import argparse
import base64
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
import tomllib


STUDY = Path(__file__).resolve().parents[1] / "case-studies" / "csv-diff"
CONFIG = STUDY / "ferrify.toml"
FROZEN = STUDY / "oracle.json"


def capture(config):
    fixtures = STUDY / config["fixtures_dir"]
    files = [CONFIG, STUDY / "upstream.lock", STUDY / "requirements.lock"]
    files.extend(sorted(path for path in fixtures.rglob("*") if path.is_file()))
    identities = {
        path.relative_to(STUDY).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
        for path in files
    }

    reference = config["reference"]["argv"]
    executable = STUDY / reference[0]
    observations = []
    for case in config["cases"]:
        arguments = [
            arg.replace("{{fixtures}}", str(fixtures))
            for arg in [*reference[1:], *case["args"]]
        ]
        with tempfile.TemporaryDirectory(prefix="ferrify-oracle-") as cwd:
            result = subprocess.run(
                [executable, *arguments],
                cwd=cwd,
                env=config["environment"],
                stdin=subprocess.DEVNULL,
                capture_output=True,
                timeout=case.get("timeout_ms", config["timeout_ms"]) / 1000,
                check=False,
            )
        if result.returncode < 0:
            raise SystemExit(f"Reference terminated by signal in {case['id']}")
        if max(len(result.stdout), len(result.stderr)) > config["max_output_bytes"]:
            raise SystemExit(f"Reference exceeded output cap in {case['id']}")
        if case["stdout_mode"] == "json":
            json.loads(result.stdout)
        observations.append(
            {
                "id": case["id"],
                "exit": result.returncode,
                "stdout_base64": base64.b64encode(result.stdout).decode("ascii"),
                "stderr_base64": base64.b64encode(result.stderr).decode("ascii"),
            }
        )
    return {"schema_version": 1, "files_sha256": identities, "observations": observations}


def compare(expected, actual):
    if expected["schema_version"] != actual["schema_version"]:
        raise SystemExit("Frozen oracle schema differs")
    if expected["files_sha256"] != actual["files_sha256"]:
        raise SystemExit("Frozen public config, lockfiles, or fixtures differ")
    before = {case["id"]: case for case in expected["observations"]}
    after = {case["id"]: case for case in actual["observations"]}
    if expected["observations"] != actual["observations"]:
        differences = sorted(case for case in before.keys() | after if before.get(case) != after.get(case))
        detail = ", ".join(differences) or "case order"
        raise SystemExit(f"Frozen oracle observations differ: {detail}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--freeze", action="store_true", help="create the original freeze once")
    args = parser.parse_args()
    if args.freeze and FROZEN.exists():
        raise SystemExit(f"Frozen oracle already exists: {FROZEN}")

    with CONFIG.open("rb") as stream:
        config = tomllib.load(stream)
    if args.freeze:
        expected = capture(config)
        compare(expected, capture(config))
        with FROZEN.open("x", encoding="utf-8", newline="\n") as stream:
            json.dump(expected, stream, indent=2, ensure_ascii=False)
            stream.write("\n")
    else:
        with FROZEN.open(encoding="utf-8") as stream:
            expected = json.load(stream)
        compare(expected, capture(config))
    print(f"Matched {len(expected['observations'])} frozen upstream observations")


if __name__ == "__main__":
    main()
