use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SoEnumOption {
    pub name: String,
    pub label: String,
    pub value: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnityAsset {
    pub id: String,
    pub guid: String,
    pub name: String,
    pub rel_path: String,
    pub asset_type: String,
    pub size_bytes: u64,
    pub status: String,
    pub issue: Option<String>,
    pub deps: Vec<String>,
    pub refs: Vec<String>,
    pub yaml_preview: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SoFieldDef {
    pub key: String,
    pub label: String,
    pub field_type: String,
    #[serde(default)]
    pub raw_type: String,
    #[serde(default)]
    pub header: Option<String>,
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub range_min: Option<f64>,
    #[serde(default)]
    pub range_max: Option<f64>,
    #[serde(default)]
    pub enum_options: Vec<SoEnumOption>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SoInstance {
    pub id: String,
    pub guid: String,
    pub rel_path: String,
    pub values: HashMap<String, String>,
    pub resolved_refs: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SoSchema {
    pub name: String,
    pub cs_path: String,
    pub script_guid: String,
    #[serde(default)]
    pub is_editor: bool,
    #[serde(default)]
    pub is_abstract: bool,
    #[serde(default)]
    pub is_third_party: bool,
    pub fields: Vec<SoFieldDef>,
    pub instances: Vec<SoInstance>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DocItem {
    pub id: String,
    pub filename: String,
    pub rel_path: String,
    pub title: String,
    pub content: String,
    pub is_root_readme: bool,
}

fn default_task_status() -> String {
    "todo".to_string()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RoadmapTask {
    pub id: u64,
    pub milestone: String,
    pub title: String,
    #[serde(default = "default_task_status")]
    pub status: String,
    #[serde(default)]
    pub tag: String,
    pub ref_kind: String,
    pub ref_id: String,
    pub done: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectSettingsSummary {
    pub tags: Vec<String>,
    pub layers: Vec<String>,
    pub build_scenes: Vec<String>,
    pub packages: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GitChange {
    pub status: String,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MetaAuditItem {
    pub rel_path: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PlacedPrefabInfo {
    pub rel_path: String,
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct SceneEnvironmentSummary {
    pub camera_count: usize,
    pub light_count: usize,
    pub directional_light_count: usize,
    pub directional_light_color_hex: Option<String>,
    pub directional_light_intensity: Option<f32>,
    pub canvas_count: usize,
    pub audio_listener_count: usize,
    pub audio_source_count: usize,
    pub collider_count: usize,
    pub particle_count: usize,
    pub terrain_count: usize,
    pub fog_color_hex: Option<String>,
    pub fog_density: Option<f32>,
    pub ambient_color_hex: Option<String>,
    pub skybox_material_path: Option<String>,
    pub skybox_is_builtin: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnitySceneSummary {
    pub rel_path: String,
    pub name: String,
    pub guid: String,
    pub size_bytes: u64,
    pub in_build: bool,
    pub build_enabled: bool,
    pub build_index: Option<i32>,
    pub game_object_count: usize,
    pub prefab_instance_count: usize,
    pub placed_prefabs: Vec<PlacedPrefabInfo>,
    pub script_refs: Vec<String>,
    pub deps: Vec<String>,
    pub has_fog: bool,
    #[serde(default)]
    pub environment: SceneEnvironmentSummary,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GitCommitDay {
    pub date: String,
    pub count: usize,
    pub subjects: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecentFileEvent {
    pub rel_path: String,
    pub mtime_secs: u64,
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnityProjectData {
    pub name: String,
    pub root_path: String,
    pub unity_version: String,
    pub serialization_mode: String,
    #[serde(default)]
    pub unity_running: bool,
    pub assets: Vec<UnityAsset>,
    pub scenes: Vec<UnitySceneSummary>,
    pub so_schemas: Vec<SoSchema>,
    pub docs: Vec<DocItem>,
    pub roadmap: Vec<RoadmapTask>,
    pub settings: ProjectSettingsSummary,
    pub git_changes: Vec<GitChange>,
    pub meta_audits: Vec<MetaAuditItem>,
    #[serde(default)]
    pub git_commits_daily: Vec<GitCommitDay>,
    #[serde(default)]
    pub recent_file_events: Vec<RecentFileEvent>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecentProjectRecord {
    pub name: String,
    pub root_path: String,
    pub unity_version: String,
    pub asset_count: usize,
    pub so_count: usize,
    pub last_opened_at: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ScanProgressPayload {
    pub stage: String,
    pub detail: String,
    pub percent: u8,
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load_recent_records(app_data_dir: &Path) -> Vec<RecentProjectRecord> {
    let file = app_data_dir.join("recent_projects.json");
    let Ok(text) = fs::read_to_string(file) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_recent_record(app_data_dir: &Path, data: &UnityProjectData) {
    let _ = fs::create_dir_all(app_data_dir);
    let mut records = load_recent_records(app_data_dir);
    records.retain(|r| r.root_path != data.root_path);
    let so_count: usize = data.so_schemas.iter().map(|s| s.instances.len()).sum();
    records.insert(
        0,
        RecentProjectRecord {
            name: data.name.clone(),
            root_path: data.root_path.clone(),
            unity_version: data.unity_version.clone(),
            asset_count: data.assets.len(),
            so_count,
            last_opened_at: now_unix_secs(),
        },
    );
    records.truncate(12);
    if let Ok(json) = serde_json::to_string_pretty(&records) {
        let _ = fs::write(app_data_dir.join("recent_projects.json"), json);
    }
}

pub fn delete_recent_record(app_data_dir: &Path, root_path: &str) -> Vec<RecentProjectRecord> {
    let _ = fs::create_dir_all(app_data_dir);
    let mut records = load_recent_records(app_data_dir);
    records.retain(|r| r.root_path != root_path);
    if let Ok(json) = serde_json::to_string_pretty(&records) {
        let _ = fs::write(app_data_dir.join("recent_projects.json"), json);
    }
    records
}

pub fn build_guid_map_from_disk(root: &Path) -> HashMap<String, String> {
    let mut files = Vec::new();
    walk_files(&root.join("Assets"), &mut files);
    let mut map = HashMap::new();
    for p in &files {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "meta" {
            continue;
        }
        let meta_path = PathBuf::from(format!("{}.meta", p.to_string_lossy()));
        if let Some(guid) = extract_meta_guid(&meta_path) {
            map.insert(guid, normalize_rel(root, p));
        }
    }
    map
}

pub(crate) fn normalize_rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

pub(crate) fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if matches!(name.as_str(), "Library" | "Temp" | "Obj" | "Logs" | ".git" | ".vs" | "node_modules") {
                continue;
            }
            walk_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn read_text_if_yaml(path: &Path, max_bytes: u64) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > max_bytes {
        return None;
    }
    let mut file = fs::File::open(path).ok()?;
    let mut head = [0u8; 256];
    let n = file.read(&mut head).ok()?;
    if head[..n].contains(&0) {
        return None;
    }
    fs::read_to_string(path).ok()
}

pub(crate) fn extract_meta_guid(meta_path: &Path) -> Option<String> {
    let content = fs::read_to_string(meta_path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("guid:") {
            let guid = rest.trim().to_string();
            if guid.len() == 32 && guid.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(guid);
            }
        }
    }
    None
}

fn extract_guids_in_text(text: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    for line in text.lines() {
        if !line.contains("guid:") {
            continue;
        }
        let is_script_line = line.trim_start().starts_with("m_Script:");
        let mut rest = line;
        while let Some(pos) = rest.find("guid:") {
            let after = rest[pos + 5..].trim_start();
            let candidate: String = after.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
            if candidate.len() == 32 {
                found.push((candidate, is_script_line));
            }
            rest = &rest[pos + 5..];
        }
    }
    found
}

fn classify_asset(ext: &str) -> &'static str {
    match ext {
        "prefab" => "Prefab",
        "unity" => "Scene",
        "mat" => "Material",
        "png" | "jpg" | "jpeg" | "tga" | "webp" | "psd" => "Texture",
        "wav" | "ogg" | "mp3" => "Audio",
        "cs" => "Script",
        "asset" => "ScriptableObject",
        "controller" | "anim" => "Animation",
        "fbx" | "obj" | "blend" => "Model",
        _ => "Other",
    }
}

fn read_unity_version(root: &Path) -> String {
    let ver_file = root.join("ProjectSettings").join("ProjectVersion.txt");
    let Ok(content) = fs::read_to_string(ver_file) else {
        return "未知版本".to_string();
    };
    for line in content.lines() {
        if let Some(v) = line.trim().strip_prefix("m_EditorVersion:") {
            return v.trim().to_string();
        }
    }
    "未知版本".to_string()
}

fn read_serialization_mode(root: &Path) -> String {
    let ed_file = root.join("ProjectSettings").join("EditorSettings.asset");
    let Ok(content) = fs::read_to_string(ed_file) else {
        return "Force Text (默认)".to_string();
    };
    for line in content.lines() {
        if let Some(v) = line.trim().strip_prefix("m_SerializationMode:") {
            return match v.trim() {
                "2" => "Force Text".to_string(),
                "1" => "Force Binary".to_string(),
                _ => "Mixed".to_string(),
            };
        }
    }
    "Force Text".to_string()
}

fn count_braces_outside_strings(line: &str) -> (i32, i32) {
    let mut open = 0;
    let mut close = 0;
    let mut in_str = false;
    let mut prev = '\0';
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if !in_str && c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            break;
        }
        if c == '"' && prev != '\\' {
            in_str = !in_str;
        } else if !in_str {
            if c == '{' { open += 1; }
            else if c == '}' { close += 1; }
        }
        prev = c;
        i += 1;
    }
    (open, close)
}

fn strip_line_comment(raw: &str) -> (&str, &str) {
    let mut in_str = false;
    let mut prev = '\0';
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' && prev != '\\' {
            in_str = !in_str;
        } else if !in_str && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return (raw[..i].trim(), raw[i + 2..].trim());
        }
        prev = b as char;
        i += 1;
    }
    (raw.trim(), "")
}

/// Identifies Unity sample templates and third-party asset store packs so custom game SOs stay focused.
pub fn is_third_party_cs_path(cs_path: &str) -> bool {
    let lower = cs_path.replace('\\', "/").to_lowercase();
    let parts: Vec<&str> = lower.split('/').collect();
    if parts.iter().any(|seg| {
        matches!(
            *seg,
            "tutorialinfo"
                | "plugins"
                | "thirdparty"
                | "3rdparty"
                | "assetstoretools"
                | "standard assets"
                | "textmesh pro"
                | "textmeshpro"
                | "synty"
                | "demigiant"
                | "dotween"
                | "moremountains"
                | "sirenix"
                | "odin"
                | "starterassets"
                | "cinemachine"
                | "oculus"
        ) || seg.starts_with("invector")
            || seg.contains("easy performant outline")
    }) {
        return true;
    }
    lower.contains("/mirror/examples/") || lower.starts_with("assets/mirror/")
}

fn parse_enum_header_name(code_only: &str) -> Option<String> {
    let before_brace = code_only.split('{').next().unwrap_or(code_only);
    let before_colon = before_brace.split(':').next().unwrap_or(before_brace);
    let tokens: Vec<&str> = before_colon.split_whitespace().collect();
    let pos = tokens.iter().position(|&t| t == "enum")?;
    let name_raw = tokens.get(pos + 1)?;
    let clean: String = name_raw.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    if clean.is_empty() { None } else { Some(clean) }
}

/// Parses C# enum declarations in a file so serialized enum ints render with human labels.
pub fn collect_cs_enums(content: &str) -> HashMap<String, Vec<SoEnumOption>> {
    let mut map: HashMap<String, Vec<SoEnumOption>> = HashMap::new();
    let mut cur_name: Option<String> = None;
    let mut waiting_open = false;
    let mut depth: i32 = 0;
    let mut next_val: i64 = 0;
    let mut cur_opts: Vec<SoEnumOption> = Vec::new();

    for raw in content.lines() {
        let (code, comment) = strip_line_comment(raw);
        let (opens, closes) = count_braces_outside_strings(code);

        if cur_name.is_none() {
            if let Some(ename) = parse_enum_header_name(code) {
                cur_name = Some(ename);
                cur_opts.clear();
                next_val = 0;
                if opens > closes {
                    depth = opens - closes;
                    waiting_open = false;
                    // Single-line enum Foo { A, B } support
                    if let Some(inner) = code.split('{').nth(1) {
                        let body = inner.split('}').next().unwrap_or(inner);
                        push_enum_items(body, "", &mut next_val, &mut cur_opts);
                        if closes >= opens {
                            if let Some(name) = cur_name.take() {
                                map.insert(name, std::mem::take(&mut cur_opts));
                            }
                            depth = 0;
                        }
                    }
                } else {
                    waiting_open = true;
                    depth = 0;
                }
                continue;
            }
            continue;
        }

        if waiting_open {
            if opens > 0 {
                waiting_open = false;
                depth += opens - closes;
                if let Some(after) = code.split('{').nth(1) {
                    let body = after.split('}').next().unwrap_or(after);
                    push_enum_items(body, comment, &mut next_val, &mut cur_opts);
                }
                if depth <= 0 {
                    if let Some(name) = cur_name.take() {
                        map.insert(name, std::mem::take(&mut cur_opts));
                    }
                    depth = 0;
                }
            }
            continue;
        }

        let body = code.split('}').next().unwrap_or(code);
        push_enum_items(body, comment, &mut next_val, &mut cur_opts);
        depth += opens - closes;
        if depth <= 0 {
            if let Some(name) = cur_name.take() {
                map.insert(name, std::mem::take(&mut cur_opts));
            }
            depth = 0;
        }
    }
    map
}

fn push_enum_items(body: &str, line_comment: &str, next_val: &mut i64, out: &mut Vec<SoEnumOption>) {
    let raw_items: Vec<&str> = body
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && !s.starts_with('['))
        .collect();
    let single_on_line = raw_items.len() == 1;

    for raw_item in raw_items {
        // Strip leading [InspectorName(...)] if present
        let mut s = raw_item;
        while s.starts_with('[') {
            if let Some(end) = s.find(']') {
                s = s[end + 1..].trim();
            } else {
                break;
            }
        }
        if s.is_empty() {
            continue;
        }
        let (name_part, val_part) = if let Some((l, r)) = s.split_once('=') {
            (l.trim(), Some(r.trim()))
        } else {
            (s, None)
        };
        let member: String = name_part
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if member.is_empty() {
            continue;
        }
        if let Some(vp) = val_part {
            if let Ok(parsed) = vp.parse::<i64>() {
                *next_val = parsed;
            }
        }
        let value = *next_val;
        *next_val += 1;

        let hint = if single_on_line && !line_comment.is_empty() && line_comment.chars().count() <= 20 {
            format!("{} · {}", member, line_comment)
        } else {
            member.clone()
        };
        out.push(SoEnumOption {
            name: member,
            label: hint,
            value,
        });
    }
}

fn extract_attr_quoted_string(attr_expr: &str) -> Option<String> {
    let start = attr_expr.find('"')? + 1;
    let rest = &attr_expr[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_range_bounds(attr_expr: &str) -> Option<(f64, f64)> {
    let open = attr_expr.find('(')? + 1;
    let close = attr_expr[open..].find(')')? + open;
    let inner = &attr_expr[open..close];
    let (left, right) = inner.split_once(',')?;
    let clean_num = |s: &str| -> Option<f64> {
        let trimmed = s.trim().trim_end_matches(['f', 'F', 'd', 'D']);
        trimmed.parse::<f64>().ok()
    };
    Some((clean_num(left)?, clean_num(right)?))
}

fn apply_attribute_segment(
    seg: &str,
    header: &mut Option<String>,
    tooltip: &mut Option<String>,
    range: &mut Option<(f64, f64)>,
    next_serialized: &mut bool,
    hide_next: &mut bool,
) {
    let t = seg.trim();
    if t.starts_with("HideInInspector") || t.starts_with("NonSerialized") {
        *hide_next = true;
    } else if t.starts_with("SerializeField") {
        *next_serialized = true;
    } else if t.starts_with("Header") {
        if let Some(h) = extract_attr_quoted_string(t) {
            *header = Some(h);
        }
    } else if t.starts_with("Tooltip") {
        if let Some(tip) = extract_attr_quoted_string(t) {
            *tooltip = Some(tip);
        }
    } else if t.starts_with("Range") {
        if let Some(bounds) = extract_range_bounds(t) {
            *range = Some(bounds);
        }
    }
}

fn consume_leading_attributes<'a>(
    mut text: &'a str,
    header: &mut Option<String>,
    tooltip: &mut Option<String>,
    range: &mut Option<(f64, f64)>,
    next_serialized: &mut bool,
    hide_next: &mut bool,
) -> &'a str {
    loop {
        let trimmed = text.trim_start();
        if !trimmed.starts_with('[') {
            return trimmed;
        }
        // Locate matching ']' respecting string quotes inside [Tooltip("...")]
        let bytes = trimmed.as_bytes();
        let mut in_str = false;
        let mut prev = b'\0';
        let mut close_idx = None;
        for (i, &b) in bytes.iter().enumerate().skip(1) {
            if b == b'"' && prev != b'\\' {
                in_str = !in_str;
            } else if !in_str && b == b']' {
                close_idx = Some(i);
                break;
            }
            prev = b;
        }
        let Some(end) = close_idx else {
            return trimmed;
        };
        let inside = &trimmed[1..end];
        // Split top-level comma-separated attributes inside [Attr1(...), Attr2(...)]
        let mut seg_start = 0usize;
        let mut paren_depth = 0i32;
        let mut seg_in_str = false;
        let mut seg_prev = b'\0';
        let ib = inside.as_bytes();
        for (i, &b) in ib.iter().enumerate() {
            if b == b'"' && seg_prev != b'\\' {
                seg_in_str = !seg_in_str;
            } else if !seg_in_str {
                if b == b'(' {
                    paren_depth += 1;
                } else if b == b')' {
                    paren_depth = (paren_depth - 1).max(0);
                } else if b == b',' && paren_depth == 0 {
                    apply_attribute_segment(&inside[seg_start..i], header, tooltip, range, next_serialized, hide_next);
                    seg_start = i + 1;
                }
            }
            seg_prev = b;
        }
        apply_attribute_segment(&inside[seg_start..], header, tooltip, range, next_serialized, hide_next);
        text = &trimmed[end + 1..];
    }
}

#[derive(Debug, Clone)]
struct CsClassCandidate {
    cs_path: String,
    script_guid: String,
    class_name: String,
    base_name: String,
    is_abstract: bool,
    is_editor: bool,
    is_third_party: bool,
    own_fields: Vec<SoFieldDef>,
}

fn parse_cs_class_header(line_no_comment: &str) -> Option<(String, String, bool)> {
    let trimmed = line_no_comment.trim();
    if trimmed.is_empty() || trimmed.starts_with('[') || trimmed.starts_with("//") {
        return None;
    }
    let before_brace = trimmed.split('{').next().unwrap_or(trimmed).trim();
    if before_brace.contains(" where ") {
        return None;
    }
    let tokens: Vec<&str> = before_brace.split_whitespace().collect();
    let class_pos = tokens.iter().position(|&t| t == "class")?;
    let name_raw = tokens.get(class_pos + 1)?;
    let class_name: String = name_raw.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    if class_name.is_empty() {
        return None;
    }
    let is_abstract = tokens[..class_pos].contains(&"abstract");

    let (_, after_colon) = before_brace.split_once(':')?;
    let first_base = after_colon.split(',').next().unwrap_or("").trim();
    let base_clean = first_base
        .split('<')
        .next()
        .unwrap_or(first_base)
        .rsplit('.')
        .next()
        .unwrap_or("")
        .trim();
    if base_clean.is_empty() {
        return None;
    }
    Some((class_name, base_clean.to_string(), is_abstract))
}

fn classify_cs_field_type(raw_type: &str) -> (&'static str, String) {
    let base_name = raw_type.rsplit('.').next().unwrap_or(raw_type);
    if raw_type.ends_with("[]") || raw_type.starts_with("List<") {
        return ("array", base_name.to_string());
    }
    let ftype = match base_name {
        "int" | "float" | "double" | "long" | "uint" | "short" | "byte" => "number",
        "bool" => "bool",
        "string"
        | "Vector2"
        | "Vector3"
        | "Vector4"
        | "Vector2Int"
        | "Vector3Int"
        | "Color"
        | "Color32"
        | "Quaternion"
        | "Rect"
        | "Bounds"
        | "LayerMask" => "text",
        _ => "ref",
    };
    (ftype, base_name.to_string())
}

fn collect_cs_class_candidates(content: &str, cs_path: &str, script_guid: &str) -> Vec<CsClassCandidate> {
    let is_editor_path = cs_path.starts_with("Editor/")
        || cs_path.contains("/Editor/")
        || content.trim_start_matches('\u{feff}').starts_with("#if UNITY_EDITOR");
    let is_third_party = is_third_party_cs_path(cs_path);

    let mut candidates = Vec::new();
    let mut brace_depth: i32 = 0;

    let mut cur_name: Option<String> = None;
    let mut cur_base = String::new();
    let mut cur_abstract = false;
    let mut cur_depth: i32 = 0;
    let mut waiting_open_brace = false;
    let mut cur_fields: Vec<SoFieldDef> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut cur_header: Option<String> = None;
    let mut next_tooltip: Option<String> = None;
    let mut next_range: Option<(f64, f64)> = None;
    let mut next_serialized = false;
    let mut hide_next = false;

    for raw in content.lines() {
        let (code_only, _) = strip_line_comment(raw);
        let (opens, closes) = count_braces_outside_strings(raw.trim());

        if cur_name.is_none() {
            if let Some((cname, bname, is_abs)) = parse_cs_class_header(code_only) {
                let next_depth = brace_depth + opens - closes;
                if opens > 0 && next_depth <= brace_depth {
                    candidates.push(CsClassCandidate {
                        cs_path: cs_path.to_string(),
                        script_guid: script_guid.to_string(),
                        class_name: cname,
                        base_name: bname,
                        is_abstract: is_abs,
                        is_editor: is_editor_path,
                        is_third_party,
                        own_fields: Vec::new(),
                    });
                    brace_depth = next_depth;
                    continue;
                }
                cur_name = Some(cname);
                cur_base = bname;
                cur_abstract = is_abs;
                cur_fields.clear();
                seen_keys.clear();
                cur_header = None;
                next_tooltip = None;
                next_range = None;
                next_serialized = false;
                hide_next = false;
                if opens > 0 {
                    cur_depth = next_depth;
                } else {
                    waiting_open_brace = true;
                }
                brace_depth = next_depth;
                continue;
            }
        }

        if waiting_open_brace && opens > 0 {
            cur_depth = brace_depth + opens - closes;
            waiting_open_brace = false;
            brace_depth += opens - closes;
            continue;
        }

        let in_body = cur_name.is_some() && !waiting_open_brace && brace_depth == cur_depth;
        brace_depth += opens - closes;

        if cur_name.is_some() && !waiting_open_brace && brace_depth < cur_depth {
            if let Some(cname) = cur_name.take() {
                candidates.push(CsClassCandidate {
                    cs_path: cs_path.to_string(),
                    script_guid: script_guid.to_string(),
                    class_name: cname,
                    base_name: cur_base.clone(),
                    is_abstract: cur_abstract,
                    is_editor: is_editor_path,
                    is_third_party,
                    own_fields: std::mem::take(&mut cur_fields),
                });
            }
            cur_header = None;
            continue;
        }

        if !in_body || code_only.is_empty() {
            continue;
        }

        let decl_after_attr = consume_leading_attributes(
            code_only,
            &mut cur_header,
            &mut next_tooltip,
            &mut next_range,
            &mut next_serialized,
            &mut hide_next,
        );
        if decl_after_attr.is_empty() {
            continue;
        }

        let decl_head = decl_after_attr.split('=').next().unwrap_or(decl_after_attr);
        if decl_head.contains("class ")
            || decl_head.contains("struct ")
            || decl_head.contains("enum ")
            || decl_head.contains("=>")
            || decl_head.contains("{ get")
            || decl_head.contains('(')
        {
            next_serialized = false;
            hide_next = false;
            next_tooltip = None;
            next_range = None;
            continue;
        }

        let is_public = decl_head.starts_with("public ")
            && !decl_head.contains(" const ")
            && !decl_head.contains(" static ")
            && !decl_head.contains(" readonly ");
        let is_visible = (is_public || next_serialized) && !hide_next;
        next_serialized = false;
        hide_next = false;
        let tip = next_tooltip.take();
        let range = next_range.take();

        if !is_visible {
            continue;
        }

        let cleaned = decl_head.trim_end_matches(';').trim();
        let tokens_part: Vec<&str> = cleaned.split(',').collect();
        let first_parts: Vec<&str> = tokens_part[0].split_whitespace().collect();
        if first_parts.len() < 2 {
            continue;
        }
        let raw_type_token = first_parts[first_parts.len() - 2];
        let (ftype, raw_type_clean) = classify_cs_field_type(raw_type_token);

        let mut field_names = vec![first_parts[first_parts.len() - 1]];
        for extra in tokens_part.iter().skip(1) {
            let n = extra.trim();
            if !n.is_empty() {
                field_names.push(n);
            }
        }
        for fname in field_names {
            if seen_keys.insert(fname.to_string()) {
                cur_fields.push(SoFieldDef {
                    key: fname.to_string(),
                    label: fname.to_string(),
                    field_type: ftype.to_string(),
                    raw_type: raw_type_clean.clone(),
                    header: cur_header.clone(),
                    tooltip: tip.clone(),
                    range_min: range.map(|(a, _)| a),
                    range_max: range.map(|(_, b)| b),
                    enum_options: Vec::new(),
                });
            }
        }
    }

    if let Some(cname) = cur_name.take() {
        candidates.push(CsClassCandidate {
            cs_path: cs_path.to_string(),
            script_guid: script_guid.to_string(),
            class_name: cname,
            base_name: cur_base,
            is_abstract: cur_abstract,
            is_editor: is_editor_path,
            is_third_party,
            own_fields: cur_fields,
        });
    }
    candidates
}

/// Decodes UnityYAML double-quoted `\uXXXX` escapes into readable UTF-8 strings.
pub fn unescape_unity_yaml_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with('\'') && trimmed.ends_with('\'') && trimmed.len() >= 2 {
        return trimmed[1..trimmed.len() - 1].replace("''", "'");
    }
    if !(trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.len() >= 2) {
        return trimmed.to_string();
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let chars: Vec<char> = inner.chars().collect();
    let mut out = String::with_capacity(inner.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            match chars[i + 1] {
                'n' => { out.push('\n'); i += 2; continue; }
                'r' => { out.push('\r'); i += 2; continue; }
                't' => { out.push('\t'); i += 2; continue; }
                '\\' => { out.push('\\'); i += 2; continue; }
                '"' => { out.push('"'); i += 2; continue; }
                'u' if i + 5 < chars.len() => {
                    let hex: String = chars[i + 2..i + 6].iter().collect();
                    if let Ok(code) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                            i += 6;
                            continue;
                        }
                    }
                }
                _ => {}
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Formats a scalar value safely for single-line top-level `key: value` UnityYAML emission.
pub fn format_unity_yaml_scalar(val: &str) -> String {
    let single_line = val.replace("\r\n", " ").replace(['\r', '\n'], " ");
    let trimmed = single_line.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("{fileID:") || (trimmed.starts_with('{') && trimmed.ends_with('}')) {
        return trimmed.to_string();
    }
    let needs_quote = trimmed.contains(": ")
        || trimmed.contains('#')
        || trimmed.starts_with(['\'', '"', '&', '*', '!', '|', '>', '@', '%', '?'])
        || trimmed.starts_with("- ");
    if needs_quote {
        let escaped = trimmed.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{}\"", escaped)
    } else {
        trimmed.to_string()
    }
}

/// Applies top-level MonoBehaviour scalar patches non-destructively (preserving lists/refs/formatting).
pub fn apply_yaml_scalar_updates(original: &str, updates: &HashMap<String, String>) -> String {
    let mut out_lines = Vec::new();
    for line in original.lines() {
        let mut replaced = false;
        if line.starts_with("  ") && !line.starts_with("    ") && !line.starts_with("  -") {
            if let Some((k, _)) = line.trim().split_once(':') {
                let key = k.trim();
                if let Some(new_val) = updates.get(key) {
                    let formatted = format_unity_yaml_scalar(new_val);
                    if formatted.is_empty() {
                        out_lines.push(format!("  {}: ", key));
                    } else {
                        out_lines.push(format!("  {}: {}", key, formatted));
                    }
                    replaced = true;
                }
            }
        }
        if !replaced {
            out_lines.push(line.to_string());
        }
    }
    out_lines.join("\n") + "\n"
}

fn parse_asset_yaml_fields(yaml: &str) -> (Option<String>, HashMap<String, String>) {
    let mut script_guid = None;
    let mut map = HashMap::new();
    let mut in_mb = false;
    let mut current_multi_key: Option<String> = None;
    let mut multi_lines: Vec<String> = Vec::new();

    let flush_multi = |key_opt: &mut Option<String>, buf: &mut Vec<String>, map: &mut HashMap<String, String>| {
        if let Some(k) = key_opt.take() {
            let joined = if buf.is_empty() { String::new() } else { buf.join("\n") };
            map.insert(k, joined);
            buf.clear();
        }
    };

    for line in yaml.lines() {
        if line.trim() == "MonoBehaviour:" {
            in_mb = true;
            continue;
        }
        if !in_mb {
            continue;
        }
        if !line.starts_with(' ') && !line.trim().is_empty() {
            flush_multi(&mut current_multi_key, &mut multi_lines, &mut map);
            break;
        }
        let is_top_field = line.starts_with("  ") && !line.starts_with("    ") && !line.starts_with("  -");
        if is_top_field {
            flush_multi(&mut current_multi_key, &mut multi_lines, &mut map);
            let trimmed = line.trim();
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim().to_string();
                let raw_val = v.trim();
                let val = unescape_unity_yaml_string(raw_val);
                if key == "m_Script" {
                    if let Some(pos) = val.find("guid:") {
                        let g: String = val[pos + 5..].trim_start().chars().take_while(|c| c.is_ascii_hexdigit()).collect();
                        if g.len() == 32 {
                            script_guid = Some(g);
                        }
                    }
                } else if !key.starts_with("m_ObjectHideFlags")
                    && !key.starts_with("m_CorrespondingSourceObject")
                    && !key.starts_with("m_PrefabInstance")
                    && !key.starts_with("m_PrefabAsset")
                    && !key.starts_with("m_GameObject")
                    && !key.starts_with("m_Enabled")
                    && !key.starts_with("m_EditorHideFlags")
                    && !key.starts_with("m_EditorClassIdentifier")
                {
                    if raw_val.is_empty() {
                        current_multi_key = Some(key);
                    } else {
                        map.insert(key, val);
                    }
                }
            }
        } else if current_multi_key.is_some() {
            multi_lines.push(line.trim_end().to_string());
        }
    }
    flush_multi(&mut current_multi_key, &mut multi_lines, &mut map);
    (script_guid, map)
}

fn read_build_scene_entries(root: &Path) -> HashMap<String, (bool, i32)> {
    let mut map = HashMap::new();
    let Ok(eb) = fs::read_to_string(root.join("ProjectSettings").join("EditorBuildSettings.asset")) else {
        return map;
    };
    let mut current_enabled = true;
    let mut enabled_idx: i32 = 0;
    for line in eb.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("- enabled:") {
            current_enabled = rest.trim() == "1";
        } else if let Some(rest) = t.strip_prefix("enabled:") {
            current_enabled = rest.trim() == "1";
        } else if let Some(p) = t.strip_prefix("path:") {
            let path = p.trim().to_string();
            let idx = if current_enabled {
                let v = enabled_idx;
                enabled_idx += 1;
                v
            } else {
                -1
            };
            map.insert(path, (current_enabled, idx));
        }
    }
    map
}

pub fn parse_unity_color_brace(line: &str) -> Option<(u8, u8, u8, f32)> {
    let start = line.find('{')?;
    let end = line[start..].find('}')?;
    let body = &line[start + 1..start + end];
    let mut r = None;
    let mut g = None;
    let mut b = None;
    let mut a = 1.0_f32;
    for part in body.split(',') {
        let mut kv = part.splitn(2, ':');
        let k = kv.next()?.trim();
        let v: f32 = kv.next()?.trim().parse().ok()?;
        match k {
            "r" => r = Some(v),
            "g" => g = Some(v),
            "b" => b = Some(v),
            "a" => a = v,
            _ => {}
        }
    }
    let to_u8 = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some((to_u8(r?), to_u8(g?), to_u8(b?), a.clamp(0.0, 1.0)))
}

pub fn rgba_to_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

fn parse_unity_scene_streaming(
    path: &Path,
    guid_to_idx: &HashMap<String, usize>,
    raw_assets: &[(UnityAsset, PathBuf)],
) -> (
    usize,
    usize,
    Vec<PlacedPrefabInfo>,
    Vec<String>,
    Vec<String>,
    bool,
    SceneEnvironmentSummary,
) {
    let Ok(mut file) = fs::File::open(path) else {
        return (
            0,
            0,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
            SceneEnvironmentSummary::default(),
        );
    };
    let mut head = [0u8; 64];
    if let Ok(n) = file.read(&mut head) {
        if head[..n].contains(&0) {
            return (
                0,
                0,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                false,
                SceneEnvironmentSummary::default(),
            );
        }
    }
    if file.rewind().is_err() {
        return (
            0,
            0,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
            SceneEnvironmentSummary::default(),
        );
    }
    let reader = BufReader::new(file);

    let mut game_object_count = 0usize;
    let mut prefab_instance_count = 0usize;
    let mut prefab_counts: HashMap<String, usize> = HashMap::new();
    let mut script_refs = HashSet::new();
    let mut deps = HashSet::new();
    let mut has_fog = false;
    let mut env = SceneEnvironmentSummary::default();

    let mut current_block = String::new();
    let mut light_type: Option<i32> = None;
    let mut light_color: Option<String> = None;
    let mut light_intensity: Option<f32> = None;
    let mut listener_enabled = true;

    let flush_block = |block: &str,
                       env: &mut SceneEnvironmentSummary,
                       light_type: &mut Option<i32>,
                       light_color: &mut Option<String>,
                       light_intensity: &mut Option<f32>,
                       listener_enabled: &mut bool| {
        if block == "Light" {
            if *light_type == Some(1) {
                env.directional_light_count += 1;
                if env.directional_light_color_hex.is_none() {
                    env.directional_light_color_hex = light_color.take();
                    env.directional_light_intensity = *light_intensity;
                }
            }
            *light_type = None;
            *light_color = None;
            *light_intensity = None;
        } else if block == "AudioListener" {
            if *listener_enabled {
                env.audio_listener_count += 1;
            }
            *listener_enabled = true;
        }
    };

    for line_res in reader.lines() {
        let Ok(line) = line_res else { break };
        if line.starts_with("--- ") || line.starts_with('%') {
            flush_block(
                &current_block,
                &mut env,
                &mut light_type,
                &mut light_color,
                &mut light_intensity,
                &mut listener_enabled,
            );
            current_block.clear();
            continue;
        }

        if !line.is_empty() && !line.starts_with(' ') && line.ends_with(':') {
            flush_block(
                &current_block,
                &mut env,
                &mut light_type,
                &mut light_color,
                &mut light_intensity,
                &mut listener_enabled,
            );
            let block = line.trim_end_matches(':');
            current_block.clear();
            current_block.push_str(block);
            match block {
                "GameObject" => game_object_count += 1,
                "PrefabInstance" => prefab_instance_count += 1,
                "Camera" => env.camera_count += 1,
                "Light" => {
                    env.light_count += 1;
                    light_type = None;
                    light_color = None;
                    light_intensity = None;
                }
                "Canvas" => env.canvas_count += 1,
                "AudioListener" => {
                    listener_enabled = true;
                }
                "AudioSource" => env.audio_source_count += 1,
                "Terrain" => env.terrain_count += 1,
                "ParticleSystem" => env.particle_count += 1,
                "BoxCollider"
                | "SphereCollider"
                | "CapsuleCollider"
                | "MeshCollider"
                | "BoxCollider2D"
                | "CircleCollider2D"
                | "PolygonCollider2D"
                | "TerrainCollider"
                | "CharacterController" => env.collider_count += 1,
                _ => {}
            }
            continue;
        }

        let t = line.trim_start();
        match current_block.as_str() {
            "RenderSettings" => {
                if t.starts_with("m_Fog: 1") {
                    has_fog = true;
                } else if t.starts_with("m_FogColor:") {
                    if let Some((r, g, b, _)) = parse_unity_color_brace(t) {
                        env.fog_color_hex = Some(rgba_to_hex(r, g, b));
                    }
                } else if let Some(val) = t.strip_prefix("m_FogDensity:") {
                    if let Ok(d) = val.trim().parse::<f32>() {
                        env.fog_density = Some(d);
                    }
                } else if t.starts_with("m_AmbientSkyColor:") {
                    if let Some((r, g, b, _)) = parse_unity_color_brace(t) {
                        env.ambient_color_hex = Some(rgba_to_hex(r, g, b));
                    }
                } else if t.starts_with("m_SkyboxMaterial:") {
                    if let Some(pos) = t.find("guid:") {
                        let after = t[pos + 5..].trim_start();
                        let g: String = after.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
                        if g.starts_with("0000000000000000") {
                            env.skybox_is_builtin = true;
                        } else if g.len() == 32 {
                            if let Some(&idx) = guid_to_idx.get(&g) {
                                env.skybox_material_path = Some(raw_assets[idx].0.rel_path.clone());
                            }
                        }
                    }
                }
            }
            "Light" => {
                if let Some(val) = t.strip_prefix("m_Type:") {
                    light_type = val.trim().parse::<i32>().ok();
                } else if t.starts_with("m_Color:") {
                    if let Some((r, g, b, _)) = parse_unity_color_brace(t) {
                        light_color = Some(rgba_to_hex(r, g, b));
                    }
                } else if let Some(val) = t.strip_prefix("m_Intensity:") {
                    light_intensity = val.trim().parse::<f32>().ok();
                }
            }
            "AudioListener" => {
                if let Some(val) = t.strip_prefix("m_Enabled:") {
                    listener_enabled = val.trim() != "0";
                }
            }
            _ => {}
        }

        if !t.contains("guid:") {
            continue;
        }
        let is_source_prefab = t.starts_with("m_SourcePrefab:");
        let is_script = t.starts_with("m_Script:");
        let mut rest = t;
        while let Some(pos) = rest.find("guid:") {
            let after = rest[pos + 5..].trim_start();
            let candidate: String = after.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
            if candidate.len() == 32 {
                if let Some(&target_idx) = guid_to_idx.get(&candidate) {
                    let target = &raw_assets[target_idx].0;
                    deps.insert(target.rel_path.clone());
                    if is_source_prefab && target.asset_type == "Prefab" {
                        *prefab_counts.entry(target.rel_path.clone()).or_insert(0) += 1;
                    }
                    if is_script && target.asset_type == "Script" {
                        script_refs.insert(target.rel_path.clone());
                    }
                }
            }
            rest = &rest[pos + 5..];
        }
    }

    flush_block(
        &current_block,
        &mut env,
        &mut light_type,
        &mut light_color,
        &mut light_intensity,
        &mut listener_enabled,
    );

    let mut placed_prefabs: Vec<PlacedPrefabInfo> = prefab_counts
        .into_iter()
        .map(|(rel_path, count)| {
            let name = rel_path.split('/').last().unwrap_or(&rel_path).to_string();
            PlacedPrefabInfo { rel_path, name, count }
        })
        .collect();
    placed_prefabs.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));

    let mut script_vec: Vec<String> = script_refs.into_iter().collect();
    script_vec.sort();
    let mut dep_vec: Vec<String> = deps.into_iter().collect();
    dep_vec.sort();

    (
        game_object_count,
        prefab_instance_count,
        placed_prefabs,
        script_vec,
        dep_vec,
        has_fog,
        env,
    )
}

pub fn read_project_settings(root: &Path) -> ProjectSettingsSummary {
    let mut tags = Vec::new();
    let mut layers = Vec::new();
    if let Ok(tm) = fs::read_to_string(root.join("ProjectSettings").join("TagManager.asset")) {
        let mut mode = "";
        for line in tm.lines() {
            let t = line.trim();
            if t.starts_with("tags:") { mode = "tags"; continue; }
            if t.starts_with("layers:") { mode = "layers"; continue; }
            if t.starts_with("m_SortingLayers:") { mode = ""; continue; }
            if let Some(item) = t.strip_prefix("- ") {
                let val = item.trim();
                if !val.is_empty() && val != "\"\"" {
                    if mode == "tags" { tags.push(val.to_string()); }
                    if mode == "layers" { layers.push(val.to_string()); }
                }
            }
        }
    }

    let mut build_scenes = Vec::new();
    if let Ok(eb) = fs::read_to_string(root.join("ProjectSettings").join("EditorBuildSettings.asset")) {
        for line in eb.lines() {
            if let Some(p) = line.trim().strip_prefix("path:") {
                build_scenes.push(p.trim().to_string());
            }
        }
    }

    let mut packages = Vec::new();
    if let Ok(manifest) = fs::read_to_string(root.join("Packages").join("manifest.json")) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&manifest) {
            if let Some(deps) = json.get("dependencies").and_then(|d| d.as_object()) {
                for (k, v) in deps {
                    packages.push(format!("{}: {}", k, v.as_str().unwrap_or("")));
                }
            }
        }
    }

    ProjectSettingsSummary { tags, layers, build_scenes, packages }
}

fn configure_hidden_git(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
}

fn read_git_changes(root: &Path) -> Vec<GitChange> {
    let mut cmd = Command::new("git");
    cmd.args(["status", "--porcelain"]).current_dir(root);
    configure_hidden_git(&mut cmd);
    let Ok(output) = cmd.output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|l| {
            if l.len() < 4 { return None; }
            Some(GitChange {
                status: l[0..2].trim().to_string(),
                path: l[3..].trim().to_string(),
            })
        })
        .take(50)
        .collect()
}

fn read_git_daily_commits(root: &Path) -> Vec<GitCommitDay> {
    let mut cmd = Command::new("git");
    cmd.args([
        "log",
        "--since=180 days ago",
        "--date=short",
        "--pretty=format:%ad%x09%s",
        "-n",
        "800",
    ])
    .current_dir(root);
    configure_hidden_git(&mut cmd);
    let Ok(output) = cmd.output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let mut by_date: HashMap<String, (usize, Vec<String>)> = HashMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Some((date_part, subj)) = line.split_once('\t') else {
            continue;
        };
        let d = date_part.trim();
        if d.len() != 10 {
            continue;
        }
        let entry = by_date.entry(d.to_string()).or_insert_with(|| (0, Vec::new()));
        entry.0 += 1;
        let clean_s = subj.trim();
        if !clean_s.is_empty() && entry.1.len() < 5 {
            entry.1.push(clean_s.to_string());
        }
    }
    let mut out: Vec<GitCommitDay> = by_date
        .into_iter()
        .map(|(date, (count, subjects))| GitCommitDay { date, count, subjects })
        .collect();
    out.sort_by(|a, b| a.date.cmp(&b.date));
    out
}

fn collect_md_dir(root: &Path, dir: &Path, is_root: bool, out: &mut Vec<DocItem>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("md")).unwrap_or(false) {
            let filename = entry.file_name().to_string_lossy().to_string();
            let rel_path = normalize_rel(root, &p);
            let title = filename.trim_end_matches(".md").trim_end_matches(".MD").to_string();
            let content = fs::read_to_string(&p).unwrap_or_default();
            out.push(DocItem {
                id: rel_path.clone(),
                filename,
                rel_path,
                title,
                content,
                is_root_readme: is_root,
            });
        }
    }
}

