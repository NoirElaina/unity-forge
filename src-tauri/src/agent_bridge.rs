use crate::unity_scanner::{
    format_roadmap_markdown, parse_roadmap_markdown, read_docs, read_project_settings,
    read_roadmap, save_roadmap_to_disk, scan_project_with_progress, RoadmapTask,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const BRIDGE_PORT_START: u16 = 17890;
const BRIDGE_PORT_END: u16 = 17910;
const MAX_HTTP_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_ACTIVITY_LOG: usize = 30;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AgentActivityLog {
    pub timestamp_secs: u64,
    pub protocol: String,
    pub method: String,
    pub action: String,
    pub detail: String,
    pub ok: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AgentBridgeInfo {
    pub running: bool,
    pub port: u16,
    pub base_url: String,
    pub mcp_url: String,
    pub active_project: Option<String>,
    pub recent_logs: Vec<AgentActivityLog>,
}

pub struct AgentBridgeState {
    pub inner: Arc<BridgeContext>,
}

pub type BridgeEventCallback = Arc<dyn Fn(&str, Value) + Send + Sync>;

pub struct BridgeContext {
    pub port: Mutex<u16>,
    pub active_root: Mutex<Option<String>>,
    pub recent_logs: Mutex<VecDeque<AgentActivityLog>>,
    pub emitter: Mutex<Option<BridgeEventCallback>>,
}

impl Default for AgentBridgeState {
    fn default() -> Self {
        Self {
            inner: Arc::new(BridgeContext {
                port: Mutex::new(0),
                active_root: Mutex::new(None),
                recent_logs: Mutex::new(VecDeque::with_capacity(MAX_ACTIVITY_LOG)),
                emitter: Mutex::new(None),
            }),
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl BridgeContext {
    pub fn snapshot(&self) -> AgentBridgeInfo {
        let port = *self.port.lock().unwrap_or_else(|e| e.into_inner());
        let active_project = self.active_root.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let recent_logs = self
            .recent_logs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .cloned()
            .collect();
        let base_url = if port > 0 {
            format!("http://127.0.0.1:{}", port)
        } else {
            String::new()
        };
        let mcp_url = if port > 0 {
            format!("http://127.0.0.1:{}/mcp", port)
        } else {
            String::new()
        };
        AgentBridgeInfo {
            running: port > 0,
            port,
            base_url,
            mcp_url,
            active_project,
            recent_logs,
        }
    }

    pub fn set_active_project(&self, root_path: &str) {
        if let Ok(mut guard) = self.active_root.lock() {
            *guard = Some(root_path.to_string());
        }
        let port = *self.port.lock().unwrap_or_else(|e| e.into_inner());
        if port > 0 {
            let devhub = Path::new(root_path).join(".devhub");
            if devhub.is_dir() {
                let meta = json!({
                    "service": "unity-forge-agent-bridge",
                    "port": port,
                    "baseUrl": format!("http://127.0.0.1:{}", port),
                    "mcpUrl": format!("http://127.0.0.1:{}/mcp", port),
                    "projectPath": root_path,
                    "endpoints": {
                        "plan": format!("http://127.0.0.1:{}/api/plan", port),
                        "tasks": format!("http://127.0.0.1:{}/api/plan/tasks", port),
                        "docs": format!("http://127.0.0.1:{}/api/docs", port),
                        "project": format!("http://127.0.0.1:{}/api/project", port),
                    }
                });
                let _ = fs::write(devhub.join("agent-bridge.json"), serde_json::to_string_pretty(&meta).unwrap_or_default());
            }
        }
    }

    fn record_log(&self, protocol: &str, method: &str, action: &str, detail: &str, ok: bool) {
        if let Ok(mut q) = self.recent_logs.lock() {
            if q.len() >= MAX_ACTIVITY_LOG {
                q.pop_back();
            }
            q.push_front(AgentActivityLog {
                timestamp_secs: now_secs(),
                protocol: protocol.to_string(),
                method: method.to_string(),
                action: action.to_string(),
                detail: detail.to_string(),
                ok,
            });
        }
        self.emit_event("agent-bridge-log", json!({}));
    }

    fn emit_event(&self, name: &str, payload: Value) {
        if let Ok(guard) = self.emitter.lock() {
            if let Some(cb) = guard.as_ref() {
                cb(name, payload);
            }
        }
    }
}

pub fn start_agent_bridge_server(ctx: Arc<BridgeContext>, on_event: BridgeEventCallback) {
    if let Ok(mut guard) = ctx.emitter.lock() {
        *guard = Some(on_event);
    }

    std::thread::spawn(move || {
        let mut listener = None;
        let mut bound_port = 0u16;
        for port in BRIDGE_PORT_START..=BRIDGE_PORT_END {
            if let Ok(l) = TcpListener::bind(("127.0.0.1", port)) {
                listener = Some(l);
                bound_port = port;
                break;
            }
        }
        let Some(listener) = listener else {
            return;
        };
        if let Ok(mut p) = ctx.port.lock() {
            *p = bound_port;
        }

        for stream in listener.incoming().flatten() {
            let ctx_clone = Arc::clone(&ctx);
            std::thread::spawn(move || {
                let _ = handle_http_connection(stream, &ctx_clone);
            });
        }
    });
}

pub fn resolve_safe_bridge_doc_path(root_path: &str, rel_path: &str) -> Result<PathBuf, String> {
    let clean = rel_path.trim().replace('\\', "/");
    if clean.contains("..") || clean.starts_with('/') {
        return Err("非法的文档路径".to_string());
    }
    let allowed = clean.eq_ignore_ascii_case("README.md")
        || clean.eq_ignore_ascii_case(".devhub/ROADMAP.md")
        || clean.starts_with(".devhub/docs/")
        || clean.starts_with("Docs/");
    if !allowed || !clean.to_lowercase().ends_with(".md") {
        return Err("仅允许读写 README.md、.devhub/ROADMAP.md 或 .devhub/docs / Docs 下的 .md 文档".to_string());
    }
    Ok(PathBuf::from(root_path).join(clean))
}

fn handle_http_connection(mut stream: TcpStream, ctx: &BridgeContext) -> Result<(), String> {
    let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).map_err(|e| e.to_string())? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = request_line.trim().split_whitespace().collect();
    if parts.len() < 2 {
        return write_json_response(&mut stream, 400, &json!({ "ok": false, "error": "Malformed HTTP request line" }));
    }
    let method = parts[0].to_uppercase();
    let target = parts[1].to_string();

    let mut content_length: usize = 0;
    loop {
        let mut hline = String::new();
        let n = reader.read_line(&mut hline).map_err(|e| e.to_string())?;
        if n == 0 || hline == "\r\n" || hline == "\n" {
            break;
        }
        if let Some((k, v)) = hline.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse::<usize>().unwrap_or(0).min(MAX_HTTP_BODY_BYTES);
            }
        }
    }

    if method == "OPTIONS" {
        return write_cors_preflight(&mut stream);
    }

    let mut body_bytes = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body_bytes).map_err(|e| e.to_string())?;
    }
    let body_str = String::from_utf8_lossy(&body_bytes).to_string();

    let (path, query_str) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target, String::new()),
    };

    let (status_code, payload) = route_http_request(&method, &path, &query_str, &body_str, ctx);
    write_json_response(&mut stream, status_code, &payload)
}

