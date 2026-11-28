use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::unity_scanner::{extract_meta_guid, normalize_rel, walk_files};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AsmdefNode {
    pub name: String,
    pub rel_path: String,
    pub guid: String,
    pub root_namespace: String,
    pub is_editor: bool,
    pub references: Vec<String>,
    pub raw_references: Vec<String>,
    pub external_refs: Vec<String>,
    pub script_count: usize,
    pub large_script_count: usize,
    pub total_cs_lines: usize,
    pub allow_unsafe: bool,
    pub auto_referenced: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AsmdefIssue {
    pub level: String,
    pub kind: String,
    pub title: String,
    pub message: String,
    pub asmdef_path: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AsmdefAnalysisResult {
    pub nodes: Vec<AsmdefNode>,
    pub edges: Vec<(String, String)>,
    pub cycles: Vec<Vec<String>>,
    pub issues: Vec<AsmdefIssue>,
    pub loose_script_count: usize,
    pub total_cs_lines: usize,
}

struct ParsedAsmdef {
    name: String,
    rel_path: String,
    dir_prefix: String,
    guid: String,
    root_namespace: String,
    is_editor: bool,
    raw_references: Vec<String>,
    allow_unsafe: bool,
    auto_referenced: bool,
}

fn parse_asmdef_json(rel_path: &str, guid: &str, text: &str) -> Option<ParsedAsmdef> {
    let val: Value = serde_json::from_str(text).ok()?;
    let stem = rel_path
        .rsplit('/')
        .next()
        .unwrap_or(rel_path)
        .trim_end_matches(".asmdef")
        .to_string();
    let name = val
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or(stem);
    let root_namespace = val
        .get("rootNamespace")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let platforms: Vec<String> = val
        .get("includePlatforms")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let is_editor = (!platforms.is_empty() && platforms.iter().all(|p| p == "Editor"))
        || rel_path.starts_with("Editor/")
        || rel_path.contains("/Editor/");
    let raw_references: Vec<String> = val
        .get("references")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let allow_unsafe = val.get("allowUnsafeCode").and_then(|v| v.as_bool()).unwrap_or(false);
    let auto_referenced = val.get("autoReferenced").and_then(|v| v.as_bool()).unwrap_or(true);
    let dir_prefix = rel_path.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();

    Some(ParsedAsmdef {
        name,
        rel_path: rel_path.to_string(),
        dir_prefix,
        guid: guid.to_string(),
        root_namespace,
        is_editor,
        raw_references,
        allow_unsafe,
        auto_referenced,
    })
}

fn detect_cycles(node_names: &[String], adj: &HashMap<String, Vec<String>>) -> Vec<Vec<String>> {
    let mut state: HashMap<&str, u8> = HashMap::new(); // 0=unvisited, 1=visiting, 2=done
    let mut stack: Vec<String> = Vec::new();
    let mut seen_signatures: HashSet<String> = HashSet::new();
    let mut cycles: Vec<Vec<String>> = Vec::new();

    fn dfs<'a>(
        u: &'a str,
        adj: &'a HashMap<String, Vec<String>>,
        state: &mut HashMap<&'a str, u8>,
        stack: &mut Vec<String>,
        seen_sigs: &mut HashSet<String>,
        out: &mut Vec<Vec<String>>,
    ) {
        state.insert(u, 1);
        stack.push(u.to_string());
        if let Some(neighbors) = adj.get(u) {
            for v in neighbors {
                let st = *state.get(v.as_str()).unwrap_or(&0);
                if st == 0 {
                    dfs(v.as_str(), adj, state, stack, seen_sigs, out);
                } else if st == 1 {
                    if let Some(pos) = stack.iter().position(|x| x == v) {
                        let raw_cycle: Vec<String> = stack[pos..].to_vec();
                        if let Some((min_idx, _)) = raw_cycle.iter().enumerate().min_by(|a, b| a.1.cmp(b.1)) {
                            let mut rotated = Vec::with_capacity(raw_cycle.len() + 1);
                            rotated.extend_from_slice(&raw_cycle[min_idx..]);
                            rotated.extend_from_slice(&raw_cycle[..min_idx]);
                            let sig = rotated.join("->");
                            if seen_sigs.insert(sig) {
                                let mut closed = rotated;
                                closed.push(closed[0].clone());
                                out.push(closed);
                            }
                        }
                    }
                }
            }
        }
        stack.pop();
        state.insert(u, 2);
    }

    for n in node_names {
        if *state.get(n.as_str()).unwrap_or(&0) == 0 {
            dfs(n.as_str(), adj, &mut state, &mut stack, &mut seen_signatures, &mut cycles);
        }
    }
    cycles
}

pub fn analyze_asmdef_in_project(root: &Path) -> Result<AsmdefAnalysisResult, String> {
    let assets_dir = root.join("Assets");
    if !assets_dir.exists() {
        return Err("未找到 Assets 目录".to_string());
    }

    let mut all_files = Vec::new();
    walk_files(&assets_dir, &mut all_files);

    let mut parsed_list: Vec<ParsedAsmdef> = Vec::new();
    let mut cs_entries: Vec<(String, usize)> = Vec::new();

    for p in &all_files {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "asmdef" {
            let rel_path = normalize_rel(root, p);
            let meta_path = PathBuf::from(format!("{}.meta", p.to_string_lossy()));
            let guid = extract_meta_guid(&meta_path).unwrap_or_default();
            if let Ok(text) = fs::read_to_string(p) {
                if let Some(item) = parse_asmdef_json(&rel_path, &guid, &text) {
                    parsed_list.push(item);
                }
            }
        } else if ext == "cs" {
            let rel_path = normalize_rel(root, p);
            let lines = fs::read_to_string(p).map(|t| t.lines().count()).unwrap_or(0);
            cs_entries.push((rel_path, lines));
        }
    }

    Ok(analyze_asmdef_entries(parsed_list, cs_entries))
}

fn analyze_asmdef_entries(parsed_list: Vec<ParsedAsmdef>, cs_entries: Vec<(String, usize)>) -> AsmdefAnalysisResult {
    let mut guid_to_name: HashMap<String, String> = HashMap::new();
    let mut name_set: HashSet<String> = HashSet::new();
    let mut is_editor_map: HashMap<String, bool> = HashMap::new();
    let mut path_map: HashMap<String, String> = HashMap::new();

    for p in &parsed_list {
        if !p.guid.is_empty() {
            guid_to_name.insert(p.guid.to_lowercase(), p.name.clone());
        }
        name_set.insert(p.name.clone());
        is_editor_map.insert(p.name.clone(), p.is_editor);
        path_map.insert(p.name.clone(), p.rel_path.clone());
    }

    // 统计每个 .cs 文件归属的最长前缀 .asmdef
    let mut script_counts: HashMap<String, (usize, usize, usize)> = HashMap::new();
    let mut loose_script_count = 0usize;
    let mut total_cs_lines = 0usize;

    for (cs_rel, line_cnt) in &cs_entries {
        total_cs_lines += *line_cnt;
        let cs_dir = cs_rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let mut best_owner: Option<(&str, usize)> = None;
        for p in &parsed_list {
            let matches = cs_dir == p.dir_prefix || cs_dir.starts_with(&format!("{}/", p.dir_prefix));
            if matches {
                let len = p.dir_prefix.len();
                if best_owner.map(|(_, bl)| len > bl).unwrap_or(true) {
                    best_owner = Some((p.name.as_str(), len));
                }
            }
        }
        if let Some((owner, _)) = best_owner {
            let entry = script_counts.entry(owner.to_string()).or_insert((0, 0, 0));
            entry.0 += 1;
            if *line_cnt >= 400 {
                entry.1 += 1;
            }
            entry.2 += *line_cnt;
        } else {
            loose_script_count += 1;
        }
    }

    let mut nodes: Vec<AsmdefNode> = Vec::new();
    let mut edges: Vec<(String, String)> = Vec::new();
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    let mut issues: Vec<AsmdefIssue> = Vec::new();

    for p in &parsed_list {
        let mut local_refs = Vec::new();
        let mut external_refs = Vec::new();

        for r in &p.raw_references {
            let resolved_local = if let Some(rest) = r.strip_prefix("GUID:").or_else(|| r.strip_prefix("guid:")) {
                guid_to_name.get(&rest.trim().to_lowercase()).cloned()
            } else if name_set.contains(r) {
                Some(r.clone())
            } else {
                None
            };

            if let Some(target_name) = resolved_local {
                if !local_refs.contains(&target_name) {
                    local_refs.push(target_name.clone());
                    edges.push((p.name.clone(), target_name.clone()));
                    adj.entry(p.name.clone()).or_default().push(target_name.clone());
                }
                // Runtime -> Editor 边界违规检测
                if !p.is_editor && *is_editor_map.get(&target_name).unwrap_or(&false) {
                    issues.push(AsmdefIssue {
                        level: "error".to_string(),
                        kind: "boundary".to_string(),
                        title: format!("Runtime 引用了 Editor 程序集：{} → {}", p.name, target_name),
                        message: "非 Editor 程序集引用仅限 Editor 平台的程序集会导致正式打包构建失败。".to_string(),
                        asmdef_path: p.rel_path.clone(),
                    });
                }
            } else {
                let label = if let Some(rest) = r.strip_prefix("GUID:").or_else(|| r.strip_prefix("guid:")) {
                    format!("Package/外部 ({})", &rest[..rest.len().min(8)])
                } else {
                    r.clone()
                };
                external_refs.push(label);
            }
        }

        let (script_count, large_script_count, asm_lines) = script_counts.get(&p.name).copied().unwrap_or((0, 0, 0));
        if large_script_count > 0 {
            issues.push(AsmdefIssue {
                level: "info".to_string(),
                kind: "unmodularized".to_string(),
                title: format!("{} 包含 {} 个超过 400 行的较大脚本", p.name, large_script_count),
                message: "建议检查职责拆分以保持模块边界清晰。".to_string(),
                asmdef_path: p.rel_path.clone(),
            });
        }

        nodes.push(AsmdefNode {
            name: p.name.clone(),
            rel_path: p.rel_path.clone(),
            guid: p.guid.clone(),
            root_namespace: p.root_namespace.clone(),
            is_editor: p.is_editor,
            references: local_refs,
            raw_references: p.raw_references.clone(),
            external_refs,
            script_count,
            large_script_count,
            total_cs_lines: asm_lines,
            allow_unsafe: p.allow_unsafe,
            auto_referenced: p.auto_referenced,
        });
    }

    nodes.sort_by(|a, b| (a.is_editor, a.name.to_lowercase()).cmp(&(b.is_editor, b.name.to_lowercase())));
    let node_names: Vec<String> = nodes.iter().map(|n| n.name.clone()).collect();
    let cycles = detect_cycles(&node_names, &adj);

    for cyc in &cycles {
        let first_path = path_map.get(&cyc[0]).cloned().unwrap_or_default();
        issues.insert(
            0,
            AsmdefIssue {
                level: "error".to_string(),
                kind: "cycle".to_string(),
                title: format!("检测到程序集循环依赖：{}", cyc.join(" → ")),
                message: "Unity 不允许程序集之间存在闭环引用，需下沉公共接口或合并模块。".to_string(),
                asmdef_path: first_path,
            },
        );
    }

    if !nodes.is_empty() && loose_script_count > 30 {
        issues.push(AsmdefIssue {
            level: "warn".to_string(),
            kind: "unmodularized".to_string(),
            title: format!("仍有 {} 个 .cs 脚本散落在全局 Assembly-CSharp 中", loose_script_count),
            message: "已启用 .asmdef 模块化但大量脚本仍处于默认全局程序集，每次改代码都会全量重编。".to_string(),
            asmdef_path: "Assets".to_string(),
        });
    }

    AsmdefAnalysisResult {
        nodes,
        edges,
        cycles,
        issues,
        loose_script_count,
        total_cs_lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cycles_guid_refs_and_runtime_to_editor_violation() {
        let a_json = r#"{"name":"Game.Core","references":["GUID:22222222222222222222222222222222"]}"#;
        let b_json = r#"{"name":"Game.Combat","references":["Game.Core","Game.EditorTools"]}"#;
        let e_json = r#"{"name":"Game.EditorTools","includePlatforms":["Editor"],"references":["Game.Core"]}"#;

        let parsed = vec![
            parse_asmdef_json("Assets/Core/Game.Core.asmdef", "11111111111111111111111111111111", a_json).unwrap(),
            parse_asmdef_json("Assets/Combat/Game.Combat.asmdef", "22222222222222222222222222222222", b_json).unwrap(),
            parse_asmdef_json("Assets/Editor/Game.EditorTools.asmdef", "33333333333333333333333333333333", e_json).unwrap(),
        ];
        let cs = vec![
            ("Assets/Core/A.cs".to_string(), 120),
            ("Assets/Combat/B.cs".to_string(), 450),
            ("Assets/Loose/Outside.cs".to_string(), 40),
        ];

        let res = analyze_asmdef_entries(parsed, cs);
        assert_eq!(res.nodes.len(), 3);
        assert_eq!(res.loose_script_count, 1);
        assert_eq!(res.total_cs_lines, 610);
        assert!(!res.cycles.is_empty());
        assert!(res.issues.iter().any(|i| i.kind == "cycle"));
        assert!(res.issues.iter().any(|i| i.kind == "boundary" && i.title.contains("Game.Combat")));

        let combat = res.nodes.iter().find(|n| n.name == "Game.Combat").unwrap();
        assert_eq!(combat.script_count, 1);
        assert_eq!(combat.large_script_count, 1);
    }
}
