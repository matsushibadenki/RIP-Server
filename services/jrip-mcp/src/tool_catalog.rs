//! MCP tool definitions, validation and HTTP paths.
use serde_json::{Value, json};
use uuid::Uuid;

pub(super) fn scopes(name: &str) -> &'static [&'static str] {
    match name {
        "print_submit_document_inspection"
        | "print_get_document_inspection_request"
        | "print_get_document_inspection_events"
        | "print_get_document_inspection"
        | "rip_submit"
        | "print_create_preflight"
        | "print_resolve_intent"
        | "print_validate_ticket" => &["jobs:submit"],
        "print_cancel_document_inspection"
        | "rip_hold_job"
        | "rip_release_job"
        | "rip_cancel_job" => &["jobs:control"],
        "rip_retry_job" => &["jobs:control", "jobs:submit"],
        "rip_list_artifacts" => &["artifacts:read"],
        "rip_describe_artifact"
        | "color_describe_artifact"
        | "print_describe_source"
        | "print_describe_delivery_artifact" => &["jobs:read", "artifacts:read"],
        "rip_delete_job" | "print_revoke_receipt_key" => &["admin"],
        "print_deliver_job" => &["printers:print", "artifacts:read"],
        "print_preview_delivery" => &["jobs:read", "artifacts:read"],
        "print_create_pipeline_preflight"
        | "print_commit_pipeline"
        | "print_submit_pipeline"
        | "print_create_pipeline"
        | "print_resume_pipeline" => &[
            "jobs:read",
            "jobs:submit",
            "artifacts:read",
            "printers:print",
        ],
        "print_cancel_pipeline" => &["jobs:control", "printers:print"],
        "print_cancel_delivery" => &["printers:print"],
        "color_apply" => &["jobs:submit", "artifacts:read"],
        "color_cancel_attempt" => &["jobs:control"],
        _ => &["jobs:read"],
    }
}
pub(super) fn tools() -> &'static [Value] {
    static CATALOG: std::sync::LazyLock<Vec<Value>> = std::sync::LazyLock::new(build_catalog);
    &CATALOG
}

