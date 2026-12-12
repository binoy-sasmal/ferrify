# csv-diff 1.2 compatibility contract

The original is Simon Willison’s csv-diff 1.2 at commit `26903b74eefcd65be761810f51b0e55c033bde66`. The reference ran with CPython 3.12.3, Click 8.1.8, dictdiffer 0.9.0, `LC_ALL=C.UTF-8`, `TZ=UTC`, and `PYTHONHASHSEED=0`. Use the versions and checksums in [upstream.lock](upstream.lock) and [requirements.lock](requirements.lock). The Rust executable is `csv-diff-rs` and uses `csv-diff` as the display name for the frozen help, version, and usage messages. [Pinned release source](https://github.com/simonw/csv-diff/tree/26903b74eefcd65be761810f51b0e55c033bde66)

| Upstream behavior | v0.1 scope | Public coverage |
| --- | --- | --- |
| Two file operands `PREVIOUS CURRENT` | Required for readable regular files, including quoted paths as single argv items | CSV and TSV pairs, filenames containing spaces, directory, dash, and absent paths |
| `--key KEY` and `--key=KEY` | Required. A keyed row uses the named field’s string value. Duplicate keys keep the last row’s values at the first key’s insertion position. | Explicit alternate keys, empty values, leading zeros, renamed keys, duplicate keys |
| Omitted or empty `--key` | Required. Identity uses the entire row without regard to header order. Identical duplicate rows collapse and a changed row becomes an addition and a removal. | Default and empty key, duplicates, mixed changes |
| Auto-detection | Required for ordinary comma, tab, and semicolon files with unambiguous delimiters, per file. Includes the normal consistent leading-space dialect. | CSV and TSV, mixed input types, semicolon, consistent space after comma |
| `--format csv` and `--format tsv` | Required. Explicit mode fixes the delimiter for both files and preserves initial spaces. | Explicit CSV and TSV, quoted embedded comma and tab, CRLF |
| `--format json` | Stretch, outside the acceptance scope | — |
| `--json` | Required. Full structured result with string cell values and an ordered array for each diff section. JSON schema cases allow up to one added and one removed column per pair. | No change, additions, removals, updates, schema-only differences, and mixed results |
| Default text output | Required. Exact UTF-8 bytes, section layout, and final newline, including the single newline for no changes. Text can report multiple added or removed columns. | Text pairs for row changes, no change, and multi-column changes |
| `--singular TEXT`, `--plural TEXT` | Required for text row counts | One removal and multiple changes and additions |
| `--show-unchanged` | Stretch, outside the acceptance scope | — |
| `--extra KEY TEMPLATE` | Stretch, outside the acceptance scope | — |
| `--help`, `--version` | Required at the top level, including the upstream list of flags and usage | Exact output and exit status |
| Argument and path errors | Required for the specified diagnostics. Click reports usage errors on stderr and exits 2. | Missing operand, missing file, directory, dash, unknown option, invalid format, missing value, extra positional argument, flag with attached value |
| Python library or Docker wrapper | Outside the CLI acceptance scope | — |

Supported tabular data is UTF-8 with distinct headings and at least one data row in each file. Include comma and tab inside quoted values, doubled quotes, embedded line breaks, CRLF, missing final newline, empty cells, dotted headings, and Unicode without normalization. The one public surplus-field case captures upstream’s behavior of ignoring trailing fields beyond the headings. Empty or header-only files, short or malformed records, duplicate headings, invalid UTF-8, unavailable keys, and forced delimiters that make a required key unavailable are excluded from output parity. Several of these trigger uncaught Python exceptions with interpreter- and path-dependent tracebacks. Ambiguous dialect inference, atypical quoting dialects, and filesystem side effects are outside the measured scope.

Added and changed rows follow current-file key order. Removals follow previous-file key order. A surviving key whose only differences are in added or removed columns has no row change. Text renders changed fields in previous header order, renders complete added and removed rows in their own file’s header order, and sorts column names for display. In JSON, the upstream column arrays derive from Python sets. Multiple columns added on one side or removed on one side can acquire a different order with a different Python runtime or hash seed. The contract excludes those JSON cases before freezing and covers the behavior with exact text cases. [Upstream loading, comparison, and rendering](https://github.com/simonw/csv-diff/blob/26903b74eefcd65be761810f51b0e55c033bde66/csv_diff/__init__.py)

## Frozen public acceptance

The public manifest contains 48 required cases over 39 input files. There are 23 structural JSON and 25 exact stdout cases. Exit status and stderr always compare exactly. JSON ignores object-key order and representation whitespace while preserving array order, multiplicity, types, and values. Every ordered array and every field participates in the comparison. Success and usage cases are all required.

Fixtures were authored for Ferrify. Upstream tests informed coverage for text labels, dotted headings, semicolon detection, delimiter overrides, and extra fields. The original source and tests remain in the pinned local checkout. The release tree includes an Apache-2.0 LICENSE and no separate NOTICE. Its unchanged license is included in [licenses/csv-diff-1.2.txt](licenses/csv-diff-1.2.txt). [Upstream CLI tests](https://github.com/simonw/csv-diff/blob/26903b74eefcd65be761810f51b0e55c033bde66/tests/test_cli.py)

[oracle.json](oracle.json) contains the original exit statuses and lossless stdout and stderr plus SHA-256 digests of the config, every fixture, and both dependency locks. Two original runs agreed byte-for-byte before this artifact was created. To check a fresh checkout, bootstrap the original and replay the artifact. Ferrify’s own snapshot also binds the executable launcher and selected source files. Re-record that operational snapshot if the checkout moves because the installed launcher embeds its virtual environment’s absolute path.

```bash
bash scripts/bootstrap-reference.sh
python3 scripts/check-reference-freeze.py
target/release/ferrify record --config case-studies/csv-diff/ferrify.toml
target/release/ferrify verify --config case-studies/csv-diff/ferrify.toml
```

The scope and public corpus establish tested compatibility for these cases. No case is eligible for a pass on the basis of an excluded flag, unmatched diagnostics, or skipped execution.