fn parse_query_param(query_str: &str, key: &str) -> Option<String> {
    for pair in query_str.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(url_decode(v));
            }
        }
    }
    None
}

fn url_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn resolve_target_root(query_str: &str, body_val: Option<&Value>, ctx: &BridgeContext) -> Result<String, String> {
    let from_query = parse_query_param(query_str, "project");
    let from_body = body_val
        .and_then(|v| v.get("projectPath").or_else(|| v.get("project_path")))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let chosen = from_query
        .or(from_body)
        .or_else(|| ctx.active_root.lock().ok().and_then(|g| g.clone()))
        .ok_or_else(|| "当前 Unity Forge 尚未打开工程，请先打开工程或在请求中传入 project / projectPath".to_string())?;

    let p = Path::new(&chosen);
    if !p.exists() || !p.join("Assets").exists() {
        return Err(format!("无效的 Unity 工程目录: {}", chosen));
    }
    Ok(chosen)
}

fn plan_stats_json(tasks: &[RoadmapTask]) -> Value {
    let total = tasks.len();
    let done = tasks.iter().filter(|t| t.done || t.status == "done").count();
    let doing = tasks.iter().filter(|t| !t.done && t.status == "doing").count();
    let review = tasks.iter().filter(|t| !t.done && t.status == "review").count();
    let todo = total.saturating_sub(done + doing + review);
    json!({ "total": total, "done": done, "doing": doing, "review": review, "todo": todo })
}

