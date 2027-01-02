// SPDX-License-Identifier: Elastic-2.0
//! The rmcp server: capability advertisement and the tool, resource and
//! skills handlers. Result rendering lives in `render`, the transport loop
//! and its deadlines in `transport`.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CustomRequest, CustomResult, ErrorCode,
    GetSkillRequestParams, GetSkillResult, Implementation, ListResourcesResult, ListSkillsResult,
    ListToolsResult, PaginatedRequestParams, ReadResourceDirectoryRequestParams,
    ReadResourceRequestParams, ReadResourceResponse, Resource, ResourceUpdatedNotificationParam,
    ResultType, ServerCapabilities, ServerConfig, SubscribeRequestParams, SubscriptionFilter, Tool,
    ToolAnnotations, UnsubscribeRequestParams,
};
use rmcp::service::{NotificationContext, Peer, RequestContext, SubscriptionContext};
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler};
use serde_json::{Value, json};
use tokio::time::Instant as TokioInstant;

use tessera_core::mcp::{RateLimits, RejectCode, TokenBucket, ToolClass};

use crate::policy::{Policy, SharedLimiter, SharedPolicy, tick};
use crate::port::{ControlPort, SessionChangeTopic};
use crate::resources::{self, RESOURCES};
use crate::skills::{Catalog, SkillsError};
use crate::tools::{ToolSpec, registry};

pub(crate) mod render;
mod transport;

pub use render::AUDIT_TARGET;
use render::JSON_MIME;
use transport::Listening;
pub use transport::{
    Activity, Clock, HANDSHAKE_TIMEOUT, IDLE_TIMEOUT, MAX_FRAME_BYTES, Timeouts, serve,
};

/// MCP extension id of the skills proposal (directory-read variant).
pub const SKILLS_EXTENSION_ID: &str = "io.modelcontextprotocol/skills";

#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("MCP handshake failed: {0}")]
    Handshake(String),
    #[error("MCP session task failed: {0}")]
    Session(String),
}

pub struct TesseraServer {
    connection: crate::agent_log::Connection,
    port: Arc<dyn ControlPort>,
    policy: SharedPolicy,
    /// The listener-wide ceiling shared by every connection.
    limiter: SharedLimiter,
    /// This connection's own budget.
    local: std::sync::Mutex<TokenBucket>,
    activity: Activity,
    peer_pid: Option<u32>,
    catalog: &'static Catalog,
    clock: Clock,
    /// Whether `limiter` is this server's own, so `with_clock` may re-seat it.
    own_limiter: bool,
    /// Zero of the rate limiter's tick scale; a listener's connections share it.
    origin: TokioInstant,
    /// Resource URIs this connection is currently subscribed to.
    subscriptions: Arc<std::sync::Mutex<BTreeMap<&'static str, Listening>>>,
    /// Whether the port event listener task has been started for this connection.
    listener_started: std::sync::Mutex<bool>,
    /// Dropped with the server to stop any spawned subscription listener task.
    shutdown_tx: tokio::sync::watch::Sender<()>,
}

impl TesseraServer {
    pub fn new(port: Arc<dyn ControlPort>, policy: Policy) -> Self {
        let origin = TokioInstant::now();
        let now = tick(origin, origin);
        let (shutdown_tx, _) = tokio::sync::watch::channel(());
        Self {
            port,
            policy: SharedPolicy::new(policy),
            limiter: SharedLimiter::new(TokenBucket::global(RateLimits::STANDARD, now)),
            local: std::sync::Mutex::new(TokenBucket::new(RateLimits::STANDARD, now)),
            connection: crate::agent_log::AgentLog::default().connection(),
            activity: Activity::new(),
            peer_pid: None,
            catalog: Catalog::shared_bundled(),
            clock: TokioInstant::now,
            origin,
            own_limiter: true,
            subscriptions: Arc::default(),
            listener_started: std::sync::Mutex::new(false),
            shutdown_tx,
        }
    }

