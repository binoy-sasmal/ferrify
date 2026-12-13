#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

fn command(root: &Path, arguments: &[&str]) -> Command {
    let mut process = Command::new(env!("CARGO_BIN_EXE_ferrify"));
    process.current_dir(root).args(arguments);
    process
}

fn invoke(root: &Path, arguments: &[&str], code: i32) -> Output {
    let output = command(root, arguments).output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(code),
        "{:?}: {} {}",
        arguments,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn put(root: &Path, path: &str, bytes: impl AsRef<[u8]>) {
    fs::write(root.join(path), bytes).unwrap();
}

fn program(root: &Path, path: &str, body: &str) {
    put(root, path, format!("#!/usr/bin/python3\n{body}\n"));
    fs::set_permissions(root.join(path), fs::Permissions::from_mode(0o755)).unwrap();
}

fn config(root: &Path, split: &str, total: usize) {
    fs::create_dir(root.join(format!("{split}-fixtures"))).unwrap();
    let mut config = format!(
        r#"
schema_version = 1
results_dir = "{split}-results"
fixtures_dir = "{split}-fixtures"
timeout_ms = 3000
max_output_bytes = 10000
jobs = 1
{}
[reference]
argv = ["reference"]
[candidate]
argv = ["candidate"]
"#,
        if split == "bench" {
            "primary_workload = \"bench-0\""
        } else {
            ""
        }
    );
    let kind = if split == "bench" {
        "workloads"
    } else {
        "cases"
    };
    for number in 0..total {
        config.push_str(&format!(
            r#"
[[{kind}]]
id = "{split}-{number}"
args = ["{split}-{number}"]
required = true
stdout_mode = "exact"
"#
        ));
    }
    put(root, &format!("{split}.toml"), config);
}

fn init(root: &Path) {
    config(root, "public", 2);
    config(root, "bench", 1);
    config(root, "holdout", 15);
    program(
        root,
        "reference",
        "import time,sys\na=bytearray(28*1024*1024)\ntime.sleep(.04)\nprint(sys.argv[1])",
    );
    program(root, "candidate", "print('wrong')");
    let output = invoke(
        root,
        &["workflow", "fingerprint", "--config", "holdout.toml"],
        0,
    );
    let commitment: String = serde_json::from_slice(&output.stdout).unwrap();
    fs::rename(root.join("holdout.toml"), root.join("withheld.toml")).unwrap();
    put(
        root,
        "workflow.toml",
        format!(
            r#"
schema_version = 1
run_id = "simulation"
host = "codex"
source_revision = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
public_config = "public.toml"
benchmark_config = "bench.toml"
holdout_config = "holdout.toml"
holdout_commitment = "{commitment}"
minimum_speedup = 1.01
minimum_rss_reduction_pct = 1.0
"#
        ),
    );
    invoke(
        root,
        &[
            "workflow",
            "init",
            "--config",
            "workflow.toml",
            "--run",
            "run",
        ],
        0,
    );
}

fn next(root: &Path) -> Value {
    serde_json::from_slice(&invoke(root, &["workflow", "next", "--run", "run"], 0).stdout).unwrap()
}

fn claim(root: &Path, phase: &str) -> Value {
    let task = next(root);
    assert_eq!(task["phase"], phase);
    serde_json::from_slice(
        &invoke(
            root,
            &[
                "workflow",
                "claim",
                "--run",
                "run",
                "--task",
                task["task_id"].as_str().unwrap(),
            ],
            0,
        )
        .stdout,
    )
    .unwrap()
}

fn handoff(root: &Path, task: &Value, options: &[&str]) -> Value {
    let evidence: Vec<_> = options
        .iter()
        .map(|name| {
            json!({
                "path": name, "sha256": ferrify::provenance::hash_file(&root.join(name)).unwrap()
            })
        })
        .collect();
    json!({
        "schema_version":1, "run_id":task["run_id"], "task_id":task["task_id"],
        "attempt":task["attempt"], "role":task["role"], "contract_id":task["contract_id"],
        "candidate_id":task["candidate_id"], "status":"passed", "summary":"Simulated fixture, no host execution",
        "evidence":evidence,
    })
}

fn submit(root: &Path, result: &Value, code: i32) -> Output {
    put(root, "result.json", serde_json::to_vec(result).unwrap());
    invoke(
        root,
        &[
            "workflow",
            "submit",
            "--run",
            "run",
            "--result",
            "result.json",
        ],
        code,
    )
}

fn analysis(root: &Path) {
    put(
        root,
        "analysis.json",
        r#"{"source_revision":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","scope":"copy argument","license":"test fixture","plan":"compare output"}"#,
    );
    let task = claim(root, "analyze");
    submit(root, &handoff(root, &task, &["analysis.json"]), 0);
}

#[test]
fn completes_a_simulated_repair_using_real_engine_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    init(root);
    analysis(root);
    for (phase, artifacts) in [
        ("prepare", &[][..]),
        ("implement", &["candidate"][..]),
        ("verify", &[][..]),
    ] {
        let task = claim(root, phase);
        submit(root, &handoff(root, &task, artifacts), 0);
    }
    let task = claim(root, "repair");
    assert_eq!(task["counterexamples"].as_array().unwrap().len(), 2);
    program(root, "candidate", "import sys\nprint(sys.argv[1])");
    submit(root, &handoff(root, &task, &["candidate"]), 0);
    for phase in ["verify", "baseline", "optimize", "reverify", "benchmark"] {
        let task = claim(root, phase);
        let artifacts = if phase == "optimize" {
            &["candidate"][..]
        } else {
            &[][..]
        };
        submit(root, &handoff(root, &task, artifacts), 0);
    }
    let task = claim(root, "review");
    fs::rename(root.join("withheld.toml"), root.join("holdout.toml")).unwrap();
    put(
        root,
        "review.json",
        serde_json::to_vec(&json!({"candidate_id":task["candidate_id"], "findings":[]})).unwrap(),
    );
    fs::create_dir(root.join("holdout-results")).unwrap();
    let first_pass = "holdout-results/verification.json";
    put(root, first_pass, b"previous first-pass bytes");
    let failed = submit(root, &handoff(root, &task, &["review.json"]), 2);
    assert!(String::from_utf8_lossy(&failed.stderr).contains("preserve the first pass"));
    assert_eq!(
        fs::read(root.join(first_pass)).unwrap(),
        b"previous first-pass bytes"
    );
    fs::remove_file(root.join(first_pass)).unwrap();
    submit(root, &handoff(root, &task, &["review.json"]), 0);
    let task = claim(root, "finalize");
    let public_evidence = "public-results/verification.json";
    let original = fs::read(root.join(public_evidence)).unwrap();
    put(root, public_evidence, b"replacement evidence");
    let failed = submit(root, &handoff(root, &task, &[]), 2);
    assert!(String::from_utf8_lossy(&failed.stderr).contains("evidence changed since Reverify"));
    put(root, public_evidence, original);
    let receipt = fs::read_dir(root.join("run"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("reverify-")
        })
        .unwrap();
    let bytes = fs::read(&receipt).unwrap();
    fs::write(&receipt, b"tampered receipt").unwrap();
    let failed = submit(root, &handoff(root, &task, &[]), 2);
    assert!(String::from_utf8_lossy(&failed.stderr).contains("receipt changed since Reverify"));
    fs::write(receipt, bytes).unwrap();

    let task_id = task["task_id"].as_str().unwrap();
    let orphan = format!("run/{task_id}-a1-final-gate.json");
    put(root, &orphan, b"interrupted attempt");
    invoke(
        root,
        &[
            "workflow",
            "resume",
            "--run",
            "run",
            "--abandon",
            "test interrupted final gate",
        ],
        0,
    );
    let retry = claim(root, "finalize");
    assert_eq!(retry["attempt"], 2);
    submit(root, &handoff(root, &task, &[]), 2);
    let output = submit(root, &handoff(root, &retry, &[]), 0);
    let state: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(state["status"], "complete");
    assert_eq!(state["repairs"], 1);
    assert_eq!(state["optimisations"], 1);
    assert_eq!(fs::read(root.join(orphan)).unwrap(), b"interrupted attempt");
    let path = root.join(format!("run/{task_id}-a2-final-gate.json"));
    let report: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert!(
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|check| check["status"] == "passed")
    );
}

