use std::sync::Arc;

use async_stream::try_stream;
use codex_app_server_protocol::ServerNotification;
use codex_app_server_protocol::ThreadItem;
use codex_app_server_protocol::ThreadResumeParams;
use codex_app_server_protocol::ThreadResumeResponse;
use codex_app_server_protocol::ThreadStartParams;
use codex_app_server_protocol::ThreadStartResponse;
use codex_app_server_protocol::ThreadTokenUsageUpdatedNotification;
use codex_app_server_protocol::Turn;
use codex_app_server_protocol::TurnCompletedNotification;
use codex_app_server_protocol::TurnStartParams;
use codex_app_server_protocol::TurnStartResponse;
use codex_app_server_protocol::TurnStatus;
use futures_core::Stream;
use futures_util::StreamExt;
use tokio::sync::Mutex;

use crate::AppServerConfig;
use crate::ApprovalHandler;
use crate::DefaultApprovalHandler;
use crate::Error;
use crate::Input;
use crate::Notification;
use crate::Result;
use crate::RunResult;
use crate::ThreadOptions;
use crate::TurnCompleted;
use crate::TurnOptions;
use crate::transport::AppServerTransport;
use crate::transport::SpawnTransport;

pub struct Codex {
    inner: Arc<ClientInner>,
}

pub struct Thread {
    inner: Arc<ClientInner>,
    id: String,
}

pub struct TurnHandle {
    inner: Arc<ClientInner>,
    thread_id: String,
    id: String,
}

struct ClientInner {
    transport: Arc<dyn AppServerTransport>,
    active_turn_consumer: Mutex<Option<String>>,
}

struct TurnConsumerLease {
    inner: Arc<ClientInner>,
    turn_id: String,
}

impl Codex {
    pub async fn spawn(config: AppServerConfig) -> Result<Self> {
        Self::spawn_with_approval_handler(config, Arc::new(DefaultApprovalHandler)).await
    }

    pub async fn spawn_with_approval_handler(
        config: AppServerConfig,
        approval_handler: Arc<dyn ApprovalHandler>,
    ) -> Result<Self> {
        let transport = SpawnTransport::spawn(&config, approval_handler).await?;
        Ok(Self {
            inner: Arc::new(ClientInner {
                transport: Arc::new(transport),
                active_turn_consumer: Mutex::new(None),
            }),
        })
    }

    #[cfg(test)]
    pub(crate) fn from_transport(transport: Arc<dyn AppServerTransport>) -> Self {
        Self {
            inner: Arc::new(ClientInner {
                transport,
                active_turn_consumer: Mutex::new(None),
            }),
        }
    }

    pub async fn start_thread(&self, options: ThreadOptions) -> Result<Thread> {
        let params = ThreadStartParams {
            model: options.model,
            model_provider: options.model_provider,
            service_tier: options.service_tier,
            cwd: options.cwd,
            approval_policy: options.approval_policy,
            approvals_reviewer: options.approvals_reviewer,
            sandbox: options.sandbox,
            config: options
                .config
                .map(serde_json::Map::into_iter)
                .map(Iterator::collect),
            service_name: options.service_name,
            base_instructions: options.base_instructions,
            developer_instructions: options.developer_instructions,
            personality: options.personality,
            ephemeral: options.ephemeral,
            ..ThreadStartParams::default()
        };
        let response: ThreadStartResponse = self.inner.request("thread/start", &params).await?;
        Ok(Thread {
            inner: Arc::clone(&self.inner),
            id: response.thread.id,
        })
    }

    pub async fn resume_thread(&self, thread_id: impl Into<String>) -> Result<Thread> {
        self.resume_thread_with_options(thread_id, ThreadOptions::default())
            .await
    }

