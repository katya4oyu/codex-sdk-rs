use std::collections::VecDeque;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::Mutex as StdMutex;

use async_trait::async_trait;
use codex_app_server_protocol::InitializeCapabilities;
use codex_app_server_protocol::JSONRPCError;
use codex_app_server_protocol::JSONRPCMessage;
use codex_app_server_protocol::JSONRPCNotification;
use codex_app_server_protocol::JSONRPCRequest;
use codex_app_server_protocol::JSONRPCResponse;
use codex_app_server_protocol::RequestId;
use codex_app_server_protocol::ServerNotification;
use codex_app_server_protocol::ServerRequest;
use serde_json::Value;
use tokio::io::AsyncBufReadExt;
use tokio::io::AsyncWriteExt;
use tokio::io::BufReader;
use tokio::process::Child;
use tokio::process::ChildStdin;
use tokio::process::ChildStdout;
use tokio::process::Command;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::AppServerConfig;
use crate::ApprovalHandler;
use crate::ApprovalResponse;
use crate::Error;
use crate::Result;

#[async_trait]
pub trait AppServerTransport: Send + Sync {
    async fn request_raw(&self, method: &str, params: Value) -> Result<Value>;
    async fn notify_raw(&self, method: &str, params: Value) -> Result<()>;
    async fn next_notification(&self) -> Result<ServerNotification>;
}

pub struct SpawnTransport {
    state: Mutex<SpawnState>,
    approval_handler: Arc<dyn ApprovalHandler>,
    stderr_lines: Arc<StdMutex<VecDeque<String>>>,
}

struct SpawnState {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    pending_notifications: VecDeque<ServerNotification>,
}

impl SpawnTransport {
    pub async fn spawn(
        config: &AppServerConfig,
        approval_handler: Arc<dyn ApprovalHandler>,
    ) -> Result<Self> {
        let mut command = Command::new(&config.codex_bin);
        for kv in &config.config_overrides {
            command.arg("--config");
            command.arg(kv);
        }
        command.arg("app-server");
        command.arg("--listen");
        command.arg("stdio://");
        command.stdin(Stdio::piped());
        command.stdout(Stdio::piped());
        command.stderr(Stdio::piped());
        if let Some(cwd) = &config.cwd {
            command.current_dir(cwd);
        }
        if let Some(env) = &config.env {
            command.env_clear();
            for (key, value) in env {
                command.env(key, value);
            }
        }

        let mut child = command.spawn()?;
        let stdin = child.stdin.take().ok_or_else(|| Error::Protocol {
            message: "spawned codex app-server is missing stdin".to_string(),
        })?;
        let stdout = child.stdout.take().ok_or_else(|| Error::Protocol {
            message: "spawned codex app-server is missing stdout".to_string(),
        })?;
        let stderr = child.stderr.take().ok_or_else(|| Error::Protocol {
            message: "spawned codex app-server is missing stderr".to_string(),
        })?;

        let stderr_lines = Arc::new(StdMutex::new(VecDeque::with_capacity(400)));
        let stderr_target = Arc::clone(&stderr_lines);
        tokio::spawn(async move {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let mut lines = stderr_target.lock().expect("stderr mutex poisoned");
                if lines.len() >= 400 {
                    lines.pop_front();
                }
                lines.push_back(line);
            }
        });

