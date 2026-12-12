use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use crate::evidence::Observation;

/// Fully resolved argv and explicit environment for one trusted local command.
pub struct RunSpec {
    pub argv: Vec<OsString>,
    pub env: BTreeMap<OsString, OsString>,
    pub stdin: Option<PathBuf>,
    pub timeout: Duration,
    pub max_output_bytes: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("deadline exceeded ({0:?})")]
    Timeout(Duration),
    #[error("{stream} exceeded the {limit}-byte output limit")]
    OutputLimit { stream: &'static str, limit: usize },
    #[error("could not spawn {program:?}: {source}")]
    Spawn {
        program: OsString,
        #[source]
        source: std::io::Error,
    },
    #[error("{0}")]
    Execution(String),
    #[error("Ferrify subprocess execution requires Linux")]
    Unsupported,
}

impl RunError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Timeout(_) => "timeout",
            Self::OutputLimit { .. } => "output-limit",
            Self::Spawn { .. } => "spawn",
            Self::Execution(_) => "execution",
            Self::Unsupported => "unsupported",
        }
    }
}

/// Run a command without inheriting the caller's environment or working directory.
pub fn run(spec: &RunSpec) -> Result<Observation, RunError> {
    run_timed(spec).map(|(observation, _)| observation)
}

/// Observe a command and the monotonic duration from launch through reaping.
pub(crate) fn run_timed(spec: &RunSpec) -> Result<(Observation, Duration), RunError> {
    #[cfg(target_os = "linux")]
    {
        linux::run(spec)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = spec;
        Err(RunError::Unsupported)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::fs::File;
    use std::io::{self, Read};
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::time::{Duration, Instant};

    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use rustix::fs::{Mode, OFlags, open};
    use rustix::io::Errno;
    use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process_group, waitid};

    use super::{Observation, RunError, RunSpec};
    use crate::evidence::Termination;

    pub(super) fn run(spec: &RunSpec) -> Result<(Observation, Duration), RunError> {
        let (program, args) = spec
            .argv
            .split_first()
            .ok_or_else(|| RunError::Execution("missing executable in argv".into()))?;
        let cwd = tempfile::tempdir()
            .map_err(|error| execution("could not create working directory", error))?;
        let stdin = match &spec.stdin {
            Some(path) => {
                // Open nonblocking so an accidentally configured FIFO cannot hang the runner.
                let descriptor = open(
                    path,
                    OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
                    Mode::empty(),
                )
                .map_err(|error| execution("could not open stdin file", error))?;
                let file = File::from(descriptor);
                let metadata = file
                    .metadata()
                    .map_err(|error| execution("could not stat stdin file", error))?;
                if !metadata.is_file() {
                    return Err(RunError::Execution("stdin must be a regular file".into()));
                }
                Stdio::from(file)
            }
            None => Stdio::null(),
        };
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(cwd.path())
            .env_clear()
            .envs(&spec.env)
            .stdin(stdin)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        let started = Instant::now();
        let mut child = command.spawn().map_err(|source| RunError::Spawn {
            program: program.clone(),
            source,
        })?;

        // Keep the leader unreaped until after killing the group so its process ID cannot
        // be reused while we still need the group.
        let pid = Pid::from_child(&child);
        let captured = capture(&mut child, pid, started, spec);
        let status = cleanup(&mut child, pid, captured.is_err())?;
        let elapsed = started.elapsed();
        let (stdout, stderr) = captured?;
        let termination = match (status.code(), status.signal()) {
            (Some(code), _) => Termination::Exit(code),
            (_, Some(signal)) => Termination::Signal(signal),
            _ => return Err(RunError::Execution("missing process exit status".into())),
        };
        cwd.close()
            .map_err(|error| execution("could not remove working directory", error))?;
        Ok((
            Observation {
                stdout,
                stderr,
                termination,
            },
            elapsed,
        ))
    }

    fn capture(
        child: &mut Child,
        pid: Pid,
        started: Instant,
        spec: &RunSpec,
    ) -> Result<(Vec<u8>, Vec<u8>), RunError> {
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| RunError::Execution("missing stdout pipe".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| RunError::Execution("missing stderr pipe".into()))?;
        let mut stdout = Stream::new(stdout, "stdout");
        let mut stderr = Stream::new(stderr, "stderr");
        let mut buffer = [0; 16 * 1024];

        loop {
            let remaining = spec.timeout.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                return Err(RunError::Timeout(spec.timeout));
            }
            let poll_for = if stdout.eof && stderr.eof {
                // EOF can precede exit when a command closes its output.
                let flags = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | WaitIdOptions::NOHANG;
                match waitid(WaitId::Pid(pid), flags) {
                    Ok(None) => (),
                    Ok(Some(_)) => return Ok((stdout.bytes, stderr.bytes)),
                    Err(Errno::INTR) => continue,
                    Err(error) => return Err(execution("could not inspect process exit", error)),
                }
                remaining.min(Duration::from_millis(1))
            } else {
                remaining
            };
            let timeout = Timespec::try_from(poll_for)
                .map_err(|error| execution("invalid poll duration", error))?;
            let mut fds = [
                PollFd::new(&stdout.pipe, PollFlags::IN),
                PollFd::new(&stderr.pipe, PollFlags::IN),
            ];
            let open = usize::from(stdout.eof)..2 - usize::from(stderr.eof);
            match poll(&mut fds[open], Some(&timeout)) {
                Ok(0) | Err(Errno::INTR) => continue,
                Ok(_) => (),
                Err(error) => return Err(execution("could not poll subprocess output", error)),
            }
            let [stdout_events, stderr_events] = fds.map(|fd| fd.revents());
            stdout.read(stdout_events, &mut buffer, spec.max_output_bytes)?;
            stderr.read(stderr_events, &mut buffer, spec.max_output_bytes)?;
        }
    }

    fn cleanup(child: &mut Child, pid: Pid, capture_failed: bool) -> Result<ExitStatus, RunError> {
        let kill_error = match kill_process_group(pid, Signal::KILL) {
            Ok(()) | Err(Errno::SRCH) => None,
            Err(error) => Some(error),
        };
        if capture_failed || kill_error.is_some() {
            // A live child can move to another process group before capture fails.
            child
                .kill()
                .map_err(|error| execution("could not terminate subprocess", error))?;
        }
        let status = child
            .wait()
            .map_err(|error| execution("could not reap subprocess", error))?;
        if let Some(error) = kill_error {
            return Err(execution("could not terminate subprocess group", error));
        }
        Ok(status)
    }

    struct Stream<R> {
        pipe: R,
        name: &'static str,
        bytes: Vec<u8>,
        eof: bool,
    }

    impl<R: Read> Stream<R> {
        fn new(pipe: R, name: &'static str) -> Self {
            Self {
                pipe,
                name,
                bytes: Vec::new(),
                eof: false,
            }
        }

        fn read(
            &mut self,
            events: PollFlags,
            buffer: &mut [u8],
            limit: usize,
        ) -> Result<(), RunError> {
            if events.is_empty() {
                return Ok(());
            }
            if events.intersects(PollFlags::ERR | PollFlags::NVAL) {
                return Err(RunError::Execution(format!("{} pipe error", self.name)));
            }
            let count = match self.pipe.read(buffer) {
                Ok(0) => {
                    self.eof = true;
                    return Ok(());
                }
                Ok(count) => count,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => return Ok(()),
                Err(error) => return Err(execution("could not read subprocess output", error)),
            };
            if count > limit - self.bytes.len() {
                return Err(RunError::OutputLimit {
                    stream: self.name,
                    limit,
                });
            }
            let new_len = self.bytes.len() + count;
            if new_len > self.bytes.capacity() {
                let new_capacity = new_len.max(self.bytes.capacity().saturating_mul(2).min(limit));
                self.bytes
                    .try_reserve_exact(new_capacity - self.bytes.len())
                    .map_err(|error| execution("could not allocate subprocess output", error))?;
            }
            self.bytes.extend_from_slice(&buffer[..count]);
            Ok(())
        }
    }

    fn execution(context: &str, error: impl std::fmt::Display) -> RunError {
        RunError::Execution(format!("{context}: {error}"))
    }
}
