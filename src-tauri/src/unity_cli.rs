use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static CLI_VERSION_CACHE: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();
static EDITORS_CACHE: OnceLock<Mutex<Option<(Instant, Vec<InstalledUnityEditor>)>>> = OnceLock::new();
const EDITORS_CACHE_TTL: Duration = Duration::from_secs(300);

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct InstalledUnityEditor {
    pub version: String,
    pub alias: String,
    pub architecture: String,
    pub location: Option<String>,
    pub is_default: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RunningEditorInstance {
    pub project_name: String,
    pub project_path: String,
    pub pid: u64,
    pub port: Option<u16>,
    pub editor_version: String,
    pub state: String,
    pub is_reachable: bool,
    pub has_pipeline_package: bool,
    pub pipeline_version: Option<String>,
    pub pipeline_compatible: bool,
    pub update_available: bool,
    pub safe_mode_errors: Vec<String>,
    pub blocked_by: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnityCliEnvReport {
    pub cli_installed: bool,
    pub cli_version: String,
    pub cli_path: Option<String>,
    #[serde(default)]
    pub cli_source: String,
    pub cli_error: Option<String>,
    pub installed_editors: Vec<InstalledUnityEditor>,
    pub target_project_path: Option<String>,
    pub project_unity_version: Option<String>,
    pub matching_editor_installed: bool,
    pub pipeline_in_manifest: Option<String>,
    pub pipeline_compatible: bool,
    pub pipeline_latest_version: Option<String>,
    pub running_instances: Vec<RunningEditorInstance>,
    pub active_instance: Option<RunningEditorInstance>,
    pub can_execute_live_commands: bool,
    pub blocking_reason: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnityCmdParamDef {
    pub name: String,
    pub description: String,
    pub param_type: String,
    pub required: bool,
    pub default_value: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnityLiveCommandDef {
    pub name: String,
    #[serde(default)]
    pub group: String,
    pub description: String,
    pub main_thread_required: bool,
    pub runtime_only: bool,
    pub method_name: String,
    pub is_custom: bool,
    pub parameters: Vec<UnityCmdParamDef>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnityLiveCommandCatalog {
    pub server_version: String,
    pub port: Option<u16>,
    pub project_path: String,
    pub commands: Vec<UnityLiveCommandDef>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct UnityCmdParamArg {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UnityCliExecResult {
    pub success: bool,
    pub exit_code: i32,
    pub command: String,
    pub data: Option<Value>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub raw_stdout: String,
    pub raw_stderr: String,
    pub duration_ms: u64,
}

fn configure_hidden_command(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW prevents flashing console windows inside Tauri desktop GUI.
        cmd.creation_flags(0x0800_0000);
    }
    cmd.env("UNITY_NO_UPDATE_CHECK", "1");
    cmd.env("UNITY_NO_AGENT_HINTS", "1");
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedUnityCli {
    pub path: String,
    pub source: &'static str,
}

pub fn resolve_unity_binary() -> Option<ResolvedUnityCli> {
    // 1. Prefer built-in bundled Tauri sidecar beside executable (or src-tauri/binaries during dev/test)
    let sidecar_names = if cfg!(target_os = "windows") {
        vec!["unity.exe", "unity-x86_64-pc-windows-msvc.exe"]
    } else if cfg!(target_os = "macos") {
        vec!["unity", "unity-aarch64-apple-darwin", "unity-x86_64-apple-darwin"]
    } else {
        vec!["unity", "unity-x86_64-unknown-linux-gnu"]
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in &sidecar_names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(ResolvedUnityCli {
                        path: candidate.to_string_lossy().to_string(),
                        source: "bundled",
                    });
                }
            }
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for name in &sidecar_names {
        let candidate = manifest_dir.join("binaries").join(name);
        if candidate.is_file() {
            return Some(ResolvedUnityCli {
                path: candidate.to_string_lossy().to_string(),
                source: "bundled",
            });
        }
    }

    // 2. Fallback to system PATH / Unity Hub default install location only if sidecar is absent
    let mut probe = Command::new("unity");
    configure_hidden_command(&mut probe);
    if probe.arg("--version").output().map(|o| o.status.success()).unwrap_or(false) {
        return Some(ResolvedUnityCli {
            path: "unity".to_string(),
            source: "system",
        });
    }
    #[cfg(target_os = "windows")]
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let candidate = PathBuf::from(local_app).join("Unity").join("bin").join("unity.exe");
        if candidate.is_file() {
            return Some(ResolvedUnityCli {
                path: candidate.to_string_lossy().to_string(),
                source: "system",
            });
        }
    }
    None
}

/// Global CLI flags must precede subcommands so Pipeline command handlers do not
/// receive `--no-color` or `--format` as unknown command parameters.
fn build_unity_cli_args(args: &[&str], json_mode: bool) -> Vec<String> {
    let mut full = vec![
        "--no-banner".to_string(),
        "--no-color".to_string(),
        "--non-interactive".to_string(),
    ];
    if json_mode {
        full.push("--format".to_string());
        full.push("json".to_string());
    }
    full.extend(args.iter().map(|s| s.to_string()));
    full
}

fn run_unity_bin(bin: &str, args: &[&str], json_mode: bool) -> Result<(i32, String, String, u64), String> {
    let started = Instant::now();
    let mut cmd = Command::new(bin);
    configure_hidden_command(&mut cmd);
    cmd.args(build_unity_cli_args(args, json_mode));
    let output = cmd.output().map_err(|e| format!("无法执行 Unity CLI ({}): {}", bin, e))?;
    let elapsed = started.elapsed().as_millis() as u64;
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    Ok((code, stdout, stderr, elapsed))
}

fn normalize_path_key(p: &str) -> String {
    p.trim()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// Checks whether a com.unity.pipeline SemVer string supports unity CLI argument passing (>= 0.6.0).
pub fn is_pipeline_version_compatible(ver: &str) -> bool {
    let core = ver.trim().trim_start_matches(['v', '^', '~']).split('-').next().unwrap_or("");
    let mut nums = core.split('.').filter_map(|s| s.parse::<u64>().ok());
    let major = nums.next().unwrap_or(0);
    let minor = nums.next().unwrap_or(0);
    major > 0 || minor >= 6
}

fn read_manifest_pipeline_version(project_root: &Path) -> Option<String> {
    let manifest_path = project_root.join("Packages").join("manifest.json");
    let text = fs::read_to_string(manifest_path).ok()?;
    let json: Value = serde_json::from_str(&text).ok()?;
    json.get("dependencies")?
        .get("com.unity.pipeline")?
        .as_str()
        .map(|s| s.to_string())
}

fn read_project_editor_version(project_root: &Path) -> Option<String> {
    let text = fs::read_to_string(project_root.join("ProjectSettings").join("ProjectVersion.txt")).ok()?;
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("m_EditorVersion:") {
            let v = rest.trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Parses either a standard CLI JSON envelope or a raw streamed Pipeline result.
pub fn parse_unity_json_result(
    command_label: &str,
    exit_code: i32,
    stdout: &str,
    stderr: &str,
    duration_ms: u64,
) -> UnityCliExecResult {
    let trimmed = stdout.trim();
    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
        if let Some(has_success) = val.get("success").and_then(|v| v.as_bool()) {
            let errors = val
                .get("errors")
                .and_then(|e| e.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let code = item.get("code").and_then(|c| c.as_str()).unwrap_or("");
                            let msg = item.get("message").and_then(|m| m.as_str()).unwrap_or("");
                            if msg.is_empty() && code.is_empty() {
                                None
                            } else if code.is_empty() {
                                Some(msg.to_string())
                            } else {
                                Some(format!("[{}] {}", code, msg))
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let warnings = val
                .get("warnings")
                .and_then(|w| w.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let data = val.get("data").cloned().filter(|d| !d.is_null());
            let cmd_name = val
                .get("command")
                .and_then(|c| c.as_str())
                .unwrap_or(command_label)
                .to_string();
            return UnityCliExecResult {
                success: has_success,
                exit_code,
                command: cmd_name,
                data,
                errors,
                warnings,
                raw_stdout: stdout.to_string(),
                raw_stderr: stderr.to_string(),
                duration_ms,
            };
        }
        return UnityCliExecResult {
            success: exit_code == 0,
            exit_code,
            command: command_label.to_string(),
            data: Some(val),
            errors: if exit_code == 0 || stderr.trim().is_empty() {
                Vec::new()
            } else {
                vec![stderr.trim().to_string()]
            },
            warnings: Vec::new(),
            raw_stdout: stdout.to_string(),
            raw_stderr: stderr.to_string(),
            duration_ms,
        };
    }

    // Some commands under --json return NDJSON lines (or plain error text on stderr)
    let mut errs = Vec::new();
    if exit_code != 0 {
        let msg = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else if !trimmed.is_empty() {
            trimmed.to_string()
        } else {
            format!("命令退出码 {}", exit_code)
        };
        errs.push(msg);
    }
    UnityCliExecResult {
        success: exit_code == 0,
        exit_code,
        command: command_label.to_string(),
        data: None,
        errors: errs,
        warnings: Vec::new(),
        raw_stdout: stdout.to_string(),
        raw_stderr: stderr.to_string(),
        duration_ms,
    }
}

fn resolve_cli_version_cached(bin: &str) -> String {
    let lock = CLI_VERSION_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some((cached_bin, cached_ver)) = guard.as_ref() {
            if cached_bin == bin && !cached_ver.is_empty() {
                return cached_ver.clone();
            }
        }
    }
    let ver = run_unity_bin(bin, &["--version"], false)
        .map(|(_, out, _, _)| out.trim().to_string())
        .unwrap_or_default();
    if !ver.is_empty() {
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((bin.to_string(), ver.clone()));
        }
    }
    ver
}

fn fetch_installed_editors_cached(bin: &str, force_refresh: bool) -> Vec<InstalledUnityEditor> {
    let lock = EDITORS_CACHE.get_or_init(|| Mutex::new(None));
    if !force_refresh {
        if let Ok(guard) = lock.lock() {
            if let Some((fetched_at, list)) = guard.as_ref() {
                if fetched_at.elapsed() < EDITORS_CACHE_TTL {
                    return list.clone();
                }
            }
        }
    }

    let mut installed_editors = Vec::new();
    if let Ok((code, out, err, ms)) = run_unity_bin(bin, &["editors"], true) {
        let parsed = parse_unity_json_result("editors", code, &out, &err, ms);
        if let Some(items) = parsed.data.as_ref().and_then(|d| d.get("items")).and_then(|i| i.as_array()) {
            for item in items {
                let version = item.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if version.is_empty() {
                    continue;
                }
                installed_editors.push(InstalledUnityEditor {
                    version,
                    alias: item.get("alias").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    architecture: item.get("architecture").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    location: item.get("location").and_then(|v| v.as_str()).map(|s| s.to_string()),
                    is_default: item.get("default").and_then(|v| v.as_bool()).unwrap_or(false),
                });
            }
        }
        if !installed_editors.is_empty() {
            if let Ok(mut guard) = lock.lock() {
                *guard = Some((Instant::now(), installed_editors.clone()));
            }
        }
    }
    installed_editors
}

/// Fast-path target probe using `command --project-path <p> editor status` (~0.6s)
/// instead of waiting ~8s on `editors` + `status` + `pipeline editors` when the target
/// editor is already running and healthy.
fn try_fast_probe_target(
    bin: &str,
    project_path: &str,
    pipeline_ver: &str,
    project_unity_version: Option<&str>,
) -> Option<RunningEditorInstance> {
    let is_legacy = pipeline_ver.trim().starts_with("0.");
    let args: Vec<&str> = if is_legacy {
        vec!["command", "--project-path", project_path, "editor_status"]
    } else {
        vec!["command", "--project-path", project_path, "editor", "status"]
    };
    let (code, out, err, ms) = run_unity_bin(bin, &args, true).ok()?;
    let parsed = parse_unity_json_result("fast editor status", code, &out, &err, ms);
    if !parsed.success {
        return None;
    }
    let d = parsed.data?;
    let status = d.get("status").and_then(|v| v.as_str()).unwrap_or("");
    let compiling = d.get("compiling").and_then(|v| v.as_bool()).unwrap_or(false);
    let reloading = d.get("domainReloadInProgress").and_then(|v| v.as_bool()).unwrap_or(false);
    let is_ready = status.eq_ignore_ascii_case("ready") || (is_legacy && !compiling && !reloading);
    if !is_ready || compiling || reloading {
        return None;
    }

    let editor_version = d
        .get("unityVersion")
        .or_else(|| d.get("editorVersion"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or_else(|| project_unity_version.map(|s| s.to_string()))
        .unwrap_or_default();

    let name = Path::new(project_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| project_path.to_string());

    Some(RunningEditorInstance {
        project_name: name,
        project_path: project_path.to_string(),
        pid: d.get("pid").and_then(|v| v.as_u64()).unwrap_or(0),
        port: d.get("port").and_then(|v| v.as_u64()).map(|n| n as u16),
        editor_version,
        state: "ready".to_string(),
        is_reachable: true,
        has_pipeline_package: true,
        pipeline_version: Some(pipeline_ver.to_string()),
        pipeline_compatible: true,
        update_available: false,
        safe_mode_errors: Vec::new(),
        blocked_by: None,
    })
}

pub fn detect_unity_cli_env(target_project_path: Option<&str>, force_full: bool) -> UnityCliEnvReport {
    let target_opt = target_project_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let project_unity_version = target_opt
        .as_deref()
        .and_then(|p| read_project_editor_version(Path::new(p)));
    let pipeline_in_manifest = target_opt
        .as_deref()
        .and_then(|p| read_manifest_pipeline_version(Path::new(p)));

    let Some(resolved) = resolve_unity_binary() else {
        return UnityCliEnvReport {
            cli_installed: false,
            cli_version: String::new(),
            cli_path: None,
            cli_source: "missing".to_string(),
            cli_error: Some("未找到内置或系统 unity CLI 可执行文件".to_string()),
            installed_editors: Vec::new(),
            target_project_path: target_opt,
            project_unity_version,
            matching_editor_installed: false,
            pipeline_compatible: pipeline_in_manifest
                .as_deref()
                .map(is_pipeline_version_compatible)
                .unwrap_or(false),
            pipeline_in_manifest,
            pipeline_latest_version: None,
            running_instances: Vec::new(),
            active_instance: None,
            can_execute_live_commands: false,
            blocking_reason: Some("未检测到 Unity CLI (unity.exe)".to_string()),
        };
    };

    let bin = resolved.path.as_str();
    let manifest_compatible = pipeline_in_manifest
        .as_deref()
        .map(is_pipeline_version_compatible)
        .unwrap_or(false);

    // Fast path (~0.6s): if caller isn't forcing a full scan and manifest already has a compatible
    // Pipeline package, probe the target editor directly instead of running slow global scans.
    if !force_full && manifest_compatible {
        if let (Some(tpath), Some(pver)) = (target_opt.as_deref(), pipeline_in_manifest.as_deref()) {
            let proj_ver_ref = project_unity_version.as_deref();
            let (cli_version, fast_inst) = std::thread::scope(|s| {
                let h_ver = s.spawn(|| resolve_cli_version_cached(bin));
                let h_probe = s.spawn(|| try_fast_probe_target(bin, tpath, pver, proj_ver_ref));
                (
                    h_ver.join().unwrap_or_default(),
                    h_probe.join().ok().flatten(),
                )
            });

            if let Some(inst) = fast_inst {
                let matching = project_unity_version
                    .as_deref()
                    .map(|pv| inst.editor_version == pv || inst.editor_version.is_empty())
                    .unwrap_or(true);
                return UnityCliEnvReport {
                    cli_installed: true,
                    cli_version,
                    cli_path: Some(resolved.path),
                    cli_source: resolved.source.to_string(),
                    cli_error: None,
                    installed_editors: Vec::new(),
                    target_project_path: target_opt,
                    project_unity_version,
                    matching_editor_installed: matching,
                    pipeline_in_manifest,
                    pipeline_compatible: true,
                    pipeline_latest_version: None,
                    running_instances: vec![inst.clone()],
                    active_instance: Some(inst),
                    can_execute_live_commands: true,
                    blocking_reason: None,
                };
            }
        }
    }

    // Full scan fallback: run --version, editors (TTL cached), status, and pipeline editors IN PARALLEL.
    let (cli_version, installed_editors, status_res, pipe_editors_res) = std::thread::scope(|s| {
        let h_ver = s.spawn(|| resolve_cli_version_cached(bin));
        let h_ed = s.spawn(|| fetch_installed_editors_cached(bin, force_full));
        let h_st = s.spawn(|| run_unity_bin(bin, &["status"], true));
        let h_pe = s.spawn(|| run_unity_bin(bin, &["pipeline", "editors"], true));
        (
            h_ver.join().unwrap_or_default(),
            h_ed.join().unwrap_or_default(),
            h_st.join().unwrap_or_else(|_| Err("status thread panicked".to_string())),
            h_pe.join().unwrap_or_else(|_| Err("pipeline editors thread panicked".to_string())),
        )
    });

    let matching_editor_installed = project_unity_version
        .as_deref()
        .map(|pv| installed_editors.iter().any(|e| e.version == pv))
        .unwrap_or(false);

    // 2. Merge live status + pipeline package inspection
    let mut by_path: HashMap<String, RunningEditorInstance> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    if let Ok((code, out, err, ms)) = status_res {
        let parsed = parse_unity_json_result("status", code, &out, &err, ms);
        if let Some(items) = parsed.data.as_ref().and_then(|d| d.get("items")).and_then(|i| i.as_array()) {
            for item in items {
                let path = item
                    .get("projectPath")
                    .or_else(|| item.get("project"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if path.is_empty() {
                    continue;
                }
                let key = normalize_path_key(&path);
                let name = Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.clone());
                let safe_errors: Vec<String> = item
                    .get("safeMode")
                    .and_then(|sm| sm.get("compileErrors"))
                    .and_then(|e| e.as_array())
                    .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                let blocked_by = item
                    .get("blockedBy")
                    .and_then(|b| b.as_str().or_else(|| b.get("title").and_then(|t| t.as_str())))
                    .map(|s| s.to_string());

                order.push(key.clone());
                by_path.insert(
                    key,
                    RunningEditorInstance {
                        project_name: name,
                        project_path: path,
                        pid: item.get("pid").and_then(|v| v.as_u64()).unwrap_or(0),
                        port: item.get("port").and_then(|v| v.as_u64()).map(|n| n as u16),
                        editor_version: item
                            .get("editorVersion")
                            .or_else(|| item.get("version"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        state: item.get("state").and_then(|v| v.as_str()).unwrap_or("unknown").to_string(),
                        is_reachable: item.get("state").and_then(|v| v.as_str()) == Some("ready"),
                        has_pipeline_package: true,
                        pipeline_version: None,
                        pipeline_compatible: false,
                        update_available: false,
                        safe_mode_errors: safe_errors,
                        blocked_by,
                    },
                );
            }
        }
    }

    let mut pipeline_latest_version = None;
    if let Ok((code, out, err, ms)) = pipe_editors_res {
        let parsed = parse_unity_json_result("pipeline editors list", code, &out, &err, ms);
        pipeline_latest_version = parsed
            .data
            .as_ref()
            .and_then(|d| d.get("latestVersion"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        if let Some(items) = parsed.data.as_ref().and_then(|d| d.get("items")).and_then(|i| i.as_array()) {
            for item in items {
                let path = item.get("projectPath").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if path.is_empty() {
                    continue;
                }
                let key = normalize_path_key(&path);
                let pipe_ver = item
                    .get("pipelineVersion")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let compatible = pipe_ver.as_deref().map(is_pipeline_version_compatible).unwrap_or(false);
                let reachable = item
                    .get("pipelineServer")
                    .and_then(|s| s.get("isReachable"))
                    .and_then(|b| b.as_bool())
                    .unwrap_or(false);
                let safe_errors: Vec<String> = item
                    .get("safeMode")
                    .and_then(|sm| sm.get("compileErrors"))
                    .and_then(|e| e.as_array())
                    .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();

                if let Some(existing) = by_path.get_mut(&key) {
                    existing.has_pipeline_package = item.get("hasPipelinePackage").and_then(|b| b.as_bool()).unwrap_or(false);
                    existing.pipeline_version = pipe_ver;
                    existing.pipeline_compatible = compatible;
                    existing.update_available = item.get("updateAvailable").and_then(|b| b.as_bool()).unwrap_or(false);
                    if reachable {
                        existing.is_reachable = true;
                    }
                    if let Some(p) = item.get("pipelineServer").and_then(|s| s.get("port")).and_then(|n| n.as_u64()) {
                        existing.port = Some(p as u16);
                    }
                    if !safe_errors.is_empty() {
                        existing.safe_mode_errors = safe_errors;
                    }
                } else {
                    order.push(key.clone());
                    by_path.insert(
                        key,
                        RunningEditorInstance {
                            project_name: item
                                .get("projectName")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Unity")
                                .to_string(),
                            project_path: path,
                            pid: item.get("pid").and_then(|v| v.as_u64()).unwrap_or(0),
                            port: item
                                .get("pipelineServer")
                                .and_then(|s| s.get("port"))
                                .and_then(|n| n.as_u64())
                                .map(|n| n as u16),
                            editor_version: String::new(),
                            state: if reachable { "ready".to_string() } else { "offline".to_string() },
                            is_reachable: reachable,
                            has_pipeline_package: item.get("hasPipelinePackage").and_then(|b| b.as_bool()).unwrap_or(false),
                            pipeline_version: pipe_ver,
                            pipeline_compatible: compatible,
                            update_available: item.get("updateAvailable").and_then(|b| b.as_bool()).unwrap_or(false),
                            safe_mode_errors: safe_errors,
                            blocked_by: None,
                        },
                    );
                }
            }
        }
    }

    let running_instances: Vec<RunningEditorInstance> = order
        .into_iter()
        .filter_map(|k| by_path.remove(&k))
        .collect();

    let active_instance = target_opt
        .as_deref()
        .and_then(|t| {
            let tk = normalize_path_key(t);
            running_instances.iter().find(|inst| normalize_path_key(&inst.project_path) == tk).cloned()
        });

    let effective_pipe_ver = active_instance
        .as_ref()
        .and_then(|a| a.pipeline_version.clone())
        .or_else(|| pipeline_in_manifest.clone());
    let pipeline_compatible = effective_pipe_ver
        .as_deref()
        .map(is_pipeline_version_compatible)
        .unwrap_or(false);

    let (can_execute_live_commands, blocking_reason) = if let Some(ref inst) = active_instance {
        if !inst.safe_mode_errors.is_empty() {
            (false, Some("Unity 当前处于 Safe Mode，请先修复 C# 编译错误".to_string()))
        } else if let Some(ref dlg) = inst.blocked_by {
            (false, Some(format!("Unity 当前被弹窗阻塞：{}", dlg)))
        } else if !inst.has_pipeline_package && pipeline_in_manifest.is_none() {
            (false, Some("当前工程尚未安装官方 com.unity.pipeline 包".to_string()))
        } else if !pipeline_compatible {
            let cur = effective_pipe_ver.as_deref().unwrap_or("未知版本");
            (
                false,
                Some(format!(
                    "Pipeline 包版本 {} 低于 0.6.0-exp.1，CLI 无法传参操控，请先升级",
                    cur
                )),
            )
        } else if !inst.is_reachable {
            (false, Some(format!("Unity 编辑器状态：{}（等待就绪）", inst.state)))
        } else {
            (true, None)
        }
    } else if target_opt.is_none() {
        (false, Some("请先打开一个本地 Unity 工程目录".to_string()))
    } else if pipeline_in_manifest.is_none() {
        (false, Some("当前工程未安装 com.unity.pipeline，且未检测到 Unity 运行实例".to_string()))
    } else if !pipeline_compatible {
        (
            false,
            Some(format!(
                "当前工程 Pipeline 版本 ({}) 过旧且编辑器未启动，建议先升级并打开 Unity",
                pipeline_in_manifest.as_deref().unwrap_or("?")
            )),
        )
    } else {
        (false, Some("当前工程未检测到正在运行的 Unity 编辑器，可点击上方启动".to_string()))
    };

    UnityCliEnvReport {
        cli_installed: true,
        cli_version,
        cli_path: Some(resolved.path),
        cli_source: resolved.source.to_string(),
        cli_error: None,
        installed_editors,
        target_project_path: target_opt,
        project_unity_version,
        matching_editor_installed,
        pipeline_in_manifest,
        pipeline_compatible,
        pipeline_latest_version,
        running_instances,
        active_instance,
        can_execute_live_commands,
        blocking_reason,
    }
}

fn require_unity_bin() -> Result<String, String> {
    resolve_unity_binary()
        .map(|r| r.path)
        .ok_or_else(|| "未找到内置或系统 unity CLI 可执行文件".to_string())
}

fn parse_live_command_catalog(project_root: &str, data: Value) -> UnityLiveCommandCatalog {
    let server_version = data
        .get("server")
        .and_then(|s| s.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let port = data
        .get("server")
        .and_then(|s| s.get("port"))
        .and_then(|v| v.as_u64())
        .map(|p| p as u16);
    let target_path = data
        .get("target")
        .and_then(|t| t.get("projectPath"))
        .and_then(|v| v.as_str())
        .unwrap_or(project_root)
        .to_string();

    let mut commands = Vec::new();
    if let Some(arr) = data.get("commands").and_then(|c| c.as_array()) {
        for item in arr {
            // Pipeline 1.0+ uses `command` for full multi-token names (e.g. "editor.playmode start"),
            // while 0.6-0.8 uses `name` only.
            let name = item
                .get("command")
                .or_else(|| item.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let group = item
                .get("group")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();

            // Pipeline 1.0+ embeds `schema` as a JSON string; 0.8 stores a JSON object.
            let schema_val: Option<Value> = match item.get("schema") {
                Some(Value::String(s)) => serde_json::from_str::<Value>(s).ok(),
                Some(v) if v.is_object() => Some(v.clone()),
                _ => None,
            };
            let method_name = schema_val
                .as_ref()
                .and_then(|s| s.get("x-command-metadata"))
                .and_then(|m| m.get("methodName"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let package = item.get("package").and_then(|v| v.as_str()).unwrap_or("");
            let is_custom = if !package.is_empty() {
                !package.starts_with("Unity.Pipeline")
            } else {
                !method_name.is_empty() && !method_name.starts_with("Unity.Pipeline.")
            };

            let parameters = item
                .get("parameters")
                .and_then(|p| p.as_array())
                .map(|plist| {
                    plist
                        .iter()
                        .filter_map(|p| {
                            let pname = p.get("name").and_then(|v| v.as_str())?.to_string();
                            Some(UnityCmdParamDef {
                                name: pname,
                                description: p.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                param_type: p.get("type").and_then(|v| v.as_str()).unwrap_or("String").to_string(),
                                required: p.get("required").and_then(|v| v.as_bool()).unwrap_or(false),
                                default_value: p.get("defaultValue").cloned(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();

            commands.push(UnityLiveCommandDef {
                name,
                group,
                description: item.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                main_thread_required: item.get("mainThreadRequired").and_then(|v| v.as_bool()).unwrap_or(false),
                runtime_only: item.get("runtimeOnly").and_then(|v| v.as_bool()).unwrap_or(false),
                method_name,
                is_custom,
                parameters,
            });
        }
    }
    commands.sort_by(|a, b| (!a.is_custom, a.name.to_lowercase()).cmp(&(!b.is_custom, b.name.to_lowercase())));

    UnityLiveCommandCatalog {
        server_version,
        port,
        project_path: target_path,
        commands,
    }
}

fn fetch_live_commands_with_args(bin: &str, project_root: &str, extra_args: &[&str]) -> Result<UnityLiveCommandCatalog, String> {
    let mut args = vec!["command", "--project-path", project_root];
    args.extend_from_slice(extra_args);
    let (code, out, err, ms) = run_unity_bin(bin, &args, true)?;
    let parsed = parse_unity_json_result("command", code, &out, &err, ms);
    if !parsed.success {
        let msg = parsed.errors.first().cloned().unwrap_or_else(|| "无法拉取 Unity Editor 命令列表".to_string());
        return Err(msg);
    }
    let data = parsed.data.ok_or_else(|| "Unity CLI 未返回命令数据".to_string())?;
    if !data.get("commands").and_then(|c| c.as_array()).map(|a| !a.is_empty()).unwrap_or(false) {
        return Err("命令列表为空".to_string());
    }
    Ok(parse_live_command_catalog(project_root, data))
}

fn is_legacy_pipeline_v0(project_root: &str) -> bool {
    read_manifest_pipeline_version(Path::new(project_root))
        .map(|v| v.trim().starts_with("0."))
        .unwrap_or(false)
}

pub fn list_unity_live_commands(project_root: &str) -> Result<UnityLiveCommandCatalog, String> {
    let bin = require_unity_bin()?;
    let prefer_legacy = is_legacy_pipeline_v0(project_root);

    if prefer_legacy {
        if let Ok(cat) = fetch_live_commands_with_args(&bin, project_root, &[]) {
            return Ok(cat);
        }
        return fetch_live_commands_with_args(&bin, project_root, &["pipeline", "list_commands", "--detail", "full"]);
    }

    match fetch_live_commands_with_args(&bin, project_root, &["pipeline", "list_commands", "--detail", "full"]) {
        Ok(cat) => Ok(cat),
        Err(v1_err) => fetch_live_commands_with_args(&bin, project_root, &[]).map_err(|_| v1_err),
    }
}

fn build_live_command_args(project_root: &str, command_name: &str, params: Vec<UnityCmdParamArg>) -> Vec<String> {
    let mut owned_args = vec![
        "command".to_string(),
        "--project-path".to_string(),
        project_root.to_string(),
    ];
    for token in command_name.split_whitespace() {
        owned_args.push(token.to_string());
    }
    for p in params {
        let key = p.name.trim().trim_start_matches('-');
        if key.is_empty() {
            continue;
        }
        owned_args.push(format!("--{}", key));
        owned_args.push(p.value);
    }
    owned_args
}

pub fn execute_unity_live_command(
    project_root: &str,
    command_name: &str,
    params: Vec<UnityCmdParamArg>,
) -> Result<UnityCliExecResult, String> {
    let bin = require_unity_bin()?;
    let clean_cmd = command_name.trim();
    if clean_cmd.is_empty() {
        return Err("命令名不能为空".to_string());
    }
    let owned_args = build_live_command_args(project_root, clean_cmd, params);
    let arg_refs: Vec<&str> = owned_args.iter().map(|s| s.as_str()).collect();
    let (code, out, err, ms) = run_unity_bin(&bin, &arg_refs, true)?;
    Ok(parse_unity_json_result(clean_cmd, code, &out, &err, ms))
}

pub fn open_unity_project_cli(project_root: &str) -> Result<UnityCliExecResult, String> {
    let bin = require_unity_bin()?;
    let (code, out, err, ms) = run_unity_bin(&bin, &["open", project_root], true)?;
    Ok(parse_unity_json_result("open", code, &out, &err, ms))
}

pub fn close_unity_project_cli(project_root: &str) -> Result<UnityCliExecResult, String> {
    let bin = require_unity_bin()?;
    let (code, out, err, ms) = run_unity_bin(&bin, &["close", project_root], true)?;
    Ok(parse_unity_json_result("close", code, &out, &err, ms))
}

pub fn pipeline_install_or_upgrade_cli(project_root: &str, upgrade: bool) -> Result<UnityCliExecResult, String> {
    let bin = require_unity_bin()?;
    let sub = if upgrade { "upgrade" } else { "install" };
    let (code, out, err, ms) = run_unity_bin(
        &bin,
        &["pipeline", sub, "--project-path", project_root, "--no-skill"],
        true,
    )?;
    Ok(parse_unity_json_result(&format!("pipeline {}", sub), code, &out, &err, ms))
}

pub fn recompile_unity_cli(project_root: &str) -> Result<UnityCliExecResult, String> {
    let bin = require_unity_bin()?;
    let (code, out, err, ms) = run_unity_bin(&bin, &["recompile", "--project-path", project_root], true)?;
    Ok(parse_unity_json_result("recompile", code, &out, &err, ms))
}

pub fn run_unity_tests_cli(project_root: &str, mode: &str, live_connected: bool) -> Result<UnityCliExecResult, String> {
    let bin = require_unity_bin()?;
    if live_connected {
        let is_legacy = is_legacy_pipeline_v0(project_root);
        let is_play = mode.eq_ignore_ascii_case("playmode");
        let m = if is_play { "playmode" } else { "editor" };
        if is_legacy {
            let (code, out, err, ms) = run_unity_bin(
                &bin,
                &["command", "--project-path", project_root, "run_tests", "--mode", m],
                true,
            )?;
            Ok(parse_unity_json_result("command run_tests", code, &out, &err, ms))
        } else {
            let mut args = vec!["command", "--project-path", project_root, "test", "run", "--mode", m];
            if is_play {
                args.extend_from_slice(&["--async-tests", "true"]);
            }
            let (code, out, err, ms) = run_unity_bin(&bin, &args, true)?;
            Ok(parse_unity_json_result("test run", code, &out, &err, ms))
        }
    } else {
        let m = if mode.eq_ignore_ascii_case("playmode") { "PlayMode" } else { "EditMode" };
        let (code, out, err, ms) = run_unity_bin(&bin, &["test", project_root, "--mode", m], true)?;
        Ok(parse_unity_json_result("test", code, &out, &err, ms))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_semver_compatibility_checks() {
        assert!(!is_pipeline_version_compatible("0.4.0-exp.1"));
        assert!(!is_pipeline_version_compatible("0.5.9"));
        assert!(is_pipeline_version_compatible("0.6.0-exp.1"));
        assert!(is_pipeline_version_compatible("0.8.0-exp.1"));
        assert!(is_pipeline_version_compatible("1.0.1"));
    }

    #[test]
    fn parses_cli_json_envelope_and_raw_json_result() {
        let err_env = r#"{
          "success": false,
          "command": "command",
          "data": null,
          "errors": [{ "code": "COMMAND_FAILED", "message": "Pipeline too old" }],
          "warnings": ["slow scan"]
        }"#;
        let parsed = parse_unity_json_result("eval", 1, err_env, "", 45);
        assert!(!parsed.success);
        assert_eq!(parsed.exit_code, 1);
        assert_eq!(parsed.errors, vec!["[COMMAND_FAILED] Pipeline too old"]);
        assert_eq!(parsed.warnings, vec!["slow scan"]);

        let raw_result = r#"{"result": 2, "executionTimeMs": 12}"#;
        let raw_parsed = parse_unity_json_result("eval", 0, raw_result, "", 18);
        assert!(raw_parsed.success);
        assert_eq!(raw_parsed.data.as_ref().and_then(|d| d.get("result")).and_then(|v| v.as_i64()), Some(2));
    }

    #[test]
    fn cli_flags_precede_subcommand_and_split_multi_token_commands() {
        let cmd_args = build_live_command_args(
            "D:/Proj",
            "script eval",
            vec![UnityCmdParamArg {
                name: "--code".to_string(),
                value: "1+1".to_string(),
            }],
        );
        let cmd_refs: Vec<&str> = cmd_args.iter().map(|s| s.as_str()).collect();
        let full = build_unity_cli_args(&cmd_refs, true);
        let format_pos = full.iter().position(|x| x == "--format").unwrap();
        let command_pos = full.iter().position(|x| x == "command").unwrap();
        assert!(format_pos < command_pos);
        assert_eq!(
            full,
            vec![
                "--no-banner",
                "--no-color",
                "--non-interactive",
                "--format",
                "json",
                "command",
                "--project-path",
                "D:/Proj",
                "script",
                "eval",
                "--code",
                "1+1",
            ]
        );
    }

    #[test]
    fn parses_pipeline_v1_and_legacy_command_catalogs() {
        let payload = serde_json::json!({
            "commands": [
                {
                    "name": "start",
                    "command": "editor.playmode start",
                    "group": "editor.playmode",
                    "package": "Unity.Pipeline.Editor",
                    "description": "Enter Play Mode",
                    "schema": "{\"x-command-metadata\":{\"methodName\":\"Unity.Pipeline.Editor.PlayMode.Start\"}}",
                    "parameters": []
                },
                {
                    "name": "spawn_wave",
                    "command": "game.spawn_wave",
                    "group": "game",
                    "package": "Assembly-CSharp-Editor",
                    "description": "Custom wave command",
                    "schema": "{\"x-command-metadata\":{\"methodName\":\"GamePipelineCommands.SpawnWave\"}}",
                    "parameters": [
                        { "name": "count", "type": "Int32", "required": false, "description": "Count" }
                    ]
                }
            ]
        });
        let cat = parse_live_command_catalog("D:/Study", payload);
        assert_eq!(cat.commands.len(), 2);
        // Custom command sorts first
        assert_eq!(cat.commands[0].name, "game.spawn_wave");
        assert!(cat.commands[0].is_custom);
        assert_eq!(cat.commands[1].name, "editor.playmode start");
        assert!(!cat.commands[1].is_custom);
        assert_eq!(cat.commands[1].group, "editor.playmode");
    }

    #[test]
    fn resolves_bundled_sidecar_cli_first() {
        let res = resolve_unity_binary().expect("bundled unity sidecar should exist");
        assert_eq!(res.source, "bundled");
        assert!(res.path.contains("unity"));
    }
}
