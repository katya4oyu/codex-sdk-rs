use serde_json::Value;

use crate::ApprovalsReviewer;
use crate::AskForApproval;
use crate::Personality;
use crate::ReasoningEffort;
use crate::ReasoningSummary;
use crate::SandboxMode;
use crate::SandboxPolicy;
use crate::ServiceTier;

#[derive(Debug, Clone)]
pub struct AppServerConfig {
    pub codex_bin: String,
    pub cwd: Option<String>,
    pub env: Option<Vec<(String, String)>>,
    pub config_overrides: Vec<String>,
    pub client_name: String,
    pub client_version: String,
    pub experimental_api: bool,
}

impl Default for AppServerConfig {
    fn default() -> Self {
        Self {
            codex_bin: "codex".to_string(),
            cwd: None,
            env: None,
            config_overrides: Vec::new(),
            client_name: "codex_sdk_rs".to_string(),
            client_version: env!("CARGO_PKG_VERSION").to_string(),
            experimental_api: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ThreadOptions {
    pub model: Option<String>,
    pub model_provider: Option<String>,
    pub service_tier: Option<Option<ServiceTier>>,
    pub cwd: Option<String>,
    pub approval_policy: Option<AskForApproval>,
    pub approvals_reviewer: Option<ApprovalsReviewer>,
    pub sandbox: Option<SandboxMode>,
    pub config: Option<serde_json::Map<String, Value>>,
    pub service_name: Option<String>,
    pub base_instructions: Option<String>,
    pub developer_instructions: Option<String>,
    pub personality: Option<Personality>,
    pub ephemeral: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct TurnOptions {
    pub cwd: Option<String>,
    pub approval_policy: Option<AskForApproval>,
    pub approvals_reviewer: Option<ApprovalsReviewer>,
    pub sandbox_policy: Option<SandboxPolicy>,
    pub model: Option<String>,
    pub service_tier: Option<Option<ServiceTier>>,
    pub effort: Option<ReasoningEffort>,
    pub summary: Option<ReasoningSummary>,
    pub personality: Option<Personality>,
    pub output_schema: Option<Value>,
}