fn normalize_status_str(s: &str, done_flag: Option<bool>) -> (String, bool) {
    if done_flag == Some(true) || s.eq_ignore_ascii_case("done") {
        ("done".to_string(), true)
    } else if matches!(s, "doing" | "review" | "todo") {
        (s.to_string(), false)
    } else {
        ("todo".to_string(), false)
    }
}

pub fn create_task_in_project(root: &Path, args: &Value) -> Result<(RoadmapTask, Vec<RoadmapTask>, String), String> {
    let title = args
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "缺少必填字段 title".to_string())?;

    let mut tasks = read_roadmap(root);
    let next_id = tasks.iter().map(|t| t.id).max().unwrap_or(0) + 1;
    let milestone = args
        .get("milestone")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "M1 核心战斗".to_string());
    let raw_status = args.get("status").and_then(|v| v.as_str()).unwrap_or("todo");
    let (status, done) = normalize_status_str(raw_status, args.get("done").and_then(|v| v.as_bool()));

    let task = RoadmapTask {
        id: next_id,
        milestone,
        title,
        status,
        tag: args.get("tag").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
        ref_kind: args.get("ref_kind").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
        ref_id: args.get("ref_id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
        done,
    };
    tasks.push(task.clone());
    let md = save_roadmap_to_disk(root, &mut tasks)?;
    Ok((task, tasks, md))
}

pub fn update_task_in_project(
    root: &Path,
    task_id: Option<u64>,
    args: &Value,
) -> Result<(RoadmapTask, Vec<RoadmapTask>, String), String> {
    let mut tasks = read_roadmap(root);
    let match_title = args
        .get("match_title")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let idx = if let Some(id) = task_id {
        tasks.iter().position(|t| t.id == id)
    } else if let Some(ref needle) = match_title {
        tasks
            .iter()
            .position(|t| t.title.to_lowercase() == *needle)
            .or_else(|| tasks.iter().position(|t| t.title.to_lowercase().contains(needle)))
    } else {
        None
    }
    .ok_or_else(|| "未找到匹配的计划任务（请检查 id 或 match_title）".to_string())?;

    if let Some(title) = args.get("title").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        tasks[idx].title = title.to_string();
    }
    if let Some(ms) = args.get("milestone").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        tasks[idx].milestone = ms.to_string();
    }
    if let Some(tag) = args.get("tag").and_then(|v| v.as_str()) {
        tasks[idx].tag = tag.trim().to_string();
    }
    if let Some(rk) = args.get("ref_kind").and_then(|v| v.as_str()) {
        tasks[idx].ref_kind = rk.trim().to_string();
    }
    if let Some(ri) = args.get("ref_id").and_then(|v| v.as_str()) {
        tasks[idx].ref_id = ri.trim().to_string();
    }
    if args.get("status").is_some() || args.get("done").is_some() {
        let raw_s = args
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| if args.get("done").and_then(|d| d.as_bool()) == Some(true) { "done" } else { &tasks[idx].status });
        let (st, dn) = normalize_status_str(raw_s, args.get("done").and_then(|v| v.as_bool()));
        tasks[idx].status = st;
        tasks[idx].done = dn;
    }

    let updated = tasks[idx].clone();
    let md = save_roadmap_to_disk(root, &mut tasks)?;
    Ok((updated, tasks, md))
}

pub fn delete_task_in_project(root: &Path, task_id: u64) -> Result<(RoadmapTask, Vec<RoadmapTask>, String), String> {
    let mut tasks = read_roadmap(root);
    let idx = tasks
        .iter()
        .position(|t| t.id == task_id)
        .ok_or_else(|| format!("未找到任务 ID {}", task_id))?;
    let removed = tasks.remove(idx);
    let md = save_roadmap_to_disk(root, &mut tasks)?;
    Ok((removed, tasks, md))
}

