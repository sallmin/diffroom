use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::git::process::{run_git, run_git_checked, strip_trailing_nul_or_newline};
use crate::git::status::{ChangeGroup, ChangeRow, ChangeStatus};

pub const MAX_SIDE_BYTES: usize = 1024 * 1024;
pub const MAX_SIDE_LINES: usize = 30_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Side {
    #[serde(rename = "absent")]
    Absent,
    #[serde(rename = "text")]
    Text {
        text: String,
        #[serde(rename = "displayPath")]
        display_path: String,
        #[serde(rename = "versionLabel")]
        version_label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        mode: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Preview {
    #[serde(rename = "text")]
    Text {
        left: Side,
        right: Side,
        notes: Vec<String>,
    },
    #[serde(rename = "metadata")]
    Metadata {
        title: String,
        notes: Vec<String>,
    },
    #[serde(rename = "unavailable")]
    Unavailable {
        reason: UnavailableReason,
        detail: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UnavailableReason {
    Binary,
    TooLarge,
    Encoding,
    Conflict,
}

#[derive(Debug, Clone)]
enum FilePayload {
    Absent,
    Bytes {
        bytes: Vec<u8>,
        mode: Option<String>,
        label: String,
        display_path: String,
    },
    Metadata {
        title: String,
        notes: Vec<String>,
    },
}

pub async fn load_comparison(
    root: &Path,
    head_oid: Option<&str>,
    row: &ChangeRow,
) -> AppResult<Preview> {
    if row.group == ChangeGroup::Conflicted || row.status == ChangeStatus::Conflicted {
        return Ok(Preview::Unavailable {
            reason: UnavailableReason::Conflict,
            detail: format!(
                "Conflicted path `{}` needs merge resolution outside Diffroom.",
                row.path
            ),
        });
    }

    match row.group {
        ChangeGroup::Staged => load_staged(root, head_oid, row).await,
        ChangeGroup::Unstaged => load_unstaged(root, row).await,
        ChangeGroup::Untracked => load_untracked(root, row).await,
        ChangeGroup::Conflicted => Ok(Preview::Unavailable {
            reason: UnavailableReason::Conflict,
            detail: format!("Conflicted path `{}`.", row.path),
        }),
    }
}

async fn load_staged(
    root: &Path,
    head_oid: Option<&str>,
    row: &ChangeRow,
) -> AppResult<Preview> {
    let left_path = row
        .previous_path_bytes
        .as_ref()
        .unwrap_or(&row.path_bytes);
    let left = if row.status == ChangeStatus::Added || head_oid.is_none() {
        FilePayload::Absent
    } else if let Some(oid) = row.head_oid.as_deref().filter(|o| *o != zero_oid(o.len())) {
        read_blob(root, oid, "HEAD", &display_from_bytes(left_path), row.head_mode.clone()).await?
    } else if let Some(commit) = head_oid {
        read_tree_blob(
            root,
            commit,
            left_path,
            "HEAD",
            &display_from_bytes(left_path),
        )
        .await?
    } else {
        FilePayload::Absent
    };

    let right = if row.status == ChangeStatus::Deleted {
        FilePayload::Absent
    } else if let Some(oid) = row.index_oid.as_deref().filter(|o| *o != zero_oid(o.len())) {
        read_blob(
            root,
            oid,
            "Index",
            &row.path,
            row.index_mode.clone(),
        )
        .await?
    } else {
        read_index_blob(root, &row.path_bytes, "Index", &row.path).await?
    };

    compose_preview(left, right, row).await
}

async fn load_unstaged(root: &Path, row: &ChangeRow) -> AppResult<Preview> {
    let left = if row.status == ChangeStatus::Added {
        FilePayload::Absent
    } else if let Some(oid) = row.index_oid.as_deref().filter(|o| *o != zero_oid(o.len())) {
        read_blob(
            root,
            oid,
            "Index",
            &row.path,
            row.index_mode.clone(),
        )
        .await?
    } else {
        read_index_blob(root, &row.path_bytes, "Index", &row.path).await?
    };

    let right = if row.status == ChangeStatus::Deleted {
        FilePayload::Absent
    } else {
        read_worktree_file(root, &row.path_bytes, &row.path).await?
    };

    compose_preview(left, right, row).await
}

async fn load_untracked(root: &Path, row: &ChangeRow) -> AppResult<Preview> {
    let right = read_worktree_file(root, &row.path_bytes, &row.path).await?;
    compose_preview(FilePayload::Absent, right, row).await
}

async fn compose_preview(
    left: FilePayload,
    right: FilePayload,
    row: &ChangeRow,
) -> AppResult<Preview> {
    if let FilePayload::Metadata { title, notes } = left {
        return Ok(Preview::Metadata { title, notes });
    }
    if let FilePayload::Metadata { title, notes } = right {
        return Ok(Preview::Metadata { title, notes });
    }

    let mut notes = Vec::new();
    if let Some(prev) = &row.previous_path {
        notes.push(format!("Renamed from {prev}"));
    }

    let left_side = match payload_to_side(left) {
        Ok(side) => side,
        Err(preview) => return Ok(*preview),
    };
    let right_side = match payload_to_side(right) {
        Ok(side) => side,
        Err(preview) => return Ok(*preview),
    };

    match (&left_side, &right_side) {
        (Side::Text { text: l, mode: lm, .. }, Side::Text { text: r, mode: rm, .. })
            if l == r =>
        {
            if lm != rm {
                return Ok(Preview::Metadata {
                    title: "Mode change only".into(),
                    notes: vec![format!(
                        "Mode {} → {}",
                        lm.clone().unwrap_or_else(|| "unknown".into()),
                        rm.clone().unwrap_or_else(|| "unknown".into())
                    )],
                });
            }
            if only_eol_difference_bytes(l.as_bytes(), r.as_bytes()) {
                notes.push("Only EOL or final newline differs".into());
            }
        }
        _ => {}
    }

    Ok(Preview::Text {
        left: left_side,
        right: right_side,
        notes,
    })
}

fn payload_to_side(payload: FilePayload) -> Result<Side, Box<Preview>> {
    match payload {
        FilePayload::Absent => Ok(Side::Absent),
        FilePayload::Metadata { title, notes } => Err(Box::new(Preview::Metadata { title, notes })),
        FilePayload::Bytes {
            bytes,
            mode,
            label,
            display_path,
        } => decode_side(bytes, display_path, label, mode),
    }
}

fn decode_side(
    bytes: Vec<u8>,
    display_path: String,
    version_label: String,
    mode: Option<String>,
) -> Result<Side, Box<Preview>> {
    if bytes.len() > MAX_SIDE_BYTES {
        return Err(Box::new(Preview::Unavailable {
            reason: UnavailableReason::TooLarge,
            detail: format!(
                "File exceeds preview limits ({} bytes or {} lines).",
                MAX_SIDE_BYTES, MAX_SIDE_LINES
            ),
        }));
    }
    if is_binary(&bytes) {
        return Err(Box::new(Preview::Unavailable {
            reason: UnavailableReason::Binary,
            detail: "Binary content cannot be shown in the text diff.".into(),
        }));
    }
    let text = match decode_text(&bytes) {
        Ok(text) => text,
        Err(_) => {
            return Err(Box::new(Preview::Unavailable {
                reason: UnavailableReason::Encoding,
                detail: "Unsupported text encoding. Only UTF-8 is supported in v1.".into(),
            }));
        }
    };
    if text.lines().count() > MAX_SIDE_LINES {
        return Err(Box::new(Preview::Unavailable {
            reason: UnavailableReason::TooLarge,
            detail: format!(
                "File exceeds preview limits ({} bytes or {} lines).",
                MAX_SIDE_BYTES, MAX_SIDE_LINES
            ),
        }));
    }
    Ok(Side::Text {
        text,
        display_path,
        version_label,
        mode,
    })
}

async fn read_blob(
    root: &Path,
    oid: &str,
    label: &str,
    display_path: &str,
    mode: Option<String>,
) -> AppResult<FilePayload> {
    validate_oid(oid)?;
    if let Some(mode) = mode.as_deref() {
        if mode == "160000" {
            return Ok(FilePayload::Metadata {
                title: "Submodule".into(),
                notes: vec![format!("{label} gitlink {oid}")],
            });
        }
        if mode == "120000" {
            let output = run_git_checked(root, &["cat-file", "blob", oid]).await?;
            let target = String::from_utf8_lossy(&output.stdout).into_owned();
            return Ok(FilePayload::Metadata {
                title: "Symbolic link".into(),
                notes: vec![format!("{label} → {target}")],
            });
        }
    }
    let size_out = run_git_checked(root, &["cat-file", "-s", oid]).await?;
    let size_str = String::from_utf8_lossy(strip_trailing_nul_or_newline(&size_out.stdout));
    let size: usize = size_str
        .trim()
        .parse()
        .map_err(|_| AppError::UnexpectedGit("invalid blob size".into()))?;
    if size > MAX_SIDE_BYTES {
        return Err(AppError::Internal("too large".into()));
    }

    let output = run_git_checked(root, &["cat-file", "blob", oid]).await?;
    if output.stdout.len() > MAX_SIDE_BYTES {
        return Err(AppError::Internal("too large".into()));
    }
    Ok(FilePayload::Bytes {
        bytes: output.stdout,
        mode,
        label: label.to_string(),
        display_path: display_path.to_string(),
    })
}

async fn read_tree_blob(
    root: &Path,
    commit: &str,
    path_bytes: &[u8],
    label: &str,
    display_path: &str,
) -> AppResult<FilePayload> {
    validate_oid(commit)?;
    let path = display_from_bytes(path_bytes);
    let output = run_git(
        root,
        &[
            "--literal-pathspecs",
            "ls-tree",
            "-z",
            "--full-tree",
            commit,
            "--",
            &path,
        ],
        1024 * 1024,
        10,
    )
    .await?;
    if output.status_code != 0 || output.stdout.is_empty() {
        return Ok(FilePayload::Absent);
    }
    let record = strip_trailing_nul_or_newline(&output.stdout);
    // <mode> <type> <oid>\t<path>
    let tab = record
        .iter()
        .position(|b| *b == b'\t')
        .ok_or_else(|| AppError::UnexpectedGit("malformed ls-tree".into()))?;
    let meta = std::str::from_utf8(&record[..tab])
        .map_err(|_| AppError::UnexpectedGit("malformed ls-tree meta".into()))?;
    let returned_path = &record[tab + 1..];
    if returned_path != path_bytes {
        return Err(AppError::UnexpectedGit(
            "ls-tree path mismatch".into(),
        ));
    }
    let parts: Vec<&str> = meta.split_whitespace().collect();
    if parts.len() != 3 {
        return Err(AppError::UnexpectedGit("malformed ls-tree fields".into()));
    }
    let mode = parts[0].to_string();
    let oid = parts[2];
    read_blob(root, oid, label, display_path, Some(mode)).await
}

async fn read_index_blob(
    root: &Path,
    path_bytes: &[u8],
    label: &str,
    display_path: &str,
) -> AppResult<FilePayload> {
    let path = display_from_bytes(path_bytes);
    let output = run_git(
        root,
        &["--literal-pathspecs", "ls-files", "--stage", "-z", "--", &path],
        1024 * 1024,
        10,
    )
    .await?;
    if output.status_code != 0 || output.stdout.is_empty() {
        return Ok(FilePayload::Absent);
    }
    for record in output.stdout.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        // <mode> <oid> <stage>\t<path>
        let tab = match record.iter().position(|b| *b == b'\t') {
            Some(t) => t,
            None => continue,
        };
        let meta = std::str::from_utf8(&record[..tab])
            .map_err(|_| AppError::UnexpectedGit("malformed ls-files".into()))?;
        let returned_path = &record[tab + 1..];
        if returned_path != path_bytes {
            continue;
        }
        let parts: Vec<&str> = meta.split_whitespace().collect();
        if parts.len() != 3 {
            continue;
        }
        let stage: u32 = parts[2]
            .parse()
            .map_err(|_| AppError::UnexpectedGit("invalid index stage".into()))?;
        if stage != 0 {
            continue;
        }
        return read_blob(root, parts[1], label, display_path, Some(parts[0].to_string())).await;
    }
    Ok(FilePayload::Absent)
}

async fn read_worktree_file(
    root: &Path,
    path_bytes: &[u8],
    display_path: &str,
) -> AppResult<FilePayload> {
    let rel = PathBuf::from(display_from_bytes(path_bytes));
    let abs = safe_join(root, &rel)?;
    let meta = fs::symlink_metadata(&abs).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            AppError::PathDisappeared(display_path.to_string())
        } else {
            e.into()
        }
    })?;

    if meta.file_type().is_symlink() {
        let target = fs::read_link(&abs)?;
        return Ok(FilePayload::Metadata {
            title: "Symbolic link".into(),
            notes: vec![format!("Working Tree → {}", target.display())],
        });
    }
    if meta.is_dir() {
        return Err(AppError::UnexpectedGit(
            "path resolves to a directory".into(),
        ));
    }
    if !meta.is_file() {
        return Ok(FilePayload::Metadata {
            title: "Special file".into(),
            notes: vec!["Working tree entry is not a regular file.".into()],
        });
    }
    if meta.len() as usize > MAX_SIDE_BYTES {
        return Err(AppError::Internal("too large".into()));
    }

    let bytes = fs::read(&abs)?;
    if bytes.len() > MAX_SIDE_BYTES {
        return Err(AppError::Internal("too large".into()));
    }
    let mode = format!("{:o}", meta.mode() & 0o777777);
    Ok(FilePayload::Bytes {
        bytes,
        mode: Some(mode),
        label: "Working Tree".into(),
        display_path: display_path.to_string(),
    })
}

