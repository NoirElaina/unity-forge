mod agent_bridge;
mod asmdef_analyzer;
mod unity_cli;
mod unity_scanner;
mod yaml_semantic;

use agent_bridge::{
    install_agent_configs_to_project, start_agent_bridge_server, AgentBridgeInfo, AgentBridgeState,
};
use asmdef_analyzer::{analyze_asmdef_in_project, AsmdefAnalysisResult};
use unity_cli::{
    close_unity_project_cli, detect_unity_cli_env, execute_unity_live_command,
    list_unity_live_commands, open_unity_project_cli, pipeline_install_or_upgrade_cli,
    recompile_unity_cli, run_unity_tests_cli, UnityCliEnvReport, UnityCliExecResult,
    UnityCmdParamArg, UnityLiveCommandCatalog,
};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use unity_scanner::{
    apply_yaml_scalar_updates, build_guid_map_from_disk, delete_recent_record, extract_meta_guid,
    generate_guid, load_recent_records, parse_roadmap_markdown, parse_unity_color_brace,
    read_roadmap, rgba_to_hex, save_recent_record, save_roadmap_to_disk,
    scan_project_with_progress, RecentProjectRecord, RoadmapTask, ScanProgressPayload,
    UnityProjectData,
};
use yaml_semantic::{
    apply_gitattributes_smart_merge, check_smart_merge_status, diff_semantic_yaml,
    inspect_unity_yaml_semantic, SemanticDiffResult, SemanticInspectResult, SmartMergeStatus,
};

#[derive(Default)]
struct WorkbenchState {
    guid_maps: Mutex<HashMap<String, HashMap<String, String>>>,
}

fn cache_project_guids(state: &State<'_, WorkbenchState>, data: &UnityProjectData) {
    let mut map = HashMap::with_capacity(data.assets.len());
    for a in &data.assets {
        if !a.guid.starts_with("noguid-") {
            map.insert(a.guid.clone(), a.rel_path.clone());
        }
    }
    if let Ok(mut guard) = state.guid_maps.lock() {
        guard.insert(data.root_path.clone(), map);
    }
}

fn resolve_project_guid_map(state: &State<'_, WorkbenchState>, root_path: &str) -> HashMap<String, String> {
    if let Ok(guard) = state.guid_maps.lock() {
        if let Some(found) = guard.get(root_path) {
            return found.clone();
        }
    }
    let fresh = build_guid_map_from_disk(&PathBuf::from(root_path));
    if let Ok(mut guard) = state.guid_maps.lock() {
        guard.insert(root_path.to_string(), fresh.clone());
    }
    fresh
}

#[tauri::command]
async fn scan_unity_project(
    app: AppHandle,
    state: State<'_, WorkbenchState>,
    bridge: State<'_, AgentBridgeState>,
    root_path: String,
) -> Result<UnityProjectData, String> {
    let app_handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        scan_project_with_progress(&root_path, |stage, detail, percent| {
            let _ = app_handle.emit(
                "scan-progress",
                ScanProgressPayload {
                    stage: stage.to_string(),
                    detail: detail.to_string(),
                    percent,
                },
            );
        })
    })
    .await
    .map_err(|e| e.to_string())??;

    cache_project_guids(&state, &result);
    bridge.inner.set_active_project(&result.root_path);
    if let Ok(app_data) = app.path().app_data_dir() {
        save_recent_record(&app_data, &result);
    }
    Ok(result)
}

#[tauri::command]
fn get_recent_projects(app: AppHandle) -> Vec<RecentProjectRecord> {
    match app.path().app_data_dir() {
        Ok(dir) => load_recent_records(&dir),
        Err(_) => Vec::new(),
    }
}

#[tauri::command]
fn remove_recent_project(app: AppHandle, root_path: String) -> Vec<RecentProjectRecord> {
    match app.path().app_data_dir() {
        Ok(dir) => delete_recent_record(&dir, &root_path),
        Err(_) => Vec::new(),
    }
}

#[tauri::command]
fn save_roadmap_tasks(root_path: String, mut tasks: Vec<RoadmapTask>) -> Result<String, String> {
    save_roadmap_to_disk(&PathBuf::from(&root_path), &mut tasks)
}

#[tauri::command]
fn get_agent_bridge_info(bridge: State<'_, AgentBridgeState>) -> AgentBridgeInfo {
    bridge.inner.snapshot()
}

#[tauri::command]
fn install_project_agent_configs(
    bridge: State<'_, AgentBridgeState>,
    root_path: String,
    mode: String,
) -> Result<String, String> {
    let port = bridge.inner.snapshot().port;
    if port == 0 {
        return Err("本地 Agent Bridge 服务仍在初始化端口，请稍候重试".to_string());
    }
    install_agent_configs_to_project(&root_path, &mode, port)
}

#[tauri::command]
fn get_roadmap_tasks(root_path: String) -> Vec<RoadmapTask> {
    read_roadmap(&PathBuf::from(&root_path))
}

fn resolve_safe_doc_path(root_path: &str, rel_path: &str) -> Result<PathBuf, String> {
    let clean = rel_path.trim().replace('\\', "/");
    if clean.contains("..") || clean.starts_with('/') {
        return Err("非法的文档路径".to_string());
    }
    let allowed = clean.eq_ignore_ascii_case("README.md")
        || clean.eq_ignore_ascii_case(".devhub/ROADMAP.md")
        || clean.starts_with(".devhub/docs/")
        || clean.starts_with("Docs/");
    if !allowed || !clean.to_lowercase().ends_with(".md") {
        return Err("仅允许编辑根目录 README.md、.devhub/ROADMAP.md 或 .devhub/docs / Docs 下的 .md 文档".to_string());
    }
    Ok(PathBuf::from(root_path).join(clean))
}