    pub async fn resume_thread_with_options(
        &self,
        thread_id: impl Into<String>,
        options: ThreadOptions,
    ) -> Result<Thread> {
        let thread_id = thread_id.into();
        let params = ThreadResumeParams {
            thread_id: thread_id.clone(),
            history: None,
            path: None,
            model: options.model,
            model_provider: options.model_provider,
            service_tier: options.service_tier,
            cwd: options.cwd,
            approval_policy: options.approval_policy,
            approvals_reviewer: options.approvals_reviewer,
            sandbox: options.sandbox,
            config: options
                .config
                .map(serde_json::Map::into_iter)
                .map(Iterator::collect),
            base_instructions: options.base_instructions,
            developer_instructions: options.developer_instructions,
            personality: options.personality,
            persist_extended_history: false,
        };
        let response: ThreadResumeResponse = self.inner.request("thread/resume", &params).await?;
        Ok(Thread {
            inner: Arc::clone(&self.inner),
            id: response.thread.id,
        })
    }
}

impl Thread {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub async fn run(&self, input: impl Into<Input>, options: TurnOptions) -> Result<RunResult> {
        let turn = self.turn(input, options).await?;
        turn.collect_run_result().await
    }

    pub async fn turn(&self, input: impl Into<Input>, options: TurnOptions) -> Result<TurnHandle> {
        let params = TurnStartParams {
            thread_id: self.id.clone(),
            input: input.into().into_wire(),
            cwd: options.cwd.map(Into::into),
            approval_policy: options.approval_policy,
            approvals_reviewer: options.approvals_reviewer,
            sandbox_policy: options.sandbox_policy,
            model: options.model,
            service_tier: options.service_tier,
            effort: options.effort,
            summary: options.summary,
            personality: options.personality,
            output_schema: options.output_schema,
            responsesapi_client_metadata: None,
            collaboration_mode: None,
        };
        let response: TurnStartResponse = self.inner.request("turn/start", &params).await?;
        Ok(TurnHandle {
            inner: Arc::clone(&self.inner),
            thread_id: self.id.clone(),
            id: response.turn.id,
        })
    }
}

impl TurnHandle {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn thread_id(&self) -> &str {
        &self.thread_id
    }

    pub async fn steer(&self, input: impl Into<Input>) -> Result<()> {
        let params = serde_json::json!({
            "threadId": self.thread_id,
            "turnId": self.id,
            "input": input.into().into_wire(),
        });
        let _response: serde_json::Value = self.inner.request_value("turn/steer", params).await?;
        Ok(())
    }

    pub async fn interrupt(&self) -> Result<()> {
        let params = serde_json::json!({
            "threadId": self.thread_id,
            "turnId": self.id,
        });
        let _response: serde_json::Value =
            self.inner.request_value("turn/interrupt", params).await?;
        Ok(())
    }

    pub fn stream(&self) -> impl Stream<Item = Result<Notification>> + Send + 'static {
        let inner = Arc::clone(&self.inner);
        let turn_id = self.id.clone();
        try_stream! {
            let _lease = inner.acquire_turn_consumer(turn_id.clone()).await?;
            loop {
                let event = inner.next_notification().await?;
                let is_done = matches!(
                    &event,
                    ServerNotification::TurnCompleted(payload) if payload.turn.id == turn_id
                );
                yield event;
                if is_done {
                    break;
                }
            }
        }
    }

    pub async fn run(&self) -> Result<TurnCompleted> {
        let mut stream = Box::pin(self.stream());
        let mut completed = None;
        while let Some(event) = stream.next().await {
            match event? {
                ServerNotification::TurnCompleted(payload) if payload.turn.id == self.id => {
                    completed = Some(payload.turn);
                    break;
                }
                _ => {}
            }
        }
        let turn = completed.ok_or_else(|| Error::Protocol {
            message: format!("turn/completed was not received for `{}`", self.id),
        })?;
        ensure_turn_succeeded(&turn)?;
        Ok(turn)
    }

    async fn collect_run_result(&self) -> Result<RunResult> {
        let mut items = Vec::<ThreadItem>::new();
        let mut usage = None;
        let mut completed = None::<Turn>;
        let mut stream = Box::pin(self.stream());
        while let Some(event) = stream.next().await {
            match event? {
                ServerNotification::ItemCompleted(payload) if payload.turn_id == self.id => {
                    items.push(payload.item);
                }
                ServerNotification::ThreadTokenUsageUpdated(
                    ThreadTokenUsageUpdatedNotification {
                        turn_id,
                        token_usage,
                        ..
                    },
                ) if turn_id == self.id => {
                    usage = Some(token_usage);
                }
                ServerNotification::TurnCompleted(TurnCompletedNotification { turn, .. })
                    if turn.id == self.id =>
                {
                    completed = Some(turn);
                    break;
                }
                _ => {}
            }
        }
        let completed = completed.ok_or_else(|| Error::Protocol {
            message: format!("turn/completed was not received for `{}`", self.id),
        })?;
        ensure_turn_succeeded(&completed)?;
        Ok(RunResult {
            final_response: final_response_from_items(&items),
            items,
            usage,
        })
    }
}

