use std::fs::{self, File, OpenOptions};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, ensure};

use super::state::Run;
use crate::provenance::{read_checked, write_checked};

const STATE: &str = "state.json";
const LOCK: &str = "state.lock";

pub(super) struct Store {
    directory: PathBuf,
    _lock: File,
}

fn directory(path: &Path) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    ensure!(
        !path
            .components()
            .any(|part| matches!(part, Component::ParentDir)),
        "run path contains parent traversal"
    );
    Ok(path)
}

fn check_file(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => ensure!(
            metadata.is_file(),
            "expected a regular run file: {}",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

impl Store {
    fn lock(directory: PathBuf) -> Result<Self> {
        ensure!(
            directory.canonicalize()? == directory && directory.is_dir(),
            "run directory must not use a symlink"
        );
        let path = directory.join(LOCK);
        check_file(&path)?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        lock.lock().context("lock workflow state")?;
        check_file(&directory.join(STATE))?;
        Ok(Self {
            directory,
            _lock: lock,
        })
    }

    pub(super) fn save(&self, run: &Run) -> Result<()> {
        write_checked(&self.directory.join(STATE), run, true)
    }

    pub(super) fn path(&self) -> &Path {
        &self.directory
    }
}

pub(super) fn init(path: &Path, run: Run) -> Result<Run> {
    let directory = directory(path)?;
    ensure!(
        directory != run.workspace && directory.starts_with(&run.workspace),
        "run directory must be inside the workspace"
    );
    let parent = directory.parent().context("run directory has no parent")?;
    ensure!(
        parent.canonicalize()? == parent,
        "run directory parent must exist and must not use a symlink"
    );
    fs::create_dir(&directory).context("create new run directory")?;
    let store = Store::lock(directory)?;
    write_checked(&store.directory.join(STATE), &run, false)?;
    Ok(run)
}

pub(super) fn open(path: &Path) -> Result<(Store, Run)> {
    let directory = directory(path)?;
    // Avoid creating a lock file in unrelated directories.
    ensure!(directory.join(STATE).is_file(), "workflow state is missing");
    let store = Store::lock(directory)?;
    let run: Run = read_checked(&store.directory.join(STATE))?;
    run.config.validate()?;
    ensure!(
        store.directory.starts_with(&run.workspace),
        "run directory moved outside its workspace"
    );
    Ok((store, run))
}