    fn identify(&self, context: &RequestContext<RoleServer>) {
        if let Some(client) = context.client_info() {
            self.connection
                .join(client.title.as_deref().unwrap_or_default(), &client.name);
        }
    }

    pub fn with_log(mut self, log: &crate::agent_log::AgentLog) -> Self {
        self.connection = log.connection();
        self
    }
    /// The connecting process, for the audit log only.
    pub fn with_peer_pid(mut self, pid: Option<u32>) -> Self {
        self.peer_pid = pid;
        self
    }

    /// The connection's activity record, for the listener to rank connections
    /// by idleness when it needs a slot.
    pub fn activity(&self) -> Activity {
        self.activity.clone()
    }

    /// Serves with a policy the daemon can replace while connections live.
    pub fn with_shared_policy(mut self, policy: SharedPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Serves with a rate limiter shared across all connections of the listener.
    pub fn with_shared_limiter(mut self, limiter: SharedLimiter) -> Self {
        self.limiter = limiter;
        self.own_limiter = false;
        self
    }

    /// Reads the rate limiter's time from `clock` (tests freeze it).
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self.origin = clock();
        let now = tick(self.origin, self.origin);
        self.local = std::sync::Mutex::new(TokenBucket::new(RateLimits::STANDARD, now));
        if self.own_limiter {
            self.limiter = SharedLimiter::new(TokenBucket::global(RateLimits::STANDARD, now));
        }
        self
    }

    /// Puts this connection on the tick scale of `origin`, the one its
    /// listener's shared limiter was created on.
    pub fn with_origin(mut self, origin: TokioInstant) -> Self {
        self.origin = origin;
        let now = tick(origin, (self.clock)());
        self.local = std::sync::Mutex::new(TokenBucket::new(RateLimits::STANDARD, now));
        self
    }