impl ClientInner {
    async fn request<T>(&self, method: &str, params: &impl serde::Serialize) -> Result<T>
    where
        T: serde::de::DeserializeOwned,
    {
        serde_json::from_value(
            self.request_value(method, serde_json::to_value(params)?)
                .await?,
        )
        .map_err(Into::into)
    }

    async fn request_value(
        &self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value> {
        self.transport.request_raw(method, params).await
    }

    async fn next_notification(&self) -> Result<ServerNotification> {
        self.transport.next_notification().await
    }

    async fn acquire_turn_consumer(self: &Arc<Self>, turn_id: String) -> Result<TurnConsumerLease> {
        let mut active = self.active_turn_consumer.lock().await;
        if let Some(existing) = active.as_ref() {
            return Err(Error::ConcurrentTurnConsumer {
                active_turn_id: existing.clone(),
                requested_turn_id: turn_id,
            });
        }
        *active = Some(turn_id.clone());
        Ok(TurnConsumerLease {
            inner: Arc::clone(self),
            turn_id,
        })
    }
}

impl Drop for TurnConsumerLease {
    fn drop(&mut self) {
        let inner = Arc::clone(&self.inner);
        let turn_id = self.turn_id.clone();
        tokio::spawn(async move {
            let mut active = inner.active_turn_consumer.lock().await;
            if active.as_deref() == Some(turn_id.as_str()) {
                *active = None;
            }
        });
    }
}

fn ensure_turn_succeeded(turn: &Turn) -> Result<()> {
    if turn.status != TurnStatus::Failed {
        return Ok(());
    }
    let message = turn
        .error
        .as_ref()
        .map(|error| error.message.clone())
        .unwrap_or_else(|| "turn failed without error details".to_string());
    Err(Error::TurnFailed {
        turn_id: turn.id.clone(),
        message,
    })
}

fn final_response_from_items(items: &[ThreadItem]) -> Option<String> {
    items.iter().rev().find_map(|item| match item {
        ThreadItem::AgentMessage { text, .. } => Some(text.clone()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use codex_app_server_protocol::ApprovalsReviewer;
    use codex_app_server_protocol::AskForApproval;
    use codex_app_server_protocol::SandboxPolicy;
    use codex_app_server_protocol::ServerNotification;
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::transport::MockRequestExpectation;
    use crate::transport::MockTransport;

    fn thread_start_response(thread_id: &str) -> serde_json::Value {
        serde_json::json!({
            "thread": {
                "id": thread_id,
                "forkedFromId": null,
                "preview": "",
                "ephemeral": true,
                "modelProvider": "openai",
                "createdAt": 0,
                "updatedAt": 0,
                "status": { "type": "idle" },
                "path": null,
                "cwd": "/tmp",
                "cliVersion": "0.0.0-test",
                "source": "cli",
                "agentNickname": null,
                "agentRole": null,
                "gitInfo": null,
                "name": null,
                "turns": []
            },
            "model": "gpt-5",
            "modelProvider": "openai",
            "serviceTier": null,
            "cwd": "/tmp",
            "instructionSources": [],
            "approvalPolicy": serde_json::to_value(AskForApproval::Never).expect("approval policy should serialize"),
            "approvalsReviewer": serde_json::to_value(ApprovalsReviewer::User).expect("approvals reviewer should serialize"),
            "sandbox": serde_json::to_value(SandboxPolicy::DangerFullAccess).expect("sandbox policy should serialize"),
            "reasoningEffort": null
        })
    }

    fn turn_start_response(turn_id: &str) -> serde_json::Value {
        serde_json::json!({
            "turn": {
                "id": turn_id,
                "items": [],
                "status": "inProgress",
                "error": null,
                "startedAt": null,
                "completedAt": null,
                "durationMs": null
            }
        })
    }

    fn item_completed_notification(turn_id: &str, text: &str) -> ServerNotification {
        ServerNotification::ItemCompleted(codex_app_server_protocol::ItemCompletedNotification {
            thread_id: "thread-1".to_string(),
            turn_id: turn_id.to_string(),
            item: ThreadItem::AgentMessage {
                id: "item-1".to_string(),
                text: text.to_string(),
                phase: None,
                memory_citation: None,
            },
        })
    }

    fn turn_completed_notification(turn_id: &str) -> ServerNotification {
        ServerNotification::TurnCompleted(codex_app_server_protocol::TurnCompletedNotification {
            thread_id: "thread-1".to_string(),
            turn: Turn {
                id: turn_id.to_string(),
                items: Vec::new(),
                status: TurnStatus::Completed,
                error: None,
                started_at: None,
                completed_at: Some(0),
                duration_ms: Some(1),
            },
        })
    }

    #[tokio::test]
    async fn initialize_handshake_is_performed_by_spawn_config_surface() {
        let transport = MockTransport::new(
            vec![MockRequestExpectation {
                method: "thread/start".to_string(),
                response: Ok(thread_start_response("thread-1")),
            }],
            vec![],
        );
        let codex = Codex::from_transport(Arc::new(transport));
        let thread = codex
            .start_thread(ThreadOptions::default())
            .await
            .expect("thread/start should succeed");
        assert_eq!(thread.id(), "thread-1");
    }

    #[tokio::test]
    async fn run_collects_completed_items_and_final_response() {
        let transport = MockTransport::new(
            vec![
                MockRequestExpectation {
                    method: "thread/start".to_string(),
                    response: Ok(thread_start_response("thread-1")),
                },
                MockRequestExpectation {
                    method: "turn/start".to_string(),
                    response: Ok(turn_start_response("turn-1")),
                },
            ],
            vec![
                Ok(item_completed_notification("turn-1", "hello")),
                Ok(turn_completed_notification("turn-1")),
            ],
        );
        let codex = Codex::from_transport(Arc::new(transport));
        let thread = codex
            .start_thread(ThreadOptions::default())
            .await
            .expect("thread/start should succeed");

        let result = thread
            .run("say hello", TurnOptions::default())
            .await
            .expect("run should succeed");

        assert_eq!(result.final_response, Some("hello".to_string()));
        assert_eq!(result.items.len(), 1);
    }

    #[tokio::test]
    async fn concurrent_turn_consumers_fail_clearly() {
        let transport = MockTransport::new(
            vec![
                MockRequestExpectation {
                    method: "thread/start".to_string(),
                    response: Ok(thread_start_response("thread-1")),
                },
                MockRequestExpectation {
                    method: "turn/start".to_string(),
                    response: Ok(turn_start_response("turn-1")),
                },
            ],
            vec![Ok(turn_completed_notification("turn-1"))],
        );
        let codex = Codex::from_transport(Arc::new(transport));
        let thread = codex
            .start_thread(ThreadOptions::default())
            .await
            .expect("thread/start should succeed");
        let turn = thread
            .turn("hello", TurnOptions::default())
            .await
            .expect("turn/start should succeed");

        let mut stream_one = Box::pin(turn.stream());
        let first = stream_one.next().await.expect("stream should yield");
        assert!(first.is_ok());

        let mut stream_two = Box::pin(turn.stream());
        let second = stream_two
            .next()
            .await
            .expect("second stream should yield an error");
        assert!(matches!(second, Err(Error::ConcurrentTurnConsumer { .. })));
    }
}