fn route_http_request(method: &str, path: &str, query_str: &str, body_str: &str, ctx: &BridgeContext) -> (u16, Value) {
    if method == "GET" && path == "/api/health" {
        return (200, json!({ "ok": true, "bridge": ctx.snapshot() }));
    }

    let body_json: Option<Value> = if body_str.trim().is_empty() {
        None
    } else {
        serde_json::from_str(body_str).ok()
    };

    if method == "POST" && path == "/mcp" {
        return handle_mcp_rpc(body_json, query_str, ctx);
    }

    let root = match resolve_target_root(query_str, body_json.as_ref(), ctx) {
        Ok(r) => r,
        Err(e) => return (400, json!({ "ok": false, "error": e })),
    };
    let root_p = Path::new(&root);

    if method == "GET" && path == "/api/project" {
        match scan_project_with_progress(&root, |_, _, _| {}) {
            Ok(p) => {
                ctx.record_log("HTTP", method, "GET /api/project", &p.name, true);
                let docs: Vec<Value> = p
                    .docs
                    .iter()
                    .map(|d| json!({ "id": d.id, "title": d.title, "rel_path": d.rel_path }))
                    .collect();
                let sos: Vec<Value> = p
                    .so_schemas
                    .iter()
                    .filter(|s| !s.is_editor && !s.is_third_party)
                    .map(|s| json!({ "name": s.name, "instances": s.instances.len(), "fields": s.fields.iter().map(|f| &f.key).collect::<Vec<_>>() }))
                    .collect();
                let scenes: Vec<Value> = p
                    .scenes
                    .iter()
                    .map(|s| json!({ "name": s.name, "rel_path": s.rel_path, "build_enabled": s.build_enabled, "build_index": s.build_index }))
                    .collect();
                return (
                    200,
                    json!({
                        "ok": true,
                        "name": p.name,
                        "root_path": p.root_path,
                        "unity_version": p.unity_version,
                        "asset_count": p.assets.len(),
                        "scenes": scenes,
                        "so_schemas": sos,
                        "git_changes": p.git_changes,
                        "meta_audits_count": p.meta_audits.len(),
                        "roadmap_stats": plan_stats_json(&p.roadmap),
                        "docs": docs,
                        "settings": read_project_settings(root_p),
                    }),
                );
            }
            Err(e) => return (500, json!({ "ok": false, "error": e })),
        }
    }

    if method == "GET" && path == "/api/plan" {
        let mut tasks = read_roadmap(root_p);
        let status_filter = parse_query_param(query_str, "status");
        let ms_filter = parse_query_param(query_str, "milestone");
        if let Some(ref sf) = status_filter {
            tasks.retain(|t| t.status.eq_ignore_ascii_case(sf));
        }
        if let Some(ref mf) = ms_filter {
            tasks.retain(|t| t.milestone.to_lowercase().contains(&mf.to_lowercase()));
        }
        let md = fs::read_to_string(root_p.join(".devhub").join("ROADMAP.md")).unwrap_or_else(|_| format_roadmap_markdown(&tasks));
        ctx.record_log("HTTP", method, "GET /api/plan", &format!("{} 条任务", tasks.len()), true);
        return (
            200,
            json!({
                "ok": true,
                "project_path": root,
                "stats": plan_stats_json(&tasks),
                "tasks": tasks,
                "markdown": md,
            }),
        );
    }

    if method == "POST" && path == "/api/plan/tasks" {
        let Some(args) = body_json else {
            return (400, json!({ "ok": false, "error": "请求体必须是合法 JSON" }));
        };
        return match create_task_in_project(root_p, &args) {
            Ok((task, tasks, _)) => {
                ctx.record_log("HTTP", method, "新增任务", &task.title, true);
                ctx.emit_event("agent-plan-updated", json!({ "root_path": root, "action": "create", "title": task.title }));
                (200, json!({ "ok": true, "task": task, "stats": plan_stats_json(&tasks), "tasks": tasks }))
            }
            Err(e) => {
                ctx.record_log("HTTP", method, "新增任务失败", &e, false);
                (400, json!({ "ok": false, "error": e }))
            }
        };
    }

    if let Some(id_str) = path.strip_prefix("/api/plan/tasks/") {
        let task_id = id_str.trim().parse::<u64>().ok();
        if method == "PATCH" || method == "POST" {
            let Some(args) = body_json else {
                return (400, json!({ "ok": false, "error": "请求体必须是合法 JSON" }));
            };
            return match update_task_in_project(root_p, task_id, &args) {
                Ok((task, tasks, _)) => {
                    ctx.record_log("HTTP", method, "更新任务", &format!("#{} {} -> {}", task.id, task.title, task.status), true);
                    ctx.emit_event("agent-plan-updated", json!({ "root_path": root, "action": "update", "title": task.title }));
                    (200, json!({ "ok": true, "task": task, "stats": plan_stats_json(&tasks), "tasks": tasks }))
                }
                Err(e) => {
                    ctx.record_log("HTTP", method, "更新任务失败", &e, false);
                    (404, json!({ "ok": false, "error": e }))
                }
            };
        } else if method == "DELETE" {
            let Some(id) = task_id else {
                return (400, json!({ "ok": false, "error": "任务 ID 必须为正整数" }));
            };
            return match delete_task_in_project(root_p, id) {
                Ok((removed, tasks, _)) => {
                    ctx.record_log("HTTP", method, "删除任务", &removed.title, true);
                    ctx.emit_event("agent-plan-updated", json!({ "root_path": root, "action": "delete", "title": removed.title }));
                    (200, json!({ "ok": true, "deleted": removed, "tasks": tasks }))
                }
                Err(e) => (404, json!({ "ok": false, "error": e })),
            };
        }
    }

    if method == "PUT" && path == "/api/plan/markdown" {
        let md = body_json
            .as_ref()
            .and_then(|v| v.get("markdown"))
            .and_then(|v| v.as_str())
            .unwrap_or(body_str);
        let mut parsed = parse_roadmap_markdown(md);
        return match save_roadmap_to_disk(root_p, &mut parsed) {
            Ok(_) => {
                ctx.record_log("HTTP", method, "重写 ROADMAP.md", &format!("{} 条任务", parsed.len()), true);
                ctx.emit_event("agent-plan-updated", json!({ "root_path": root, "action": "replace" }));
                (200, json!({ "ok": true, "tasks": parsed, "stats": plan_stats_json(&parsed) }))
            }
            Err(e) => (500, json!({ "ok": false, "error": e })),
        };
    }

    if method == "GET" && path == "/api/docs" {
        let docs = read_docs(root_p);
        ctx.record_log("HTTP", method, "GET /api/docs", &format!("{} 篇", docs.len()), true);
        let list: Vec<Value> = docs
            .iter()
            .map(|d| json!({ "id": d.id, "title": d.title, "rel_path": d.rel_path }))
            .collect();
        return (200, json!({ "ok": true, "docs": list }));
    }

    if method == "GET" && path == "/api/docs/read" {
        let Some(rel) = parse_query_param(query_str, "path") else {
            return (400, json!({ "ok": false, "error": "缺少 path 查询参数" }));
        };
        return match resolve_safe_bridge_doc_path(&root, &rel).and_then(|p| fs::read_to_string(p).map_err(|e| e.to_string())) {
            Ok(content) => (200, json!({ "ok": true, "rel_path": rel, "content": content })),
            Err(e) => (404, json!({ "ok": false, "error": e })),
        };
    }

    if method == "POST" && path == "/api/docs/write" {
        let Some(args) = body_json else {
            return (400, json!({ "ok": false, "error": "请求体必须是合法 JSON" }));
        };
        let rel = args.get("rel_path").and_then(|v| v.as_str()).unwrap_or("");
        let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
        return match resolve_safe_bridge_doc_path(&root, rel) {
            Ok(target) => {
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                match fs::write(&target, content) {
                    Ok(_) => {
                        ctx.record_log("HTTP", method, "写入文档", rel, true);
                        let is_roadmap = rel.replace('\\', "/").eq_ignore_ascii_case(".devhub/ROADMAP.md");
                        ctx.emit_event(if is_roadmap { "agent-plan-updated" } else { "agent-docs-updated" }, json!({ "root_path": root, "rel_path": rel }));
                        (200, json!({ "ok": true, "rel_path": rel }))
                    }
                    Err(e) => (500, json!({ "ok": false, "error": e.to_string() })),
                }
            }
            Err(e) => (400, json!({ "ok": false, "error": e })),
        };
    }

    (404, json!({ "ok": false, "error": format!("未知接口: {} {}", method, path) }))
}