    fn tools(&self) -> impl Iterator<Item = &'static ToolSpec> {
        let policy = self.policy.get();
        registry().iter().filter(move |spec| policy.permits(spec))
    }

    /// Resources the policy of this moment permits, advertised exactly like the
    /// tools.
    fn resources(&self) -> impl Iterator<Item = &'static resources::ResourceSpec> {
        let policy = self.policy.get();
        RESOURCES
            .iter()
            .filter(move |spec| policy.permits_resource(spec.uri))
    }

    /// One token of the class's bucket, from the connection's own budget and
    /// then the listener-wide ceiling, through the path `tools/call`,
    /// `resources/read` and the custom methods share. Spending a token is not
    /// activity: only a request the server recognises is.
    fn take(&self, class: ToolClass) -> bool {
        let now = tick(self.origin, (self.clock)());
        let own = self
            .local
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take(now, class);
        own && self.limiter.take(now, class)
    }

    /// [`Self::take`] for a request that marks the connection live: only a
    /// request the rate limiter accepts counts, so a refused flood cannot keep
    /// a slot.
    fn admitted(&self, class: ToolClass) -> bool {
        let granted = self.take(class);
        if granted {
            self.activity.touch();
            self.connection.touch();
        }
        granted
    }

    /// A skills request: it spends a read token and marks the connection live;
    /// the catalog's JSON answer is read back as the typed rmcp result.
    fn skills_request<T: serde::de::DeserializeOwned>(
        &self,
        answer: impl FnOnce(&Catalog) -> Result<Value, SkillsError>,
    ) -> Result<T, McpError> {
        if !self.take(ToolClass::Read) {
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        self.activity.touch();
        self.connection.touch();
        answer(self.catalog)
            .map_err(|error| McpError::invalid_params(error.to_string(), None))
            .and_then(|value| {
                serde_json::from_value(value)
                    .map_err(|error| McpError::internal_error(error.to_string(), None))
            })
    }
    /// Starts the background task forwarding `ControlPort::subscribe_events()`
    /// to `notifications/resources/updated` once per connection.
    pub(super) fn ensure_subscription_listener(&self, peer: &Peer<RoleServer>) {
        let mut started = self
            .listener_started
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *started {
            return;
        }
        *started = true;
        drop(started);

        let mut events = self.port.subscribe_events();
        let peer = peer.clone();
        let subscriptions = Arc::clone(&self.subscriptions);
        let policy = self.policy.clone();
        let mut shutdown = self.shutdown_tx.subscribe();
        tokio::spawn(async move {
            loop {
                let topic = tokio::select! {
                    _ = shutdown.changed() => break,
                    topic = next_change(&mut events) => topic,
                };
                let uri = resources::for_topic(topic).uri;
                let subscribed = subscriptions
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .contains_key(uri);
                if !subscribed || !policy.get().permits_resource(uri) {
                    continue;
                }
                if peer
                    .notify_resource_updated(ResourceUpdatedNotificationParam::new(uri))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });
    }
}

/// The next change `events` tells of; without a feed, or after its end, none ever comes.
async fn next_change(
    events: &mut Option<tokio::sync::broadcast::Receiver<SessionChangeTopic>>,
) -> SessionChangeTopic {
    use tokio::sync::broadcast::error::RecvError;
    while let Some(feed) = events {
        match feed.recv().await {
            Ok(topic) => return topic,
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => *events = None,
        }
    }
    std::future::pending().await
}

impl ServerHandler for TesseraServer {
    fn get_info(&self) -> ServerConfig {
        let skills = json!({"directoryRead": true})
            .as_object()
            .cloned()
            .unwrap_or_default();
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_tool_list_changed()
            .enable_resources()
            .enable_resources_subscribe()
            .enable_extensions_with(BTreeMap::from([(SKILLS_EXTENSION_ID.to_owned(), skills)]))
            .build();
        ServerConfig::new(capabilities)
            .with_server_info(Implementation::new("tessera", env!("CARGO_PKG_VERSION")))
            .with_instructions("Tessera window manager: read the tessera-* skills first.")
    }

    /// The session of an agent that opened it with `initialize` starts: from here it is told
    /// when the tools it may see change.
    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        if let Some(info) = context.peer.peer_info() {
            let client = &info.client_info;
            self.connection
                .join(client.title.as_deref().unwrap_or_default(), &client.name);
        }
        let mut offered = self.policy.offered_tools();
        let mut shutdown = self.shutdown_tx.subscribe();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown.changed() => break,
                    () = offered.changed() => {
                        if context.peer.notify_tool_list_changed().await.is_err() {
                            break;
                        }
                    }
                }
            }
        });
    }

    /// Since protocol 2026-07-28 a client asks for the notices it wants: changes of the tool
    /// list, and of the resources that it may read.
    fn accepted_subscription_filter(
        &self,
        requested: &SubscriptionFilter,
    ) -> Option<SubscriptionFilter> {
        let mut accepted = SubscriptionFilter::default();
        accepted.tools_list_changed = requested.tools_list_changed;
        let policy = self.policy.get();
        accepted.resource_subscriptions = requested.resource_subscriptions.as_ref().map(|uris| {
            uris.iter()
                .filter(|uri| {
                    resources::find(uri).is_some_and(|spec| policy.permits_resource(spec.uri))
                })
                .cloned()
                .collect()
        });
        Some(accepted)
    }

    async fn listen(&self, subscription: SubscriptionContext) -> Result<(), McpError> {
        if !self.admitted(ToolClass::Read) {
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        self.identify(subscription.request_context());
        let mut offered = self.policy.offered_tools();
        let tools = subscription.accepted().tools_list_changed == Some(true);
        let watched = subscription
            .accepted()
            .resource_subscriptions
            .clone()
            .unwrap_or_default();
        let _open = (tools || !watched.is_empty()).then(|| self.activity.listen());
        let mut changes = self.port.subscribe_events();
        for spec in watched.iter().filter_map(|uri| resources::find(uri)) {
            self.audit_resource(spec.uri, "subscribed", Instant::now());
        }
        loop {
            let sent = tokio::select! {
                () = subscription.cancelled() => return Ok(()),
                () = offered.changed(), if tools => {
                    subscription.sink().notify_tool_list_changed().await
                }
                topic = next_change(&mut changes), if !watched.is_empty() => {
                    let uri = resources::for_topic(topic).uri;
                    if !watched.iter().any(|known| known == uri)
                        || !self.policy.get().permits_resource(uri)
                    {
                        continue;
                    }
                    subscription.sink().notify_resource_updated(uri).await
                }
            };
            sent.map_err(|error| McpError::internal_error(error.to_string(), None))?;
        }
    }

    /// The protocol keep-alive. It is a request like any other: it spends a
    /// read token, so it cannot outpace the budget, and it marks the
    /// connection live.
    async fn ping(&self, context: RequestContext<RoleServer>) -> Result<(), McpError> {
        self.identify(&context);
        if self.admitted(ToolClass::Read) {
            Ok(())
        } else {
            Err(Self::rejected(RejectCode::RateLimited))
        }
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        self.identify(&context);
        if !self.admitted(ToolClass::Read) {
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        let tools = self
            .tools()
            .map(|spec| {
                let schema = match (spec.input_schema)() {
                    Value::Object(map) => map,
                    _ => serde_json::Map::new(),
                };
                let output = match (spec.output_schema)() {
                    Value::Object(map) => map,
                    _ => serde_json::Map::new(),
                };
                let mut tool = Tool::new(spec.name, spec.description, Arc::new(schema))
                    .with_raw_output_schema(Arc::new(output));
                let is_read = spec.class == ToolClass::Read;
                let mut annotations = ToolAnnotations::default();
                annotations.read_only_hint = Some(is_read);
                annotations.destructive_hint = Some(!is_read);
                annotations.idempotent_hint = Some(is_read || spec.idempotent);
                annotations.open_world_hint = Some(false);
                tool.annotations = Some(annotations);
                tool
            })
            .collect();
        let mut result = ListToolsResult::with_all_items(tools);
        result.ttl_ms = Some(300_000);
        result.cache_scope = Some(CacheScope::Public);
        result.result_type = Some(ResultType::COMPLETE);
        Ok(result)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        self.identify(&context);
        self.call_tool_audited(request).await
    }

    /// Requests rmcp could not parse into a typed one land here: a malformed
    /// skills call, or a method the server does not know. Both spend a read token.
    async fn on_custom_request(
        &self,
        request: CustomRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<CustomResult, McpError> {
        self.identify(&context);
        if !self.take(ToolClass::Read) {
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        match request.method.as_str() {
            "skills/list" | "skills/get" | "resources/directory/read" => {
                self.activity.touch();
                self.connection.touch();
                Err(McpError::invalid_params(
                    format!("malformed `{}` params", request.method),
                    None,
                ))
            }
            _ => Err(McpError::new(
                ErrorCode::METHOD_NOT_FOUND,
                request.method,
                None,
            )),
        }
    }

    async fn list_skills(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, McpError> {
        self.identify(&context);
        self.skills_request(|catalog| {
            catalog.list(request.as_ref().and_then(|p| p.cursor.as_deref()))
        })
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, McpError> {
        self.identify(&context);
        self.skills_request(|catalog| catalog.get(&request.uri))
    }

    async fn read_resource_directory(
        &self,
        request: ReadResourceDirectoryRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        self.identify(&context);
        self.skills_request(|catalog| catalog.read_directory(&request.uri))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        self.identify(&context);
        if !self.admitted(ToolClass::Read) {
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        let resources = self
            .resources()
            .map(|spec| {
                Resource::new(spec.uri, spec.name)
                    .with_description(spec.description)
                    .with_mime_type(JSON_MIME)
            })
            .collect();
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        self.identify(&context);
        self.read_resource_audited(request).await
    }

    #[allow(deprecated)]
    async fn subscribe(
        &self,
        request: SubscribeRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<(), McpError> {
        self.identify(&context);
        self.subscribe_resource_audited(request, &context.peer)
    }

    #[allow(deprecated)]
    async fn unsubscribe(
        &self,
        request: UnsubscribeRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<(), McpError> {
        self.identify(&context);
        self.unsubscribe_resource_audited(request)
    }
}
