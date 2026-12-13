#!/bin/sh
set -eu
exec "${0%/*}/.venv/bin/strip-tags" "$@"

