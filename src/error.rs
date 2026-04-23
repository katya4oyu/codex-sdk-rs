use std::io;

use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("JSON-RPC request `{method}` failed with code {code}: {message}")]
    JsonRpc {
        method: String,
        code: i64,
        message: String,
        data: Option<Value>,
    },

    #[error("protocol error: {message}")]
    Protocol { message: String },

    #[error("codex app-server process exited{status_suffix}: {stderr_tail}")]
    ProcessExited {
        status_suffix: String,
        stderr_tail: String,
    },

    #[error(
        "concurrent turn consumers are not supported; active turn `{active_turn_id}` blocks `{requested_turn_id}`"
    )]
    ConcurrentTurnConsumer {
        active_turn_id: String,
        requested_turn_id: String,
    },

    #[error("unsupported server request `{method}`")]
    UnsupportedServerRequest { method: String },

    #[error("turn `{turn_id}` failed: {message}")]
    TurnFailed { turn_id: String, message: String },
}

impl Error {
    pub(crate) fn process_exited(status_code: Option<i32>, stderr_tail: String) -> Self {
        let status_suffix = match status_code {
            Some(code) => format!(" with exit code {code}"),
            None => String::new(),
        };
        let stderr_tail = if stderr_tail.trim().is_empty() {
            "stderr was empty".to_string()
        } else {
            stderr_tail
        };
        Self::ProcessExited {
            status_suffix,
            stderr_tail,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