pub fn read_docs(root: &Path) -> Vec<DocItem> {
    let mut items = Vec::new();
    let root_readme = if root.join("README.md").exists() {
        Some(root.join("README.md"))
    } else if root.join("readme.md").exists() {
        Some(root.join("readme.md"))
    } else {
        None
    };

    if let Some(rp) = root_readme {
        let filename = rp.file_name().unwrap_or_default().to_string_lossy().to_string();
        let content = fs::read_to_string(&rp).unwrap_or_default();
        items.push(DocItem {
            id: filename.clone(),
            filename: filename.clone(),
            rel_path: filename,
            title: "README".to_string(),
            content,
            is_root_readme: true,
        });
    }

    let mut sub_docs = Vec::new();
    let roadmap_md = root.join(".devhub").join("ROADMAP.md");
    if roadmap_md.exists() {
        let content = fs::read_to_string(&roadmap_md).unwrap_or_default();
        items.push(DocItem {
            id: ".devhub/ROADMAP.md".to_string(),
            filename: "ROADMAP.md".to_string(),
            rel_path: ".devhub/ROADMAP.md".to_string(),
            title: "ROADMAP".to_string(),
            content,
            is_root_readme: false,
        });
    }
    collect_md_dir(root, &root.join(".devhub").join("docs"), false, &mut sub_docs);
    collect_md_dir(root, &root.join("Docs"), false, &mut sub_docs);
    sub_docs.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    items.extend(sub_docs);
    items
}