fn mcp_tools_schema() -> Value {
    json!([
        {
            "name": "get_project_plan",
            "description": "Read the active Unity project's milestones and tasks from .devhub/ROADMAP.md.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "status": { "type": "string", "description": "Optional filter: todo | doing | review | done" },
                    "milestone": { "type": "string", "description": "Optional substring filter for milestone name" }
                }
            }
        },
        {
            "name": "create_plan_task",
            "description": "Add a new task item to the Unity Forge project plan (.devhub/ROADMAP.md) and notify the desktop UI live.",
            "inputSchema": {
                "type": "object",
                "required": ["title"],
                "properties": {
                    "title": { "type": "string", "description": "Task title" },
                    "milestone": { "type": "string", "description": "Milestone heading, e.g. M1 核心战斗" },
                    "status": { "type": "string", "enum": ["todo", "doing", "review", "done"] },
                    "tag": { "type": "string", "description": "Discipline tag: 程序 | 场景 | SO数值 | 资源" },
                    "ref_kind": { "type": "string", "description": "Optional ref type: asset | so | doc" },
                    "ref_id": { "type": "string", "description": "Optional asset/doc relative path" }
                }
            }
        },
        {
            "name": "update_plan_task",
            "description": "Update an existing plan task's status (todo/doing/review/done), title, milestone, or tag by id or match_title.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "integer", "description": "Numeric task ID from get_project_plan" },
                    "match_title": { "type": "string", "description": "Fallback task title match if id is unknown" },
                    "status": { "type": "string", "enum": ["todo", "doing", "review", "done"] },
                    "title": { "type": "string" },
                    "milestone": { "type": "string" },
                    "tag": { "type": "string" }
                }
            }
        },
        {
            "name": "delete_plan_task",
            "description": "Remove a task by numeric id from .devhub/ROADMAP.md.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "integer" }
                }
            }
        },
        {
            "name": "get_project_summary",
            "description": "Get active Unity project summary: version, scenes, SO schemas, docs, and uncommitted git changes.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "read_or_write_doc",
            "description": "Read or update a design doc under README.md or .devhub/docs/*.md.",
            "inputSchema": {
                "type": "object",
                "required": ["rel_path"],
                "properties": {
                    "rel_path": { "type": "string", "description": "Relative path e.g. .devhub/docs/01_GDD_核心循环.md" },
                    "content": { "type": "string", "description": "Omit to read; provide full Markdown string to write" }
                }
            }
        }
    ])
}

