use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Git is not available. On macOS install Command Line Tools with `xcode-select --install`, then retry.")]
    GitUnavailable { detail: String },

    #[error("{0}")]
    InvalidRepository(String),

    #[error("The selected snapshot is no longer current. Refresh and try again.")]
    StaleSnapshot,

    #[error("Permission denied: {0}")]
    Permission(String),

    #[error("Git timed out after {0} seconds.")]
    Timeout(u64),

    #[error("Path disappeared or changed while reading: {0}")]
    PathDisappeared(String),

    #[error("Unexpected Git output: {0}")]
    UnexpectedGit(String),

    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::GitUnavailable { .. } => "git_unavailable",
            Self::InvalidRepository(_) => "invalid_repository",
            Self::StaleSnapshot => "stale_snapshot",
            Self::Permission(_) => "permission",
            Self::Timeout(_) => "timeout",
            Self::PathDisappeared(_) => "path_disappeared",
            Self::UnexpectedGit(_) => "unexpected_git",
            Self::Internal(_) => "internal",
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        ErrorPayload {
            code: self.code().to_string(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        match value.kind() {
            std::io::ErrorKind::PermissionDenied => Self::Permission(value.to_string()),
            std::io::ErrorKind::NotFound => Self::PathDisappeared(value.to_string()),
            _ => Self::Internal(value.to_string()),
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