        let transport = Self {
            state: Mutex::new(SpawnState {
                child,
                stdin,
                stdout: BufReader::new(stdout),
                pending_notifications: VecDeque::new(),
            }),
            approval_handler,
            stderr_lines,
        };
        transport.initialize(config).await?;
        Ok(transport)
    }

    async fn initialize(&self, config: &AppServerConfig) -> Result<()> {
        let params = serde_json::json!({
            "clientInfo": {
                "name": config.client_name,
                "title": "codex-sdk-rs",
                "version": config.client_version,
            },
            "capabilities": InitializeCapabilities {
                experimental_api: config.experimental_api,
                opt_out_notification_methods: None::<Vec<String>>,
            },
        });
        let _response = self.request_raw("initialize", params).await?;
        self.notify_raw("initialized", Value::Object(Default::default()))
            .await
    }

    async fn write_message_locked(state: &mut SpawnState, message: &JSONRPCMessage) -> Result<()> {
        let payload = serde_json::to_string(message)?;
        state.stdin.write_all(payload.as_bytes()).await?;
        state.stdin.write_all(b"\n").await?;
        state.stdin.flush().await?;
        Ok(())
    }

    async fn read_message_locked(
        &self,
        state: &mut SpawnState,
        method: Option<&str>,
    ) -> Result<JSONRPCMessage> {
        let mut line = String::new();
        let bytes = state.stdout.read_line(&mut line).await?;
        if bytes == 0 {
            let status = state.child.try_wait()?.and_then(|value| value.code());
            return Err(Error::process_exited(status, self.stderr_tail()));
        }
        let parsed = serde_json::from_str::<JSONRPCMessage>(&line)?;
        if let Some(method) = method
            && let JSONRPCMessage::Error(JSONRPCError { error, .. }) = &parsed
        {
            return Err(Error::JsonRpc {
                method: method.to_string(),
                code: error.code,
                message: error.message.clone(),
                data: error.data.clone(),
            });
        }
        Ok(parsed)
    }

    async fn handle_server_request_locked(
        &self,
        state: &mut SpawnState,
        request: JSONRPCRequest,
    ) -> Result<()> {
        let server_request = ServerRequest::try_from(request)?;
        let request_id = server_request.id().clone();
        let response = self.approval_handler.handle(&server_request);
        let message = match response {
            Ok(ApprovalResponse::Result(result)) => JSONRPCMessage::Response(JSONRPCResponse {
                id: request_id,
                result,
            }),
            Ok(ApprovalResponse::Error {
                code,
                message,
                data,
            }) => JSONRPCMessage::Error(JSONRPCError {
                id: request_id,
                error: codex_app_server_protocol::JSONRPCErrorError {
                    code,
                    message,
                    data,
                },
            }),
            Err(error) => JSONRPCMessage::Error(JSONRPCError {
                id: request_id,
                error: codex_app_server_protocol::JSONRPCErrorError {
                    code: -32000,
                    message: error.to_string(),
                    data: None,
                },
            }),
        };
        Self::write_message_locked(state, &message).await
    }

    fn stderr_tail(&self) -> String {
        self.stderr_lines
            .lock()
            .expect("stderr mutex poisoned")
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[async_trait]
impl AppServerTransport for SpawnTransport {
    async fn request_raw(&self, method: &str, params: Value) -> Result<Value> {
        let request_id = RequestId::String(Uuid::new_v4().to_string());
        let request = JSONRPCMessage::Request(JSONRPCRequest {
            id: request_id.clone(),
            method: method.to_string(),
            params: Some(params),
            trace: None,
        });
        let mut state = self.state.lock().await;
        Self::write_message_locked(&mut state, &request).await?;

        loop {
            match self.read_message_locked(&mut state, Some(method)).await? {
                JSONRPCMessage::Response(response) if response.id == request_id => {
                    return Ok(response.result);
                }
                JSONRPCMessage::Response(_) => continue,
                JSONRPCMessage::Notification(notification) => {
                    state
                        .pending_notifications
                        .push_back(ServerNotification::try_from(notification)?);
                }
                JSONRPCMessage::Request(request) => {
                    self.handle_server_request_locked(&mut state, request)
                        .await?;
                }
                JSONRPCMessage::Error(error) => {
                    return Err(Error::JsonRpc {
                        method: method.to_string(),
                        code: error.error.code,
                        message: error.error.message,
                        data: error.error.data,
                    });
                }
            }
        }
    }

    async fn notify_raw(&self, method: &str, params: Value) -> Result<()> {
        let mut state = self.state.lock().await;
        Self::write_message_locked(
            &mut state,
            &JSONRPCMessage::Notification(JSONRPCNotification {
                method: method.to_string(),
                params: Some(params),
            }),
        )
        .await
    }

    async fn next_notification(&self) -> Result<ServerNotification> {
        let mut state = self.state.lock().await;
        if let Some(notification) = state.pending_notifications.pop_front() {
            return Ok(notification);
        }

        loop {
            match self.read_message_locked(&mut state, None).await? {
                JSONRPCMessage::Notification(notification) => {
                    return Ok(ServerNotification::try_from(notification)?);
                }
                JSONRPCMessage::Request(request) => {
                    self.handle_server_request_locked(&mut state, request)
                        .await?;
                }
                JSONRPCMessage::Response(_) => {
                    return Err(Error::Protocol {
                        message:
                            "received unexpected JSON-RPC response while waiting for notification"
                                .to_string(),
                    });
                }
                JSONRPCMessage::Error(error) => {
                    return Err(Error::JsonRpc {
                        method: "notification".to_string(),
                        code: error.error.code,
                        message: error.error.message,
                        data: error.error.data,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) struct MockTransport {
    requests: Mutex<VecDeque<MockRequestExpectation>>,
    notifications: Mutex<VecDeque<Result<ServerNotification>>>,
}

#[cfg(test)]
pub(crate) struct MockRequestExpectation {
    pub method: String,
    pub response: Result<Value>,
}

#[cfg(test)]
impl MockTransport {
    pub(crate) fn new(
        requests: Vec<MockRequestExpectation>,
        notifications: Vec<Result<ServerNotification>>,
    ) -> Self {
        Self {
            requests: Mutex::new(VecDeque::from(requests)),
            notifications: Mutex::new(VecDeque::from(notifications)),
        }
    }
}

#[cfg(test)]
#[async_trait]
impl AppServerTransport for MockTransport {
    async fn request_raw(&self, method: &str, _params: Value) -> Result<Value> {
        let mut requests = self.requests.lock().await;
        let expected = requests.pop_front().ok_or_else(|| Error::Protocol {
            message: format!("unexpected request `{method}`"),
        })?;
        if expected.method != method {
            return Err(Error::Protocol {
                message: format!("expected request `{}`, got `{method}`", expected.method),
            });
        }
        expected.response
    }

    async fn notify_raw(&self, _method: &str, _params: Value) -> Result<()> {
        Ok(())
    }

    async fn next_notification(&self) -> Result<ServerNotification> {
        self.notifications
            .lock()
            .await
            .pop_front()
            .ok_or_else(|| Error::Protocol {
                message: "unexpected notification read".to_string(),
            })?
    }
}