fn parse_status_heading(heading: &str) -> Option<&'static str> {
    let lower = heading.trim().to_lowercase();
    match lower.as_str() {
        "进行中" | "doing" | "in progress" | "今日焦点" => Some("doing"),
        "待联调" | "待测试" | "待验证" | "review" | "testing" => Some("review"),
        "已完成" | "done" | "completed" => Some("done"),
        "待办" | "待规划" | "backlog" | "todo" | "to do" => Some("todo"),
        _ => None,
    }
}

fn extract_discipline_tag(raw_title: &str) -> (String, String) {
    let mut picked_tag = String::new();
    let mut kept_words = Vec::new();
    for word in raw_title.split_whitespace() {
        if picked_tag.is_empty() {
            if let Some(after_hash) = word.strip_prefix('#') {
                let first_char = after_hash.chars().next();
                let is_valid_tag = first_char
                    .map(|c| !c.is_ascii_digit() && c != '#')
                    .unwrap_or(false)
                    && after_hash.len() <= 24;
                if is_valid_tag {
                    picked_tag = after_hash.to_string();
                    continue;
                }
            }
        }
        kept_words.push(word);
    }
    (picked_tag, kept_words.join(" "))
}

pub fn parse_roadmap_markdown(md: &str) -> Vec<RoadmapTask> {
    let mut tasks = Vec::new();
    let mut current_milestone = "M1 核心战斗".to_string();
    let mut section_status = "todo";
    let mut next_id: u64 = 1;

    for raw in md.lines() {
        let t = raw.trim();
        if let Some(heading) = t.strip_prefix("## ") {
            let h = heading.trim();
            if !h.is_empty() {
                current_milestone = h.to_string();
                section_status = "todo";
            }
            continue;
        }
        if let Some(sub) = t.strip_prefix("### ") {
            if let Some(mapped) = parse_status_heading(sub) {
                section_status = mapped;
            }
            continue;
        }
        let (checked, rest) = if let Some(r) = t.strip_prefix("- [ ] ") {
            (false, r.trim())
        } else if let Some(r) = t.strip_prefix("- [x] ").or_else(|| t.strip_prefix("- [X] ")) {
            (true, r.trim())
        } else {
            continue;
        };

        let mut title = rest.to_string();
        let mut ref_kind = String::new();
        let mut ref_id = String::new();
        for kind in ["asset", "so", "doc"] {
            let marker = format!("@{}:", kind);
            if let Some(pos) = title.find(&marker) {
                let after = &title[pos + marker.len()..];
                let token = after.split_whitespace().next().unwrap_or("");
                if !token.is_empty() {
                    ref_kind = kind.to_string();
                    ref_id = token.to_string();
                    let full_tag = format!("{}{}", marker, token);
                    title = title.replace(&full_tag, "").trim().to_string();
                    break;
                }
            }
        }
        let (tag, clean_title) = extract_discipline_tag(&title);
        if !clean_title.is_empty() {
            let status = if checked {
                "done".to_string()
            } else if section_status == "done" {
                "todo".to_string()
            } else {
                section_status.to_string()
            };
            tasks.push(RoadmapTask {
                id: next_id,
                milestone: current_milestone.clone(),
                title: clean_title,
                status: status.clone(),
                tag,
                ref_kind,
                ref_id,
                done: status == "done",
            });
            next_id += 1;
        }
    }
    tasks
}