#[test]
fn protects_claims_artifacts_and_authoritative_state() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    init(root);
    invoke(
        root,
        &[
            "workflow",
            "claim",
            "--run",
            "run",
            "--task",
            "implement-001",
        ],
        2,
    );
    let task = next(root);
    let id = task["task_id"].as_str().unwrap();
    let args = ["workflow", "claim", "--run", "run", "--task", id];
    let mut first = command(root, &args).spawn().unwrap();
    let mut second = command(root, &args).spawn().unwrap();
    let mut codes = [
        first.wait().unwrap().code().unwrap(),
        second.wait().unwrap().code().unwrap(),
    ];
    codes.sort_unstable();
    assert_eq!(codes, [0, 2]);
    put(root, "analysis.json", b"{}");
    let old = handoff(root, &task, &["analysis.json"]);
    invoke(
        root,
        &[
            "workflow",
            "resume",
            "--run",
            "run",
            "--abandon",
            "test abandoned writer",
        ],
        0,
    );
    let task = claim(root, "analyze");
    assert_eq!(task["attempt"], 2);
    submit(root, &old, 2);
    let mut forged = handoff(root, &task, &["analysis.json"]);
    forged["role"] = json!("reviewer");
    submit(root, &forged, 2);
    submit(root, &handoff(root, &task, &[]), 2);
    let tampered = handoff(root, &task, &["analysis.json"]);
    put(root, "analysis.json", b"changed");
    submit(root, &tampered, 2);
    put(root, "run/state.json", b"corrupt");
    invoke(root, &["workflow", "resume", "--run", "run"], 2);
}
