use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use base64::Engine as _;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;
use uuid::Uuid;
pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;
mod tool_catalog;
use tool_catalog::{scopes, tool_path, tools, validate};
pub mod http;
pub mod rate_limit;
const MAX_SUBSCRIPTIONS: usize = 32;
#[derive(Clone, Default)]
struct ResourceCursor {
    after: i64,
    stream: Option<String>,
    pruned: i64,
    unavailable: bool,
}
pub struct Session {
    router: Router,
    audit: Option<rip_storage::Repository>,
    token: String,
    initialized: bool,
    ready: bool,
    identity: String,
    scopes: Vec<String>,
    input_root: Option<PathBuf>,
    subscriptions: BTreeMap<String, ResourceCursor>,
}
impl Session {
    pub fn new(router: Router, token: String) -> Self {
        Self {
            router,
            audit: None,
            token,
            initialized: false,
            ready: false,
            identity: "legacy-local".into(),
            scopes: vec!["admin".into()],
            input_root: None,
            subscriptions: BTreeMap::new(),
        }
    }
    pub fn with_access(
        mut self,
        identity: String,
        scopes: Vec<String>,
        input_root: Option<PathBuf>,
    ) -> Self {
        self.identity = identity;
        self.scopes = scopes;
        self.input_root = input_root;
        self
    }
    pub fn with_audit(mut self, repo: rip_storage::Repository) -> Self {
        self.audit = Some(repo);
        self
    }
    async fn audited_call(&self, name: &str, args: &Value) -> Result<Value, Value> {
        let target = args["jobId"]
            .as_str()
            .or_else(|| args["deliveryId"].as_str())
            .or_else(|| args["colorAttemptId"].as_str())
            .or_else(|| args["pipelineId"].as_str())
            .or_else(|| args["inspectionId"].as_str())
            .and_then(|id| Uuid::parse_str(id).ok());
        let sequence = if let Some(repo) = &self.audit {
            Some(
                repo.begin_audit(Uuid::new_v4(), &self.identity, name, target)
                    .await
                    .map_err(|_| json!({"code":"audit_unavailable"}))?,
            )
        } else {
            None
        };
        let result = self.call(name, args).await;
        if let (Some(repo), Some(sequence)) = (&self.audit, sequence) {
            let status = if result.is_ok() {
                200
            } else if !self.tool_allowed(name) {
                403
            } else {
                400
            };
            if let Err(error) = repo.finish_audit(sequence, status).await {
                eprintln!("MCP audit completion failed: {error}");
            }
        }
        result
    }
    fn allowed(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope || s == "admin")
    }
    fn tool_allowed(&self, name: &str) -> bool {
        scopes(name).iter().all(|s| self.allowed(s))
            && (!matches!(
                name,
                "rip_submit"
                    | "print_submit_pipeline"
                    | "print_commit_pipeline"
                    | "print_submit_document_inspection"
            ) || self.input_root.is_some())
    }
    async fn api(&self, request: Request<Body>) -> Result<Value, Value> {
        let response = self.router.clone().oneshot(request).await.unwrap();
        let success = response.status().is_success();
        let no_content = response.status() == axum::http::StatusCode::NO_CONTENT;
        let bytes = to_bytes(response.into_body(), 4 * 1024 * 1024)
            .await
            .map_err(|_| json!({"code":"response_too_large"}))?;
        if success && no_content {
            return Ok(json!({"deleted":true}));
        }
        let value =
            serde_json::from_slice(&bytes).map_err(|_| json!({"code":"invalid_api_response"}))?;
        if success { Ok(value) } else { Err(value) }
    }
    fn builder(&self, method: &str, path: &str) -> axum::http::request::Builder {
        Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {}", self.token))
    }
    async fn get(&self, path: &str) -> Result<Value, Value> {
        let request = self
            .builder("GET", path)
            .body(Body::empty())
            .map_err(|_| json!({"code":"invalid_credential"}))?;
        self.api(request).await
    }
    async fn call(&self, name: &str, args: &Value) -> Result<Value, Value> {
        eprintln!(
            "MCP identity={} operation={name} allowed={}",
            self.identity,
            self.tool_allowed(name)
        );
        if !self.tool_allowed(name) {
            return Err(
                json!({"code":"forbidden","messages":{"en":"Insufficient permission or input root unavailable","ja":"権限不足または原稿rootが未設定です","zh-CN":"权限不足或未设置原稿目录"}}),
            );
        }
        if name == "print_revoke_receipt_key" {
            let path = format!(
                "/api/v1/print/receipt-keys/{}/revoke",
                args["keyId"].as_str().unwrap()
            );
            let mut builder = self.builder("POST", &path);
            if let Some(id) = args["approvalId"].as_str() {
                builder = builder.header("x-jrip-approval-id", id);
            }
            let request = builder
                .header("content-type", "application/json")
                .body(Body::from(json!({"reason":args["reason"]}).to_string()))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if matches!(
            name,
            "print_create_pipeline" | "print_resume_pipeline" | "print_cancel_pipeline"
        ) {
            let path = if name == "print_create_pipeline" {
                format!("/api/v1/jobs/{}/pipelines", args["jobId"].as_str().unwrap())
            } else {
                format!(
                    "/api/v1/pipelines/{}/{}",
                    args["pipelineId"].as_str().unwrap(),
                    if name == "print_resume_pipeline" {
                        "resume"
                    } else {
                        "cancel"
                    }
                )
            };
            let body = if name == "print_create_pipeline" {
                json!({"requestId":args["requestId"],"expectedRevision":args["expectedRevision"],"printerId":args["printerId"],"media":args["media"],"copies":args["copies"].as_u64().unwrap_or(1),"sides":args["sides"].as_str().unwrap_or("one-sided"),"pageRanges":args.get("pageRanges").cloned().unwrap_or(json!([])),"color":args["color"]})
            } else if name == "print_resume_pipeline" {
                json!({"expectedRevision":args["expectedRevision"],"approvalId":args["approvalId"]})
            } else {
                json!({"expectedRevision":args["expectedRevision"]})
            };
            let request = self
                .builder("POST", &path)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if name == "color_apply" || name == "color_cancel_attempt" {
            let path = if name == "color_apply" {
                format!(
                    "/api/v1/jobs/{}/color-attempts",
                    args["jobId"].as_str().unwrap()
                )
            } else {
                format!(
                    "/api/v1/color/attempts/{}/cancel",
                    args["colorAttemptId"].as_str().unwrap()
                )
            };
            let body = if name == "color_apply" {
                json!({"requestId":args["requestId"],"expectedRevision":args["expectedRevision"],"inputProfileSha256":args["inputProfileSha256"],"outputProfileSha256":args["outputProfileSha256"],"policy":args["policy"]})
            } else {
                json!({"expectedRevision":args["expectedRevision"]})
            };
            let request = self
                .builder("POST", &path)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if matches!(
            name,
            "print_deliver_job" | "print_preview_delivery" | "print_cancel_delivery"
        ) {
            let path = if name == "print_preview_delivery" {
                format!(
                    "/api/v1/jobs/{}/delivery-preview",
                    args["jobId"].as_str().unwrap()
                )
            } else if name == "print_deliver_job" {
                format!(
                    "/api/v1/jobs/{}/deliveries",
                    args["jobId"].as_str().unwrap()
                )
            } else {
                format!(
                    "/api/v1/deliveries/{}/cancel",
                    args["deliveryId"].as_str().unwrap()
                )
            };
            let body = if name != "print_cancel_delivery" {
                json!({"requestId":args["requestId"],"printerId":args["printerId"],"media":args["media"],"copies":args["copies"].as_u64().unwrap_or(1),"sides":args["sides"].as_str().unwrap_or("one-sided"),"pageRanges":args.get("pageRanges").cloned().unwrap_or(json!([])),"expectedRevision":args["expectedRevision"],"colorAttemptId":args["colorAttemptId"],"expectedTicketSha256":args["expectedTicketSha256"]})
            } else {
                json!({"expectedRevision":args["expectedRevision"]})
            };
            let mut builder = self.builder("POST", &path);
            if let Some(id) = args["approvalId"].as_str() {
                builder = builder.header("x-jrip-approval-id", id);
            }
            let request = builder
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if name == "rip_delete_job" {
            let mut builder = self.builder(
                "DELETE",
                &format!("/api/v1/jobs/{}", args["jobId"].as_str().unwrap()),
            );
            if let Some(id) = args["approvalId"].as_str() {
                builder = builder.header("x-jrip-approval-id", id);
            }
            let request = builder
                .header(
                    "x-jrip-expected-revision",
                    args["expectedRevision"].as_i64().unwrap().to_string(),
                )
                .body(Body::empty())
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if matches!(
            name,
            "rip_submit"
                | "print_submit_pipeline"
                | "print_commit_pipeline"
                | "print_submit_document_inspection"
        ) {
            let inspecting = name == "print_submit_document_inspection";
            let atomic = name == "print_submit_pipeline";
            let physical_commit = name == "print_commit_pipeline";
            let root = self.input_root.as_ref().unwrap();
            let name = args["sourceName"].as_str().unwrap();
            if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\']) {
                return Err(json!({"code":"invalid_source_name"}));
            }
            let canonical_root = tokio::fs::canonicalize(root)
                .await
                .map_err(|_| json!({"code":"input_root_unavailable"}))?;
            let path = canonical_root.join(name);
            if tokio::fs::canonicalize(&path)
                .await
                .map_err(|_| json!({"code":"source_not_found"}))?
                != path
            {
                return Err(json!({"code":"invalid_source"}));
            }
            let file = tokio::fs::File::open(&path)
                .await
                .map_err(|_| json!({"code":"source_not_found"}))?;
            let metadata = file
                .metadata()
                .await
                .map_err(|_| json!({"code":"source_not_found"}))?;
            if metadata.len() > jrip_server::MAX_DOCUMENT_BYTES as u64 {
                return Err(json!({"code":"document_too_large"}));
            }
            if !metadata.is_file() {
                return Err(json!({"code":"invalid_source"}));
            }
            let mut document = Vec::new();
            file.take(jrip_server::MAX_DOCUMENT_BYTES as u64 + 1)
                .read_to_end(&mut document)
                .await
                .map_err(|_| json!({"code":"source_read_failed"}))?;
            if document.len() > jrip_server::MAX_DOCUMENT_BYTES {
                return Err(json!({"code":"document_too_large"}));
            }
            let boundary = format!("jrip-{}", Uuid::new_v4());
            let mut body=format!("--{boundary}\r\nContent-Disposition: form-data; name=\"document\"; filename=\"source\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
            body.extend_from_slice(&document);
            drop(document);
            if inspecting {
                body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
                let request = self
                    .builder(
                        "POST",
                        &format!(
                            "/api/v1/print/document-inspection-requests/{}",
                            args["inspectionId"].as_str().unwrap()
                        ),
                    )
                    .header(
                        "content-type",
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(body))
                    .map_err(|_| json!({"code":"invalid_request"}))?;
                return self.api(request).await;
            }
            if atomic {
                for key in ["manifest", "pipeline"] {
                    body.extend_from_slice(format!("\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{}",args[key]).as_bytes());
                }
                body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
                let request = self
                    .builder("POST", "/api/v1/print/submissions")
                    .header(
                        "content-type",
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(body))
                    .map_err(|_| json!({"code":"invalid_request"}))?;
                return self.api(request).await;
            }
            body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            let request = self
                .builder(
                    "POST",
                    &format!(
                        "/api/v1/print/{}/{}/commit",
                        if physical_commit {
                            "pipeline-preflights"
                        } else {
                            "preflights"
                        },
                        args["preflightId"].as_str().unwrap()
                    ),
                )
                .header(
                    "x-jrip-preflight-digest",
                    args["preflightDigest"].as_str().unwrap(),
                )
                .header(
                    "content-type",
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(Body::from(body))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if name == "print_cancel_document_inspection" {
            let request = self
                .builder(
                    "POST",
                    &format!(
                        "/api/v1/print/document-inspection-requests/{}/cancel",
                        args["inspectionId"].as_str().unwrap()
                    ),
                )
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"expectedRevision":args["expectedRevision"]}).to_string(),
                ))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if name == "print_get_document_inspection_request" {
            let request = self
                .builder(
                    "GET",
                    &format!(
                        "/api/v1/print/document-inspection-requests/{}",
                        args["inspectionId"].as_str().unwrap()
                    ),
                )
                .body(Body::empty())
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if name == "print_get_document_inspection" {
            let request = self
                .builder(
                    "GET",
                    &format!(
                        "/api/v1/print/document-inspections/{}",
                        args["inspectionId"].as_str().unwrap()
                    ),
                )
                .body(Body::empty())
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if name == "print_create_pipeline_preflight" {
            let mut payload = args.clone();
            payload.as_object_mut().unwrap().remove("digestProfile");
            let request = self
                .builder("POST", "/api/v1/print/pipeline-preflights")
                .header(
                    "x-jrip-digest-profile",
                    args["digestProfile"]
                        .as_str()
                        .unwrap_or("org.jrip.jcs-safe-v1"),
                )
                .header("content-type", "application/json")
                .body(Body::from(payload.to_string()))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if name == "print_validate_ticket" {
            let request = self
                .builder("POST", "/api/v1/print/validate-ticket")
                .header("content-type", "application/json")
                .body(Body::from(args["ticket"].to_string()))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if matches!(name, "print_create_preflight" | "print_resolve_intent") {
            let request = self
                .builder(
                    "POST",
                    if name == "print_resolve_intent" {
                        "/api/v1/print/resolve"
                    } else {
                        "/api/v1/print/preflights"
                    },
                )
                .header("content-type", "application/json")
                .header(
                    "x-jrip-digest-profile",
                    args["digestProfile"]
                        .as_str()
                        .unwrap_or("org.jrip.jcs-safe-v1"),
                )
                .body(Body::from(args["intent"].to_string()))
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        let path = tool_path(name, args).ok_or_else(|| json!({"code":"unknown_tool"}))?;
        if name == "rip_retry_job" {
            let request=self.builder("POST",&path).header("content-type","application/json")
                .body(Body::from(json!({"requestId":args["requestId"],"expectedRevision":args["expectedRevision"]}).to_string())).map_err(|_|json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        if matches!(name, "rip_hold_job" | "rip_release_job" | "rip_cancel_job") {
            let request = self
                .builder("POST", &path)
                .header(
                    "x-jrip-expected-revision",
                    args["expectedRevision"].as_i64().unwrap().to_string(),
                )
                .body(Body::empty())
                .map_err(|_| json!({"code":"invalid_request"}))?;
            return self.api(request).await;
        }
        self.get(&path).await
    }
    pub async fn handle(&mut self, message: Value) -> Option<Value> {
        let id = message.get("id").cloned().unwrap_or(Value::Null);
        if !message.is_object()
            || message["jsonrpc"] != "2.0"
            || !message["method"].is_string()
            || message
                .get("id")
                .is_some_and(|id| !(id.is_string() || id.is_number()))
        {
            return Some(error(id, -32600, "Invalid Request"));
        }
        let method = message["method"].as_str().unwrap();
        if message.get("id").is_none() {
            if method == "notifications/initialized" && self.initialized {
                self.ready = true;
            }
            return None;
        }
        let params = &message["params"];
        let result = match method {
            "initialize" if !self.initialized => {
                if !params["protocolVersion"].is_string()
                    || !params["clientInfo"].is_object()
                    || !params["capabilities"].is_object()
                {
                    return Some(error(id, -32602, "Invalid initialize params"));
                }
                self.initialized = true;
                json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{},"resources":{"subscribe":true}},"serverInfo":{"name":"jrip-mcp","version":env!("CARGO_PKG_VERSION")},"instructions":"RIP completion means TIFF export. Physical delivery and color processing are separate attempts / RIP完了はTIFF出力で、実機出力と色処理は別attemptです / RIP完成代表TIFF导出，实体投递及颜色处理为独立尝试"})
            }
            "ping" => json!({}),
            _ if !self.ready => return Some(error(id, -32000, "Initialize the session first")),
            "tools/list" => {
                if params.get("cursor").is_some() {
                    return Some(error(id, -32602, "Invalid cursor"));
                }
                json!({"tools":tools().iter().filter(|t|self.tool_allowed(t["name"].as_str().unwrap())).collect::<Vec<_>>()})
            }
            "tools/call" => {
                let Some(name) = params["name"].as_str() else {
                    return Some(error(id, -32602, "Tool name required"));
                };
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                if let Err(reason) = validate(name, &args) {
                    return Some(error(id, -32602, reason));
                }
                match self.audited_call(name, &args).await {
                    Ok(value) => {
                        json!({"content":[{"type":"text","text":value.to_string()}],"isError":false})
                    }
                    Err(value) => {
                        json!({"content":[{"type":"text","text":value.to_string()}],"isError":true})
                    }
                }
            }
            "resources/list" => {
                let resources = if self.allowed("jobs:read") || self.allowed("settings:write") {
                    vec![
                        json!({"uri":"jrip://approval-policy","name":"Approval policy / 承認ポリシー / 审批策略","mimeType":"application/json"}),
                    ]
                } else {
                    vec![]
                };
                json!({"resources":resources})
            }
            "resources/templates/list" => {
                let mut templates = vec![];
                for (suffix, scope, label) in [
                    ("", "jobs:read", "Job / ジョブ / 任务"),
                    ("/events", "jobs:read", "Events / 履歴 / 历史"),
                    ("/manifest", "jobs:read", "Manifest / 設定 / 设置"),
                    (
                        "/source-validation",
                        "jobs:read",
                        "Source validation / 原稿検証 / 原稿验证",
                    ),
                    ("/artifacts", "artifacts:read", "Artifacts / 成果物 / 产物"),
                ] {
                    if self.allowed(scope) {
                        templates.push(json!({"uriTemplate":format!("jrip://jobs/{{jobId}}{suffix}"),"name":label,"mimeType":"application/json"}));
                    }
                }
                if self.allowed("artifacts:read") {
                    templates.push(json!({"uriTemplate":"jrip://color/attempts/{colorAttemptId}/artifacts/{name}/chunks/{offset}/{length}","name":"Color artifact chunk / 色変換成果物の範囲取得 / 色转换产物分块读取","mimeType":"application/octet-stream"}));
                    templates.push(json!({"uriTemplate":"jrip://jobs/{jobId}/artifacts/{name}/chunks/{offset}/{length}","name":"Artifact chunk (1–32768 bytes) / 成果物の範囲取得 / 产物分块读取","mimeType":"application/octet-stream"}));
                }
                if self.allowed("jobs:read") && self.allowed("artifacts:read") {
                    templates.push(json!({"uriTemplate":"jrip://deliveries/{deliveryId}/artifact/descriptor","name":"Verified delivery descriptor / 検証済み送信成果物 / 已验证投递描述","mimeType":"application/json"}));
                    templates.push(json!({"uriTemplate":"jrip://deliveries/{deliveryId}/artifact/chunks/{offset}/{length}","name":"Delivery chunk (1–32768 bytes) / 送信成果物の範囲取得 / 投递产物分块读取","mimeType":"application/octet-stream"}));
                    templates.push(json!({"uriTemplate":"jrip://jobs/{jobId}/source/descriptor","name":"Verified source descriptor / 検証済み原稿情報 / 已验证原稿描述","mimeType":"application/json"}));
                    templates.push(json!({"uriTemplate":"jrip://jobs/{jobId}/source/chunks/{offset}/{length}","name":"Verified source chunk (1–32768 bytes) / 原稿の範囲取得 / 原稿分块读取","mimeType":"application/octet-stream"}));
                }
                if self.allowed("jobs:read") {
                    templates.push(json!({"uriTemplate":"jrip://printers/{printerId}/observations","name":"Stored device history / 保存済み機器履歴 / 已保存设备历史","description":"Subscribe to stored changes; no device polling / 保存済み変化を購読、機器pollなし / 订阅已保存变化，不轮询设备","mimeType":"application/json"}));
                    templates.push(json!({"uriTemplate":"jrip://printers/{printerId}/observations/{sequence}","name":"Stored device event / 保存済み機器イベント / 已保存设备事件","mimeType":"application/json"}));
                    templates.push(json!({"uriTemplate":"jrip://printers/{printerId}","name":"Printer / プリンター / 打印机","mimeType":"application/json"}));
                    templates.push(json!({"uriTemplate":"jrip://pipelines/{pipelineId}/timeline","name":"Unified timeline / 全工程履歴 / 统一阶段历史","mimeType":"application/json"}));
                }
                if self.allowed("jobs:submit") {
                    templates.push(json!({"uriTemplate":"jrip://inspections/{inspectionId}/events","name":"Inspection events / 検査履歴 / 检查历史","mimeType":"application/json"}));
                }
                json!({"resourceTemplates":templates})
            }
            "resources/read" => {
                let Some(uri) = params["uri"].as_str() else {
                    return Some(error(id, -32602, "URI required"));
                };
                if uri == "jrip://approval-policy" {
                    if !self.allowed("jobs:read") && !self.allowed("settings:write") {
                        return Some(error(id, -32001, "Insufficient permission"));
                    }
                    let value = match self.get("/api/v1/approval-policy").await {
                        Ok(value) => value,
                        Err(_) => return Some(error(id, -32002, "Approval policy unavailable")),
                    };
                    return Some(
                        json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"mimeType":"application/json","text":value.to_string()}]}}),
                    );
                }
                if uri.contains("/artifacts/")
                    || uri.contains("/source/chunks/")
                    || uri.contains("/artifact/chunks/")
                {
                    let (path, offset, length, source) = if let Some((job, name, offset, length)) =
                        artifact_chunk(uri)
                    {
                        (
                            format!("/api/v1/jobs/{job}/artifacts/{name}"),
                            offset,
                            length,
                            false,
                        )
                    } else if let Some((attempt, name, offset, length)) = color_artifact_chunk(uri)
                    {
                        (
                            format!("/api/v1/color/attempts/{attempt}/artifacts/{name}"),
                            offset,
                            length,
                            false,
                        )
                    } else if let Some((job, offset, length)) = source_chunk(uri) {
                        (format!("/api/v1/jobs/{job}/source"), offset, length, true)
                    } else if let Some((delivery, offset, length)) = delivery_chunk(uri) {
                        (
                            format!("/api/v1/deliveries/{delivery}/artifact"),
                            offset,
                            length,
                            true,
                        )
                    } else {
                        return Some(error(
                            id,
                            -32602,
                            "Invalid content chunk URI / 範囲URIが不正です / 分块URI无效",
                        ));
                    };
                    if !self.allowed("artifacts:read") || (source && !self.allowed("jobs:read")) {
                        return Some(error(id, -32001, "Insufficient permission"));
                    }
                    let request = match self
                        .builder("GET", &path)
                        .header("range", format!("bytes={offset}-{}", offset + length - 1))
                        .body(Body::empty())
                    {
                        Ok(request) => request,
                        Err(_) => return Some(error(id, -32002, "Artifact unavailable")),
                    };
                    let response = self.router.clone().oneshot(request).await.unwrap();
                    if response.status() != axum::http::StatusCode::PARTIAL_CONTENT {
                        return Some(error(
                            id,
                            -32002,
                            "Artifact unavailable, forbidden or range unsatisfiable / 成果物・権限・範囲を確認してください / 请检查产物、权限及范围",
                        ));
                    }
                    let etag = response
                        .headers()
                        .get("etag")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_owned();
                    let range = response
                        .headers()
                        .get("content-range")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_owned();
                    let bytes = match to_bytes(response.into_body(), length as usize).await {
                        Ok(bytes) => bytes,
                        Err(_) => return Some(error(id, -32002, "Artifact response too large")),
                    };
                    return Some(
                        json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"mimeType":"application/octet-stream","blob":base64::engine::general_purpose::STANDARD.encode(&bytes),"_meta":{"org.jrip.artifact-chunk-v1":{"etag":etag,"contentRange":range,"bytes":bytes.len()}}}]}}),
                    );
                }
                if timeline_resource(uri).is_some() || inspection_resource(uri).is_some() {
                    if !self.allowed(event_scope(uri)) {
                        return Some(error(id, -32001, "Insufficient permission"));
                    }
                    let path = event_resource(uri).unwrap().0;
                    let value = match self.get(&path).await {
                        Ok(value) => value,
                        Err(_) => {
                            return Some(error(id, -32002, "Resource not found or forbidden"));
                        }
                    };
                    return Some(
                        json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"mimeType":"application/json","text":value.to_string()}]}}),
                    );
                }
                if let Some(tail) = uri.strip_prefix("jrip://deliveries/") {
                    let Some(delivery) = tail
                        .strip_suffix("/artifact/descriptor")
                        .and_then(|v| Uuid::parse_str(v).ok())
                    else {
                        return Some(error(id, -32602, "Invalid delivery resource URI"));
                    };
                    if !self.allowed("jobs:read") || !self.allowed("artifacts:read") {
                        return Some(error(id, -32001, "Insufficient permission"));
                    }
                    let value = match self
                        .get(&format!(
                            "/api/v1/deliveries/{delivery}/artifact/descriptor"
                        ))
                        .await
                    {
                        Ok(value) => value,
                        Err(_) => return Some(error(id, -32002, "Delivery artifact unavailable")),
                    };
                    return Some(
                        json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"mimeType":"application/json","text":value.to_string()}]}}),
                    );
                }
                if let Some(tail) = uri.strip_prefix("jrip://printers/")
                    && tail.split('/').nth(1) == Some("observations")
                {
                    if !self.allowed("jobs:read") {
                        return Some(error(id, -32001, "Insufficient permission"));
                    }
                    let parts: Vec<_> = tail.split('/').collect();
                    if !(2..=3).contains(&parts.len())
                        || parts[0].is_empty()
                        || parts[0].len() > 128
                        || !parts[0]
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    {
                        return Some(error(id, -32602, "Invalid printer observation URI"));
                    }
                    let mut path = format!("/api/v1/printers/{}/observations", parts[0]);
                    if parts.len() == 3 {
                        let Some(sequence) = parts[2]
                            .parse::<i64>()
                            .ok()
                            .filter(|n| *n > 0 && n.to_string() == parts[2])
                        else {
                            return Some(error(id, -32602, "Invalid observation sequence"));
                        };
                        path.push_str(&format!("/{sequence}"));
                    }
                    let value = match self.get(&path).await {
                        Ok(value) => value,
                        Err(_) => {
                            return Some(error(id, -32002, "Observation unavailable or forbidden"));
                        }
                    };
                    return Some(
                        json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"mimeType":"application/json","text":value.to_string()}]}}),
                    );
                }
                if let Some(printer) = uri.strip_prefix("jrip://printers/") {
                    if !self.allowed("jobs:read") {
                        return Some(error(id, -32001, "Insufficient permission"));
                    }
                    if printer.is_empty()
                        || printer.len() > 128
                        || !printer
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    {
                        return Some(error(id, -32602, "Invalid printer resource URI"));
                    }
                    let value = match self.get(&format!("/api/v1/printers/{printer}")).await {
                        Ok(value) => value,
                        Err(_) => {
                            return Some(error(id, -32002, "Printer unavailable or forbidden"));
                        }
                    };
                    return Some(
                        json!({"jsonrpc":"2.0","id":id,"result":{"contents":[{"uri":uri,"mimeType":"application/json","text":value.to_string()}]}}),
                    );
                }
                let Some((job, suffix)) = job_resource(uri) else {
                    return Some(error(id, -32602, "Invalid resource URI"));
                };
                if suffix == "source/descriptor" && !self.allowed("artifacts:read") {
                    return Some(error(id, -32001, "Insufficient permission"));
                }
                let scope = if suffix == "artifacts" {
                    "artifacts:read"
                } else {
                    "jobs:read"
                };
                if !self.allowed(scope) {
                    return Some(error(id, -32001, "Insufficient permission"));
                }
                let path = if suffix.is_empty() || suffix == "manifest" {
                    format!("/api/v1/jobs/{job}")
                } else {
                    format!("/api/v1/jobs/{job}/{suffix}")
                };
                let mut value = match self.get(&path).await {
                    Ok(value) => value,
                    Err(_) => return Some(error(id, -32002, "Resource not found or forbidden")),
                };
                if suffix == "manifest" {
                    value = value["manifest"].clone();
                }
                json!({"contents":[{"uri":uri,"mimeType":"application/json","text":value.to_string()}]})
            }
            "resources/subscribe" | "resources/unsubscribe" => {
                let Some(uri) = params["uri"].as_str() else {
                    return Some(error(id, -32602, "URI required"));
                };
                let Some((path, _)) = event_resource(uri) else {
                    return Some(error(id, -32602, "Invalid event resource URI"));
                };
                if !self.allowed(event_scope(uri)) {
                    return Some(error(id, -32001, "Insufficient permission"));
                }
                if method == "resources/unsubscribe" {
                    self.subscriptions.remove(uri);
                    json!({})
                } else {
                    let value = match self.get(&path).await {
                        Ok(value) => value,
                        Err(_) => {
                            return Some(error(id, -32002, "Resource not found or forbidden"));
                        }
                    };
                    if self.subscriptions.len() >= MAX_SUBSCRIPTIONS
                        && !self.subscriptions.contains_key(uri)
                    {
                        return Some(error(id, -32000, "Subscription limit reached"));
                    }
                    let mut cursor = ResourceCursor::default();
                    if printer_observation_resource(uri).is_some() {
                        let Some(stream) = observation_stream(&value) else {
                            return Some(error(id, -32002, "Invalid observation resource"));
                        };
                        cursor.stream = stream;
                    }
                    self.subscriptions.entry(uri.to_string()).or_insert(cursor);
                    json!({})
                }
            }
            _ => return Some(error(id, -32601, "Method not found")),
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
    pub async fn notifications(&mut self) -> Vec<Value> {
        if !self.ready {
            return vec![];
        }
        let mut notifications = Vec::new();
        for (uri, cursor) in self.subscriptions.clone() {
            if !self.allowed(event_scope(&uri)) {
                continue;
            }
            let (path, cursor_key) = event_resource(&uri).unwrap();
            let printer = printer_observation_resource(&uri).is_some();
            let mut value = match self
                .get(&format!("{path}?after={}&limit=100", cursor.after))
                .await
            {
                Ok(value) => value,
                Err(value) => {
                    if printer
                        && value["error"]["code"] == "printer_not_configured"
                        && !cursor.unavailable
                    {
                        let mut next = cursor.clone();
                        next.unavailable = true;
                        self.subscriptions.insert(uri.clone(), next);
                        notifications.push(resource_updated(&uri));
                    }
                    continue;
                }
            };
            let mut next = cursor.clone();
            let mut changed = cursor.unavailable;
            if printer {
                let Some(stream) = observation_stream(&value) else {
                    continue;
                };
                if stream != cursor.stream {
                    value = match self.get(&format!("{path}?after=0&limit=100")).await {
                        Ok(value) => value,
                        Err(_) => continue,
                    };
                    next.after = 0;
                }
                let Some(stream) = observation_stream(&value) else {
                    continue;
                };
                let Some(pruned) = value["prunedThrough"].as_i64().filter(|n| *n >= 0) else {
                    continue;
                };
                changed |= stream != cursor.stream || pruned != cursor.pruned;
                next.stream = stream;
                next.pruned = pruned;
            }
            let Some(events) = value["events"].as_array() else {
                continue;
            };
            let Some(after) = value[cursor_key].as_i64().filter(|n| *n >= 0) else {
                continue;
            };
            if !events.is_empty() {
                if after <= next.after {
                    continue;
                }
                next.after = after;
                changed = true;
            }
            next.unavailable = false;
            self.subscriptions.insert(uri.clone(), next);
            if changed {
                notifications.push(resource_updated(&uri));
            }
        }
        notifications
    }
}
fn resource_updated(uri: &str) -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/resources/updated","params":{"uri":uri}})
}
fn observation_stream(value: &Value) -> Option<Option<String>> {
    if value["profile"] != rip_storage::printer_observation::PROFILE {
        return None;
    }
    match value.get("streamId")? {
        Value::Null => Some(None),
        Value::String(id) if Uuid::parse_str(id).is_ok() => Some(Some(id.clone())),
        _ => None,
    }
}
fn printer_observation_resource(uri: &str) -> Option<&str> {
    let id = uri
        .strip_prefix("jrip://printers/")?
        .strip_suffix("/observations")?;
    (!id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
    .then_some(id)
}
fn job_resource(uri: &str) -> Option<(Uuid, &str)> {
    let tail = uri.strip_prefix("jrip://jobs/")?;
    let (id, suffix) = tail.split_once('/').unwrap_or((tail, ""));
    if !matches!(
        suffix,
        "" | "events" | "manifest" | "artifacts" | "source-validation" | "source/descriptor"
    ) || tail.ends_with('/')
    {
        return None;
    }
    Some((Uuid::parse_str(id).ok()?, suffix))
}
fn resource_job(uri: &str) -> Option<Uuid> {
    let value = uri.strip_prefix("jrip://jobs/")?.strip_suffix("/events")?;
    Uuid::parse_str(value).ok()
}
fn timeline_resource(uri: &str) -> Option<Uuid> {
    let value = uri
        .strip_prefix("jrip://pipelines/")?
        .strip_suffix("/timeline")?;
    Uuid::parse_str(value).ok()
}
fn event_resource(uri: &str) -> Option<(String, &'static str)> {
    if let Some(id) = printer_observation_resource(uri) {
        Some((format!("/api/v1/printers/{id}/observations"), "nextAfter"))
    } else if let Some(id) = inspection_resource(uri) {
        Some((
            format!("/api/v1/print/document-inspection-requests/{id}/events"),
            "nextAfter",
        ))
    } else if let Some(id) = timeline_resource(uri) {
        Some((format!("/api/v1/pipelines/{id}/timeline"), "nextAfter"))
    } else {
        resource_job(uri).map(|id| (format!("/api/v1/jobs/{id}/events"), "nextCursor"))
    }
}
fn inspection_resource(uri: &str) -> Option<Uuid> {
    Uuid::parse_str(
        uri.strip_prefix("jrip://inspections/")?
            .strip_suffix("/events")?,
    )
    .ok()
}
fn event_scope(uri: &str) -> &'static str {
    if inspection_resource(uri).is_some() {
        "jobs:submit"
    } else {
        "jobs:read"
    }
}
fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
async fn read_message<R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut R,
) -> std::io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    loop {
        let chunk = reader.fill_buf().await?;
        if chunk.is_empty() {
            return Ok((!line.is_empty()).then_some(line));
        }
        let newline = chunk.iter().position(|b| *b == b'\n');
        let count = newline.map_or(chunk.len(), |p| p + 1);
        if line.len() + count > MAX_MESSAGE_BYTES {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "MCP message exceeds 64 KiB",
            ));
        }
        line.extend_from_slice(&chunk[..count]);
        reader.consume(count);
        if newline.is_some() {
            return Ok(Some(line));
        }
    }
}
async fn write_message<W: tokio::io::AsyncWrite + Unpin>(
    writer: &mut W,
    message: Value,
) -> std::io::Result<()> {
    writer.write_all(message.to_string().as_bytes()).await?;
    writer.write_all(b"\n").await?;
    writer.flush().await
}
pub async fn serve<R: tokio::io::AsyncBufRead + Unpin, W: tokio::io::AsyncWrite + Unpin>(
    mut reader: R,
    mut writer: W,
    mut session: Session,
) -> std::io::Result<()> {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let pending = read_message(&mut reader);
        tokio::pin!(pending);
        let line = loop {
            tokio::select! {
                line=&mut pending=>break line?,
                _=interval.tick()=>{for notification in session.notifications().await {write_message(&mut writer,notification).await?;}}
            }
        };
        let Some(line) = line else {
            return Ok(());
        };
        let reply = match serde_json::from_slice(&line) {
            Ok(message) => session.handle(message).await,
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        };
        if let Some(reply) = reply {
            write_message(&mut writer, reply).await?;
        }
    }
}