fn handle_mcp_rpc(body: Option<Value>, query_str: &str, ctx: &BridgeContext) -> (u16, Value) {
    let Some(req) = body else {
        return (400, json!({ "jsonrpc": "2.0", "id": Value::Null, "error": { "code": -32700, "message": "Invalid JSON" } }));
    };
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    match method {
        "initialize" => (
            200,
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "unity-forge-plan-bridge", "version": "1.0.0" }
                }
            }),
        ),
        "notifications/initialized" | "ping" => (200, json!({ "jsonrpc": "2.0", "id": id, "result": {} })),
        "tools/list" => (
            200,
            json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": mcp_tools_schema() } }),
        ),
        "tools/call" => {
            let tool_name = params.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let root = match resolve_target_root(query_str, Some(&args), ctx) {
                Ok(r) => r,
                Err(e) => {
                    ctx.record_log("MCP", tool_name, "调用失败", &e, false);
                    return (
                        200,
                        json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": { "content": [{ "type": "text", "text": e }], "isError": true }
                        }),
                    );
                }
            };
            let root_p = Path::new(&root);
            let res: Result<Value, String> = match tool_name {
                "get_project_plan" => {
                    let mut tasks = read_roadmap(root_p);
                    if let Some(st) = args.get("status").and_then(|v| v.as_str()) {
                        tasks.retain(|t| t.status.eq_ignore_ascii_case(st));
                    }
                    if let Some(ms) = args.get("milestone").and_then(|v| v.as_str()) {
                        tasks.retain(|t| t.milestone.to_lowercase().contains(&ms.to_lowercase()));
                    }
                    ctx.record_log("MCP", tool_name, "读取计划", &format!("{} 条任务", tasks.len()), true);
                    Ok(json!({ "project_path": root, "stats": plan_stats_json(&tasks), "tasks": tasks }))
                }
                "create_plan_task" => create_task_in_project(root_p, &args).map(|(task, tasks, _)| {
                    ctx.record_log("MCP", tool_name, "新增任务", &task.title, true);
                    ctx.emit_event("agent-plan-updated", json!({ "root_path": root, "action": "create", "title": task.title }));
                    json!({ "ok": true, "task": task, "stats": plan_stats_json(&tasks) })
                }),
                "update_plan_task" => {
                    let tid = args.get("id").and_then(|v| v.as_u64());
                    update_task_in_project(root_p, tid, &args).map(|(task, tasks, _)| {
                        ctx.record_log("MCP", tool_name, "更新任务", &format!("#{} {} -> {}", task.id, task.title, task.status), true);
                        ctx.emit_event("agent-plan-updated", json!({ "root_path": root, "action": "update", "title": task.title }));
                        json!({ "ok": true, "task": task, "stats": plan_stats_json(&tasks) })
                    })
                }
                "delete_plan_task" => {
                    let Some(tid) = args.get("id").and_then(|v| v.as_u64()) else {
                        return (
                            200,
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": { "content": [{ "type": "text", "text": "缺少 id" }], "isError": true }
                            }),
                        );
                    };
                    delete_task_in_project(root_p, tid).map(|(removed, tasks, _)| {
                        ctx.record_log("MCP", tool_name, "删除任务", &removed.title, true);
                        ctx.emit_event("agent-plan-updated", json!({ "root_path": root, "action": "delete", "title": removed.title }));
                        json!({ "ok": true, "deleted": removed, "stats": plan_stats_json(&tasks) })
                    })
                }
                "get_project_summary" => scan_project_with_progress(&root, |_, _, _| {}).map(|p| {
                    ctx.record_log("MCP", tool_name, "读取工程概览", &p.name, true);
                    json!({
                        "name": p.name,
                        "unity_version": p.unity_version,
                        "assets": p.assets.len(),
                        "scenes": p.scenes.iter().map(|s| &s.rel_path).collect::<Vec<_>>(),
                        "so_schemas": p.so_schemas.iter().filter(|s| !s.is_editor && !s.is_third_party).map(|s| &s.name).collect::<Vec<_>>(),
                        "git_changes": p.git_changes,
                        "roadmap_stats": plan_stats_json(&p.roadmap),
                        "docs": p.docs.iter().map(|d| &d.rel_path).collect::<Vec<_>>(),
                    })
                }),
                "read_or_write_doc" => {
                    let rel = args.get("rel_path").and_then(|v| v.as_str()).unwrap_or("");
                    if let Some(content) = args.get("content").and_then(|v| v.as_str()) {
                        resolve_safe_bridge_doc_path(&root, rel).and_then(|target| {
                            if let Some(parent) = target.parent() {
                                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                            }
                            fs::write(&target, content).map_err(|e| e.to_string())?;
                            ctx.record_log("MCP", tool_name, "写入文档", rel, true);
                            ctx.emit_event("agent-docs-updated", json!({ "root_path": root, "rel_path": rel }));
                            Ok(json!({ "ok": true, "rel_path": rel }))
                        })
                    } else {
                        resolve_safe_bridge_doc_path(&root, rel)
                            .and_then(|p| fs::read_to_string(p).map_err(|e| e.to_string()))
                            .map(|content| {
                                ctx.record_log("MCP", tool_name, "读取文档", rel, true);
                                json!({ "rel_path": rel, "content": content })
                            })
                    }
                }
                _ => Err(format!("未知 MCP 工具: {}", tool_name)),
            };

            match res {
                Ok(val) => (
                    200,
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&val).unwrap_or_default() }],
                            "isError": false
                        }
                    }),
                ),
                Err(err) => {
                    ctx.record_log("MCP", tool_name, "执行失败", &err, false);
                    (
                        200,
                        json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": { "content": [{ "type": "text", "text": err }], "isError": true }
                        }),
                    )
                }
            }
        }
        _ => (200, json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("Method not found: {}", method) } })),
    }
}