fn build_catalog() -> Vec<Value> {
    [
        ("print_cancel_document_inspection","Cancel queued PDF inspection / 待機中のPDF検査を取消 / 取消排队PDF检查"),
        ("print_submit_document_inspection","Queue PDF inspection / PDF検査を依頼 / 排队PDF检查"),
        ("print_get_document_inspection_request","Read inspection queue state / 検査の受付状態を取得 / 读取检查队列状态"),
        ("print_get_document_inspection","Read bound PDF inspection / 原稿検査結果を取得 / 读取绑定PDF检查"),
        ("print_create_pipeline_preflight","Resolve physical PrintIntent / 実機向け印刷意図を事前確認 / 预检实体打印意图"),
        ("print_commit_pipeline","Commit bound physical workflow / 事前確認済み処理連携を受付 / 提交绑定实体流程"),
        ("print_submit_pipeline","Atomically submit source and workflow / 原稿と処理連携を一括受付 / 原子提交源文档与流程"),
        ("print_create_pipeline","Register pipeline awaiting RIP completion / RIP完了を待つ処理連携を登録 / 注册等待RIP完成的流程"),
        ("print_get_pipeline_timeline","Read unified stage timeline / 全工程履歴の取得 / 获取统一阶段历史"),
        ("print_get_pipeline_events","Resume pipeline stage history / 工程履歴の差分取得 / 恢复阶段历史"),
        ("print_get_pipeline","Read pipeline state / 連携状態を取得 / 获取流程状态"),
        ("print_get_document_inspection_events","Resume inspection history / 検査履歴を差分取得 / 恢复检查历史"),
        ("print_get_pipeline_ticket","Read unified raster-to-printer contract / RIPから実機までの共通契約を取得 / 获取从RIP到设备的统一契约"),
        ("print_resume_pipeline","Resume with current authority / 権限と承認を確認して再開 / 依据当前权限与审批恢复"),
        ("print_cancel_pipeline","Cancel before delivery / 送信準備前に取消 / 投递前取消"),
        ("print_preview_delivery","Verify physical delivery ticket / 実機送信契約を確認 / 验证实体投递契约"),
        ("print_get_delivery_result_receipt","Read device terminal receipt / 実機の終端Receiptを取得 / 获取设备终态回执"),
        ("print_get_delivery_ticket","Read committed physical ticket / 実機送信契約を取得 / 获取已提交实体契约"),
        ("print_revoke_receipt_key","Permanently revoke receipt signing key / Receipt署名鍵を恒久失効 / 永久撤销回执签名密钥"),
        ("print_get_receipt_keys","Discover receipt public keys; independently pin before trust / Receipt公開鍵を取得・信頼には別経路で固定 / 获取回执公钥，信任前须独立固定"),
        ("print_get_receipt","Read acceptance receipt / 受付Receiptを取得 / 获取受理回执"),
        ("print_get_result_receipt","Read raster result receipt / ラスター結果Receiptを取得 / 获取栅格结果回执"),
        ("print_get_capabilities","Get common stage capabilities / 共通工程能力を取得 / 获取通用阶段能力"),
        ("print_get_job_ticket","Get immutable job ticket / 保存済みJobTicketを取得 / 获取持久化JobTicket"),
        ("print_validate_ticket","Validate raster ticket settings / ラスター契約設定を検証 / 验证栅格契约设置"),
        ("print_describe_delivery_artifact","Inspect staged output without resending / 再送せず送信成果物を検証 / 不重发地验证投递产物"),
        ("print_describe_source","Verify source identity and recorded validation / 原稿の同一性と検証証跡を取得 / 验证原稿标识与验证证据"),
        ("rip_describe_artifact","Inspect verified raster facts and provenance / 検証済みラスター情報と生成元 / 验证栅格信息与来源"),
        ("color_describe_artifact","Inspect verified color artifact contract / 色成果物の検証済み契約 / 验证色彩产物契约"),
        ("color_get_capabilities","Get explicit ICC capabilities / ICC処理能力取得 / 获取ICC处理能力"),
        ("color_apply","Queue explicit ICC processing / ICC色処理を予約 / 排队显式ICC处理"),
        ("color_list_attempts","List bounded source-job color summaries / 原稿の色変換一覧 / 原稿色彩转换摘要列表"),
        ("color_get_attempt","Get color attempt and reports / 色処理とレポート照会 / 查询颜色尝试及报告"),
        ("color_get_events","Resume color page progress / 色処理のページ進捗 / 恢复颜色页进度"),
        ("color_cancel_attempt","Cancel queued color attempt / 待機中の色処理取消 / 取消待处理颜色尝试"),
        ("color_get_profile","Describe registered ICC / 登録ICC照会 / 查询已注册ICC"),
        ("print_get_printer_observations","Read stored printer observations and resumable change history; no device query / 保存済み機器観測と再開可能な履歴を取得、機器照会なし / 读取已保存设备观察与可恢复历史，不查询设备"),
        ("print_get_printer_observation","Read one retained device event and its verified snapshot; no device query / 保持中の機器イベントと検証済みsnapshotを取得、機器照会なし / 读取保留设备事件及已验证snapshot，不查询设备"),
        ("print_get_printer","Get live printer capabilities / 実機能力照会 / 获取设备实时能力"),
        ("print_list_printers","List configured destinations / 出力先一覧 / 已配置目标"),
        ("print_list_deliveries","List source-job output history / 原稿の出力履歴 / 原稿输出记录"),
        ("print_get_delivery","Get delivery state / 実機投递状態 / 获取投递状态"),
        ("print_deliver_job","Queue physical output / 実機出力を予約 / 排队实体输出"),
        ("print_cancel_delivery","Cancel delivery / 実機出力取消 / 取消投递"),
        ("rip_delete_job","Delete terminal job metadata / 終端ジョブ記録削除 / 删除结束任务记录"),
        ("print_resolve_intent","Negotiate PrintIntent / 印刷意図を照合 / 协商打印意图"),
        ("rip_get_capabilities","Get RIP capabilities / RIP能力取得 / 获取RIP能力"),
        ("rip_list_jobs","List jobs / ジョブ一覧 / 作业列表"),
        ("rip_get_job","Get job / ジョブ詳細 / 获取作业"),
        ("rip_get_events","Resume state history / 状態履歴 / 状态历史"),
        ("rip_list_artifacts","List artifact metadata / 成果物一覧 / 产物列表"),
        ("rip_hold_job","Hold job / 保留 / 暂停作业"),
        ("rip_release_job","Release job / 保留解除 / 恢复作业"),
        ("rip_cancel_job","Cancel job / 取消 / 取消作业"),
        ("print_create_preflight","Create preflight / 事前確認 / 创建预检"),
        ("rip_submit","Commit preflight with inbox source / 原稿を投入 / 提交原稿"),
        ("rip_retry_job","Retry failed or cancelled job / 失敗・取消ジョブを再試行 / 重试失败或取消的作业"),
    ].into_iter().map(|(name,description)| {
        let mut properties=json!({});let mut required=vec![];
        let control=matches!(name,"rip_hold_job"|"rip_release_job"|"rip_cancel_job"|"rip_retry_job"|"rip_delete_job"|"print_deliver_job"|"print_cancel_delivery");
        if (control && name!="print_cancel_delivery") || matches!(name,"print_get_receipt"|"print_get_result_receipt"|"rip_get_job"|"rip_get_events"|"rip_list_artifacts"|"print_get_job_ticket"|"print_preview_delivery") {properties["jobId"]=json!({"type":"string","format":"uuid"});required.push("jobId");}
        if name=="print_describe_delivery_artifact" {properties["deliveryId"]=json!({"type":"string","format":"uuid"});required.push("deliveryId");}
        if name=="print_describe_source" {properties["jobId"]=json!({"type":"string","format":"uuid"});required.push("jobId");}
        if matches!(name,"rip_describe_artifact"|"color_describe_artifact") {
            let key=if name=="rip_describe_artifact" {"jobId"} else {"colorAttemptId"};
            properties[key]=json!({"type":"string","format":"uuid"});required.push(key);
            properties["name"]=json!({"type":"string","format":"artifact-name","minLength":16,"maxLength":16,"pattern":"^page-(?:00000[1-9]|0000[1-9][0-9]|000100)\\.tiff$"});required.push("name");
        }
        if name=="print_submit_document_inspection" {properties["sourceName"]=json!({"type":"string","minLength":1});required.push("sourceName");}
        if name=="print_cancel_document_inspection" {properties["expectedRevision"]=json!({"type":"integer","minimum":0});required.push("expectedRevision");}
        if matches!(name,"print_get_document_inspection_events"|"print_cancel_document_inspection"|"print_get_document_inspection"|"print_get_document_inspection_request"|"print_submit_document_inspection") {properties["inspectionId"]=json!({"type":"string","format":"uuid"});required.push("inspectionId");}
        if name=="print_create_pipeline_preflight" {
            properties["inspectionId"]=json!({"type":"string","format":"uuid"});
            properties["requestId"]=json!({"type":"string","format":"uuid"});required.push("requestId");
            properties["intent"]=json!({"type":"object"});required.push("intent");
            properties["color"]=json!({"type":"object"});
        }
        if name=="print_create_pipeline" {
            for key in ["jobId","requestId"] {properties[key]=json!({"type":"string","format":"uuid"});required.push(key);}
            for key in ["printerId","media"] {properties[key]=json!({"type":"string","minLength":1});required.push(key);}
            properties["color"]=json!({"type":"object","description":"Explicit inputProfileSha256, optional outputProfileSha256 and policy; validated by Print API / Print APIで検証 / 由Print API验证"});
        }
        if matches!(name,"print_get_pipeline_ticket"|"print_get_pipeline_timeline"|"print_get_pipeline_events"|"print_get_pipeline"|"print_resume_pipeline"|"print_cancel_pipeline") {properties["pipelineId"]=json!({"type":"string","format":"uuid"});required.push("pipelineId");}
        if matches!(name,"print_create_pipeline"|"print_resume_pipeline"|"print_cancel_pipeline") {properties["expectedRevision"]=json!({"type":"integer","minimum":0});required.push("expectedRevision");}
        if matches!(name,"rip_delete_job"|"print_revoke_receipt_key") {properties["approvalId"]=json!({"type":"string","format":"uuid","description":"One-use approval issued by a separate administrator / 別の管理者が発行した1回限りの承認 / 另一管理员签发的一次性审批"});}
        if matches!(name,"print_deliver_job"|"print_preview_delivery"|"print_create_pipeline") {properties["sides"]=json!({"type":"string","enum":["one-sided","two-sided-long-edge","two-sided-short-edge"],"default":"one-sided","description":"Device binding; duplex requires a supported sheet-back mode / 実機とじ方向、両面は対応裏面方式が必要 / 设备装订，双面需支持的背面方式"});}
        if matches!(name,"print_deliver_job"|"print_preview_delivery"|"print_create_pipeline") {properties["copies"]=json!({"type":"integer","minimum":1,"maximum":999,"default":1,"description":"Device-side copies / 実機出力部数 / 实体输出份数"});}
        if matches!(name,"print_deliver_job"|"print_preview_delivery"|"print_create_pipeline") {properties["pageRanges"]=json!({"type":"array","maxItems":100,"items":{"type":"object","additionalProperties":false,"required":["first","last"],"properties":{"first":{"type":"integer","minimum":1,"maximum":100},"last":{"type":"integer","minimum":1,"maximum":100}}},"description":"Rendered page ranges, ascending and non-overlapping; empty means all / RIP済みページの昇順範囲、空は全ページ / 已渲染页码升序范围，空为全部"});}
        if name=="print_resume_pipeline" {properties["approvalId"]=json!({"type":"string","format":"uuid"});}
        if name=="print_validate_ticket" {properties["ticket"]=json!({"type":"object","description":"Versioned JobTicket; deeply validated by Print API / Print APIで検証 / 由Print API验证"});required.push("ticket");}
        if control || name=="print_preview_delivery" {properties["expectedRevision"]=json!({"type":"integer","minimum":0});required.push("expectedRevision");}
        if matches!(name,"rip_retry_job"|"print_deliver_job"|"print_preview_delivery") {properties["requestId"]=json!({"type":"string","format":"uuid"});required.push("requestId");}
        if matches!(name,"print_create_preflight"|"print_create_pipeline_preflight") {properties["digestProfile"]=json!({"type":"string","enum":["org.jrip.jcs-safe-v1","org.jrip.serde-json-v1"]});}
        if matches!(name,"print_create_preflight"|"print_resolve_intent") {properties["intent"]=json!({"type":"object","description":"ACX PrintIntent; validated by Print API / Print APIで検証 / 由Print API验证"});required.push("intent");}
        if matches!(name,"print_get_printer"|"print_get_printer_observations"|"print_get_printer_observation") {properties["printerId"]=json!({"type":"string","minLength":1});required.push("printerId");}
        if name=="print_get_printer_observation" {properties["sequence"]=json!({"type":"integer","minimum":1});required.push("sequence");}
        if name=="print_revoke_receipt_key" {properties["keyId"]=json!({"type":"string","pattern":"^sha256:[0-9a-f]{64}$"});properties["reason"]=json!({"type":"string","enum":["compromised","retired","operator-request"]});required.extend(["keyId","reason"]);}
        if name=="print_get_receipt_keys" {properties["after"]=json!({"type":"string","pattern":"^sha256:[0-9a-f]{64}$"});properties["limit"]=json!({"type":"integer","minimum":1,"maximum":100});}
        if name=="print_get_capabilities" {properties["printerId"]=json!({"type":"string","minLength":1,"maxLength":128,"pattern":"^[A-Za-z0-9_-]+$"});}
        if matches!(name,"print_get_delivery_result_receipt"|"print_get_delivery"|"print_cancel_delivery"|"print_get_delivery_ticket") {
            properties["deliveryId"]=json!({"type":"string","format":"uuid"});required.push("deliveryId");
        }
        if matches!(name,"print_deliver_job"|"print_preview_delivery") {
            properties["expectedTicketSha256"]=json!({"type":"string","format":"sha256","pattern":"^[0-9a-f]{64}$"});
            properties["approvalId"]=json!({"type":"string","format":"uuid"});
            properties["colorAttemptId"]=json!({"type":"string","format":"uuid"});
            for key in ["printerId","media"] {properties[key]=json!({"type":"string","minLength":1});required.push(key);}
        }
        if name=="color_apply" {
            for key in ["jobId","requestId"] {properties[key]=json!({"type":"string","format":"uuid"});required.push(key);}
            properties["expectedRevision"]=json!({"type":"integer","minimum":0});required.push("expectedRevision");
            for key in ["inputProfileSha256","outputProfileSha256"] {properties[key]=json!({"type":"string","format":"sha256","pattern":"^[0-9a-f]{64}$"});}required.push("inputProfileSha256");
            properties["policy"]=json!({"type":"object","additionalProperties":false,"required":["schemaVersion","inputColor","outputColor","intent","blackPointCompensation","blackPreservation"],"properties":{"schemaVersion":{"type":"integer","const":1},"inputColor":{"type":"string","enum":["rgb","cmyk","gray"]},"outputColor":{"type":"string","enum":["rgb","cmyk","gray"]},"intent":{"type":"string","enum":["perceptual","relative_colorimetric","absolute_colorimetric","saturation"]},"blackPointCompensation":{"type":"boolean"},"blackPreservation":{"type":"string","enum":["none","k_only","k_plane"]},"tacPercent":{"type":["integer","null"],"minimum":100,"maximum":400}},"description":"CMYK preservation excludes absolute intent; DeviceLink uses header intent and no extra BPC / DeviceLinkはヘッダーの意図を使い追加BPCを禁止 / DeviceLink使用头部意图且禁止额外BPC"});required.push("policy");
        }
        if matches!(name,"color_list_attempts"|"print_list_deliveries") {
            properties["jobId"]=json!({"type":"string","format":"uuid"});required.push("jobId");
            properties["limit"]=json!({"type":"integer","minimum":1,"maximum":100,"default":50});
            properties["before"]=json!({"type":"string","format":"creation-cursor","maxLength":64,"description":"Opaque nextBefore from a previous list response / 前ページのnextBefore / 上一页返回的nextBefore"});
            if name=="color_list_attempts" { properties["state"]=json!({"type":"string","enum":["QUEUED","RUNNING","COMPLETED","FAILED","CANCELLED"]}); }
        }
        if matches!(name,"color_get_attempt"|"color_get_events"|"color_cancel_attempt") {properties["colorAttemptId"]=json!({"type":"string","format":"uuid"});required.push("colorAttemptId");}
        if name=="color_cancel_attempt" {properties["expectedRevision"]=json!({"type":"integer","minimum":0});required.push("expectedRevision");}
        if name=="color_get_profile" {properties["profileSha256"]=json!({"type":"string","format":"sha256","pattern":"^[0-9a-f]{64}$"});required.push("profileSha256");}
        if name=="print_submit_pipeline" {
            properties["sourceName"]=json!({"type":"string","minLength":1});required.push("sourceName");
            for key in ["manifest","pipeline"] {properties[key]=json!({"type":"object","description":"Validated by Print API / Print APIで検証 / 由Print API验证"});required.push(key);}
        }
        if matches!(name,"rip_submit"|"print_commit_pipeline") {
            for (key,format) in [("preflightId","uuid"),("preflightDigest",""),("sourceName","")] {
                properties[key]=json!({"type":"string","minLength":1});if format=="uuid" {properties[key]["format"]=json!(format);}required.push(key);
            }
        }
        if matches!(name,"print_get_document_inspection_events"|"print_get_pipeline_timeline"|"print_get_pipeline_events"|"rip_list_jobs"|"rip_get_events"|"color_get_events"|"print_get_printer_observations") {
            properties["limit"]=json!({"type":"integer","minimum":1,"maximum":100,"default":50});
            properties[if name=="rip_list_jobs" {"offset"}else{"after"}]=json!({"type":"integer","minimum":0,"default":0});
        }
        let modifying=control||matches!(name,"print_revoke_receipt_key"|"print_cancel_document_inspection"|"print_submit_document_inspection"|"print_create_pipeline_preflight"|"print_commit_pipeline"|"print_submit_pipeline"|"print_create_pipeline"|"print_resume_pipeline"|"print_cancel_pipeline"|"print_create_preflight"|"print_resolve_intent"|"rip_submit"|"color_apply"|"color_cancel_attempt");
        json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false},"annotations":{"readOnlyHint":!modifying,"destructiveHint":control||matches!(name,"print_revoke_receipt_key"|"print_cancel_document_inspection"|"color_cancel_attempt"|"print_cancel_pipeline"),"idempotentHint":matches!(name,"print_revoke_receipt_key"|"print_submit_document_inspection"|"print_commit_pipeline"|"print_submit_pipeline"|"print_create_pipeline"|"rip_submit"|"rip_retry_job"|"print_deliver_job"|"color_apply")||!modifying,"openWorldHint":false}})
    }).collect()
}
pub(super) fn validate(name: &str, args: &Value) -> Result<(), &'static str> {
    let tool = tools()
        .iter()
        .find(|t| t["name"] == name)
        .ok_or("Unknown tool")?;
    let object = args.as_object().ok_or("Arguments must be an object")?;
    let props = tool["inputSchema"]["properties"].as_object().unwrap();
    for required in tool["inputSchema"]["required"].as_array().unwrap() {
        if !object.contains_key(required.as_str().unwrap()) {
            return Err("Required argument missing");
        }
    }
    for (key, value) in object {
        let property = props.get(key).ok_or("Unknown argument")?;
        if let Some(values) = property["enum"].as_array()
            && !values.contains(value)
        {
            return Err("Argument outside enum");
        }
        match property["type"].as_str().unwrap() {
            "integer" => {
                let n = value.as_i64().ok_or("Expected integer")?;
                if n < property["minimum"].as_i64().unwrap_or(0)
                    || property["maximum"].as_i64().is_some_and(|max| n > max)
                {
                    return Err("Argument out of range");
                }
            }
            "string" => {
                let s = value.as_str().ok_or("Expected string")?;
                if property["pattern"] == "^sha256:[0-9a-f]{64}$"
                    && (s.len() != 71
                        || !s.starts_with("sha256:")
                        || !s.as_bytes()[7..]
                            .iter()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b)))
                {
                    return Err("Invalid receipt key cursor");
                }
                if matches!(
                    property["format"].as_str(),
                    Some("color-cursor" | "creation-cursor")
                ) {
                    let valid = s.len() <= 64
                        && s.split_once(':').is_some_and(|(time, id)| {
                            time.parse::<i64>()
                                .ok()
                                .filter(|n| *n >= 0)
                                .zip(Uuid::parse_str(id).ok())
                                .is_some_and(|(time, id)| format!("{time}:{id}") == s)
                        });
                    if !valid {
                        return Err("Invalid color cursor");
                    }
                }
                if property["format"] == "artifact-name"
                    && !s
                        .strip_prefix("page-")
                        .and_then(|v| v.strip_suffix(".tiff"))
                        .is_some_and(|page| {
                            page.len() == 6
                                && page.bytes().all(|b| b.is_ascii_digit())
                                && page.parse::<u32>().is_ok_and(|n| (1..=100).contains(&n))
                        })
                {
                    return Err("Invalid artifact name");
                }
                if key == "printerId"
                    && (s.len() > 128
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
                {
                    return Err("Invalid printer identifier");
                }
                if s.is_empty() || property["format"] == "uuid" && Uuid::parse_str(s).is_err() {
                    return Err("Invalid string argument");
                }
                if property["format"] == "sha256"
                    && (s.len() != 64
                        || !s
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
                {
                    return Err("Invalid profile digest");
                }
            }
            "array" => {
                if !value.is_array() {
                    return Err("Expected array");
                }
                if key == "pageRanges" {
                    serde_json::from_value::<rip_core::pages::PageRanges>(value.clone())
                        .map_err(|_| "Invalid page ranges")?;
                }
            }
            "object" if !value.is_object() => return Err("Expected object"),
            _ => {}
        }
    }
    Ok(())
}
pub(super) fn tool_path(name: &str, args: &Value) -> Option<String> {
    let id = args["jobId"].as_str().unwrap_or("");
    Some(match name {
        "print_describe_delivery_artifact" => format!(
            "/api/v1/deliveries/{}/artifact/descriptor",
            args["deliveryId"].as_str().unwrap()
        ),
        "print_describe_source" => format!("/api/v1/jobs/{id}/source/descriptor"),
        "rip_describe_artifact" => format!(
            "/api/v1/jobs/{id}/artifacts/{}/descriptor",
            args["name"].as_str().unwrap()
        ),
        "color_describe_artifact" => format!(
            "/api/v1/color/attempts/{}/artifacts/{}/descriptor",
            args["colorAttemptId"].as_str().unwrap(),
            args["name"].as_str().unwrap()
        ),
        "color_get_capabilities" => "/api/v1/color/capabilities".into(),
        "color_list_attempts" | "print_list_deliveries" => {
            let mut path = format!(
                "/api/v1/jobs/{id}/{}?limit={}",
                if name == "color_list_attempts" {
                    "color-attempts"
                } else {
                    "deliveries"
                },
                args["limit"].as_i64().unwrap_or(50)
            );
            if let Some(before) = args["before"].as_str() {
                path.push_str(&format!("&before={before}"));
            }
            if let Some(state) = args["state"].as_str() {
                path.push_str(&format!("&state={state}"));
            }
            path
        }
        "color_get_attempt" => format!(
            "/api/v1/color/attempts/{}",
            args["colorAttemptId"].as_str().unwrap()
        ),
        "color_get_events" => format!(
            "/api/v1/color/attempts/{}/events?after={}&limit={}",
            args["colorAttemptId"].as_str().unwrap(),
            args["after"].as_i64().unwrap_or(0),
            args["limit"].as_i64().unwrap_or(50)
        ),
        "color_get_profile" => format!(
            "/api/v1/color/profiles/{}",
            args["profileSha256"].as_str().unwrap()
        ),
        "rip_get_capabilities" => "/.well-known/acx.json".into(),
        "print_get_receipt" => format!("/api/v1/jobs/{id}/receipt"),
        "print_get_result_receipt" => format!("/api/v1/jobs/{id}/result-receipt"),
        "print_get_receipt_keys" => format!(
            "/api/v1/print/receipt-keys?after={}&limit={}",
            args["after"].as_str().unwrap_or(""),
            args["limit"].as_i64().unwrap_or(50)
        ),
        "print_get_capabilities" => args["printerId"]
            .as_str()
            .map(|id| format!("/api/v1/print/capabilities?printerId={id}"))
            .unwrap_or_else(|| "/api/v1/print/capabilities".into()),
        "print_get_job_ticket" => format!("/api/v1/jobs/{id}/ticket"),
        "print_list_printers" => "/api/v1/printers".into(),
        "print_get_printer_observations" => format!(
            "/api/v1/printers/{}/observations?after={}&limit={}",
            args["printerId"].as_str().unwrap(),
            args["after"].as_i64().unwrap_or(0),
            args["limit"].as_i64().unwrap_or(50)
        ),
        "print_get_printer_observation" => format!(
            "/api/v1/printers/{}/observations/{}",
            args["printerId"].as_str().unwrap(),
            args["sequence"].as_i64().unwrap()
        ),
        "print_get_printer" => format!("/api/v1/printers/{}", args["printerId"].as_str().unwrap()),
        "print_get_delivery" => format!(
            "/api/v1/deliveries/{}",
            args["deliveryId"].as_str().unwrap()
        ),
        "print_get_pipeline_timeline" => format!(
            "/api/v1/pipelines/{}/timeline?after={}&limit={}",
            args["pipelineId"].as_str().unwrap(),
            args["after"].as_i64().unwrap_or(0),
            args["limit"].as_i64().unwrap_or(50)
        ),
        "print_get_pipeline_events" => format!(
            "/api/v1/pipelines/{}/events?after={}&limit={}",
            args["pipelineId"].as_str().unwrap(),
            args["after"].as_i64().unwrap_or(0),
            args["limit"].as_i64().unwrap_or(50)
        ),
        "print_get_pipeline" => {
            format!("/api/v1/pipelines/{}", args["pipelineId"].as_str().unwrap())
        }
        "print_get_document_inspection_events" => format!(
            "/api/v1/print/document-inspection-requests/{}/events?after={}&limit={}",
            args["inspectionId"].as_str().unwrap(),
            args["after"].as_i64().unwrap_or(0),
            args["limit"].as_i64().unwrap_or(50)
        ),
        "print_get_pipeline_ticket" => {
            format!(
                "/api/v1/pipelines/{}/ticket",
                args["pipelineId"].as_str().unwrap()
            )
        }
        "print_get_delivery_result_receipt" => format!(
            "/api/v1/deliveries/{}/result-receipt",
            args["deliveryId"].as_str().unwrap()
        ),
        "print_get_delivery_ticket" => format!(
            "/api/v1/deliveries/{}/ticket",
            args["deliveryId"].as_str().unwrap()
        ),
        "rip_list_jobs" => format!(
            "/api/v1/jobs?limit={}&offset={}",
            args["limit"].as_i64().unwrap_or(50),
            args["offset"].as_i64().unwrap_or(0)
        ),
        "rip_get_events" => format!(
            "/api/v1/jobs/{id}/events?after={}&limit={}",
            args["after"].as_i64().unwrap_or(0),
            args["limit"].as_i64().unwrap_or(50)
        ),
        "rip_list_artifacts" => format!("/api/v1/jobs/{id}/artifacts"),
        "rip_get_job" => format!("/api/v1/jobs/{id}"),
        "rip_hold_job" => format!("/api/v1/jobs/{id}/hold"),
        "rip_release_job" => format!("/api/v1/jobs/{id}/release"),
        "rip_cancel_job" => format!("/api/v1/jobs/{id}/cancel"),
        "rip_retry_job" => format!("/api/v1/jobs/{id}/retry"),
        _ => return None,
    })
}