/// Canonical decimal ranges and fixed TIFF names prevent path/query injection.
fn artifact_chunk(uri: &str) -> Option<(Uuid, &str, u64, u64)> {
    named_artifact_chunk(uri, "jrip://jobs/")
}
fn color_artifact_chunk(uri: &str) -> Option<(Uuid, &str, u64, u64)> {
    named_artifact_chunk(uri, "jrip://color/attempts/")
}
fn named_artifact_chunk<'a>(uri: &'a str, prefix: &str) -> Option<(Uuid, &'a str, u64, u64)> {
    let mut parts = uri.strip_prefix(prefix)?.split('/');
    let job = Uuid::parse_str(parts.next()?).ok()?;
    if parts.next()? != "artifacts" {
        return None;
    }
    let name = parts.next()?;
    let page = name.strip_prefix("page-")?.strip_suffix(".tiff")?;
    if page.len() != 6 || !page.bytes().all(|b| b.is_ascii_digit()) || page == "000000" {
        return None;
    }
    let (offset, length) = chunk_range(parts)?;
    Some((job, name, offset, length))
}

fn source_chunk(uri: &str) -> Option<(Uuid, u64, u64)> {
    content_chunk(uri, "jrip://jobs/", "source")
}
fn delivery_chunk(uri: &str) -> Option<(Uuid, u64, u64)> {
    content_chunk(uri, "jrip://deliveries/", "artifact")
}
fn content_chunk(uri: &str, prefix: &str, kind: &str) -> Option<(Uuid, u64, u64)> {
    let mut parts = uri.strip_prefix(prefix)?.split('/');
    let job = Uuid::parse_str(parts.next()?).ok()?;
    if parts.next()? != kind {
        return None;
    }
    let (offset, length) = chunk_range(parts)?;
    Some((job, offset, length))
}

fn chunk_range<'a>(mut parts: impl Iterator<Item = &'a str>) -> Option<(u64, u64)> {
    if parts.next()? != "chunks" {
        return None;
    }
    let offset_text = parts.next()?;
    let length_text = parts.next()?;
    let offset = offset_text.parse::<u64>().ok()?;
    let length = length_text.parse::<u64>().ok()?;
    if parts.next().is_some()
        || offset_text != offset.to_string()
        || length_text != length.to_string()
        || !(1..=32768).contains(&length)
        || offset.checked_add(length).is_none()
    {
        return None;
    }
    Some((offset, length))
}