pub fn install_agent_configs_to_project(root_path: &str, mode: &str, port: u16) -> Result<String, String> {
    let root = Path::new(root_path);
    if !root.exists() {
        return Err("工程目录不存在".to_string());
    }
    let mcp_url = format!("http://127.0.0.1:{}/mcp", port);
    let base_url = format!("http://127.0.0.1:{}", port);

    if mode == "mcp_json" {
        let mcp_path = root.join(".mcp.json");
        let mut root_obj: Value = if mcp_path.exists() {
            fs::read_to_string(&mcp_path)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .filter(|v: &Value| v.is_object())
                .unwrap_or_else(|| json!({}))
        } else {
            json!({})
        };
        if root_obj.get("mcpServers").and_then(|v| v.as_object()).is_none() {
            root_obj["mcpServers"] = json!({});
        }
        root_obj["mcpServers"]["unity-forge-plan"] = json!({
            "type": "http",
            "url": mcp_url,
        });
        let formatted = serde_json::to_string_pretty(&root_obj).map_err(|e| e.to_string())?;
        fs::write(&mcp_path, formatted).map_err(|e| e.to_string())?;
        return Ok(".mcp.json".to_string());
    }

    let devhub = root.join(".devhub");
    fs::create_dir_all(&devhub).map_err(|e| e.to_string())?;
    let guide = format!(
        "# Unity Forge 外部 AI 协作接口指南\n\n\
        当前工作台本地接口地址：`{base}`（MCP：`{mcp}`）。\n\n\
        ## 如何操作研发计划 (.devhub/ROADMAP.md)\n\
        - 查看全部计划：`GET {base}/api/plan`\n\
        - 新建计划任务：`POST {base}/api/plan/tasks` body=`{{\"title\":\"...\",\"milestone\":\"M1 核心战斗\",\"status\":\"todo\",\"tag\":\"程序\"}}`\n\
        - 更新任务进度：`PATCH {base}/api/plan/tasks/<id>` body=`{{\"status\":\"doing|review|done\"}}`\n\
        - 读取/写入设计文档：`GET {base}/api/docs`、`POST {base}/api/docs/write`\n\
        - 若支持 MCP，直接调用 `get_project_plan` / `create_plan_task` / `update_plan_task` / `read_or_write_doc` 工具即可实时联动 UI。\n",
        base = base_url,
        mcp = mcp_url
    );
    fs::write(devhub.join("AGENT_PLAN_GUIDE.md"), guide).map_err(|e| e.to_string())?;
    Ok(".devhub/AGENT_PLAN_GUIDE.md".to_string())
}

