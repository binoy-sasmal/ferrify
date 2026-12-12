#!/usr/bin/env python3
"""Create the separate seeded csv-diff development corpus."""

import csv
import hashlib
import io
import json
from pathlib import Path
import random
import tomllib


ROOT = Path(__file__).resolve().parent
SEED = 126071
COUNT = 120
CELLS = ["", "alpha", "café", "雪", 'a "quote"', "a,b", "tab\there", "line\nbreak", " leading "]


def encoded_table(headers, rows, delimiter):
    output = io.StringIO(newline="")
    writer = csv.writer(output, delimiter=delimiter, lineterminator="\n")
    writer.writerow(headers)
    writer.writerows([row[column] for column in headers] for row in rows)
    return output.getvalue().encode("utf-8")


def case(rng, index):
    headers = ["id", "description", "status", "note"]
    before = [
        {"id": f"{item:03}", **{column: rng.choice(CELLS) for column in headers[1:]}}
        for item in range(rng.randint(4, 12))
    ]
    after = [row.copy() for row in before]
    after_headers = headers.copy()
    operation = index % 6
    if operation in (1, 4):
        after[0]["description"] += " edited"
        after[1]["status"] = rng.choice(CELLS)
    if operation in (2, 4):
        after.pop(2)
        after.insert(1, dict(id="new", description="added", status="", note=rng.choice(CELLS)))
    if operation == 3:
        after_headers[2] = "new field"
        for row in after:
            row["new field"] = rng.choice(CELLS)
    if operation == 5:
        after.append({**after[0], "note": "second value"})
        before.append(before[1].copy())
    if index % 4 in (1, 2):
        rng.shuffle(after_headers)
        rng.shuffle(after)

    kind = "tsv" if (index // 2) % 2 else "csv"
    delimiter = "\t" if kind == "tsv" else ","
    identifier = f"seeded-{index:03}"
    files = {
        f"{identifier}-before.{kind}": encoded_table(headers, before, delimiter),
        f"{identifier}-after.{kind}": encoded_table(after_headers, after, delimiter),
    }
    args = [f"{{{{fixtures}}}}/{name}" for name in files]
    args.append(f"--format={kind}")
    if (index // 3) % 3:
        args.append("--key=id")
    mode = "json" if index % 2 else "exact"
    if mode == "json":
        args.append("--json")
    return files, (identifier, args, mode)


def config_header():
    with (ROOT.parent / "ferrify.toml").open("rb") as file:
        public = tomllib.load(file)
    lines = [
        'schema_version = 1',
        'results_dir = "results"',
        'fixtures_dir = "fixtures"',
        f'timeout_ms = {public["timeout_ms"]}',
        f'max_output_bytes = {public["max_output_bytes"]}',
        f'jobs = {public["jobs"]}',
    ]
    for role in ("reference", "candidate"):
        argv = public[role]["argv"]
        lines += ["", f"[{role}]", f"argv = {json.dumps(['../' + argv[0], *argv[1:]])}"]
        if "inputs" in public[role]:
            inputs = ["../" + path for path in public[role]["inputs"]]
            lines.append(f"inputs = {json.dumps(inputs)}")
    lines += ["", "[environment]"]
    lines.extend(f"{key} = {json.dumps(value)}" for key, value in public["environment"].items())
    return lines


def write_artifact(path, content):
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists():
        if path.read_bytes() != content:
            raise SystemExit(f"Existing generated path has different bytes: {path}")
    else:
        with path.open("xb") as file:
            file.write(content)


def generate():
    rng = random.Random(SEED)
    lines = config_header()
    outputs = {}
    for index in range(COUNT):
        fixtures, (identifier, args, mode) = case(rng, index)
        outputs.update({f"fixtures/{name}": content for name, content in fixtures.items()})
        lines += [
            "", "[[cases]]", f'id = "{identifier}"', f"args = {json.dumps(args)}",
            f'stdout_mode = "{mode}"', "required = true",
        ]
    outputs["ferrify.toml"] = ("\n".join(lines) + "\n").encode("utf-8")
    return outputs


def lock_bytes(outputs):
    hashes = {name: hashlib.sha256(content).hexdigest() for name, content in sorted(outputs.items())}
    lock = {"seed": SEED, "cases": COUNT, "sha256": hashes}
    return (json.dumps(lock, indent=2) + "\n").encode("utf-8")


def main():
    outputs = generate()
    if (ROOT / "corpus.lock.json").read_bytes() != lock_bytes(outputs):
        raise SystemExit("Generated case manifest differs from corpus.lock.json")
    for name, content in outputs.items():
        write_artifact(ROOT / name, content)
    print(f"Reproduced {COUNT} seeded cases (seed {SEED})")


if __name__ == "__main__":
    main()
