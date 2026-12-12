#!/usr/bin/env bash
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
study="$root/case-studies/csv-diff"
lock="$study/upstream.lock"
source_dir="$study/.upstream"
venv="$study/.venv"
bootstrap="$study/.bootstrap"
python=${PYTHON:-python3}

mapfile -t pin < <("$python" - "$lock" <<'PY'
import sys
import tomllib

with open(sys.argv[1], "rb") as stream:
    lock = tomllib.load(stream)
series = f"{sys.version_info.major}.{sys.version_info.minor}"
if sys.platform != "linux" or series != lock["python_series"]:
    raise SystemExit(f"Reference setup requires Linux CPython {lock['python_series']}")
for field in ("repository", "tag", "commit"):
    print(lock[field])
PY
)
if [[ ${#pin[@]} -ne 3 ]]; then
    exit 2
fi

if [[ ! -e "$source_dir" ]]; then
    git -c advice.detachedHead=false clone --quiet --depth 1 --branch "${pin[1]}" "${pin[0]}" "$source_dir"
fi
if [[ $(git -C "$source_dir" rev-parse HEAD) != "${pin[2]}" ]] ||
    [[ -n $(git -C "$source_dir" status --porcelain --untracked-files=no) ]]; then
    printf 'Expected clean reference tree at %s (%s)\n' "$source_dir" "${pin[2]}" >&2
    exit 2
fi

mkdir -p -- "$bootstrap"
pip_wheel=$("$python" - "$study/bootstrap.lock" "$bootstrap" <<'PY'
import hashlib
import sys
import tomllib
import urllib.request
from pathlib import Path

with open(sys.argv[1], "rb") as stream:
    pin = tomllib.load(stream)["pip"]
wheel = Path(sys.argv[2]) / f"pip-{pin['version']}-py3-none-any.whl"
if not wheel.exists():
    with urllib.request.urlopen(pin["url"], timeout=30) as response:
        contents = response.read()
else:
    contents = wheel.read_bytes()
if hashlib.sha256(contents).hexdigest() != pin["sha256"]:
    raise SystemExit(f"Wheel checksum mismatch: {wheel}")
if not wheel.exists():
    wheel.write_bytes(contents)
print(wheel)
PY
)

"$python" -m venv --without-pip "$venv"
PYTHONPATH="$pip_wheel" "$venv/bin/python" -s -m pip --isolated --disable-pip-version-check --no-input install \
    --index-url https://pypi.org/simple --no-cache-dir --force-reinstall \
    --require-hashes --only-binary=:all: -r "$study/requirements.lock"
PYTHONPATH="$pip_wheel" "$venv/bin/python" -s -m pip --isolated --disable-pip-version-check check

installed=$("$venv/bin/python" -B -I -c 'import csv_diff; from pathlib import Path; print(Path(csv_diff.__file__).parent)')
for source_file in __init__.py cli.py; do
    cmp -- "$source_dir/csv_diff/$source_file" "$installed/$source_file"
done
cmp -- "$source_dir/LICENSE" "$study/licenses/csv-diff-1.2.txt"

"$venv/bin/python" --version
"$venv/bin/csv-diff" --version
