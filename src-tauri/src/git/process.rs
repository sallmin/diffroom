use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::error::{AppError, AppResult};

pub const DEFAULT_TIMEOUT_SECS: u64 = 10;
pub const DEFAULT_OUTPUT_CAP: usize = 16 * 1024 * 1024;

static GIT_EXECUTABLE: OnceLock<Result<PathBuf, String>> = OnceLock::new();

const CLEARED_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
];

#[derive(Debug, Clone)]
pub struct GitOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub status_code: i32,
    pub truncated: bool,
}

pub fn resolve_git_executable() -> AppResult<PathBuf> {
    let cached = GIT_EXECUTABLE.get_or_init(discover_git);
    match cached {
        Ok(path) => Ok(path.clone()),
        Err(detail) => Err(AppError::GitUnavailable {
            detail: detail.clone(),
        }),
    }
}

pub fn override_git_executable(path: PathBuf) {
    let _ = GIT_EXECUTABLE.set(Ok(path));
}

fn discover_git() -> Result<PathBuf, String> {
    if let Ok(override_path) = std::env::var("DIFFROOM_GIT") {
        let path = PathBuf::from(override_path);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "DIFFROOM_GIT points to a missing executable: {}",
            path.display()
        ));
    }

    for candidate in [
        "/usr/bin/git",
        "/opt/homebrew/bin/git",
        "/usr/local/bin/git",
    ] {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Ok(path);
        }
    }

    which_git().map_err(|e| {
        format!("{e}. If Command Line Tools are missing, run `xcode-select --install`.")
    })
}

fn which_git() -> Result<PathBuf, String> {
    let output = Command::new("/usr/bin/which")
        .arg("git")
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("git was not found on PATH".into());
    }
    let path = String::from_utf8_lossy(&output.stdout);
    let path = path.strip_suffix('\n').unwrap_or(&path);
    if path.is_empty() {
        return Err("git was not found on PATH".into());
    }
    Ok(PathBuf::from(path))
}

pub async fn run_git(
    cwd: &Path,
    args: &[&str],
    output_cap: usize,
    timeout_secs: u64,
) -> AppResult<GitOutput> {
    let cwd = cwd.to_path_buf();
    let args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let git = resolve_git_executable()?;

    tokio::task::spawn_blocking(move || {
        run_git_blocking(&git, &cwd, &args, output_cap, timeout_secs)
    })
    .await
    .map_err(|e| AppError::Internal(format!("git worker join failed: {e}")))?
}

fn run_git_blocking(
    git: &Path,
    cwd: &Path,
    args: &[String],
    output_cap: usize,
    timeout_secs: u64,
) -> AppResult<GitOutput> {
    let mut command = Command::new(git);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C");

    for key in CLEARED_ENV {
        command.env_remove(key);
    }

    let mut child = command.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::GitUnavailable {
                detail: e.to_string(),
            }
        } else {
            AppError::Internal(format!("failed to start git: {e}"))
        }
    })?;

    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| AppError::Internal("git stdout pipe missing".into()))?;
    let mut stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| AppError::Internal("git stderr pipe missing".into()))?;

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let (stdout, stdout_truncated) = read_capped(&mut stdout_pipe, output_cap, deadline)?;
    let (stderr, stderr_truncated) = read_capped(&mut stderr_pipe, output_cap, deadline)?;

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(AppError::Timeout(timeout_secs));
            }
            Err(e) => return Err(e.into()),
        }
    };

    Ok(GitOutput {
        stdout,
        stderr,
        status_code: status.code().unwrap_or(-1),
        truncated: stdout_truncated || stderr_truncated,
    })
}

fn read_capped(
    reader: &mut impl Read,
    cap: usize,
    deadline: Instant,
) -> AppResult<(Vec<u8>, bool)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut truncated = false;
    loop {
        if Instant::now() > deadline {
            return Err(AppError::Timeout(DEFAULT_TIMEOUT_SECS));
        }
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if buf.len() + n > cap {
                    let remaining = cap.saturating_sub(buf.len());
                    buf.extend_from_slice(&chunk[..remaining]);
                    truncated = true;
                    let mut drain = [0u8; 8192];
                    while reader.read(&mut drain)? > 0 {}
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Ok((buf, truncated))
}

pub async fn run_git_checked(cwd: &Path, args: &[&str]) -> AppResult<GitOutput> {
    let output = run_git(cwd, args, DEFAULT_OUTPUT_CAP, DEFAULT_TIMEOUT_SECS).await?;
    if output.status_code != 0 {
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(AppError::UnexpectedGit(if detail.is_empty() {
            format!("git {:?} exited with {}", args, output.status_code)
        } else {
            sanitize_stderr(detail)
        }));
    }
    Ok(output)
}

fn sanitize_stderr(raw: &str) -> String {
    raw.lines()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(240)
        .collect()
}

pub fn strip_trailing_nul_or_newline(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 {
        match bytes[end - 1] {
            b'\0' | b'\n' | b'\r' => end -= 1,
            _ => break,
        }
    }
    &bytes[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn git_version_runs() {
        let cwd = std::env::temp_dir();
        let output = run_git_checked(&cwd, &["--version"]).await.unwrap();
        assert!(String::from_utf8_lossy(&output.stdout).starts_with("git version"));
    }

    #[tokio::test]
    async fn cat_file_in_temp_repo() {
        let dir = tempfile::tempdir().unwrap();
        std::process::Command::new("git")
            .args(["init"])
            .current_dir(dir.path())
            .status()
            .unwrap();
        std::fs::write(dir.path().join("f.txt"), "hi\n").unwrap();
        std::process::Command::new("git")
            .args(["add", "f.txt"])
            .current_dir(dir.path())
            .status()
            .unwrap();
        let hash = std::process::Command::new("git")
            .args(["rev-parse", ":f.txt"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        let oid = String::from_utf8_lossy(&hash.stdout).trim().to_string();
        let output = run_git_checked(dir.path(), &["cat-file", "blob", &oid])
            .await
            .unwrap();
        assert_eq!(output.stdout, b"hi\n");
    }
}
