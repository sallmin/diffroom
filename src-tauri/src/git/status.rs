use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeGroup {
    Staged,
    Unstaged,
    Untracked,
    Conflicted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Conflicted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRow {
    pub id: String,
    pub group: ChangeGroup,
    pub status: ChangeStatus,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_path: Option<String>,
    #[serde(skip)]
    pub path_bytes: Vec<u8>,
    #[serde(skip)]
    pub previous_path_bytes: Option<Vec<u8>>,
    #[serde(skip)]
    pub index_xy: (u8, u8),
    #[serde(skip)]
    pub worktree_xy: (u8, u8),
    #[serde(skip)]
    pub head_mode: Option<String>,
    #[serde(skip)]
    pub index_mode: Option<String>,
    #[serde(skip)]
    pub worktree_mode: Option<String>,
    #[serde(skip)]
    pub head_oid: Option<String>,
    #[serde(skip)]
    pub index_oid: Option<String>,
    #[serde(skip)]
    pub score: Option<u8>,
    #[serde(skip)]
    pub rename_kind: Option<RenameKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameKind {
    Rename,
    Copy,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub oid: Option<String>,
    pub is_detached: bool,
    pub is_initial: bool,
    pub upstream: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSnapshot {
    pub revision: u64,
    pub branch: BranchInfo,
    pub rows: Vec<ChangeRow>,
}

#[derive(Debug)]
struct OrdinaryEntry {
    xy: (u8, u8),
    #[allow(dead_code)]
    sub: String,
    head_mode: String,
    index_mode: String,
    worktree_mode: String,
    head_oid: String,
    index_oid: String,
    path: Vec<u8>,
}

#[derive(Debug)]
struct RenameEntry {
    ordinary: OrdinaryEntry,
    score: u8,
    kind: RenameKind,
    original_path: Vec<u8>,
}

#[derive(Debug)]
struct UnmergedEntry {
    xy: (u8, u8),
    #[allow(dead_code)]
    sub: String,
    stage1_mode: String,
    stage2_mode: String,
    #[allow(dead_code)]
    stage3_mode: String,
    worktree_mode: String,
    stage1_oid: String,
    stage2_oid: String,
    #[allow(dead_code)]
    stage3_oid: String,
    path: Vec<u8>,
}

pub fn parse_porcelain_v2(bytes: &[u8], revision: u64) -> AppResult<StatusSnapshot> {
    let mut branch = BranchInfo {
        name: "HEAD".into(),
        oid: None,
        is_detached: false,
        is_initial: false,
        upstream: None,
        ahead: None,
        behind: None,
    };
    let mut rows = Vec::new();
    let records = split_nul_records(bytes);
    let mut i = 0;
    while i < records.len() {
        let record = records[i];
        if record.is_empty() {
            i += 1;
            continue;
        }
        match record[0] {
            b'#' => {
                parse_branch_header(record, &mut branch)?;
                i += 1;
            }
            b'1' => {
                let entry = parse_ordinary(record)?;
                push_ordinary_rows(&mut rows, entry);
                i += 1;
            }
            b'2' => {
                i += 1;
                if i >= records.len() {
                    return Err(AppError::UnexpectedGit(
                        "rename record missing original path".into(),
                    ));
                }
                let original = records[i].to_vec();
                let entry = parse_rename(record, original)?;
                push_rename_rows(&mut rows, entry);
                i += 1;
            }
            b'u' => {
                let entry = parse_unmerged(record)?;
                rows.push(conflict_row(entry));
                i += 1;
            }
            b'?' => {
                let path = parse_path_record(record, b'?')?;
                rows.push(untracked_row(path));
                i += 1;
            }
            b'!' => {
                // Ignored entries are excluded from the normal list.
                i += 1;
            }
            _ => {
                return Err(AppError::UnexpectedGit(format!(
                    "unknown porcelain record type {}",
                    record[0] as char
                )));
            }
        }
    }

    Ok(StatusSnapshot {
        revision,
        branch,
        rows,
    })
}

fn split_nul_records(bytes: &[u8]) -> Vec<&[u8]> {
    let mut records = Vec::new();
    let mut start = 0;
    for (idx, byte) in bytes.iter().enumerate() {
        if *byte == 0 {
            records.push(&bytes[start..idx]);
            start = idx + 1;
        }
    }
    if start < bytes.len() {
        records.push(&bytes[start..]);
    }
    records
}

fn parse_branch_header(record: &[u8], branch: &mut BranchInfo) -> AppResult<()> {
    let text = std::str::from_utf8(record)
        .map_err(|_| AppError::UnexpectedGit("non-utf8 branch header".into()))?;
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.len() < 2 || parts[0] != "#" {
        return Err(AppError::UnexpectedGit(format!(
            "malformed branch header: {text}"
        )));
    }
    match parts[1] {
        "branch.oid" => {
            if parts.len() >= 3 {
                let oid = parts[2];
                if oid != "(initial)" {
                    branch.oid = Some(oid.to_string());
                }
            }
        }
        "branch.head" => {
            if parts.len() >= 3 {
                let name = parts[2];
                if name == "(detached)" {
                    branch.is_detached = true;
                    branch.name = "Detached HEAD".into();
                } else {
                    branch.name = name.to_string();
                }
            }
        }
        "branch.upstream" => {
            if parts.len() >= 3 {
                branch.upstream = Some(parts[2].to_string());
            }
        }
        "branch.ab" => {
            // # branch.ab +N -M
            for part in &parts[2..] {
                if let Some(rest) = part.strip_prefix('+') {
                    branch.ahead = rest.parse().ok();
                } else if let Some(rest) = part.strip_prefix('-') {
                    branch.behind = rest.parse().ok();
                }
            }
        }
        _ => {}
    }
    if branch.oid.is_none() && !branch.is_detached {
        // porcelain reports branch.oid (initial) for repos with no commits
        if text.contains("(initial)") || branch.oid.is_none() {
            // Detected via oid parser above; keep flag if still none after oid header.
        }
    }
    Ok(())
}

fn finalize_branch(branch: &mut BranchInfo) {
    if branch.oid.is_none() && !branch.is_detached {
        branch.is_initial = true;
        if branch.name == "HEAD" {
            branch.name = "Initial branch".into();
        } else if !branch.name.contains("(no commits)") {
            branch.name = format!("{} (no commits)", branch.name);
        }
    }
}

pub fn parse_porcelain_v2_with_branch(bytes: &[u8], revision: u64) -> AppResult<StatusSnapshot> {
    let mut snapshot = parse_porcelain_v2(bytes, revision)?;
    // Re-scan for initial oid marker explicitly.
    for record in split_nul_records(bytes) {
        if record.starts_with(b"# branch.oid (initial)") {
            snapshot.branch.is_initial = true;
            snapshot.branch.oid = None;
        }
    }
    finalize_branch(&mut snapshot.branch);
    Ok(snapshot)
}

fn parse_ordinary(record: &[u8]) -> AppResult<OrdinaryEntry> {
    // 1 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <path>
    let fields = split_ascii_fields(record, 9)?;
    if fields[0] != b"1" {
        return Err(AppError::UnexpectedGit("expected ordinary record".into()));
    }
    let xy = parse_xy(fields[1])?;
    Ok(OrdinaryEntry {
        xy,
        sub: bytes_to_string(fields[2])?,
        head_mode: bytes_to_string(fields[3])?,
        index_mode: bytes_to_string(fields[4])?,
        worktree_mode: bytes_to_string(fields[5])?,
        head_oid: bytes_to_string(fields[6])?,
        index_oid: bytes_to_string(fields[7])?,
        path: fields[8].to_vec(),
    })
}

fn parse_rename(record: &[u8], original_path: Vec<u8>) -> AppResult<RenameEntry> {
    // 2 <XY> <sub> <mH> <mI> <mW> <hH> <hI> <X><score> <path>\0<orig>
    let fields = split_ascii_fields(record, 10)?;
    if fields[0] != b"2" {
        return Err(AppError::UnexpectedGit("expected rename record".into()));
    }
    let xy = parse_xy(fields[1])?;
    let score_field = fields[8];
    if score_field.is_empty() {
        return Err(AppError::UnexpectedGit("missing rename score".into()));
    }
    let kind = match score_field[0] {
        b'R' => RenameKind::Rename,
        b'C' => RenameKind::Copy,
        other => {
            return Err(AppError::UnexpectedGit(format!(
                "unknown rename kind {}",
                other as char
            )));
        }
    };
    let score = std::str::from_utf8(&score_field[1..])
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok(RenameEntry {
        ordinary: OrdinaryEntry {
            xy,
            sub: bytes_to_string(fields[2])?,
            head_mode: bytes_to_string(fields[3])?,
            index_mode: bytes_to_string(fields[4])?,
            worktree_mode: bytes_to_string(fields[5])?,
            head_oid: bytes_to_string(fields[6])?,
            index_oid: bytes_to_string(fields[7])?,
            path: fields[9].to_vec(),
        },
        score,
        kind,
        original_path,
    })
}

fn parse_unmerged(record: &[u8]) -> AppResult<UnmergedEntry> {
    // u <xy> <sub> <m1> <m2> <m3> <mW> <h1> <h2> <h3> <path>
    let fields = split_ascii_fields(record, 11)?;
    if fields[0] != b"u" {
        return Err(AppError::UnexpectedGit("expected unmerged record".into()));
    }
    Ok(UnmergedEntry {
        xy: parse_xy(fields[1])?,
        sub: bytes_to_string(fields[2])?,
        stage1_mode: bytes_to_string(fields[3])?,
        stage2_mode: bytes_to_string(fields[4])?,
        stage3_mode: bytes_to_string(fields[5])?,
        worktree_mode: bytes_to_string(fields[6])?,
        stage1_oid: bytes_to_string(fields[7])?,
        stage2_oid: bytes_to_string(fields[8])?,
        stage3_oid: bytes_to_string(fields[9])?,
        path: fields[10].to_vec(),
    })
}

fn parse_path_record(record: &[u8], kind: u8) -> AppResult<Vec<u8>> {
    if record.len() < 2 || record[0] != kind || record[1] != b' ' {
        return Err(AppError::UnexpectedGit("malformed path record".into()));
    }
    Ok(record[2..].to_vec())
}

fn split_ascii_fields(record: &[u8], expected: usize) -> AppResult<Vec<&[u8]>> {
    let mut fields = Vec::with_capacity(expected);
    let mut start = 0;
    let mut count = 0;
    while count + 1 < expected {
        let mut idx = start;
        while idx < record.len() && record[idx] != b' ' {
            idx += 1;
        }
        if idx >= record.len() {
            return Err(AppError::UnexpectedGit(
                "porcelain record truncated".into(),
            ));
        }
        fields.push(&record[start..idx]);
        start = idx + 1;
        count += 1;
    }
    fields.push(&record[start..]);
    if fields.len() != expected {
        return Err(AppError::UnexpectedGit(
            "unexpected porcelain field count".into(),
        ));
    }
    Ok(fields)
}

fn parse_xy(field: &[u8]) -> AppResult<(u8, u8)> {
    if field.len() != 2 {
        return Err(AppError::UnexpectedGit("invalid XY status".into()));
    }
    Ok((field[0], field[1]))
}

fn bytes_to_string(bytes: &[u8]) -> AppResult<String> {
    std::str::from_utf8(bytes)
        .map(|s| s.to_string())
        .map_err(|_| AppError::UnexpectedGit("non-utf8 porcelain field".into()))
}

pub fn display_path(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let mut out = String::from("\\x");
            for b in bytes {
                out.push_str(&format!("{b:02x}"));
            }
            out
        }
    }
}

fn status_from_code(code: u8) -> Option<ChangeStatus> {
    match code {
        b'M' => Some(ChangeStatus::Modified),
        b'A' => Some(ChangeStatus::Added),
        b'D' => Some(ChangeStatus::Deleted),
        b'R' => Some(ChangeStatus::Renamed),
        b'C' => Some(ChangeStatus::Copied),
        b'T' => Some(ChangeStatus::TypeChanged),
        b'U' => Some(ChangeStatus::Conflicted),
        b'.' | b' ' => None,
        _ => Some(ChangeStatus::Modified),
    }
}

fn row_id(group: ChangeGroup, path: &[u8], previous: Option<&[u8]>) -> String {
    let group_key = match group {
        ChangeGroup::Staged => "staged",
        ChangeGroup::Unstaged => "unstaged",
        ChangeGroup::Untracked => "untracked",
        ChangeGroup::Conflicted => "conflicted",
    };
    let path_key = display_path(path);
    match previous {
        Some(prev) => format!("{group_key}:{path_key}<-{}", display_path(prev)),
        None => format!("{group_key}:{path_key}"),
    }
}

fn push_ordinary_rows(rows: &mut Vec<ChangeRow>, entry: OrdinaryEntry) {
    let (x, y) = entry.xy;
    if let Some(status) = status_from_code(x) {
        rows.push(ChangeRow {
            id: row_id(ChangeGroup::Staged, &entry.path, None),
            group: ChangeGroup::Staged,
            status,
            path: display_path(&entry.path),
            previous_path: None,
            path_bytes: entry.path.clone(),
            previous_path_bytes: None,
            index_xy: entry.xy,
            worktree_xy: entry.xy,
            head_mode: Some(entry.head_mode.clone()),
            index_mode: Some(entry.index_mode.clone()),
            worktree_mode: Some(entry.worktree_mode.clone()),
            head_oid: Some(entry.head_oid.clone()),
            index_oid: Some(entry.index_oid.clone()),
            score: None,
            rename_kind: None,
        });
    }
    if let Some(status) = status_from_code(y) {
        rows.push(ChangeRow {
            id: row_id(ChangeGroup::Unstaged, &entry.path, None),
            group: ChangeGroup::Unstaged,
            status,
            path: display_path(&entry.path),
            previous_path: None,
            path_bytes: entry.path.clone(),
            previous_path_bytes: None,
            index_xy: entry.xy,
            worktree_xy: entry.xy,
            head_mode: Some(entry.head_mode.clone()),
            index_mode: Some(entry.index_mode.clone()),
            worktree_mode: Some(entry.worktree_mode.clone()),
            head_oid: Some(entry.head_oid.clone()),
            index_oid: Some(entry.index_oid.clone()),
            score: None,
            rename_kind: None,
        });
    }
}

fn push_rename_rows(rows: &mut Vec<ChangeRow>, entry: RenameEntry) {
    let (x, y) = entry.ordinary.xy;
    let status = match entry.kind {
        RenameKind::Rename => ChangeStatus::Renamed,
        RenameKind::Copy => ChangeStatus::Copied,
    };
    if status_from_code(x).is_some() || x == b'R' || x == b'C' {
        rows.push(ChangeRow {
            id: row_id(
                ChangeGroup::Staged,
                &entry.ordinary.path,
                Some(&entry.original_path),
            ),
            group: ChangeGroup::Staged,
            status,
            path: display_path(&entry.ordinary.path),
            previous_path: Some(display_path(&entry.original_path)),
            path_bytes: entry.ordinary.path.clone(),
            previous_path_bytes: Some(entry.original_path.clone()),
            index_xy: entry.ordinary.xy,
            worktree_xy: entry.ordinary.xy,
            head_mode: Some(entry.ordinary.head_mode.clone()),
            index_mode: Some(entry.ordinary.index_mode.clone()),
            worktree_mode: Some(entry.ordinary.worktree_mode.clone()),
            head_oid: Some(entry.ordinary.head_oid.clone()),
            index_oid: Some(entry.ordinary.index_oid.clone()),
            score: Some(entry.score),
            rename_kind: Some(entry.kind),
        });
    }
    if let Some(wt_status) = status_from_code(y) {
        rows.push(ChangeRow {
            id: row_id(ChangeGroup::Unstaged, &entry.ordinary.path, None),
            group: ChangeGroup::Unstaged,
            status: wt_status,
            path: display_path(&entry.ordinary.path),
            previous_path: None,
            path_bytes: entry.ordinary.path.clone(),
            previous_path_bytes: None,
            index_xy: entry.ordinary.xy,
            worktree_xy: entry.ordinary.xy,
            head_mode: Some(entry.ordinary.head_mode.clone()),
            index_mode: Some(entry.ordinary.index_mode.clone()),
            worktree_mode: Some(entry.ordinary.worktree_mode.clone()),
            head_oid: Some(entry.ordinary.head_oid.clone()),
            index_oid: Some(entry.ordinary.index_oid.clone()),
            score: None,
            rename_kind: None,
        });
    }
}

fn conflict_row(entry: UnmergedEntry) -> ChangeRow {
    ChangeRow {
        id: row_id(ChangeGroup::Conflicted, &entry.path, None),
        group: ChangeGroup::Conflicted,
        status: ChangeStatus::Conflicted,
        path: display_path(&entry.path),
        previous_path: None,
        path_bytes: entry.path,
        previous_path_bytes: None,
        index_xy: entry.xy,
        worktree_xy: entry.xy,
        head_mode: Some(entry.stage1_mode),
        index_mode: Some(entry.stage2_mode),
        worktree_mode: Some(entry.worktree_mode),
        head_oid: Some(entry.stage1_oid),
        index_oid: Some(entry.stage2_oid),
        score: None,
        rename_kind: None,
    }
}

fn untracked_row(path: Vec<u8>) -> ChangeRow {
    ChangeRow {
        id: row_id(ChangeGroup::Untracked, &path, None),
        group: ChangeGroup::Untracked,
        status: ChangeStatus::Added,
        path: display_path(&path),
        previous_path: None,
        path_bytes: path,
        previous_path_bytes: None,
        index_xy: (b'?', b'?'),
        worktree_xy: (b'?', b'?'),
        head_mode: None,
        index_mode: None,
        worktree_mode: None,
        head_oid: None,
        index_oid: None,
        score: None,
        rename_kind: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modified_and_untracked() {
        let input = b"\
# branch.oid abcdef1234567890abcdef1234567890abcdef12\0\
# branch.head main\0\
1 AM N... 100644 100644 100644 abcdef1234567890abcdef1234567890abcdef12 fedcba0987654321fedcba0987654321fedcba09 file.txt\0\
? new file.txt\0";
        let snapshot = parse_porcelain_v2_with_branch(input, 1).unwrap();
        assert_eq!(snapshot.branch.name, "main");
        assert_eq!(snapshot.rows.len(), 3);
        assert!(snapshot
            .rows
            .iter()
            .any(|r| r.group == ChangeGroup::Staged && r.status == ChangeStatus::Added));
        assert!(snapshot
            .rows
            .iter()
            .any(|r| r.group == ChangeGroup::Unstaged && r.status == ChangeStatus::Modified));
        assert!(snapshot
            .rows
            .iter()
            .any(|r| r.group == ChangeGroup::Untracked && r.path == "new file.txt"));
    }

    #[test]
    fn parses_path_with_newline_via_nul_records() {
        // Path itself cannot contain NUL; spaces and unusual chars are fine.
        let input = b"1 .M N... 100644 100644 100644 abcdef1234567890abcdef1234567890abcdef12 abcdef1234567890abcdef1234567890abcdef12 path with spaces/tab\there.txt\0";
        let snapshot = parse_porcelain_v2_with_branch(input, 1).unwrap();
        assert_eq!(snapshot.rows.len(), 1);
        assert!(snapshot.rows[0].path.contains("path with spaces"));
    }

    #[test]
    fn parses_rename_record() {
        let input = b"\
# branch.oid abcdef1234567890abcdef1234567890abcdef12\0\
# branch.head main\0\
2 R. N... 100644 100644 100644 abcdef1234567890abcdef1234567890abcdef12 fedcba0987654321fedcba0987654321fedcba09 R100 new.txt\0\
old.txt\0";
        let snapshot = parse_porcelain_v2_with_branch(input, 3).unwrap();
        let staged = snapshot
            .rows
            .iter()
            .find(|r| r.group == ChangeGroup::Staged)
            .unwrap();
        assert_eq!(staged.status, ChangeStatus::Renamed);
        assert_eq!(staged.path, "new.txt");
        assert_eq!(staged.previous_path.as_deref(), Some("old.txt"));
    }
}
