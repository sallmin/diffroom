use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::git::content::{build_preview, Preview};
use crate::git::status::{ChangeRow, StatusSnapshot};
use crate::git::{open_work_tree, status_snapshot, RepositoryIdentity};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositorySummary {
    pub session_id: String,
    pub root: String,
    pub label: String,
    pub branch: crate::git::status::BranchInfo,
    pub snapshot_revision: u64,
    pub rows: Vec<ChangeRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparisonResult {
    pub session_id: String,
    pub snapshot_revision: u64,
    pub row_id: String,
    pub preview: Preview,
}

struct Session {
    identity: RepositoryIdentity,
    snapshot: StatusSnapshot,
    next_revision: u64,
    refresh_inflight: bool,
    refresh_queued: bool,
}

pub struct SessionManager {
    inner: Mutex<HashMap<String, Session>>,
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub async fn open(&self, path: PathBuf) -> AppResult<RepositorySummary> {
        let identity = open_work_tree(&path).await?;
        let snapshot = status_snapshot(&identity.root, 1).await?;
        let session_id = Uuid::new_v4().to_string();
        let summary = summary_from(&session_id, &identity, &snapshot);

        let mut guard = self.inner.lock().map_err(|_| {
            AppError::Internal("session lock poisoned".into())
        })?;
        guard.insert(
            session_id.clone(),
            Session {
                identity,
                snapshot,
                next_revision: 2,
                refresh_inflight: false,
                refresh_queued: false,
            },
        );
        Ok(summary)
    }

    pub async fn refresh(&self, session_id: &str) -> AppResult<RepositorySummary> {
        let (root, revision) = {
            let mut guard = self.inner.lock().map_err(|_| {
                AppError::Internal("session lock poisoned".into())
            })?;
            let session = guard
                .get_mut(session_id)
                .ok_or_else(|| AppError::InvalidRepository("Unknown session".into()))?;
            if session.refresh_inflight {
                session.refresh_queued = true;
                let summary = summary_from(session_id, &session.identity, &session.snapshot);
                return Ok(summary);
            }
            session.refresh_inflight = true;
            let revision = session.next_revision;
            session.next_revision += 1;
            (session.identity.root.clone(), revision)
        };

        let result = status_snapshot(&root, revision).await;

        let (summary, queued) = {
            let mut guard = self.inner.lock().map_err(|_| {
                AppError::Internal("session lock poisoned".into())
            })?;
            let session = guard
                .get_mut(session_id)
                .ok_or_else(|| AppError::InvalidRepository("Unknown session".into()))?;
            session.refresh_inflight = false;
            let queued = session.refresh_queued;
            session.refresh_queued = false;
            match result {
                Ok(snapshot) => {
                    session.snapshot = snapshot;
                    let summary = summary_from(session_id, &session.identity, &session.snapshot);
                    Ok::<_, AppError>((summary, queued))
                }
                Err(err) => Err(err),
            }
        }?;

        if queued {
            return Box::pin(self.refresh(session_id)).await;
        }
        Ok(summary)
    }

    pub async fn load_comparison(
        &self,
        session_id: &str,
        snapshot_revision: u64,
        row_id: &str,
    ) -> AppResult<ComparisonResult> {
        let (root, head_oid, row) = {
            let guard = self.inner.lock().map_err(|_| {
                AppError::Internal("session lock poisoned".into())
            })?;
            let session = guard
                .get(session_id)
                .ok_or_else(|| AppError::InvalidRepository("Unknown session".into()))?;
            if session.snapshot.revision != snapshot_revision {
                return Err(AppError::StaleSnapshot);
            }
            let row = session
                .snapshot
                .rows
                .iter()
                .find(|row| row.id == row_id)
                .cloned()
                .ok_or(AppError::StaleSnapshot)?;
            (
                session.identity.root.clone(),
                session.snapshot.branch.oid.clone(),
                row,
            )
        };

        let preview = build_preview(&root, head_oid.as_deref(), &row).await?;
        Ok(ComparisonResult {
            session_id: session_id.to_string(),
            snapshot_revision,
            row_id: row_id.to_string(),
            preview,
        })
    }

    pub fn close(&self, session_id: &str) -> AppResult<()> {
        let mut guard = self.inner.lock().map_err(|_| {
            AppError::Internal("session lock poisoned".into())
        })?;
        guard.remove(session_id);
        Ok(())
    }
}

fn summary_from(
    session_id: &str,
    identity: &RepositoryIdentity,
    snapshot: &StatusSnapshot,
) -> RepositorySummary {
    let label = identity
        .root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("repository")
        .to_string();
    RepositorySummary {
        session_id: session_id.to_string(),
        root: identity.root.to_string_lossy().into_owned(),
        label,
        branch: snapshot.branch.clone(),
        snapshot_revision: snapshot.revision,
        rows: snapshot.rows.clone(),
    }
}