fn write_cors_preflight(stream: &mut TcpStream) -> Result<(), String> {
    let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, PATCH, PUT, DELETE, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Accept, Mcp-Session-Id\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    stream.write_all(resp.as_bytes()).map_err(|e| e.to_string())
}

fn write_json_response(stream: &mut TcpStream, status: u16, value: &Value) -> Result<(), String> {
    let body = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string());
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Content-Type, Accept, Mcp-Session-Id\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason,
        body.len()
    );
    stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_rest_and_mcp_operate_project_plan_cleanly() {
        let tmp = std::env::temp_dir().join(format!("uf_bridge_test_{}", now_secs()));
        fs::create_dir_all(tmp.join("Assets")).unwrap();
        fs::create_dir_all(tmp.join(".devhub")).unwrap();
        let root_str = tmp.to_string_lossy().to_string();

        let ctx = BridgeContext {
            port: Mutex::new(17890),
            active_root: Mutex::new(Some(root_str.clone())),
            recent_logs: Mutex::new(VecDeque::new()),
            emitter: Mutex::new(None),
        };

        // 1. Create via REST POST
        let (st, created) = route_http_request(
            "POST",
            "/api/plan/tasks",
            "",
            r#"{"title":"实现 Boss 二阶段变身","milestone":"M2 Boss战","status":"todo","tag":"场景"}"#,
            &ctx,
        );
        assert_eq!(st, 200);
        let tid = created["task"]["id"].as_u64().unwrap();
        assert_eq!(created["task"]["title"], "实现 Boss 二阶段变身");

        // 2. Update via MCP tools/call
        let mcp_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "update_plan_task",
                "arguments": { "id": tid, "status": "done" }
            }
        });
        let (mst, mres) = route_http_request("POST", "/mcp", "", &mcp_req.to_string(), &ctx);
        assert_eq!(mst, 200);
        assert_eq!(mres["result"]["isError"], false);

        // 3. Verify persisted markdown
        let roadmap = read_roadmap(&tmp);
        assert_eq!(roadmap.len(), 1);
        assert!(roadmap[0].done);
        assert_eq!(roadmap[0].milestone, "M2 Boss战");

        let _ = fs::remove_dir_all(&tmp);
    }
}
