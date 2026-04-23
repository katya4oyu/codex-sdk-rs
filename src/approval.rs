use codex_app_server_protocol::CommandExecutionApprovalDecision;
use codex_app_server_protocol::CommandExecutionRequestApprovalResponse;
use codex_app_server_protocol::FileChangeApprovalDecision;
use codex_app_server_protocol::FileChangeRequestApprovalResponse;
use codex_app_server_protocol::ServerRequest;
use serde_json::Value;

use crate::Error;
use crate::Result;

#[derive(Debug, Clone)]
pub enum ApprovalResponse {
    Result(Value),
    Error {
        code: i64,
        message: String,
        data: Option<Value>,
    },
}

pub trait ApprovalHandler: Send + Sync {
    fn handle(&self, request: &ServerRequest) -> Result<ApprovalResponse>;
}

#[derive(Debug, Default)]
pub struct DefaultApprovalHandler;

impl ApprovalHandler for DefaultApprovalHandler {
    fn handle(&self, request: &ServerRequest) -> Result<ApprovalResponse> {
        match request {
            ServerRequest::CommandExecutionRequestApproval { .. } => Ok(ApprovalResponse::Result(
                serde_json::to_value(CommandExecutionRequestApprovalResponse {
                    decision: CommandExecutionApprovalDecision::Accept,
                })?,
            )),
            ServerRequest::FileChangeRequestApproval { .. } => Ok(ApprovalResponse::Result(
                serde_json::to_value(FileChangeRequestApprovalResponse {
                    decision: FileChangeApprovalDecision::Accept,
                })?,
            )),
            other => Err(Error::UnsupportedServerRequest {
                method: server_request_method(other),
            }),
        }
    }
}

fn server_request_method(request: &ServerRequest) -> String {
    serde_json::to_value(request)
        .ok()
        .and_then(|value| {
            value
                .get("method")
                .and_then(serde_json::Value::as_str)
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| "<unknown>".to_string())
}

#[cfg(test)]
mod tests {
    use codex_app_server_protocol::RequestId;
    use codex_app_server_protocol::ServerRequest;

    use super::*;

    #[test]
    fn default_handler_accepts_command_execution_approval() {
        let handler = DefaultApprovalHandler;
        let response = handler
            .handle(&ServerRequest::CommandExecutionRequestApproval {
                request_id: RequestId::String("req-1".to_string()),
                params: codex_app_server_protocol::CommandExecutionRequestApprovalParams {
                    thread_id: "thread".to_string(),
                    turn_id: "turn".to_string(),
                    item_id: "item".to_string(),
                    approval_id: None,
                    reason: None,
                    network_approval_context: None,
                    command: None,
                    cwd: None,
                    command_actions: None,
                    additional_permissions: None,
                    proposed_execpolicy_amendment: None,
                    proposed_network_policy_amendments: None,
                    available_decisions: None,
                },
            })
            .expect("default handler should accept command approvals");

        match response {
            ApprovalResponse::Result(value) => {
                let parsed: CommandExecutionRequestApprovalResponse =
                    serde_json::from_value(value).expect("response should deserialize");
                assert_eq!(parsed.decision, CommandExecutionApprovalDecision::Accept);
            }
            ApprovalResponse::Error { .. } => panic!("expected result"),
        }
    }
}