pub fn format_roadmap_markdown(tasks: &[RoadmapTask]) -> String {
    let mut milestone_order: Vec<String> = Vec::new();
    for t in tasks {
        let ms = if t.milestone.trim().is_empty() {
            "M1 核心战斗".to_string()
        } else {
            t.milestone.clone()
        };
        if !milestone_order.contains(&ms) {
            milestone_order.push(ms);
        }
    }

    let status_sections = [
        ("doing", "进行中"),
        ("review", "待联调"),
        ("todo", "待办"),
        ("done", "已完成"),
    ];

    let mut out = String::from("# 项目开发工作流 (ROADMAP)\n\n> 标准 Markdown 分区结构，由 Unity Forge 工作台双向同步。\n\n");
    for ms in milestone_order {
        out.push_str(&format!("## {}\n\n", ms));
        for (status_key, heading_label) in status_sections {
            let group: Vec<&RoadmapTask> = tasks
                .iter()
                .filter(|x| {
                    let xm = if x.milestone.trim().is_empty() {
                        "M1 核心战斗"
                    } else {
                        x.milestone.as_str()
                    };
                    let xs = if x.done || x.status == "done" {
                        "done"
                    } else if matches!(x.status.as_str(), "doing" | "review" | "todo") {
                        x.status.as_str()
                    } else {
                        "todo"
                    };
                    xm == ms && xs == status_key
                })
                .collect();
            if group.is_empty() {
                continue;
            }
            out.push_str(&format!("### {}\n", heading_label));
            for t in group {
                let is_done = status_key == "done";
                let box_mark = if is_done { "[x]" } else { "[ ]" };
                let mut line = format!("- {} {}", box_mark, t.title.trim());
                if !t.tag.trim().is_empty() {
                    line.push_str(&format!(" #{}", t.tag.trim().trim_start_matches('#')));
                }
                if !t.ref_id.is_empty() && !t.ref_kind.is_empty() {
                    line.push_str(&format!(" @{}:{}", t.ref_kind, t.ref_id));
                }
                out.push_str(&line);
                out.push('\n');
            }
            out.push('\n');
        }
    }
    out
}