fn safe_join(root: &Path, relative: &Path) -> AppResult<PathBuf> {
    if relative.is_absolute() {
        return Err(AppError::Permission(
            "absolute paths are not allowed".into(),
        ));
    }
    for component in relative.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => {}
            _ => {
                return Err(AppError::Permission(
                    "path escapes the repository root".into(),
                ));
            }
        }
    }
    let joined = root.join(relative);
    let root_canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    if let Ok(canon) = joined.canonicalize() {
        if !canon.starts_with(&root_canon) {
            return Err(AppError::Permission(
                "path escapes the repository root".into(),
            ));
        }
        return Ok(canon);
    }
    // For missing files during deletion reads, still constrain parent.
    let parent = joined.parent().unwrap_or(root);
    if let Ok(parent_canon) = parent.canonicalize() {
        if !parent_canon.starts_with(&root_canon) {
            return Err(AppError::Permission(
                "path escapes the repository root".into(),
            ));
        }
    }
    Ok(joined)
}

fn validate_oid(oid: &str) -> AppResult<()> {
    let len = oid.len();
    if !(len == 40 || len == 64) || !oid.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::UnexpectedGit("invalid object id".into()));
    }
    Ok(())
}

fn zero_oid(len: usize) -> &'static str {
    if len == 64 {
        "0000000000000000000000000000000000000000000000000000000000000000"
    } else {
        "0000000000000000000000000000000000000000"
    }
}

