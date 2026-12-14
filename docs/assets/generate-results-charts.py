"""Render the README charts from committed evidence using only the standard library."""

import argparse
from dataclasses import dataclass
from html import escape
import json
from pathlib import Path
from statistics import median


ASSETS = Path(__file__).resolve().parent
REPORTS = ASSETS.parents[1] / "reports"
FOLLOWUP = "strip-tags-v0.2-followup"
PAIRED = "agent-experiment"
SLATE = "#64748B"
PURPLE = "#8B5CF6"
TEAL = "#0D9488"
COPPER = "#B76E41"


@dataclass(frozen=True)
class Metrics:
    wall_ms: float
    peak_rss_kib: float


@dataclass(frozen=True)
class Benchmark:
    reference: Metrics
    candidate: Metrics
    candidate_id: str


def load_report(path):
    return json.loads((REPORTS / path).read_bytes())["content"]


def benchmark(path, workload_id):
    report = load_report(path)
    workload, = (work for work in report["workloads"] if work["id"] == workload_id)
    if report["primary_workload"] != workload_id or workload["status"] != "passed":
        raise ValueError(f"missing passing primary workload {workload_id} in {path}")

    def measure(side):
        samples = [sample for sample in workload["samples"] if sample["side"] == side]
        if len(samples) != report["runs"] or report["runs"] != 10:
            raise ValueError(f"unexpected measured sample count for {side} in {path}")
        return Metrics(median(s["wall_ns"] for s in samples) / 1e6,
                       median(s["peak_rss_kib"] for s in samples))

    return Benchmark(measure("reference"), measure("candidate"), report["binding"]["candidate_sha256"])


def passed_cases(path, expected_count, candidate_id):
    report = load_report(path)
    cases = report["cases"]
    ids = {case["id"] for case in cases if case["required"] and case["status"] == "passed"}
    if report["candidate_sha256"] != candidate_id or len(cases) != expected_count or len(ids) != expected_count:
        raise ValueError(f"expected {expected_count} passing cases for the plotted candidate in {path}")
    return ids


def reduction(original, candidate):
    return 100 * (1 - candidate / original)


def text(x, y, value, css, anchor="start"):
    return f'  <text x="{x:g}" y="{y:g}" class="{css}" text-anchor="{anchor}">{escape(value)}</text>'


def line(x1, y1, x2, y2, css):
    return f'  <line x1="{x1:g}" y1="{y1:g}" x2="{x2:g}" y2="{y2:g}" class="{css}"/>'


def canvas(title, subtitle, description, height, contents):
    return "\n".join([
        f'<svg xmlns="http://www.w3.org/2000/svg" width="960" height="{height}" viewBox="0 0 960 {height}" role="img" aria-labelledby="title description">',
        f'  <title id="title">{escape(title)}</title>',
        f'  <desc id="description">{escape(description)}</desc>',
        '  <style>',
        '    text { font-family: "Segoe UI", Arial, sans-serif; fill: #182438; }',
        '    .heading { font-size: 30px; font-weight: 700; }',
        '    .subtitle, .detail, .note { fill: #46556A; font-size: 16px; }',
        '    .panel-title { font-size: 21px; font-weight: 700; }',
        '    .label, .value { font-size: 17px; font-weight: 600; }',
        '    .value, .tick, .change { font-variant-numeric: tabular-nums; }',
        '    .tick { fill: #46556A; font-size: 14px; }',
        '    .change { fill: #573889; font-size: 19px; font-weight: 700; }',
        '    .grid { stroke: #DCE3EA; stroke-width: 1; }',
        '    .axis { stroke: #94A3B8; stroke-width: 1; }',
        '  </style>',
        f'  <rect x="1" y="1" width="958" height="{height - 2}" rx="20" fill="#FCFDFF" stroke="#DCE3EA"/>',
        text(36, 48, title, "heading"),
        text(36, 76, subtitle, "subtitle"),
        line(36, 92, 924, 92, "grid"),
        *contents,
        '</svg>',
        '',
    ])


def row_labels(rows, labels):
    for y, (name, detail) in zip(rows, labels, strict=True):
        yield text(36, y - 2, name, "label")
        yield text(36, y + 20, detail, "detail")


def panel(x, width, title, unit, rows, series, ticks, tick_label=str):
    """Draw one zero-based panel with labels at the ends of its bars."""
    end = rows[-1] + 25
    maximum = ticks[-1]
    yield text(x, 122, title, "panel-title")
    yield text(x, 144, unit, "detail")
    for tick in ticks:
        grid_x = x + width * tick / maximum
        yield line(grid_x, 156, grid_x, end, "axis" if tick == 0 else "grid")
        yield text(grid_x, end + 21, tick_label(tick), "tick", "middle")
    yield line(x, end, x + width, end, "axis")
    for y, (value, label, colour) in zip(rows, series, strict=True):
        if not 0 < value <= maximum:
            raise ValueError(f"{title} value {value} is outside the configured chart scale")
        bar = width * value / maximum
        yield f'  <rect x="{x}" y="{y - 10}" width="{bar:.2f}" height="20" rx="{min(2, bar / 2):.2f}" fill="{colour}"/>'
        yield text(x + bar + 9, y + 6, label, "value")