pub fn save_roadmap_to_disk(root: &Path, tasks: &mut [RoadmapTask]) -> Result<String, String> {
    for t in tasks.iter_mut() {
        if t.done || t.status == "done" {
            t.done = true;
            t.status = "done".to_string();
        } else if !matches!(t.status.as_str(), "todo" | "doing" | "review") {
            t.status = "todo".to_string();
        }
    }
    let dir = root.join(".devhub");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let md = format_roadmap_markdown(tasks);
    fs::write(dir.join("ROADMAP.md"), &md).map_err(|e| e.to_string())?;
    Ok(md)
}

pub fn read_roadmap(root: &Path) -> Vec<RoadmapTask> {
    let md_file = root.join(".devhub").join("ROADMAP.md");
    if let Ok(md_text) = fs::read_to_string(&md_file) {
        return parse_roadmap_markdown(&md_text);
    }
    // 自动兼容迁移旧版 roadmap.json -> ROADMAP.md
    let json_file = root.join(".devhub").join("roadmap.json");
    if let Ok(text) = fs::read_to_string(&json_file) {
        if let Ok(mut tasks) = serde_json::from_str::<Vec<RoadmapTask>>(&text) {
            for t in &mut tasks {
                if t.done {
                    t.status = "done".to_string();
                } else if t.status.is_empty() {
                    t.status = "todo".to_string();
                }
            }
            let _ = fs::create_dir_all(root.join(".devhub"));
            let _ = fs::write(&md_file, format_roadmap_markdown(&tasks));
            return tasks;
        }
    }
    Vec::new()
}