fn display_from_bytes(bytes: &[u8]) -> String {
    crate::git::status::display_path(bytes)
}

fn is_binary(bytes: &[u8]) -> bool {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return false;
    }
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        // UTF-16 BOM recognized but not decoded in v1 → treat via encoding path later.
        return false;
    }
    bytes.contains(&0)
}

fn decode_text(bytes: &[u8]) -> Result<String, UnavailableReason> {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(UnavailableReason::Encoding);
    }
    let body = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &bytes[3..]
    } else {
        bytes
    };
    String::from_utf8(body.to_vec()).map_err(|_| UnavailableReason::Encoding)
}

fn only_eol_difference_bytes(a: &[u8], b: &[u8]) -> bool {
    fn norm(input: &[u8]) -> Vec<u8> {
        input
            .iter()
            .copied()
            .filter(|b| *b != b'\r')
            .collect::<Vec<_>>()
    }
    norm(a) == norm(b) && a != b
}

/// Higher-level helper used by repository sessions.
pub async fn build_preview(
    root: &Path,
    head_oid: Option<&str>,
    row: &ChangeRow,
) -> AppResult<Preview> {
    match load_comparison(root, head_oid, row).await {
        Ok(preview) => Ok(preview),
        Err(AppError::Internal(msg)) if msg == "binary" => Ok(Preview::Unavailable {
            reason: UnavailableReason::Binary,
            detail: "Binary content cannot be shown in the text diff.".into(),
        }),
        Err(AppError::Internal(msg)) if msg == "too large" => Ok(Preview::Unavailable {
            reason: UnavailableReason::TooLarge,
            detail: format!(
                "File exceeds preview limits ({} bytes or {} lines).",
                MAX_SIDE_BYTES, MAX_SIDE_LINES
            ),
        }),
        Err(AppError::Internal(msg)) if msg == "encoding" => Ok(Preview::Unavailable {
            reason: UnavailableReason::Encoding,
            detail: "Unsupported text encoding. Only UTF-8 is supported in v1.".into(),
        }),
        Err(other) => Err(other),
    }
}
