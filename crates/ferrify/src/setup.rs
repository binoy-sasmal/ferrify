use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::{Args, ValueEnum};
use serde::Serialize;

const ROLES: &[(&str, &str)] = &[
    ("analyst", include_str!("../../../agents/analyst.md")),
    (
        "test-designer",
        include_str!("../../../agents/test-designer.md"),
    ),
    ("migrator", include_str!("../../../agents/migrator.md")),
    ("verifier", include_str!("../../../agents/verifier.md")),
    ("optimizer", include_str!("../../../agents/optimizer.md")),
    ("reviewer", include_str!("../../../agents/reviewer.md")),
];

const SKILL: &[(&str, &str)] = &[
    (
        "SKILL.md",
        include_str!("../../../skills/ferrify-migration/SKILL.md"),
    ),
    (
        "references/handoffs.md",
        include_str!("../../../skills/ferrify-migration/references/handoffs.md"),
    ),
];

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Host {
    Codex,
    ClaudeCode,
    All,
}

#[derive(Args)]
pub struct SetupArgs {
    #[arg(long, value_enum)]
    host: Host,
    #[arg(long, default_value = ".")]
    project: PathBuf,
    #[arg(long)]
    dry_run: bool,
}

#[derive(Serialize)]
struct CodexAgent<'a> {
    name: &'a str,
    description: &'a str,
    developer_instructions: &'a str,
}

fn render(host: Host) -> Result<Vec<(PathBuf, String)>> {
    let mut files = Vec::new();
    for (id, canonical) in ROLES {
        let (metadata, body) = canonical
            .strip_prefix("---\n")
            .and_then(|text| text.split_once("\n---\n"))
            .context("bad canonical role")?;
        ensure!(
            metadata
                .lines()
                .next()
                .and_then(|line| line.strip_prefix("role: "))
                == Some(*id),
            "invalid canonical role ID"
        );
        let description = metadata
            .lines()
            .nth(1)
            .and_then(|line| line.strip_prefix("description: "))
            .context("missing canonical description")?;
        let name = format!("ferrify-{id}");
        if host != Host::ClaudeCode {
            files.push((
                format!(".codex/agents/{name}.toml").into(),
                toml::to_string(&CodexAgent {
                    name: &name,
                    description,
                    developer_instructions: body.trim(),
                })?,
            ));
        }
        if host != Host::Codex {
            files.push((
                format!(".claude/agents/{name}.md").into(),
                format!(
                    "---\nname: {name}\ndescription: {}\nmodel: inherit\n---\n{}\n",
                    serde_json::to_string(description)?,
                    body.trim()
                ),
            ));
        }
    }
    for (file, contents) in SKILL {
        if host != Host::ClaudeCode {
            files.push((
                format!(".agents/skills/ferrify-migration/{file}").into(),
                (*contents).into(),
            ));
        }
        if host != Host::Codex {
            files.push((
                format!(".claude/skills/ferrify-migration/{file}").into(),
                (*contents).into(),
            ));
        }
    }
    Ok(files)
}

fn existing(project: &Path, relative: &Path, content: &str) -> Result<bool> {
    let destination = project.join(relative);
    let mut parent = destination.parent().context("no install directory")?;
    while parent != project {
        match fs::symlink_metadata(parent) {
            Ok(metadata) => ensure!(
                metadata.is_dir(),
                "unsafe install directory: {}",
                parent.display()
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        parent = parent
            .parent()
            .context("install destination escaped project")?;
    }
    match fs::symlink_metadata(&destination) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && fs::read(&destination)? == content.as_bytes(),
                "conflicting install file: {}",
                destination.display()
            );
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn is_reserved(name: &str) -> bool {
    name.strip_prefix("ferrify-")
        .is_some_and(|id| ROLES.iter().any(|(role, _)| id == *role))
}

fn declares_reserved_role(content: &str, host: Host) -> bool {
    if host == Host::Codex {
        return toml::from_str::<toml::Value>(content)
            .ok()
            .and_then(|value| value.get("name")?.as_str().map(is_reserved))
            .unwrap_or(false);
    }
    let mut lines = content.trim_start_matches('\u{feff}').lines();
    if lines.next() != Some("---") {
        return false;
    }
    lines.take_while(|line| line.trim() != "---").any(|line| {
        let Some((key, value)) = line.split_once(':') else {
            return false;
        };
        key.trim().trim_matches(['\'', '"']) == "name"
            && is_reserved(
                value
                    .split('#')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_matches(['\'', '"']),
            )
    })
}

fn check_role_names(project: &Path, host: Host, plan: &[(PathBuf, String, bool)]) -> Result<()> {
    let mut directories = vec![project.join(if host == Host::Codex {
        ".codex/agents"
    } else {
        ".claude/agents"
    })];
    let extension = if host == Host::Codex { "toml" } else { "md" };
    while let Some(directory) = directories.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        for entry in entries {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            ensure!(
                !kind.is_symlink(),
                "unsafe agent directory entry: {}",
                path.display()
            );
            if kind.is_dir() {
                directories.push(path);
            } else if kind.is_file()
                && path.extension().is_some_and(|value| value == extension)
                && !plan
                    .iter()
                    .any(|(managed, _, _)| project.join(managed) == path)
            {
                ensure!(
                    !declares_reserved_role(&fs::read_to_string(&path)?, host),
                    "conflicting Ferrify role declaration: {}",
                    path.display()
                );
            }
        }
    }
    Ok(())
}

pub fn command(args: SetupArgs) -> Result<i32> {
    ensure!(
        !std::path::absolute(&args.project)?
            .ancestors()
            .any(|part| fs::symlink_metadata(part).is_ok_and(|metadata| metadata.is_symlink())),
        "setup project path must not use a symlink"
    );
    let project = args
        .project
        .canonicalize()
        .context("resolve setup project")?;
    ensure!(project.is_dir(), "setup project must be a directory");
    let mut plan = Vec::new();
    for (path, content) in render(args.host)? {
        let installed = existing(&project, &path, &content)?;
        plan.push((path, content, installed));
    }
    for host in [Host::Codex, Host::ClaudeCode] {
        if args.host == Host::All || args.host == host {
            check_role_names(&project, host, &plan)?;
        }
    }
    for (path, content, installed) in plan {
        if !args.dry_run && !installed {
            crate::evidence::write_artifact(&project.join(&path), false, |file| {
                file.write_all(content.as_bytes())?;
                Ok(())
            })?;
        }
        let status = if installed {
            "current"
        } else if args.dry_run {
            "would install"
        } else {
            "installed"
        };
        println!("{status} {}", path.display());
    }
    Ok(0)
}