def migration_chart():
    cases = (
        ("csv-diff", "100k mixed rows", "release-audit/benchmarks.json", "mixed-100k", TEAL),
        ("strip-tags — Codex / HTML5 DOM", "10k articles", f"{FOLLOWUP}/codex-benchmark.json", "structured-10k", TEAL),
        ("strip-tags — Claude / buffered parser", "10k articles", f"{FOLLOWUP}/claude-benchmark.json", "structured-10k", COPPER),
    )
    rows = (182, 242, 302)
    labels, speed, memory, descriptions = [], [], [], []
    for name, workload, path, workload_id, colour in cases:
        run = benchmark(path, workload_id)
        ratio = run.reference.wall_ms / run.candidate.wall_ms
        rss = reduction(run.reference.peak_rss_kib, run.candidate.peak_rss_kib)
        labels.append((name, workload))
        speed.append((ratio, f"{ratio:.2f}×", colour))
        memory.append((rss, f"{rss:.2f}%", colour))
        descriptions.append(f"{name} on {workload}: {ratio:.2f}× speedup and {rss:.2f}% lower median peak RSS.")

    return canvas(
        "Python-to-Rust Migration Results", "Primary benchmark workload for each published migration",
        " ".join(descriptions) + " Results are relative to each original Python implementation. "
        "Compatibility claims apply to the frozen evaluation scopes.", 410,
        [*row_labels(rows, labels),
         *panel(348, 234, "Execution speedup", "Median wall time · Python ÷ Rust", rows, speed, range(0, 251, 50)),
         *panel(653, 222, "Peak memory reduction", "Median peak RSS · % lower", rows, memory, range(0, 101, 25)),
         line(36, 369, 924, 369, "grid"),
         text(36, 393, "Relative to each original Python implementation. Compatibility applies to the frozen scopes.", "note")],
    )


def paired_chart():
    standalone = benchmark(f"{PAIRED}/baseline-benchmarks.json", "mixed-100k")
    assisted = benchmark("benchmarks.json", "mixed-100k")
    standalone_public = passed_cases(f"{PAIRED}/baseline-public.json", 48, standalone.candidate_id)
    assisted_public = passed_cases("public-verification.json", 48, assisted.candidate_id)
    standalone_holdout = passed_cases(f"{PAIRED}/baseline-holdout.json", 22, standalone.candidate_id)
    assisted_holdout = passed_cases("holdout/first-pass/verification.json", 22, assisted.candidate_id)
    if standalone_public != assisted_public or standalone_holdout != assisted_holdout:
        raise ValueError("paired candidates were evaluated on different compatibility cases")

    count = len(standalone_public) + len(standalone_holdout)
    rows = (182, 242)
    roles = ("Standalone Codex agent", "Ferrify-assisted Codex agent")
    labels = [(name, f"{count}/{count} compatibility cases") for name in roles]
    time, memory, descriptions = [], [], []
    for name, result, colour in zip(roles, (standalone, assisted), (SLATE, PURPLE), strict=True):
        metrics = result.candidate
        time.append((metrics.wall_ms, f"{metrics.wall_ms:,.2f} ms", colour))
        memory.append((metrics.peak_rss_kib, f"{metrics.peak_rss_kib:,.0f} KiB", colour))
        descriptions.append(f"{name}: {metrics.wall_ms:,.2f} ms and {metrics.peak_rss_kib:,.0f} KiB.")
    time_delta = reduction(standalone.candidate.wall_ms, assisted.candidate.wall_ms)
    memory_delta = reduction(standalone.candidate.peak_rss_kib, assisted.candidate.peak_rss_kib)

    return canvas(
        "Standalone vs Ferrify-Assisted Agent", "csv-diff · v0.1 paired experiment · Rust binaries on 100k mixed rows",
        " ".join(descriptions) + f" Both passed {count}/{count} compatibility cases. The assisted binary used "
        f"{time_delta:.2f}% less time and {memory_delta:.2f}% less peak RSS in one pair measured in separate sessions.",
        367,
        [*row_labels(rows, labels),
         *panel(348, 234, "Median execution time", "Wall time · milliseconds", rows, time, range(0, 801, 200)),
         *panel(653, 222, "Median peak RSS", "Peak resident memory · KiB", rows, memory, range(0, 80001, 20000),
                lambda value: f"{value // 1000}k" if value else "0"),
         text(348, 320, f"{time_delta:.2f}% lower", "change"),
         text(653, 320, f"{memory_delta:.2f}% lower", "change"),
         line(36, 333, 924, 333, "grid"),
         text(36, 353, "One pair measured in separate sessions. Results describe the two Rust binaries.", "note")],
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare generated and committed SVG bytes")
    args = parser.parse_args()
    for filename, chart in (
        ("python-to-rust-migration-results.svg", migration_chart()),
        ("standalone-vs-ferrify-assisted-agent.svg", paired_chart()),
    ):
        output = ASSETS / filename
        rendered = chart.encode("utf-8")
        if args.check:
            if output.read_bytes() != rendered:
                parser.error(f"{output.name} differs from the generated chart")
        else:
            output.write_bytes(rendered)
        print(f"{'Checked' if args.check else 'Generated'} {output.relative_to(ASSETS.parents[1])}")


if __name__ == "__main__":
    main()