pub fn scan_project_with_progress<F>(root_path: &str, on_progress: F) -> Result<UnityProjectData, String>
where
    F: Fn(&str, &str, u8),
{
    let root = PathBuf::from(root_path);
    if !root.exists() || !root.join("Assets").exists() {
        return Err("所选目录不是有效的 Unity 工程（未找到 Assets 文件夹）".to_string());
    }

    on_progress("正在读取工程配置", "解析 ProjectVersion 与项目目录结构...", 10);
    let name = root.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "UnityProject".to_string());
    let unity_version = read_unity_version(&root);
    let serialization_mode = read_serialization_mode(&root);

    let mut all_files = Vec::new();
    walk_files(&root.join("Assets"), &mut all_files);
    on_progress("正在索引 .meta 与脚本", &format!("发现 {} 个磁盘条目...", all_files.len()), 30);

    let mut guid_to_idx: HashMap<String, usize> = HashMap::new();
    let mut raw_assets: Vec<(UnityAsset, PathBuf)> = Vec::new();
    let mut meta_audits = Vec::new();
    let mut cs_candidates: Vec<CsClassCandidate> = Vec::new();
    let mut file_enums_by_cs: HashMap<String, HashMap<String, Vec<SoEnumOption>>> = HashMap::new();
    let mut global_enums: HashMap<String, Vec<SoEnumOption>> = HashMap::new();
    let mut so_schemas_by_guid: HashMap<String, SoSchema> = HashMap::new();
    let cutoff_secs = now_unix_secs().saturating_sub(180 * 86_400);
    let mut recent_file_events: Vec<RecentFileEvent> = Vec::new();

    for path in &all_files {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "meta" {
            continue;
        }
        let rel_path = normalize_rel(&root, path);
        let file_name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let meta_info = fs::metadata(path).ok();
        let size_bytes = meta_info.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime_secs = meta_info
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let asset_type = classify_asset(&ext).to_string();
        if mtime_secs >= cutoff_secs && asset_type != "Other" {
            recent_file_events.push(RecentFileEvent {
                rel_path: rel_path.clone(),
                mtime_secs,
                kind: asset_type.clone(),
            });
        }
        let meta_path = PathBuf::from(format!("{}.meta", path.to_string_lossy()));
        let guid = extract_meta_guid(&meta_path).unwrap_or_else(|| format!("noguid-{}", raw_assets.len()));

        if matches!(ext.as_str(), "png" | "jpg" | "tga" | "wav" | "ogg" | "mp3") {
            if let Ok(meta_text) = fs::read_to_string(&meta_path) {
                if matches!(ext.as_str(), "png" | "jpg" | "tga") && meta_text.contains("textureCompression: 0") {
                    meta_audits.push(MetaAuditItem {
                        rel_path: rel_path.clone(),
                        level: "warn".to_string(),
                        message: "贴图未开启压缩 (textureCompression: 0)".to_string(),
                    });
                }
                if matches!(ext.as_str(), "wav" | "ogg" | "mp3") && size_bytes > 2 * 1024 * 1024 && !meta_text.contains("loadType: 2") {
                    meta_audits.push(MetaAuditItem {
                        rel_path: rel_path.clone(),
                        level: "warn".to_string(),
                        message: "超过 2MB 的音频建议设为 Streaming (loadType: 2)".to_string(),
                    });
                }
            }
        }

        if ext == "cs" && size_bytes < 512 * 1024 {
            if let Ok(cs_text) = fs::read_to_string(path) {
                let enums = collect_cs_enums(&cs_text);
                if !enums.is_empty() {
                    for (k, v) in &enums {
                        global_enums.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                    file_enums_by_cs.insert(rel_path.clone(), enums);
                }
                cs_candidates.extend(collect_cs_class_candidates(&cs_text, &rel_path, &guid));
            }
        }

        let idx = raw_assets.len();
        guid_to_idx.insert(guid.clone(), idx);
        raw_assets.push((
            UnityAsset {
                id: file_name.clone(),
                guid,
                name: file_name,
                rel_path,
                asset_type,
                size_bytes,
                status: "ok".to_string(),
                issue: None,
                deps: Vec::new(),
                refs: Vec::new(),
                yaml_preview: String::new(),
            },
            path.clone(),
        ));
    }

    on_progress("正在分析依赖与 ScriptableObject", &format!("解析 {} 项资产引用关系...", raw_assets.len()), 65);

    // 多轮解析直接与间接继承 ScriptableObject 的子类，并继承父类字段与枚举选项
    let resolve_enum_field = |cs_path: &str, f: &mut SoFieldDef| {
        if f.field_type == "ref" && !f.raw_type.is_empty() {
            let found = file_enums_by_cs
                .get(cs_path)
                .and_then(|m| m.get(&f.raw_type))
                .or_else(|| global_enums.get(&f.raw_type));
            if let Some(opts) = found {
                if !opts.is_empty() {
                    f.field_type = "enum".to_string();
                    f.enum_options = opts.clone();
                }
            }
        }
    };

    let mut known_so_fields: HashMap<String, Vec<SoFieldDef>> = HashMap::new();
    known_so_fields.insert("ScriptableObject".to_string(), Vec::new());
    for _ in 0..6 {
        let mut progressed = false;
        for cand in &cs_candidates {
            if known_so_fields.contains_key(&cand.class_name) {
                continue;
            }
            if let Some(parent_fields) = known_so_fields.get(&cand.base_name).cloned() {
                let mut merged = vec![SoFieldDef {
                    key: "m_Name".to_string(),
                    label: "资产名".to_string(),
                    field_type: "readonly".to_string(),
                    raw_type: "string".to_string(),
                    header: None,
                    tooltip: None,
                    range_min: None,
                    range_max: None,
                    enum_options: Vec::new(),
                }];
                let mut seen = HashSet::from(["m_Name".to_string()]);
                for mut pf in parent_fields {
                    if seen.insert(pf.key.clone()) {
                        resolve_enum_field(&cand.cs_path, &mut pf);
                        merged.push(pf);
                    }
                }
                for cf in &cand.own_fields {
                    if seen.insert(cf.key.clone()) {
                        let mut enriched = cf.clone();
                        resolve_enum_field(&cand.cs_path, &mut enriched);
                        merged.push(enriched);
                    }
                }
                let raw_only: Vec<SoFieldDef> = merged.iter().skip(1).cloned().collect();
                known_so_fields.insert(cand.class_name.clone(), raw_only);
                so_schemas_by_guid.insert(
                    cand.script_guid.clone(),
                    SoSchema {
                        name: cand.class_name.clone(),
                        cs_path: cand.cs_path.clone(),
                        script_guid: cand.script_guid.clone(),
                        is_editor: cand.is_editor,
                        is_abstract: cand.is_abstract,
                        is_third_party: cand.is_third_party,
                        fields: merged,
                        instances: Vec::new(),
                    },
                );
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }

    let max_yaml_bytes: u64 = 4 * 1024 * 1024;
    let mut ref_edges: Vec<(usize, usize)> = Vec::new();
    for idx in 0..raw_assets.len() {
        let path = raw_assets[idx].1.clone();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if !matches!(ext.as_str(), "prefab" | "unity" | "mat" | "asset" | "controller") {
            continue;
        }
        let Some(text) = read_text_if_yaml(&path, max_yaml_bytes) else {
            continue;
        };
        raw_assets[idx].0.yaml_preview = text.lines().take(24).collect::<Vec<_>>().join("\n");

        if ext == "prefab" && text.contains("m_RaycastTarget: 1") {
            meta_audits.push(MetaAuditItem {
                rel_path: raw_assets[idx].0.rel_path.clone(),
                level: "info".to_string(),
                message: "Prefab 包含 m_RaycastTarget: 1（若非按钮可关闭以优化 UI）".to_string(),
            });
        }

        if ext == "asset" {
            let (s_guid, values) = parse_asset_yaml_fields(&text);
            if let Some(sg) = s_guid {
                if let Some(schema) = so_schemas_by_guid.get_mut(&sg) {
                    let inst_id = values
                        .get("m_Name")
                        .cloned()
                        .unwrap_or_else(|| raw_assets[idx].0.name.trim_end_matches(".asset").to_string());
                    let mut resolved_refs = HashMap::new();
                    for (fk, fv) in &values {
                        if fv.contains("{fileID:") {
                            let mut resolved_lines = Vec::new();
                            for line in fv.lines() {
                                if let Some(gpos) = line.find("guid:") {
                                    let g: String = line[gpos + 5..].trim_start().chars().take_while(|c| c.is_ascii_hexdigit()).collect();
                                    if let Some(&tidx) = guid_to_idx.get(&g) {
                                        resolved_lines.push(raw_assets[tidx].0.rel_path.clone());
                                    } else if g.starts_with("0000000000000000") {
                                        resolved_lines.push("Unity 内置资源".to_string());
                                    } else if g.len() == 32 {
                                        resolved_lines.push(format!("包内/外部资源 ({})", &g[..8]));
                                    }
                                } else if line.contains("fileID: 0") {
                                    resolved_lines.push("未赋值 (None)".to_string());
                                }
                            }
                            if !resolved_lines.is_empty() {
                                resolved_refs.insert(fk.clone(), resolved_lines.join("\n"));
                            }
                        }
                    }
                    schema.instances.push(SoInstance {
                        id: inst_id,
                        guid: raw_assets[idx].0.guid.clone(),
                        rel_path: raw_assets[idx].0.rel_path.clone(),
                        values,
                        resolved_refs,
                    });
                }
            }
        }

        let mut dep_names = HashSet::new();
        for (g, is_script) in extract_guids_in_text(&text) {
            if let Some(&target_idx) = guid_to_idx.get(&g) {
                if target_idx != idx {
                    dep_names.insert(raw_assets[target_idx].0.rel_path.clone());
                    ref_edges.push((idx, target_idx));
                }
            } else if is_script && !g.starts_with("0000000000000000") && raw_assets[idx].0.status == "ok" && ext == "prefab" {
                raw_assets[idx].0.status = "warn".to_string();
                raw_assets[idx].0.issue = Some(format!("引用外部或缺失脚本 GUID: {}", &g[..8]));
            }
        }
        raw_assets[idx].0.deps = dep_names.into_iter().collect();
    }

    on_progress("正在汇总工程数据", "整理反向引用、场景、文档与 Git 状态...", 90);
    for (src, dst) in ref_edges {
        let src_path = raw_assets[src].0.rel_path.clone();
        if !raw_assets[dst].0.refs.contains(&src_path) {
            raw_assets[dst].0.refs.push(src_path);
        }
    }

    let build_scene_map = read_build_scene_entries(&root);
    let mut scenes: Vec<UnitySceneSummary> = Vec::new();
    for (asset, path) in &raw_assets {
        if asset.asset_type != "Scene" {
            continue;
        }
        let (go_count, pi_count, placed_prefabs, script_refs, scene_deps, has_fog, environment) =
            parse_unity_scene_streaming(path, &guid_to_idx, &raw_assets);
        let build_info = build_scene_map.get(&asset.rel_path);
        let in_build = build_info.is_some();
        let build_enabled = build_info.map(|(e, _)| *e).unwrap_or(false);
        let build_index = build_info.and_then(|(e, i)| if *e && *i >= 0 { Some(*i) } else { None });
        let final_deps = if scene_deps.is_empty() { asset.deps.clone() } else { scene_deps };

        scenes.push(UnitySceneSummary {
            rel_path: asset.rel_path.clone(),
            name: asset.name.trim_end_matches(".unity").to_string(),
            guid: asset.guid.clone(),
            size_bytes: asset.size_bytes,
            in_build,
            build_enabled,
            build_index,
            game_object_count: go_count,
            prefab_instance_count: pi_count,
            placed_prefabs,
            script_refs,
            deps: final_deps,
            has_fog,
            environment,
        });
    }
    scenes.sort_by(|a, b| {
        match (a.build_index, b.build_index) {
            (Some(ai), Some(bi)) => ai.cmp(&bi),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.rel_path.cmp(&b.rel_path),
        }
    });

    let mut assets: Vec<UnityAsset> = raw_assets.into_iter().map(|(a, _)| a).collect();
    for a in &mut assets {
        if a.refs.is_empty()
            && matches!(a.asset_type.as_str(), "Texture" | "Audio" | "Material" | "Prefab")
            && !a.rel_path.contains("/Resources/")
            && a.status == "ok"
        {
            a.status = "orphan".to_string();
            a.issue = Some("本地 Assets 内无直接引用（孤儿或动态加载资源）".to_string());
        }
    }

    let mut so_schemas: Vec<SoSchema> = so_schemas_by_guid
        .into_values()
        .filter(|s| !(s.is_abstract && s.instances.is_empty()))
        .collect();
    so_schemas.sort_by(|a, b| {
        (a.is_editor, a.is_third_party, a.instances.is_empty(), a.name.to_lowercase())
            .cmp(&(b.is_editor, b.is_third_party, b.instances.is_empty(), b.name.to_lowercase()))
    });

    let unity_running = root.join("Temp").join("UnityLockfile").exists();
    let docs = read_docs(&root);
    for d in &docs {
        let full_doc = root.join(&d.rel_path);
        if let Ok(m) = fs::metadata(&full_doc) {
            if let Some(secs) = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|du| du.as_secs()) {
                if secs >= cutoff_secs {
                    recent_file_events.push(RecentFileEvent {
                        rel_path: d.rel_path.clone(),
                        mtime_secs: secs,
                        kind: if d.rel_path.ends_with("ROADMAP.md") { "Plan".to_string() } else { "Doc".to_string() },
                    });
                }
            }
        }
    }
    recent_file_events.sort_by(|a, b| b.mtime_secs.cmp(&a.mtime_secs));
    recent_file_events.truncate(2000);

    let roadmap = read_roadmap(&root);
    let settings = read_project_settings(&root);
    let git_changes = read_git_changes(&root);
    let git_commits_daily = read_git_daily_commits(&root);

    on_progress("扫描完成", "即将进入工作台", 100);
    Ok(UnityProjectData {
        name,
        root_path: root.to_string_lossy().to_string(),
        unity_version,
        serialization_mode,
        unity_running,
        assets,
        scenes,
        so_schemas,
        docs,
        roadmap,
        settings,
        git_changes,
        meta_audits,
        git_commits_daily,
        recent_file_events,
    })
}

static GUID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn generate_guid() -> String {
    let seq = GUID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(123456789);
    let mut x = (nanos as u64) ^ seq.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    let mut y = ((nanos >> 64) as u64) ^ seq.wrapping_add(0x517c_c1b7_2722_0a95);
    y ^= y >> 31;
    y = y.wrapping_mul(0x94d0_49bb_1331_11eb);
    y ^= y >> 31;
    format!("{:016x}{:016x}", x ^ seq, y ^ (seq << 17))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roadmap_markdown_roundtrip_and_sections() {
        let tasks = vec![
            RoadmapTask {
                id: 1,
                milestone: "M1 核心战斗".to_string(),
                title: "修复 #12 主角翻滚无敌帧".to_string(),
                status: "doing".to_string(),
                tag: "程序".to_string(),
                ref_kind: "so".to_string(),
                ref_id: "PlayerConfig".to_string(),
                done: false,
            },
            RoadmapTask {
                id: 2,
                milestone: "M1 核心战斗".to_string(),
                title: "验收 Boss 房门碰撞".to_string(),
                status: "review".to_string(),
                tag: "场景".to_string(),
                ref_kind: "asset".to_string(),
                ref_id: "Assets/Scenes/Boss.unity".to_string(),
                done: false,
            },
            RoadmapTask {
                id: 3,
                milestone: "M1 核心战斗".to_string(),
                title: "搭建基础框架".to_string(),
                status: "done".to_string(),
                tag: "".to_string(),
                ref_kind: "".to_string(),
                ref_id: "".to_string(),
                done: true,
            },
        ];

        let md = format_roadmap_markdown(&tasks);
        assert!(md.contains("## M1 核心战斗"));
        assert!(md.contains("### 进行中"));
        assert!(md.contains("### 待联调"));
        assert!(md.contains("### 已完成"));

        let parsed = parse_roadmap_markdown(&md);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].status, "doing");
        assert_eq!(parsed[0].tag, "程序");
        assert_eq!(parsed[0].title, "修复 #12 主角翻滚无敌帧");
        assert_eq!(parsed[0].ref_kind, "so");
        assert_eq!(parsed[0].ref_id, "PlayerConfig");
        assert_eq!(parsed[1].status, "review");
        assert_eq!(parsed[1].tag, "场景");
        assert_eq!(parsed[2].status, "done");
        assert!(parsed[2].done);
    }

    #[test]
    fn checked_box_overrides_active_heading() {
        let md = "## M2 关卡\n\n### 进行中\n- [x] 手动勾选完成的项 #场景\n";
        let parsed = parse_roadmap_markdown(md);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].status, "done");
        assert!(parsed[0].done);
        assert_eq!(parsed[0].tag, "场景");
    }

    #[test]
    fn so_cs_parser_ignores_comments_where_clauses_and_tracks_editor_or_abstract() {
        let fake_comment = r#"
        // public class NotAnSO : ScriptableObject
        public static class UtilityHelper {
            public static void Create<T>() where T : ScriptableObject {}
        }
        "#;
        assert!(collect_cs_class_candidates(fake_comment, "Assets/Scripts/Utility.cs", "g1").is_empty());

        let abs_so = r#"
        public abstract class vImpactEffectBase : ScriptableObject {
            public float power = 1.0f;
        }
        "#;
        let abs_res = collect_cs_class_candidates(abs_so, "Assets/Scripts/vImpactEffectBase.cs", "g2");
        assert_eq!(abs_res.len(), 1);
        assert!(abs_res[0].is_abstract);
        assert!(!abs_res[0].is_editor);

        let editor_so = r#"
        #if UNITY_EDITOR
        [CustomEditor(typeof(HelperCfg))]
        public class HelperEditor : Editor {}
        public class HelperCfg : ScriptableObject {
            [HideInInspector]
            public List<int> hiddenList = new List<int>();
            public string packName = "Synty";
        }
        #endif
        "#;
        let ed_res = collect_cs_class_candidates(editor_so, "Assets/Synty/Editor/HelperCfg.cs", "g3");
        assert_eq!(ed_res.len(), 2);
        assert_eq!(ed_res[1].class_name, "HelperCfg");
        assert!(ed_res[1].is_editor);
        assert_eq!(ed_res[1].own_fields.len(), 1);
        assert_eq!(ed_res[1].own_fields[0].key, "packName");
    }

    #[test]
    fn parses_cs_enums_headers_tooltips_ranges_and_third_party_classification() {
        let cs = r#"
        namespace Project.Data {
            public enum WeaponType {
                Pistol, // 手枪
                Rifle,  // 突击步枪
                Sniper = 3 // 狙击枪
            }
            public class WeaponDataSO : ScriptableObject {
                [Header("战斗数值")]
                [Tooltip("基础单发伤害")]
                [Range(1f, 200f)]
                public float baseDamage = 30f;
                public WeaponType weaponType = WeaponType.Rifle;
                public Vector3 recoilOffset;
            }
        }
        "#;
        let enums = collect_cs_enums(cs);
        let wt = enums.get("WeaponType").expect("WeaponType enum");
        assert_eq!(wt.len(), 3);
        assert_eq!(wt[1].value, 1);
        assert_eq!(wt[2].value, 3);
        assert!(wt[2].label.contains("狙击枪"));

        let classes = collect_cs_class_candidates(cs, "Assets/_Project/Scripts/Data/WeaponDataSO.cs", "g_w");
        assert_eq!(classes.len(), 1);
        assert!(!classes[0].is_third_party);
        assert_eq!(classes[0].own_fields[0].header.as_deref(), Some("战斗数值"));
        assert_eq!(classes[0].own_fields[0].tooltip.as_deref(), Some("基础单发伤害"));
        assert_eq!(classes[0].own_fields[0].range_min, Some(1.0));
        assert_eq!(classes[0].own_fields[0].range_max, Some(200.0));
        assert_eq!(classes[0].own_fields[1].raw_type, "WeaponType");
        assert_eq!(classes[0].own_fields[2].field_type, "text");

        assert!(is_third_party_cs_path("Assets/TutorialInfo/Readme.cs"));
        assert!(is_third_party_cs_path("Assets/Invector-3rdPersonController/Shooter/Scripts/Shooter/vAmmoListData.cs"));
        assert!(!is_third_party_cs_path("Assets/_Project/Scripts/Data/WeaponDataSO.cs"));
    }

    #[test]
    fn yaml_unicode_unescape_scalar_patch_and_unique_guids() {
        assert_eq!(unescape_unity_yaml_string(r#""\u654C\u4EBA-AK47""#), "敌人-AK47");
        let src = "%YAML 1.1\nMonoBehaviour:\n  m_Name: Rifle\n  baseDamage: 30\n  weaponDisplayName: M4A1\n  items:\n  - id: 1\n";
        let mut updates = HashMap::new();
        updates.insert("baseDamage".to_string(), "45".to_string());
        updates.insert("weaponDisplayName".to_string(), "M4: 战术版".to_string());
        let patched = apply_yaml_scalar_updates(src, &updates);
        assert!(patched.contains("  baseDamage: 45"));
        assert!(patched.contains("  weaponDisplayName: \"M4: 战术版\""));
        assert!(patched.contains("  - id: 1"));

        let mut guids = HashSet::new();
        for _ in 0..50 {
            let g = generate_guid();
            assert_eq!(g.len(), 32);
            assert!(guids.insert(g));
        }
    }

    #[test]
    fn parses_scene_environment_lighting_audio_and_skybox() {
        let dir = std::env::temp_dir().join(format!("unity_forge_scene_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let scene_path = dir.join("SampleScene.unity");
        let scene_yaml = r#"%YAML 1.1
%TAG !u! tag:unity3d.com,2011:
--- !u!104 &2
RenderSettings:
  m_Fog: 1
  m_FogColor: {r: 0.5, g: 0.6, b: 0.7, a: 1}
  m_FogDensity: 0.025
  m_AmbientSkyColor: {r: 0.2, g: 0.3, b: 0.4, a: 1}
  m_SkyboxMaterial: {fileID: 2100000, guid: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, type: 2}
--- !u!1 &10
GameObject:
  m_Name: Main Camera
--- !u!20 &11
Camera:
  m_Enabled: 1
--- !u!81 &12
AudioListener:
  m_Enabled: 1
--- !u!81 &13
AudioListener:
  m_Enabled: 0
--- !u!108 &14
Light:
  m_Type: 1
  m_Color: {r: 1, g: 0.9, b: 0.8, a: 1}
  m_Intensity: 1.5
--- !u!223 &15
Canvas:
  m_RenderMode: 0
--- !u!65 &16
BoxCollider:
  m_IsTrigger: 1
"#;
        fs::write(&scene_path, scene_yaml).expect("write test scene");

        let sky_asset = UnityAsset {
            id: "sky1".to_string(),
            name: "DaySky.mat".to_string(),
            rel_path: "Assets/_Project/Materials/DaySky.mat".to_string(),
            guid: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
            asset_type: "Material".to_string(),
            size_bytes: 512,
            refs: Vec::new(),
            deps: Vec::new(),
            status: "ok".to_string(),
            issue: None,
            yaml_preview: String::new(),
        };
        let raw_assets = vec![(sky_asset, dir.join("DaySky.mat"))];
        let mut guid_to_idx = HashMap::new();
        guid_to_idx.insert("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(), 0usize);

        let (go_count, _pi, _prefabs, _scripts, deps, has_fog, env) =
            parse_unity_scene_streaming(&scene_path, &guid_to_idx, &raw_assets);

        let _ = fs::remove_dir_all(&dir);

        assert_eq!(go_count, 1);
        assert!(has_fog);
        assert_eq!(env.camera_count, 1);
        assert_eq!(env.audio_listener_count, 1);
        assert_eq!(env.light_count, 1);
        assert_eq!(env.directional_light_count, 1);
        assert_eq!(env.directional_light_color_hex.as_deref(), Some("#FFE6CC"));
        assert_eq!(env.directional_light_intensity, Some(1.5));
        assert_eq!(env.canvas_count, 1);
        assert_eq!(env.collider_count, 1);
        assert_eq!(env.fog_color_hex.as_deref(), Some("#8099B3"));
        assert_eq!(env.fog_density, Some(0.025));
        assert_eq!(env.ambient_color_hex.as_deref(), Some("#334D66"));
        assert_eq!(env.skybox_material_path.as_deref(), Some("Assets/_Project/Materials/DaySky.mat"));
        assert!(deps.contains(&"Assets/_Project/Materials/DaySky.mat".to_string()));
    }
}