#[tauri::command]
fn save_doc_file(root_path: String, rel_path: String, content: String) -> Result<Option<Vec<RoadmapTask>>, String> {
    let target = resolve_safe_doc_path(&root_path, &rel_path)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(target, &content).map_err(|e| e.to_string())?;
    if rel_path.replace('\\', "/").eq_ignore_ascii_case(".devhub/ROADMAP.md") {
        return Ok(Some(parse_roadmap_markdown(&content)));
    }
    Ok(None)
}

#[tauri::command]
fn delete_doc_file(root_path: String, rel_path: String) -> Result<(), String> {
    let target = resolve_safe_doc_path(&root_path, &rel_path)?;
    if target.exists() {
        fs::remove_file(target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct BatchSoPatch {
    rel_path: String,
    updates: HashMap<String, String>,
}

#[derive(serde::Deserialize)]
struct BatchCreateSoItem {
    name: String,
    updates: HashMap<String, String>,
}

fn resolve_safe_asset_path(root: &std::path::Path, rel_path: &str) -> Result<PathBuf, String> {
    let clean = rel_path.trim().replace('\\', "/");
    if clean.is_empty() || clean.contains("..") || clean.starts_with('/') {
        return Err("非法的资产相对路径".to_string());
    }
    Ok(root.join(clean))
}

fn patch_single_so_with_backup(
    root: &std::path::Path,
    rel_path: &str,
    updates: &HashMap<String, String>,
    backup_dir: &std::path::Path,
) -> Result<(), String> {
    if updates.is_empty() {
        return Ok(());
    }
    let target = resolve_safe_asset_path(root, rel_path)?;
    if !target.exists() {
        return Err(format!("目标 .asset 文件不存在: {}", rel_path));
    }
    let original = fs::read_to_string(&target).map_err(|e| e.to_string())?;
    fs::create_dir_all(backup_dir).map_err(|e| e.to_string())?;
    let bak_name = format!(
        "{}.{}.bak",
        target.file_name().unwrap_or_default().to_string_lossy(),
        &generate_guid()[..8]
    );
    fs::write(backup_dir.join(bak_name), &original).map_err(|e| e.to_string())?;
    let patched = apply_yaml_scalar_updates(&original, updates);
    fs::write(&target, patched).map_err(|e| e.to_string())
}

fn create_so_from_template(
    root: &std::path::Path,
    template_rel_path: &str,
    new_name: &str,
    updates: &HashMap<String, String>,
) -> Result<String, String> {
    let src = resolve_safe_asset_path(root, template_rel_path)?;
    let parent = src.parent().ok_or_else(|| "无效模板路径".to_string())?;
    let clean_name = new_name.trim().trim_end_matches(".asset");
    if clean_name.is_empty() || clean_name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || clean_name.contains("..") {
        return Err(format!("非法的资产文件名: {}", new_name));
    }
    let dest = parent.join(format!("{}.asset", clean_name));
    if dest.exists() {
        return Err(format!("目标名称已存在: {}", clean_name));
    }
    let content = fs::read_to_string(&src).map_err(|e| e.to_string())?;
    let mut merged_updates = updates.clone();
    merged_updates.insert("m_Name".to_string(), clean_name.to_string());
    let updated = apply_yaml_scalar_updates(&content, &merged_updates);
    fs::write(&dest, updated).map_err(|e| e.to_string())?;

    let new_guid = generate_guid();
    let meta = format!(
        "fileFormatVersion: 2\nguid: {}\nNativeFormatImporter:\n  externalObjects: {{}}\n  mainObjectFileID: 11400000\n",
        new_guid
    );
    fs::write(format!("{}.meta", dest.to_string_lossy()), meta).map_err(|e| e.to_string())?;
    Ok(dest.strip_prefix(root).unwrap_or(&dest).to_string_lossy().replace('\\', "/"))
}

#[tauri::command]
fn check_unity_lockfile(root_path: String) -> bool {
    PathBuf::from(&root_path).join("Temp").join("UnityLockfile").exists()
}

#[tauri::command]
fn patch_so_yaml(root_path: String, rel_path: String, updates: HashMap<String, String>) -> Result<(), String> {
    let root = PathBuf::from(&root_path);
    let backup_dir = root.join(".devhub").join("backups");
    patch_single_so_with_backup(&root, &rel_path, &updates, &backup_dir)
}

#[tauri::command]
fn batch_patch_so_yaml(root_path: String, patches: Vec<BatchSoPatch>) -> Result<usize, String> {
    if patches.is_empty() {
        return Ok(0);
    }
    let root = PathBuf::from(&root_path);
    let backup_dir = root
        .join(".devhub")
        .join("backups")
        .join(format!("batch-{}", &generate_guid()[..8]));
    let mut written = 0usize;
    for item in patches {
        if !item.updates.is_empty() {
            patch_single_so_with_backup(&root, &item.rel_path, &item.updates, &backup_dir)?;
            written += 1;
        }
    }
    Ok(written)
}

#[tauri::command]
fn clone_so_asset(root_path: String, src_rel_path: String, new_name: String) -> Result<String, String> {
    let root = PathBuf::from(&root_path);
    create_so_from_template(&root, &src_rel_path, &new_name, &HashMap::new())
}

#[tauri::command]
fn batch_create_so_assets(
    root_path: String,
    template_rel_path: String,
    items: Vec<BatchCreateSoItem>,
) -> Result<Vec<String>, String> {
    let root = PathBuf::from(&root_path);
    let src = resolve_safe_asset_path(&root, &template_rel_path)?;
    let parent = src.parent().ok_or_else(|| "无效模板路径".to_string())?;
    let mut seen_names = std::collections::HashSet::new();
    for it in &items {
        let clean = it.name.trim().trim_end_matches(".asset");
        if clean.is_empty() || clean.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || clean.contains("..") {
            return Err(format!("存在非法资产名: {}", it.name));
        }
        if !seen_names.insert(clean.to_lowercase()) {
            return Err(format!("导入列表中存在重复资产名: {}", clean));
        }
        if parent.join(format!("{}.asset", clean)).exists() {
            return Err(format!("目标目录下已存在同名资产: {}.asset", clean));
        }
    }

    let mut created = Vec::with_capacity(items.len());
    for it in items {
        created.push(create_so_from_template(&root, &template_rel_path, &it.name, &it.updates)?);
    }
    Ok(created)
}

fn extract_meta_main_file_id(meta_text: &str) -> Option<&str> {
    for line in meta_text.lines() {
        if let Some(rest) = line.trim().strip_prefix("mainObjectFileID:") {
            let id = rest.trim();
            if !id.is_empty() {
                return Some(id);
            }
        }
    }
    None
}

fn extract_prefab_root_gameobject_id(prefab_text: &str) -> Option<String> {
    // Root Transform / RectTransform has m_Father: {fileID: 0} and points to root GameObject
    let mut cur_go: Option<String> = None;
    let mut in_transform = false;
    let mut first_go_id: Option<String> = None;

    for raw in prefab_text.lines() {
        let trimmed = raw.trim();
        if let Some(after) = trimmed.strip_prefix("--- !u!1 &") {
            let gid: String = after.chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
            if first_go_id.is_none() && !gid.is_empty() {
                first_go_id = Some(gid);
            }
        }
        if trimmed == "Transform:" || trimmed == "RectTransform:" {
            in_transform = true;
            cur_go = None;
            continue;
        }
        if !raw.starts_with(' ') && !trimmed.is_empty() {
            in_transform = false;
            cur_go = None;
            continue;
        }
        if in_transform {
            if let Some(rest) = trimmed.strip_prefix("m_GameObject:") {
                if let Some(pos) = rest.find("fileID:") {
                    let id: String = rest[pos + 7..]
                        .trim_start()
                        .chars()
                        .take_while(|c| c.is_ascii_digit() || *c == '-')
                        .collect();
                    if !id.is_empty() && id != "0" {
                        cur_go = Some(id);
                    }
                }
            } else if trimmed.starts_with("m_Father:") && trimmed.contains("fileID: 0") {
                if let Some(go_id) = cur_go.clone() {
                    return Some(go_id);
                }
            }
        }
    }
    first_go_id
}

#[tauri::command]
fn build_unity_asset_ref(
    root_path: String,
    target_rel_path: String,
    field_raw_type: String,
) -> Result<String, String> {
    let root = PathBuf::from(&root_path);
    let target = resolve_safe_asset_path(&root, &target_rel_path)?;
    if !target.exists() {
        return Err(format!("目标资产不存在: {}", target_rel_path));
    }
    let meta_path = PathBuf::from(format!("{}.meta", target.to_string_lossy()));
    let guid = extract_meta_guid(&meta_path).ok_or_else(|| "目标资产缺少有效 .meta GUID".to_string())?;
    let meta_text = fs::read_to_string(&meta_path).unwrap_or_default();
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let (file_id, asset_type) = match ext.as_str() {
        "asset" => (
            extract_meta_main_file_id(&meta_text).unwrap_or("11400000").to_string(),
            2,
        ),
        "mat" => ("2100000".to_string(), 2),
        "wav" | "ogg" | "mp3" | "aiff" => ("8300000".to_string(), 3),
        "png" | "jpg" | "jpeg" | "tga" | "psd" | "webp" => {
            let is_sprite = field_raw_type.eq_ignore_ascii_case("Sprite") || meta_text.contains("textureType: 8");
            ((if is_sprite { "21300000" } else { "2800000" }).to_string(), 3)
        }
        "prefab" => {
            let prefab_text = fs::read_to_string(&target).unwrap_or_default();
            let id = extract_prefab_root_gameobject_id(&prefab_text).unwrap_or_else(|| "100100000".to_string());
            (id, 3)
        }
        _ => (
            extract_meta_main_file_id(&meta_text).unwrap_or("100000").to_string(),
            3,
        ),
    };

    Ok(format!("{{fileID: {}, guid: {}, type: {}}}", file_id, guid, asset_type))
}

fn base64_encode(bytes: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = *chunk.get(1).unwrap_or(&0) as usize;
        let b2 = *chunk.get(2).unwrap_or(&0) as usize;
        out.push(TBL[b0 >> 2] as char);
        out.push(TBL[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        out.push(if chunk.len() > 1 { TBL[((b1 & 0x0f) << 2) | (b2 >> 6)] as char } else { '=' });
        out.push(if chunk.len() > 2 { TBL[b2 & 0x3f] as char } else { '=' });
    }
    out
}

fn read_binary_as_data_url(target: &std::path::Path, mime: &str, max_bytes: u64, limit_label: &str) -> Result<String, String> {
    let meta = fs::metadata(target).map_err(|e| e.to_string())?;
    if meta.len() > max_bytes {
        return Err(limit_label.to_string());
    }
    let bytes = fs::read(target).map_err(|e| e.to_string())?;
    Ok(format!("data:{};base64,{}", mime, base64_encode(&bytes)))
}

fn read_image_file_as_data_url(target: &std::path::Path) -> Result<String, String> {
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        _ => return Err("暂仅支持预览 PNG/JPG/WebP/GIF/SVG 图片".to_string()),
    };
    read_binary_as_data_url(target, mime, 8 * 1024 * 1024, "图片超过 8MB，已跳过直接预览")
}

fn read_safe_model_bytes(
    root: &std::path::Path,
    rel_path: &str,
    max_bytes: u64,
) -> Result<Vec<u8>, String> {
    const HARD_MAX_BYTES: u64 = 45 * 1024 * 1024;
    let target = resolve_safe_asset_path(root, rel_path)?;
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !matches!(ext.as_str(), "fbx" | "obj" | "glb" | "gltf") {
        return Err("暂仅支持预览 FBX/OBJ/GLB/GLTF 3D 模型".to_string());
    }
    let cap = max_bytes.min(HARD_MAX_BYTES);
    let meta = fs::metadata(&target).map_err(|e| e.to_string())?;
    if meta.len() > cap {
        let mb = meta.len() as f64 / (1024.0 * 1024.0);
        let cap_mb = cap as f64 / (1024.0 * 1024.0);
        return Err(format!("模型体积 ({:.1} MB) 超过预览上限 ({:.0} MB)", mb, cap_mb));
    }
    fs::read(&target).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_model_binary(
    root_path: String,
    rel_path: String,
    max_bytes: Option<u64>,
) -> Result<tauri::ipc::Response, String> {
    let root = PathBuf::from(&root_path);
    let cap = max_bytes.unwrap_or(20 * 1024 * 1024);
    let bytes = read_safe_model_bytes(&root, &rel_path, cap)?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn read_asset_thumbnail(root_path: String, rel_path: String) -> Result<String, String> {
    let root = PathBuf::from(&root_path);
    let target = resolve_safe_asset_path(&root, &rel_path)?;
    read_image_file_as_data_url(&target)
}

#[tauri::command]
fn read_asset_audio(root_path: String, rel_path: String) -> Result<String, String> {
    let root = PathBuf::from(&root_path);
    let target = resolve_safe_asset_path(&root, &rel_path)?;
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mime = match ext.as_str() {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        _ => return Err("暂仅支持试听 WAV/MP3/OGG 音频".to_string()),
    };
    read_binary_as_data_url(&target, mime, 10 * 1024 * 1024, "音频超过 10MB，已跳过内嵌试听")
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct MaterialVisualMeta {
    pub color_rgba: Option<String>,
    pub color_hex: Option<String>,
    pub color_prop: Option<String>,
    pub alpha: Option<f32>,
    pub emission_hex: Option<String>,
    pub main_tex_guid: Option<String>,
    pub metallic: Option<f32>,
    pub smoothness: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TextureImportMeta {
    pub texture_type: String,
    pub sprite_pixels_per_unit: f32,
    pub max_texture_size: i32,
    pub texture_compression: String,
    pub filter_mode: String,
    pub mipmap_enabled: bool,
    pub is_readable: bool,
}

impl Default for TextureImportMeta {
    fn default() -> Self {
        Self {
            texture_type: "Default".to_string(),
            sprite_pixels_per_unit: 100.0,
            max_texture_size: 2048,
            texture_compression: "Compressed".to_string(),
            filter_mode: "Bilinear".to_string(),
            mipmap_enabled: true,
            is_readable: false,
        }
    }
}

fn extract_guid_value(line: &str) -> Option<String> {
    let idx = line.find("guid:")?;
    let rest = line[idx + 5..].trim_start();
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    if hex.len() >= 16 { Some(hex) } else { None }
}

fn parse_material_visual_yaml(yaml: &str) -> MaterialVisualMeta {
    let mut meta = MaterialVisualMeta::default();
    let mut section = "";
    let mut active_tex_prop = "";
    let mut base_color: Option<(u8, u8, u8, f32)> = None;
    let mut legacy_color: Option<(u8, u8, u8, f32)> = None;
    let mut base_tex: Option<String> = None;
    let mut main_tex: Option<String> = None;

    for raw in yaml.lines() {
        let line = raw.trim();
        if line.starts_with("m_TexEnvs:") {
            section = "tex";
            active_tex_prop = "";
            continue;
        } else if line.starts_with("m_Floats:") {
            section = "float";
            continue;
        } else if line.starts_with("m_Colors:") {
            section = "color";
            continue;
        } else if line.starts_with("m_Ints:") || line.starts_with("disabledShaderPasses:") {
            section = "";
            continue;
        }

        match section {
            "tex" => {
                if let Some(prop) = line.strip_prefix("- ") {
                    let pname = prop.trim_end_matches(':').trim();
                    active_tex_prop = pname;
                } else if line.starts_with("m_Texture:") && (active_tex_prop == "_BaseMap" || active_tex_prop == "_MainTex") {
                    if let Some(g) = extract_guid_value(line) {
                        if active_tex_prop == "_BaseMap" {
                            base_tex = Some(g);
                        } else {
                            main_tex = Some(g);
                        }
                    }
                }
            }
            "color" => {
                if let Some(rest) = line.strip_prefix("- _BaseColor:") {
                    base_color = parse_unity_color_brace(rest);
                } else if let Some(rest) = line.strip_prefix("- _Color:") {
                    legacy_color = parse_unity_color_brace(rest);
                } else if let Some(rest) = line.strip_prefix("- _EmissionColor:") {
                    if let Some((r, g, b, _)) = parse_unity_color_brace(rest) {
                        if r > 8 || g > 8 || b > 8 {
                            meta.emission_hex = Some(rgba_to_hex(r, g, b));
                        }
                    }
                }
            }
            "float" => {
                if let Some(v) = line.strip_prefix("- _Metallic:").and_then(|s| s.trim().parse::<f32>().ok()) {
                    meta.metallic = Some(v);
                } else if let Some(v) = line
                    .strip_prefix("- _Smoothness:")
                    .or_else(|| line.strip_prefix("- _Glossiness:"))
                    .and_then(|s| s.trim().parse::<f32>().ok())
                {
                    meta.smoothness = Some(v);
                }
            }
            _ => {}
        }
    }

    if let Some((r, g, b, a)) = base_color.or(legacy_color) {
        meta.color_prop = Some(if base_color.is_some() { "_BaseColor" } else { "_Color" }.to_string());
        meta.alpha = Some(a);
        meta.color_hex = Some(rgba_to_hex(r, g, b));
        meta.color_rgba = Some(format!("rgba({}, {}, {}, {:.2})", r, g, b, a));
    }
    meta.main_tex_guid = base_tex.or(main_tex);
    meta
}

fn parse_texture_import_meta_yaml(meta_yaml: &str) -> TextureImportMeta {
    let mut info = TextureImportMeta::default();
    let mut in_tex_importer = false;
    let mut max_size_found = false;

    for raw in meta_yaml.lines() {
        let indent = raw.len() - raw.trim_start().len();
        let line = raw.trim();
        if line == "TextureImporter:" {
            in_tex_importer = true;
            continue;
        }
        if !in_tex_importer {
            continue;
        }
        if indent == 0 && line.ends_with(':') {
            break;
        }

        if let Some(val) = line.strip_prefix("textureType:") {
            info.texture_type = match val.trim() {
                "1" => "NormalMap",
                "2" => "GUI",
                "4" => "Cookie",
                "6" => "Lightmap",
                "7" => "Cursor",
                "8" => "Sprite",
                "10" => "SingleChannel",
                _ => "Default",
            }
            .to_string();
        } else if let Some(val) = line.strip_prefix("spritePixelsPerUnit:") {
            if let Ok(n) = val.trim().parse::<f32>() {
                info.sprite_pixels_per_unit = n;
            }
        } else if let Some(val) = line.strip_prefix("maxTextureSize:") {
            if !max_size_found {
                if let Ok(n) = val.trim().parse::<i32>() {
                    info.max_texture_size = n;
                    max_size_found = true;
                }
            }
        } else if let Some(val) = line.strip_prefix("textureCompression:") {
            info.texture_compression = match val.trim() {
                "0" => "Uncompressed",
                "2" => "CompressedHQ",
                "3" => "CompressedLQ",
                _ => "Compressed",
            }
            .to_string();
        } else if let Some(val) = line.strip_prefix("filterMode:") {
            info.filter_mode = match val.trim() {
                "0" => "Point",
                "2" => "Trilinear",
                _ => "Bilinear",
            }
            .to_string();
        } else if let Some(val) = line.strip_prefix("enableMipMap:") {
            info.mipmap_enabled = val.trim() == "1" || val.trim().eq_ignore_ascii_case("true");
        } else if let Some(val) = line.strip_prefix("isReadable:") {
            info.is_readable = val.trim() == "1" || val.trim().eq_ignore_ascii_case("true");
        }
    }
    info
}

#[tauri::command]
fn read_texture_import_meta(root_path: String, rel_path: String) -> Result<TextureImportMeta, String> {
    let root = PathBuf::from(&root_path);
    let target = resolve_safe_asset_path(&root, &rel_path)?;
    let meta_path = PathBuf::from(format!("{}.meta", target.to_string_lossy()));
    let text = fs::read_to_string(&meta_path).map_err(|e| format!("无法读取 .meta 文件: {}", e))?;
    Ok(parse_texture_import_meta_yaml(&text))
}

#[tauri::command]
fn read_material_visuals(
    root_path: String,
    rel_paths: Vec<String>,
) -> Result<HashMap<String, MaterialVisualMeta>, String> {
    let root = PathBuf::from(&root_path);
    let mut out = HashMap::new();
    for rel in rel_paths.into_iter().take(60) {
        let clean = rel.trim().replace('\\', "/");
        if clean.is_empty() {
            continue;
        }
        if let Ok(target) = resolve_safe_asset_path(&root, &clean) {
            if let Ok(text) = fs::read_to_string(target) {
                out.insert(clean, parse_material_visual_yaml(&text));
            }
        }
    }
    Ok(out)
}

#[tauri::command]
fn read_local_image_data_url(project_root: String, image_path: String) -> Result<String, String> {
    let p = PathBuf::from(image_path.trim());
    let target = if p.is_absolute() {
        let root_canon = fs::canonicalize(&project_root).map_err(|e| e.to_string())?;
        let file_canon = fs::canonicalize(&p).map_err(|e| e.to_string())?;
        if !file_canon.starts_with(&root_canon) {
            return Err("仅允许读取当前 Unity 工程目录内的截图文件".to_string());
        }
        file_canon
    } else {
        resolve_safe_asset_path(&PathBuf::from(&project_root), &image_path)?
    };
    read_image_file_as_data_url(&target)
}

#[tauri::command]
async fn cli_detect_unity_env(
    project_root: Option<String>,
    force_full: Option<bool>,
) -> Result<UnityCliEnvReport, String> {
    let full = force_full.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || detect_unity_cli_env(project_root.as_deref(), full))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn cli_list_live_commands(project_root: String) -> Result<UnityLiveCommandCatalog, String> {
    tauri::async_runtime::spawn_blocking(move || list_unity_live_commands(&project_root))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cli_exec_live_command(
    project_root: String,
    command_name: String,
    params: Vec<UnityCmdParamArg>,
) -> Result<UnityCliExecResult, String> {
    tauri::async_runtime::spawn_blocking(move || execute_unity_live_command(&project_root, &command_name, params))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cli_open_unity_project(project_root: String) -> Result<UnityCliExecResult, String> {
    tauri::async_runtime::spawn_blocking(move || open_unity_project_cli(&project_root))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cli_close_unity_project(project_root: String) -> Result<UnityCliExecResult, String> {
    tauri::async_runtime::spawn_blocking(move || close_unity_project_cli(&project_root))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cli_manage_pipeline_pkg(project_root: String, upgrade: bool) -> Result<UnityCliExecResult, String> {
    tauri::async_runtime::spawn_blocking(move || pipeline_install_or_upgrade_cli(&project_root, upgrade))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cli_recompile_unity(project_root: String) -> Result<UnityCliExecResult, String> {
    tauri::async_runtime::spawn_blocking(move || recompile_unity_cli(&project_root))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn cli_run_unity_tests(
    project_root: String,
    mode: String,
    live_connected: bool,
) -> Result<UnityCliExecResult, String> {
    tauri::async_runtime::spawn_blocking(move || run_unity_tests_cli(&project_root, &mode, live_connected))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn reveal_in_explorer(root_path: String, rel_path: String) -> Result<(), String> {
    let full = PathBuf::from(&root_path).join(&rel_path);
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", full.to_string_lossy()))
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = full;
        Err("仅实现了 Windows 资源管理器定位".to_string())
    }
}

#[tauri::command]
fn inspect_asset_semantic(
    state: State<'_, WorkbenchState>,
    root_path: String,
    rel_path: String,
) -> Result<SemanticInspectResult, String> {
    let clean_rel = rel_path.trim().replace('\\', "/");
    if clean_rel.contains("..") {
        return Err("非法相对路径".to_string());
    }
    let full = PathBuf::from(&root_path).join(&clean_rel);
    let meta = fs::metadata(&full).map_err(|e| e.to_string())?;
    if meta.len() > 8 * 1024 * 1024 {
        return Err("文件超过 8MB，暂跳过语义树展开".to_string());
    }
    let bytes = fs::read(&full).map_err(|e| e.to_string())?;
    if bytes.iter().take(512).any(|&b| b == 0) {
        return Ok(inspect_unity_yaml_semantic(&clean_rel, "", &HashMap::new()));
    }
    let content = String::from_utf8_lossy(&bytes);
    let guid_map = resolve_project_guid_map(&state, &root_path);
    Ok(inspect_unity_yaml_semantic(&clean_rel, &content, &guid_map))
}

#[tauri::command]
fn diff_git_unity_asset(
    state: State<'_, WorkbenchState>,
    root_path: String,
    rel_path: String,
    git_status: String,
) -> Result<SemanticDiffResult, String> {
    let clean_rel = rel_path.trim().replace('\\', "/");
    let root = PathBuf::from(&root_path);
    let spec = format!("HEAD:{}", clean_rel);
    let old_text = Command::new("git")
        .args(["show", &spec])
        .current_dir(&root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let full = root.join(&clean_rel);
    let new_text = fs::read_to_string(&full).unwrap_or_default();

    let mut raw_diff = Command::new("git")
        .args(["diff", "--", &clean_rel])
        .current_dir(&root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    if raw_diff.is_empty() && !new_text.is_empty() && git_status.contains('?') {
        raw_diff = new_text
            .lines()
            .take(200)
            .map(|l| format!("+ {}", l))
            .collect::<Vec<_>>()
            .join("\n");
    } else if raw_diff.lines().count() > 350 {
        raw_diff = raw_diff.lines().take(350).collect::<Vec<_>>().join("\n") + "\n... (已截断超过 350 行的原始 Diff)";
    }

    let guid_map = resolve_project_guid_map(&state, &root_path);
    Ok(diff_semantic_yaml(
        &clean_rel,
        &old_text,
        &new_text,
        &git_status,
        raw_diff,
        &guid_map,
    ))
}

#[tauri::command]
fn get_smart_merge_status(root_path: String) -> SmartMergeStatus {
    check_smart_merge_status(&PathBuf::from(&root_path))
}

#[tauri::command]
fn apply_smart_merge_gitattributes(root_path: String) -> Result<SmartMergeStatus, String> {
    apply_gitattributes_smart_merge(&PathBuf::from(&root_path))
}

#[tauri::command]
fn analyze_project_asmdef(root_path: String) -> Result<AsmdefAnalysisResult, String> {
    analyze_asmdef_in_project(&PathBuf::from(&root_path))
}

#[tauri::command]
async fn init_sample_unity_project(
    app: AppHandle,
    state: State<'_, WorkbenchState>,
    bridge: State<'_, AgentBridgeState>,
    root_path: String,
) -> Result<UnityProjectData, String> {
    let app_handle = app.clone();
    let path_for_scan = root_path.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&path_for_scan);
        fs::create_dir_all(root.join("ProjectSettings")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("Packages")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("Assets/Scripts/Data")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("Assets/Data/Weapons")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("Assets/Prefabs")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("Assets/Scenes")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join(".devhub/docs")).map_err(|e| e.to_string())?;

        fs::write(root.join("ProjectSettings/ProjectVersion.txt"), "m_EditorVersion: 6000.7.1f1\n").map_err(|e| e.to_string())?;
        fs::write(root.join("ProjectSettings/EditorSettings.asset"), "%YAML 1.1\nEditorSettings:\n  m_SerializationMode: 2\n").map_err(|e| e.to_string())?;
        fs::write(root.join("ProjectSettings/TagManager.asset"), "TagManager:\n  tags:\n  - Enemy\n  - Hitbox\n  layers:\n  - Default\n  - Player\n").map_err(|e| e.to_string())?;
        fs::write(root.join("ProjectSettings/EditorBuildSettings.asset"), "EditorBuildSettings:\n  m_Scenes:\n  - enabled: 1\n    path: Assets/Scenes/Dungeon_01.unity\n").map_err(|e| e.to_string())?;
        fs::write(root.join("Packages/manifest.json"), "{\n  \"dependencies\": {\n    \"com.unity.render-pipelines.universal\": \"17.2.0\"\n  }\n}\n").map_err(|e| e.to_string())?;

        let cs_guid = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        fs::write(
            root.join("Assets/Scripts/Data/WeaponConfigSO.cs"),
            "using UnityEngine;\npublic class WeaponConfigSO : ScriptableObject {\n  public string displayName;\n  public int attack;\n  public float cooldown;\n}\n",
        ).map_err(|e| e.to_string())?;
        fs::write(root.join("Assets/Scripts/Data/WeaponConfigSO.cs.meta"), format!("fileFormatVersion: 2\nguid: {}\n", cs_guid)).map_err(|e| e.to_string())?;

        let w1_guid = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        fs::write(
            root.join("Assets/Data/Weapons/Weapon_IronSword.asset"),
            format!("%YAML 1.1\n--- !u!114 &11400000\nMonoBehaviour:\n  m_Name: Weapon_IronSword\n  m_Script: {{fileID: 11500000, guid: {}, type: 3}}\n  displayName: 铁制长剑\n  attack: 24\n  cooldown: 0.65\n", cs_guid),
        ).map_err(|e| e.to_string())?;
        fs::write(root.join("Assets/Data/Weapons/Weapon_IronSword.asset.meta"), format!("fileFormatVersion: 2\nguid: {}\n", w1_guid)).map_err(|e| e.to_string())?;

        let w2_guid = "cccccccccccccccccccccccccccccccc";
        fs::write(
            root.join("Assets/Data/Weapons/Weapon_FlameBlade.asset"),
            format!("%YAML 1.1\n--- !u!114 &11400000\nMonoBehaviour:\n  m_Name: Weapon_FlameBlade\n  m_Script: {{fileID: 11500000, guid: {}, type: 3}}\n  displayName: 炽炎大剑\n  attack: 68\n  cooldown: 1.1\n", cs_guid),
        ).map_err(|e| e.to_string())?;
        fs::write(root.join("Assets/Data/Weapons/Weapon_FlameBlade.asset.meta"), format!("fileFormatVersion: 2\nguid: {}\n", w2_guid)).map_err(|e| e.to_string())?;

        let pf_guid = "dddddddddddddddddddddddddddddddd";
        fs::write(
            root.join("Assets/Prefabs/PF_Player.prefab"),
            format!("%YAML 1.1\nGameObject:\n  m_Name: PF_Player\n  weapon: {{fileID: 11400000, guid: {}, type: 2}}\n", w1_guid),
        ).map_err(|e| e.to_string())?;
        fs::write(root.join("Assets/Prefabs/PF_Player.prefab.meta"), format!("fileFormatVersion: 2\nguid: {}\n", pf_guid)).map_err(|e| e.to_string())?;

        fs::write(
            root.join("Assets/Scenes/Dungeon_01.unity"),
            format!("%YAML 1.1\nScene:\n  player: {{fileID: 100100000, guid: {}, type: 3}}\n", pf_guid),
        ).map_err(|e| e.to_string())?;
        fs::write(root.join("Assets/Scenes/Dungeon_01.unity.meta"), "fileFormatVersion: 2\nguid: eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee\n").map_err(|e| e.to_string())?;

        fs::write(
            root.join(".devhub/docs/01_GDD_核心循环.md"),
            "# 核心玩法设计\n\n玩家在 @asset:Assets/Scenes/Dungeon_01.unity 中使用 @so:Weapon_IronSword 开启试炼。\n\n- [ ] 调试炽炎大剑攻击手感\n",
        ).map_err(|e| e.to_string())?;

        let init_tasks = vec![
            RoadmapTask {
                id: 1,
                milestone: "M1 核心战斗".to_string(),
                title: "完成主角与初始武器试炼".to_string(),
                status: "doing".to_string(),
                tag: "程序".to_string(),
                ref_kind: "asset".to_string(),
                ref_id: "Assets/Prefabs/PF_Player.prefab".to_string(),
                done: false,
            },
            RoadmapTask {
                id: 2,
                milestone: "M1 核心战斗".to_string(),
                title: "调整炽炎大剑攻击数值与冷却".to_string(),
                status: "todo".to_string(),
                tag: "SO数值".to_string(),
                ref_kind: "so".to_string(),
                ref_id: "Weapon_FlameBlade".to_string(),
                done: false,
            },
        ];
        save_roadmap_tasks(path_for_scan.clone(), init_tasks)?;

        scan_project_with_progress(&path_for_scan, |stage, detail, percent| {
            let _ = app_handle.emit(
                "scan-progress",
                ScanProgressPayload {
                    stage: stage.to_string(),
                    detail: detail.to_string(),
                    percent,
                },
            );
        })
    })
    .await
    .map_err(|e| e.to_string())??;

    cache_project_guids(&state, &result);
    bridge.inner.set_active_project(&result.root_path);
    if let Ok(app_data) = app.path().app_data_dir() {
        save_recent_record(&app_data, &result);
    }
    Ok(result)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(WorkbenchState::default())
        .manage(AgentBridgeState::default())
        .setup(|app| {
            let bridge = app.state::<AgentBridgeState>();
            let app_handle = app.handle().clone();
            start_agent_bridge_server(
                Arc::clone(&bridge.inner),
                Arc::new(move |name, payload| {
                    let _ = app_handle.emit(name, payload);
                }),
            );
            Ok(())
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            scan_unity_project,
            get_recent_projects,
            remove_recent_project,
            save_roadmap_tasks,
            get_roadmap_tasks,
            get_agent_bridge_info,
            install_project_agent_configs,
            save_doc_file,
            delete_doc_file,
            check_unity_lockfile,
            patch_so_yaml,
            batch_patch_so_yaml,
            clone_so_asset,
            batch_create_so_assets,
            build_unity_asset_ref,
            read_asset_thumbnail,
            read_asset_audio,
            read_model_binary,
            read_material_visuals,
            read_texture_import_meta,
            read_local_image_data_url,
            cli_detect_unity_env,
            cli_list_live_commands,
            cli_exec_live_command,
            cli_open_unity_project,
            cli_close_unity_project,
            cli_manage_pipeline_pkg,
            cli_recompile_unity,
            cli_run_unity_tests,
            reveal_in_explorer,
            inspect_asset_semantic,
            diff_git_unity_asset,
            get_smart_merge_status,
            apply_smart_merge_gitattributes,
            analyze_project_asmdef,
            init_sample_unity_project
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unity_material_colors_and_base_map_guid() {
        let yaml = r#"%YAML 1.1
Material:
  m_SavedProperties:
    m_TexEnvs:
    - _BaseMap:
        m_Texture: {fileID: 2800000, guid: a1b2c3d4e5f60718293a4b5c6d7e8f90, type: 3}
    - _MainTex:
        m_Texture: {fileID: 0}
    m_Floats:
    - _Metallic: 0.75
    - _Smoothness: 0.4
    m_Colors:
    - _BaseColor: {r: 1, g: 0.5, b: 0, a: 1}
    - _EmissionColor: {r: 0, g: 0.2, b: 0.4, a: 1}
"#;
        let meta = parse_material_visual_yaml(yaml);
        assert_eq!(meta.color_hex.as_deref(), Some("#FF8000"));
        assert_eq!(meta.color_prop.as_deref(), Some("_BaseColor"));
        assert_eq!(meta.emission_hex.as_deref(), Some("#003366"));
        assert_eq!(meta.main_tex_guid.as_deref(), Some("a1b2c3d4e5f60718293a4b5c6d7e8f90"));
        assert_eq!(meta.metallic, Some(0.75));
        assert_eq!(meta.smoothness, Some(0.4));
    }

    #[test]
    fn parses_unity_texture_importer_meta() {
        let meta_yaml = r#"fileFormatVersion: 2
guid: 1234567890abcdef1234567890abcdef
TextureImporter:
  mipmaps:
    enableMipMap: 0
  textureSettings:
    filterMode: 0
  maxTextureSize: 1024
  textureCompression: 2
  spritePixelsPerUnit: 32
  isReadable: 1
  textureType: 8
"#;
        let parsed = parse_texture_import_meta_yaml(meta_yaml);
        assert_eq!(parsed.texture_type, "Sprite");
        assert_eq!(parsed.sprite_pixels_per_unit, 32.0);
        assert_eq!(parsed.max_texture_size, 1024);
        assert_eq!(parsed.texture_compression, "CompressedHQ");
        assert_eq!(parsed.filter_mode, "Point");
        assert!(!parsed.mipmap_enabled);
        assert!(parsed.is_readable);
    }

    #[test]
    fn model_binary_reader_enforces_extensions_safety_and_cap() {
        let dir = std::env::temp_dir().join(format!("unity_forge_model_test_{}", std::process::id()));
        let assets = dir.join("Assets");
        let _ = fs::create_dir_all(&assets);
        fs::write(assets.join("Hero.fbx"), b"Kaydara FBX Binary  \x00\x1a\x00").expect("write fbx");
        fs::write(assets.join("Bad.exe"), b"MZ").expect("write exe");

        assert!(read_safe_model_bytes(&dir, "../etc/passwd", 1024).is_err());
        assert!(read_safe_model_bytes(&dir, "Assets/Bad.exe", 1024).is_err());
        assert!(read_safe_model_bytes(&dir, "Assets/Hero.fbx", 8).is_err());
        let ok = read_safe_model_bytes(&dir, "Assets/Hero.fbx", 1024).expect("read small fbx");
        assert!(ok.starts_with(b"Kaydara FBX"));

        let _ = fs::remove_dir_all(&dir);
    }
}
