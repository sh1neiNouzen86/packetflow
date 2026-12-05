//! Bounded managed subprocesses: timeout, cancel, capped I/O.
//!
//! Children are spawned with stdin closed and stdout/stderr piped;
//! no shell is used. Reader threads drain both streams in a loop so
//! a chatty child can never block on a full pipe, and bytes past the
//! per-stream cap are discarded (and flagged) instead of buffered.
//! On timeout or cancel the direct child is killed and waited on.
//! Killing covers the direct child only: tshark and dumpcap in the
//! modes used here spawn no grandchildren, but callers must not assume
//! a whole process group is cleaned up.

use std::io::Read;
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::error::{truncate_error_text, DissectorError, Result};

/// Output of a managed run. Streams are capped; see the flags.
#[derive(Debug)]
pub struct BoundedOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub status: ExitStatus,
    /// Always false on a returned output; timeouts are errors.
    pub timed_out: bool,
}

impl BoundedOutput {
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    pub fn stderr_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }

    /// Fail closed on a non-zero exit, keeping only bounded stderr.
    pub fn check_status(&self, tool: &str) -> Result<()> {
        if self.status.success() {
            return Ok(());
        }
        Err(DissectorError::NonZeroExit {
            tool: tool.to_string(),
            status: self.status.to_string(),
            stderr: truncate_error_text(&self.stderr_lossy()),
        })
    }
}

fn read_limited<R: Read>(mut reader: R, limit: usize) -> (Vec<u8>, bool) {
    let mut kept: Vec<u8> = Vec::new();
    let mut total: usize = 0;
    let mut truncated = false;
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => {
                total = total.saturating_add(read);
                if total > limit {
                    truncated = true;
                }
                if kept.len() < limit {
                    let take = read.min(limit - kept.len());
                    kept.extend_from_slice(&chunk[..take]);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    (kept, truncated)
}

fn spawn_reader<R: Read + Send + 'static>(reader: R, limit: usize) -> JoinHandle<(Vec<u8>, bool)> {
    thread::spawn(move || read_limited(reader, limit))
}

fn join_reader(handle: Option<JoinHandle<(Vec<u8>, bool)>>) -> (Vec<u8>, bool) {
    match handle {
        Some(handle) => handle.join().unwrap_or_default(),
        None => (Vec::new(), false),
    }
}

/// A running child that can be cancelled from another thread.
///
/// `cancel` is safe to call repeatedly and from any thread. Dropping
/// the process without waiting kills the child (see the `Drop` impl).
#[derive(Debug)]
pub struct ManagedProcess {
    tool: String,
    child: Arc<Mutex<Child>>,
    stdout_handle: Option<JoinHandle<(Vec<u8>, bool)>>,
    stderr_handle: Option<JoinHandle<(Vec<u8>, bool)>>,
    cancelled: Arc<AtomicBool>,
}

impl ManagedProcess {
    /// Spawn `command` with piped stdout/stderr and closed stdin.
    pub fn spawn(mut command: Command, tool: &str, max_bytes_per_stream: usize) -> Result<Self> {
        command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let mut child = command.spawn()?;
        let stdout = child
            .stdout
            .take()
            .map(|out| spawn_reader(out, max_bytes_per_stream));
        let stderr = child
            .stderr
            .take()
            .map(|err| spawn_reader(err, max_bytes_per_stream));
        Ok(Self {
            tool: tool.to_string(),
            child: Arc::new(Mutex::new(child)),
            stdout_handle: stdout,
            stderr_handle: stderr,
            cancelled: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Ask the child to stop: flag it, then kill the direct child.
    /// Safe to call from any thread, including while `wait_timeout`
    /// is running on another thread.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    fn kill_and_wait(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Wait up to `timeout` for the child, then kill it on expiry.
    /// Returns `Timeout` or `Cancelled` instead of partial output.
    pub fn wait_timeout(mut self, timeout: Duration) -> Result<BoundedOutput> {
        let started = Instant::now();
        loop {
            if self.is_cancelled() {
                self.kill_and_wait();
                let _ = join_reader(self.stdout_handle.take());
                let _ = join_reader(self.stderr_handle.take());
                return Err(DissectorError::Cancelled {
                    tool: self.tool.clone(),
                });
            }
            let status = match self.child.lock() {
                Ok(mut child) => match child.try_wait() {
                    Ok(status) => status,
                    Err(error) => return Err(DissectorError::Io(error)),
                },
                Err(_) => {
                    return Err(DissectorError::Cancelled {
                        tool: self.tool.clone(),
                    });
                }
            };
            if let Some(status) = status {
                let (stdout, stdout_truncated) = join_reader(self.stdout_handle.take());
                let (stderr, stderr_truncated) = join_reader(self.stderr_handle.take());
                return Ok(BoundedOutput {
                    stdout,
                    stderr,
                    stdout_truncated,
                    stderr_truncated,
                    status,
                    timed_out: false,
                });
            }
            if started.elapsed() >= timeout {
                self.kill_and_wait();
                let _ = join_reader(self.stdout_handle.take());
                let _ = join_reader(self.stderr_handle.take());
                return Err(DissectorError::Timeout {
                    tool: self.tool.clone(),
                    timeout_secs: timeout.as_secs(),
                });
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for ManagedProcess {
    fn drop(&mut self) {
        self.kill_and_wait();
    }
}

/// Run `command` to completion with a timeout and per-stream caps.
///
/// The exit status is returned in the output; callers decide whether
/// a non-zero status is an error via `BoundedOutput::check_status`.
pub fn run_bounded(
    command: Command,
    tool: &str,
    timeout: Duration,
    max_bytes_per_stream: usize,
) -> Result<BoundedOutput> {
    let process = ManagedProcess::spawn(command, tool, max_bytes_per_stream)?;
    process.wait_timeout(timeout)
}
