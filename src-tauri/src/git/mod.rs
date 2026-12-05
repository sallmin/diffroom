pub mod content;
pub mod process;
pub mod status;

use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};
use crate::git::process::{run_git_checked, strip_trailing_nul_or_newline};
use crate::git::status::{parse_porcelain_v2_with_branch, StatusSnapshot};

#[derive(Debug, Clone)]
pub struct RepositoryIdentity {
    pub root: PathBuf,
    pub git_dir: PathBuf,
    pub common_dir: PathBuf,
}

pub async fn open_work_tree(candidate: &Path) -> AppResult<RepositoryIdentity> {
    if !candidate.exists() {
        return Err(AppError::InvalidRepository(format!(
            "Folder does not exist: {}",
            candidate.display()
        )));
    }

    let probe = run_git_checked(candidate, &["rev-parse", "--is-inside-work-tree"]).await;
    match probe {
        Ok(output) => {
            let value = String::from_utf8_lossy(strip_trailing_nul_or_newline(&output.stdout));
            if value.trim() != "true" {
                return Err(AppError::InvalidRepository(
                    "Bare repositories are not supported. Open a work tree.".into(),
                ));
            }
        }
        Err(AppError::UnexpectedGit(_)) => {
            return Err(AppError::InvalidRepository(
                "Not a Git repository (or any of the parent directories).".into(),
            ));
        }
        Err(other) => return Err(other),
    }

    let toplevel = run_git_checked(candidate, &["rev-parse", "--show-toplevel"]).await?;
    let root_raw = strip_trailing_nul_or_newline(&toplevel.stdout);
    let root = path_from_git_bytes(root_raw)?;

    let git_dir_out = run_git_checked(&root, &["rev-parse", "--absolute-git-dir"]).await?;
    let git_dir = path_from_git_bytes(strip_trailing_nul_or_newline(&git_dir_out.stdout))?;

    let common_out = run_git_checked(&root, &["rev-parse", "--git-common-dir"]).await?;
    let common_raw = strip_trailing_nul_or_newline(&common_out.stdout);
    let common_path = path_from_git_bytes(common_raw)?;
    let common_dir = if common_path.is_absolute() {
        common_path
    } else {
        root.join(common_path)
    };

    Ok(RepositoryIdentity {
        root,
        git_dir,
        common_dir,
    })
}

pub async fn status_snapshot(root: &Path, revision: u64) -> AppResult<StatusSnapshot> {
    let output = run_git_checked(
        root,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
            "--renames",
        ],
    )
    .await?;
    if output.truncated {
        return Err(AppError::UnexpectedGit(
            "status output exceeded the 16 MiB safety cap".into(),
        ));
    }
    parse_porcelain_v2_with_branch(&output.stdout, revision)
}

fn path_from_git_bytes(bytes: &[u8]) -> AppResult<PathBuf> {
    // Only strip the specific Git output delimiter already removed by caller.
    // Do not trim arbitrary whitespace — paths may end with spaces on some systems.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| AppError::UnexpectedGit("non-utf8 repository path".into()))?;
        Ok(PathBuf::from(text))
    }
}
