use std::fs;
use std::path::Path;
use std::process::Command;

fn setup(project: &Path, host: &str, dry: bool) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ferrify"));
    command
        .args(["setup", "--host", host, "--project"])
        .arg(project);
    if dry {
        command.arg("--dry-run");
    }
    command.output().unwrap()
}

#[test]
fn renders_both_native_formats_from_the_same_roles() {
    let directory = tempfile::tempdir().unwrap();
    let project = directory.path();
    assert!(setup(project, "all", true).status.success());
    assert_eq!(fs::read_dir(project).unwrap().count(), 0);
    for _ in 0..2 {
        let output = setup(project, "all", false);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    for role in [
        "analyst",
        "test-designer",
        "migrator",
        "verifier",
        "optimizer",
        "reviewer",
    ] {
        let codex =
            fs::read_to_string(project.join(format!(".codex/agents/ferrify-{role}.toml"))).unwrap();
        let parsed: toml::Value = toml::from_str(&codex).unwrap();
        assert_eq!(parsed["name"].as_str().unwrap(), format!("ferrify-{role}"));
        let claude =
            fs::read_to_string(project.join(format!(".claude/agents/ferrify-{role}.md"))).unwrap();
        assert!(claude.starts_with(&format!("---\nname: ferrify-{role}\n")));
        assert!(claude.contains(parsed["developer_instructions"].as_str().unwrap()));
    }
    for host in [".agents", ".claude"] {
        assert_eq!(
            fs::read_to_string(project.join(host).join("skills/ferrify-migration/SKILL.md"))
                .unwrap(),
            include_str!("../../../skills/ferrify-migration/SKILL.md")
        );
    }
}

#[test]
fn refuses_drift_before_writing_other_files() {
    let directory = tempfile::tempdir().unwrap();
    let project = directory.path();
    let owned = project.join(".claude/agents/ferrify-reviewer.md");
    fs::create_dir_all(owned.parent().unwrap()).unwrap();
    fs::write(&owned, "local changes").unwrap();
    assert_eq!(setup(project, "all", false).status.code(), Some(2));
    assert_eq!(fs::read_to_string(owned).unwrap(), "local changes");
    assert!(!project.join(".codex").exists());
}

#[test]
fn refuses_duplicate_role_names_before_writing_any_files() {
    for (path, contents) in [
        (
            ".claude/agents/nested/another-file.md",
            "---\nname: 'ferrify-reviewer' # local agent\n---\nExisting role\n",
        ),
        (
            ".codex/agents/another-file.toml",
            "name = 'ferrify-reviewer'\n",
        ),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let project = directory.path();
        let existing = project.join(path);
        fs::create_dir_all(existing.parent().unwrap()).unwrap();
        fs::write(&existing, contents).unwrap();
        let result = setup(project, "all", false);
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains("role declaration"));
        assert_eq!(fs::read_to_string(existing).unwrap(), contents);
        assert!(!project.join(".agents").exists());
    }
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_destination_ancestors() {
    let directory = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), directory.path().join(".agents")).unwrap();
    assert_eq!(
        setup(directory.path(), "codex", false).status.code(),
        Some(2)
    );
    assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    assert!(!directory.path().join(".codex").exists());
}
