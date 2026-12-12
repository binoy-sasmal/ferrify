#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use ferrify::evidence::Termination;
use ferrify::runner::{RunSpec, run};

fn shell(script: &str) -> RunSpec {
    RunSpec {
        argv: ["/bin/sh", "-c", script, "runner-test"]
            .into_iter()
            .map(OsString::from)
            .collect(),
        env: BTreeMap::from([("PATH".into(), "/usr/bin:/bin".into())]),
        stdin: None,
        timeout: Duration::from_secs(5),
        max_output_bytes: 256 * 1024,
    }
}

#[test]
fn captures_bytes_and_explicit_nonzero_exit() {
    let result = run(&shell("printf '\\000\\377\\n'; printf 'err' >&2; exit 17")).unwrap();
    assert_eq!(result.stdout, [0, 255, b'\n']);
    assert_eq!(result.stderr, b"err");
    assert!(matches!(result.termination, Termination::Exit(17)));
}

#[test]
fn streams_stdin_and_drains_both_outputs() {
    let input = tempfile::NamedTempFile::new().unwrap();
    fs::write(input.path(), [0xff; 128 * 1024]).unwrap();
    let mut spec = shell("head -c 131072 /dev/zero & head -c 131072 /dev/zero >&2 & wait; cat");
    spec.stdin = Some(input.path().into());
    let result = run(&spec).unwrap();
    assert_eq!(
        result.stdout,
        [[0; 128 * 1024], [0xff; 128 * 1024]].concat()
    );
    assert_eq!(result.stderr, [0; 128 * 1024]);
    assert!(matches!(result.termination, Termination::Exit(0)));
}

#[test]
fn limits_each_stream_and_accepts_exact_limit() {
    let mut spec = shell("printf '123'; printf '456' >&2");
    spec.max_output_bytes = 3;
    assert!(run(&spec).is_ok());
    for (script, stream) in [("cat /dev/zero", "stdout"), ("cat /dev/zero >&2", "stderr")] {
        let mut spec = shell(script);
        spec.max_output_bytes = 17;
        let error = run(&spec).unwrap_err();
        assert_eq!(error.kind(), "output-limit");
        assert!(error.to_string().contains(stream));
    }
}

#[test]
fn matches_signal_separately_from_exit_code() {
    for (script, signal) in [("kill -TERM $$", 15), ("kill -34 $$", 34)] {
        let result = run(&shell(script)).unwrap();
        assert_eq!(result.termination, Termination::Signal(signal));
    }
}

#[test]
fn missing_program_is_a_spawn_failure() {
    let mut spec = shell("");
    spec.argv = vec![tempfile::tempdir().unwrap().path().join("missing").into()];
    assert_eq!(run(&spec).unwrap_err().kind(), "spawn");
}

#[test]
fn sets_a_fresh_cwd_and_closed_stdin() {
    let mut spec = shell("printf '%s\\n' \"$CONTROL\"; pwd; cat");
    spec.env.insert("CONTROL".into(), "explicit".into());
    let first = run(&spec).unwrap();
    let second = run(&spec).unwrap();
    let text = std::str::from_utf8(&first.stdout).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("explicit"));
    let cwd = Path::new(lines.next().unwrap());
    assert!(cwd.is_absolute());
    assert!(!cwd.exists());
    assert!(lines.next().is_none());
    assert_ne!(first.stdout, second.stdout);
}

#[test]
fn times_out_when_a_live_process_closes_its_pipes() {
    let mut spec = shell("exec 1>&- 2>&-; exec sleep 10");
    spec.timeout = Duration::from_millis(250);
    let started = Instant::now();
    assert_eq!(run(&spec).unwrap_err().kind(), "timeout");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn times_out_when_the_direct_child_changes_process_groups() {
    let group = rustix::process::getpgrp().as_raw_nonzero().get();
    let spec = RunSpec {
        argv: [
            "/usr/bin/python3".into(),
            "-c".into(),
            "import os, sys, time; os.setpgid(0, int(sys.argv[1])); time.sleep(4)".into(),
            group.to_string().into(),
        ]
        .into(),
        timeout: Duration::from_secs(1),
        ..shell("")
    };
    let started = Instant::now();
    assert_eq!(run(&spec).unwrap_err().kind(), "timeout");
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[test]
fn pipe_held_by_a_descendant_is_subject_to_deadline_and_cleanup() {
    let pid_file = tempfile::NamedTempFile::new().unwrap();
    let mut spec = shell("sleep 10 & printf '%s\\n' \"$!\" > \"$1\"; exit 0");
    spec.argv.push(pid_file.path().into());
    spec.timeout = Duration::from_millis(750);
    let started = Instant::now();
    assert_eq!(run(&spec).unwrap_err().kind(), "timeout");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_descendant_terminated(pid_file.path());
}

#[test]
fn successful_completion_cleans_up_descendants_that_closed_the_pipes() {
    let pid_file = tempfile::NamedTempFile::new().unwrap();
    let mut spec = shell("sleep 10 </dev/null >/dev/null 2>&1 & printf '%s\\n' \"$!\" > \"$1\"");
    spec.argv.push(pid_file.path().into());
    assert!(matches!(
        run(&spec).unwrap().termination,
        Termination::Exit(0)
    ));
    assert_descendant_terminated(pid_file.path());
}

fn assert_descendant_terminated(pid_file: &Path) {
    let pid: u32 = fs::read_to_string(pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let stat = format!("/proc/{pid}/stat");
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match fs::read_to_string(&stat) {
            Ok(data) => {
                let (_, fields) = data.rsplit_once(") ").unwrap();
                // A zombie no longer executes. Its new parent owns reaping it.
                if fields.starts_with("Z ") {
                    return;
                }
            }
            // Procfs can report ESRCH if the process exits between open and read.
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound
                    || error.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error()) =>
            {
                return;
            }
            Err(error) => panic!("checking descendant {pid}: {error}"),
        }
        assert!(Instant::now() < deadline, "descendant {pid} survived");
        thread::sleep(Duration::from_millis(10));
    }
}
