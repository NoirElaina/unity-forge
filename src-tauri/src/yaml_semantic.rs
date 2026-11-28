use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticProp {
    pub key: String,
    pub value: String,
    pub resolved_ref: Option<String>,
    pub ref_kind: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticComponent {
    pub file_id: String,
    pub kind: String,
    pub script_path: Option<String>,
    pub props: Vec<SemanticProp>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticHierarchyNode {
    pub file_id: String,
    pub name: String,
    pub node_kind: String,
    pub active: bool,
    pub tag: String,
    pub layer: String,
    pub prefab_source: Option<String>,
    pub components: Vec<SemanticComponent>,
    pub children: Vec<SemanticHierarchyNode>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticInspectResult {
    pub rel_path: String,
    pub is_yaml: bool,
    pub raw_lines: usize,
    pub clean_lines: usize,
    pub reduction_pct: u8,
    pub object_count: usize,
    pub tree: Vec<SemanticHierarchyNode>,
    pub ai_clean_yaml: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticPropDiff {
    pub key: String,
    pub change_type: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticNodeDiff {
    pub file_id: String,
    pub node_name: String,
    pub component_kind: String,
    pub change_type: String,
    pub prop_diffs: Vec<SemanticPropDiff>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SemanticDiffResult {
    pub rel_path: String,
    pub is_unity_yaml: bool,
    pub git_status: String,
    pub summary: String,
    pub node_diffs: Vec<SemanticNodeDiff>,
    pub raw_diff: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SmartMergeStatus {
    pub has_git_repo: bool,
    pub gitattributes_configured: bool,
    pub missing_extensions: Vec<String>,
    pub git_driver_configured: bool,
    pub unity_yaml_merge_path: Option<String>,
    pub recommended_git_config: String,
}

#[derive(Debug, Clone)]
struct RawYamlBlock {
    file_id: String,
    root_type: String,
    fields: Vec<(String, String)>,
    list_items: Vec<(String, Vec<String>)>,
    raw_body_lines: Vec<String>,
}

const NOISE_KEYS: &[&str] = &[
    "m_ObjectHideFlags",
    "m_CorrespondingSourceObject",
    "m_PrefabInstance",
    "m_PrefabAsset",
    "m_GameObject",
    "m_EditorHideFlags",
    "m_EditorClassIdentifier",
    "serializedVersion",
    "m_Father",
    "m_Children",
    "m_Component",
    "m_RootOrder",
    "m_ConstrainProportionsScale",
];

fn is_noise_key(key: &str) -> bool {
    NOISE_KEYS.iter().any(|&k| k == key)
}

pub fn is_unity_yaml_text(text: &str) -> bool {
    let trimmed = text.trim_start_matches('\u{feff}');
    trimmed.starts_with("%YAML") || trimmed.contains("--- !u!")
}

fn parse_header_file_id(line: &str) -> Option<String> {
    let amp = line.find('&')?;
    let rest = line[amp + 1..].trim();
    let id = rest.split_whitespace().next()?;
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

fn parse_yaml_blocks(text: &str) -> Vec<RawYamlBlock> {
    let mut blocks = Vec::new();
    let mut cur: Option<RawYamlBlock> = None;
    let mut cur_sub_key: Option<String> = None;
    let mut cur_sub_lines: Vec<String> = Vec::new();

    let flush_sub = |block: &mut RawYamlBlock, key_opt: &mut Option<String>, buf: &mut Vec<String>| {
        if let Some(k) = key_opt.take() {
            if !buf.is_empty() {
                block.list_items.push((k, std::mem::take(buf)));
            }
        }
    };

    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with("%YAML") || trimmed.starts_with("%TAG") || trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("--- !u!") {
            if let Some(mut prev) = cur.take() {
                flush_sub(&mut prev, &mut cur_sub_key, &mut cur_sub_lines);
                blocks.push(prev);
            }
            if let Some(file_id) = parse_header_file_id(trimmed) {
                cur = Some(RawYamlBlock {
                    file_id,
                    root_type: String::new(),
                    fields: Vec::new(),
                    list_items: Vec::new(),
                    raw_body_lines: Vec::new(),
                });
            }
            continue;
        }

        let Some(block) = cur.as_mut() else {
            continue;
        };
        if block.root_type.is_empty() && !raw.starts_with(' ') && trimmed.ends_with(':') {
            block.root_type = trimmed.trim_end_matches(':').to_string();
            continue;
        }
        block.raw_body_lines.push(raw.to_string());

        let is_top_field = raw.starts_with("  ") && !raw.starts_with("    ") && !raw.starts_with("  -");
        if is_top_field {
            flush_sub(block, &mut cur_sub_key, &mut cur_sub_lines);
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim().to_string();
                let val = v.trim().trim_matches('"').to_string();
                if val.is_empty() {
                    cur_sub_key = Some(key);
                } else {
                    block.fields.push((key, val));
                }
            }
        } else if cur_sub_key.is_some() {
            cur_sub_lines.push(trimmed.to_string());
        }
    }

    if let Some(mut prev) = cur.take() {
        flush_sub(&mut prev, &mut cur_sub_key, &mut cur_sub_lines);
        blocks.push(prev);
    }
    blocks
}

fn extract_inline_ref(val: &str) -> (Option<String>, Option<String>) {
    let trimmed = val.trim();
    if !trimmed.contains("fileID:") {
        return (None, None);
    }
    let file_id = trimmed.find("fileID:").map(|pos| {
        trimmed[pos + 7..]
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '-')
            .collect::<String>()
    });
    let guid = trimmed.find("guid:").map(|pos| {
        trimmed[pos + 5..]
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect::<String>()
    });
    (file_id, guid.filter(|g| g.len() == 32))
}

fn format_inline_value(
    val: &str,
    guid_map: &HashMap<String, String>,
    local_labels: &HashMap<String, String>,
) -> (String, Option<String>, Option<String>) {
    let (file_id_opt, guid_opt) = extract_inline_ref(val);
    if let Some(guid) = guid_opt {
        if guid.starts_with("0000000000000000") {
            return ("Unity 内置资源".to_string(), None, Some("builtin".to_string()));
        }
        if let Some(rel) = guid_map.get(&guid) {
            let short = rel.split('/').last().unwrap_or(rel);
            let kind = if rel.ends_with(".cs") {
                "script"
            } else if rel.ends_with(".asset") {
                "so"
            } else {
                "asset"
            };
            return (format!("{} ({})", short, rel), Some(rel.clone()), Some(kind.to_string()));
        }
        return (format!("外部/Package ({})", &guid[..8]), None, Some("external".to_string()));
    }
    if let Some(fid) = file_id_opt {
        if fid == "0" {
            return ("None".to_string(), None, None);
        }
        if let Some(label) = local_labels.get(&fid) {
            return (format!("-> {} (#{})", label, fid), None, Some("local".to_string()));
        }
        return (format!("-> 本地引用 (#{})", fid), None, Some("local".to_string()));
    }
    (val.to_string(), None, None)
}

fn find_field<'a>(block: &'a RawYamlBlock, key: &str) -> Option<&'a str> {
    block.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn parse_component_ids(block: &RawYamlBlock) -> Vec<String> {
    let mut out = Vec::new();
    for (k, lines) in &block.list_items {
        if k == "m_Component" {
            for l in lines {
                if let (Some(fid), None) = extract_inline_ref(l) {
                    if !fid.is_empty() && fid != "0" {
                        out.push(fid);
                    }
                }
            }
        }
    }
    out
}

fn parse_children_ids(block: &RawYamlBlock) -> Vec<String> {
    let mut out = Vec::new();
    for (k, lines) in &block.list_items {
        if k == "m_Children" {
            for l in lines {
                if let (Some(fid), None) = extract_inline_ref(l) {
                    if !fid.is_empty() && fid != "0" {
                        out.push(fid);
                    }
                }
            }
        }
    }
    out
}

fn parse_prefab_modifications(
    block: &RawYamlBlock,
    guid_map: &HashMap<String, String>,
    local_labels: &HashMap<String, String>,
) -> (Option<String>, Option<String>, Vec<SemanticProp>) {
    let mut parent_fid = None;
    let mut source_prefab = None;
    let mut props = Vec::new();
    let mut cur_path: Option<String> = None;
    let mut cur_val: Option<String> = None;
    let mut cur_obj_ref: Option<String> = None;

    if let Some((_, guid_opt)) = find_field(block, "m_SourcePrefab").map(extract_inline_ref) {
        if let Some(g) = guid_opt {
            source_prefab = guid_map.get(&g).cloned().or_else(|| Some(format!("GUID:{}", &g[..8])));
        }
    }

    let push_mod = |props: &mut Vec<SemanticProp>, path_opt: &mut Option<String>, val_opt: &mut Option<String>, obj_opt: &mut Option<String>| {
        if let Some(p) = path_opt.take() {
            let raw_v = val_opt.take().or_else(|| obj_opt.take()).unwrap_or_else(|| "\"\"".to_string());
            let (display, resolved, kind) = format_inline_value(&raw_v, guid_map, local_labels);
            props.push(SemanticProp {
                key: format!("覆写 {}", p),
                value: display,
                resolved_ref: resolved,
                ref_kind: kind,
            });
        }
        *val_opt = None;
        *obj_opt = None;
    };

    for raw in &block.raw_body_lines {
        let t = raw.trim();
        if let Some(rest) = t.strip_prefix("m_TransformParent:") {
            let (fid, _) = extract_inline_ref(rest);
            if fid.as_deref() != Some("0") {
                parent_fid = fid;
            }
        } else if let Some(rest) = t.strip_prefix("- target:") {
            push_mod(&mut props, &mut cur_path, &mut cur_val, &mut cur_obj_ref);
            let _ = rest;
        } else if let Some(rest) = t.strip_prefix("propertyPath:") {
            cur_path = Some(rest.trim().to_string());
        } else if let Some(rest) = t.strip_prefix("value:") {
            let v = rest.trim().to_string();
            cur_val = Some(if v.is_empty() { "\"\"".to_string() } else { v });
        } else if let Some(rest) = t.strip_prefix("objectReference:") {
            let v = rest.trim();
            if !v.contains("fileID: 0") {
                cur_obj_ref = Some(v.to_string());
            }
        }
    }
    push_mod(&mut props, &mut cur_path, &mut cur_val, &mut cur_obj_ref);

    if props.len() > 24 {
        let extra = props.len() - 24;
        props.truncate(24);
        props.push(SemanticProp {
            key: "...".to_string(),
            value: format!("另有 {} 项覆写已折叠", extra),
            resolved_ref: None,
            ref_kind: None,
        });
    }
    (parent_fid, source_prefab, props)
}

fn build_local_labels(blocks: &[RawYamlBlock], guid_map: &HashMap<String, String>) -> HashMap<String, String> {
    let mut go_names: HashMap<String, String> = HashMap::new();
    for b in blocks {
        if b.root_type == "GameObject" {
            let name = find_field(b, "m_Name").unwrap_or("GameObject").to_string();
            go_names.insert(b.file_id.clone(), name);
        }
    }

    let mut labels = HashMap::new();
    for b in blocks {
        let label = if b.root_type == "GameObject" {
            find_field(b, "m_Name").unwrap_or("GameObject").to_string()
        } else if b.root_type == "MonoBehaviour" {
            let script = find_field(b, "m_Script")
                .and_then(|v| extract_inline_ref(v).1)
                .and_then(|g| guid_map.get(&g))
                .and_then(|p| p.split('/').last())
                .map(|f| f.trim_end_matches(".cs").to_string())
                .unwrap_or_else(|| "MonoBehaviour".to_string());
            if let Some(go_fid) = find_field(b, "m_GameObject").and_then(|v| extract_inline_ref(v).0) {
                if let Some(gon) = go_names.get(&go_fid) {
                    format!("{}.{}", gon, script)
                } else {
                    script
                }
            } else {
                find_field(b, "m_Name").map(|s| s.to_string()).unwrap_or(script)
            }
        } else if let Some(go_fid) = find_field(b, "m_GameObject").and_then(|v| extract_inline_ref(v).0) {
            if let Some(gon) = go_names.get(&go_fid) {
                format!("{}.{}", gon, b.root_type)
            } else {
                b.root_type.clone()
            }
        } else {
            find_field(b, "m_Name")
                .map(|s| format!("{} ({})", s, b.root_type))
                .unwrap_or_else(|| b.root_type.clone())
        };
        labels.insert(b.file_id.clone(), label);
    }
    labels
}

fn build_component(
    block: &RawYamlBlock,
    guid_map: &HashMap<String, String>,
    local_labels: &HashMap<String, String>,
) -> SemanticComponent {
    let mut kind = block.root_type.clone();
    let mut script_path = None;
    let mut props = Vec::new();

    if block.root_type == "MonoBehaviour" {
        if let Some((_, Some(g))) = find_field(block, "m_Script").map(extract_inline_ref) {
            if let Some(path) = guid_map.get(&g) {
                script_path = Some(path.clone());
                let short = path.split('/').last().unwrap_or(path).trim_end_matches(".cs");
                kind = short.to_string();
            } else if g.starts_with("0000000000000000") {
                kind = "Unity Builtin Behaviour".to_string();
            } else {
                kind = format!("MissingScript ({})", &g[..8]);
            }
        }
    }

    for (k, v) in &block.fields {
        if is_noise_key(k) || k == "m_Script" {
            continue;
        }
        if matches!(k.as_str(), "m_Name" | "m_Layer" | "m_TagString" | "m_IsActive") && block.root_type == "GameObject" {
            continue;
        }
        let (display, resolved, rkind) = format_inline_value(v, guid_map, local_labels);
        props.push(SemanticProp {
            key: k.clone(),
            value: display,
            resolved_ref: resolved,
            ref_kind: rkind,
        });
    }

    for (k, lines) in &block.list_items {
        if is_noise_key(k) {
            continue;
        }
        let summary = if lines.len() <= 3 {
            lines
                .iter()
                .map(|l| format_inline_value(l, guid_map, local_labels).0)
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            format!("[{} 项结构/元素]", lines.len())
        };
        props.push(SemanticProp {
            key: k.clone(),
            value: summary,
            resolved_ref: None,
            ref_kind: None,
        });
    }

    SemanticComponent {
        file_id: block.file_id.clone(),
        kind,
        script_path,
        props,
    }
}

fn build_go_hierarchy_recursive(
    go_fid: &str,
    blocks_by_id: &HashMap<&str, &RawYamlBlock>,
    go_to_tr: &HashMap<&str, &str>,
    tr_to_go: &HashMap<&str, &str>,
    prefabs_by_parent_tr: &HashMap<String, Vec<&RawYamlBlock>>,
    guid_map: &HashMap<String, String>,
    local_labels: &HashMap<String, String>,
    visited: &mut HashSet<String>,
) -> Option<SemanticHierarchyNode> {
    if !visited.insert(go_fid.to_string()) {
        return None;
    }
    let go_block = blocks_by_id.get(go_fid)?;
    let name = find_field(go_block, "m_Name").unwrap_or("GameObject").to_string();
    let active = find_field(go_block, "m_IsActive").map(|v| v != "0").unwrap_or(true);
    let tag = find_field(go_block, "m_TagString").unwrap_or("Untagged").to_string();
    let layer = find_field(go_block, "m_Layer").unwrap_or("0").to_string();

    let mut components = Vec::new();
    for cid in parse_component_ids(go_block) {
        if let Some(cblock) = blocks_by_id.get(cid.as_str()) {
            components.push(build_component(cblock, guid_map, local_labels));
        }
    }

    let mut children = Vec::new();
    if let Some(&tr_fid) = go_to_tr.get(go_fid) {
        if let Some(tr_block) = blocks_by_id.get(tr_fid) {
            for child_tr_id in parse_children_ids(tr_block) {
                if let Some(&child_go_id) = tr_to_go.get(child_tr_id.as_str()) {
                    if let Some(child_node) = build_go_hierarchy_recursive(
                        child_go_id,
                        blocks_by_id,
                        go_to_tr,
                        tr_to_go,
                        prefabs_by_parent_tr,
                        guid_map,
                        local_labels,
                        visited,
                    ) {
                        children.push(child_node);
                    }
                }
            }
        }
        if let Some(prefabs) = prefabs_by_parent_tr.get(tr_fid) {
            for pb in prefabs {
                let (_, source_prefab, mod_props) = parse_prefab_modifications(pb, guid_map, local_labels);
                let pname = source_prefab
                    .as_deref()
                    .and_then(|p| p.split('/').last())
                    .map(|s| s.trim_end_matches(".prefab").to_string())
                    .unwrap_or_else(|| "PrefabInstance".to_string());
                children.push(SemanticHierarchyNode {
                    file_id: pb.file_id.clone(),
                    name: pname,
                    node_kind: "PrefabInstance".to_string(),
                    active: true,
                    tag: String::new(),
                    layer: String::new(),
                    prefab_source: source_prefab,
                    components: vec![SemanticComponent {
                        file_id: pb.file_id.clone(),
                        kind: "Prefab 覆写参数".to_string(),
                        script_path: None,
                        props: mod_props,
                    }],
                    children: Vec::new(),
                });
            }
        }
    }

    Some(SemanticHierarchyNode {
        file_id: go_block.file_id.clone(),
        name,
        node_kind: "GameObject".to_string(),
        active,
        tag,
        layer,
        prefab_source: None,
        components,
        children,
    })
}

fn format_ai_nodes(nodes: &[SemanticHierarchyNode], depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    for node in nodes {
        if node.node_kind == "GameObject" {
            let mut meta = Vec::new();
            if !node.active {
                meta.push("inactive".to_string());
            }
            if !node.tag.is_empty() && node.tag != "Untagged" {
                meta.push(format!("Tag:{}", node.tag));
            }
            if !node.layer.is_empty() && node.layer != "0" {
                meta.push(format!("Layer:{}", node.layer));
            }
            let suffix = if meta.is_empty() {
                String::new()
            } else {
                format!(" [{}]", meta.join(", "))
            };
            out.push_str(&format!("{}GameObject \"{}\"{}\n", indent, node.name, suffix));
        } else if node.node_kind == "PrefabInstance" {
            let src = node.prefab_source.as_deref().unwrap_or("UnknownPrefab");
            out.push_str(&format!("{}PrefabInstance \"{}\" ({})\n", indent, node.name, src));
        } else {
            out.push_str(&format!("{}{} \"{}\"\n", indent, node.node_kind, node.name));
        }

        for comp in &node.components {
            if let Some(sp) = &comp.script_path {
                out.push_str(&format!("{}  {} ({}):\n", indent, comp.kind, sp));
            } else {
                out.push_str(&format!("{}  {}:\n", indent, comp.kind));
            }
            for prop in &comp.props {
                out.push_str(&format!("{}    {}: {}\n", indent, prop.key, prop.value));
            }
        }

        if !node.children.is_empty() {
            format_ai_nodes(&node.children, depth + 1, out);
        }
    }
}

pub fn inspect_unity_yaml_semantic(
    rel_path: &str,
    content: &str,
    guid_map: &HashMap<String, String>,
) -> SemanticInspectResult {
    let raw_lines = content.lines().count();
    if !is_unity_yaml_text(content) {
        return SemanticInspectResult {
            rel_path: rel_path.to_string(),
            is_yaml: false,
            raw_lines,
            clean_lines: 0,
            reduction_pct: 0,
            object_count: 0,
            tree: Vec::new(),
            ai_clean_yaml: "非 Unity Text YAML 文件（可能是脚本、二进制文件或 JSON/Shader）。".to_string(),
        };
    }

    let blocks = parse_yaml_blocks(content);
    let local_labels = build_local_labels(&blocks, guid_map);
    let blocks_by_id: HashMap<&str, &RawYamlBlock> = blocks.iter().map(|b| (b.file_id.as_str(), b)).collect();

    let mut go_to_tr: HashMap<&str, &str> = HashMap::new();
    let mut tr_to_go: HashMap<&str, &str> = HashMap::new();
    let mut root_go_ids: Vec<&str> = Vec::new();
    let mut prefabs_by_parent_tr: HashMap<String, Vec<&RawYamlBlock>> = HashMap::new();
    let mut root_prefabs: Vec<&RawYamlBlock> = Vec::new();

    for b in &blocks {
        if matches!(b.root_type.as_str(), "Transform" | "RectTransform") {
            if let Some(go_fid) = find_field(b, "m_GameObject").and_then(|v| extract_inline_ref(v).0) {
                if go_fid != "0" {
                    go_to_tr.insert(blocks_by_id.get(go_fid.as_str()).map(|x| x.file_id.as_str()).unwrap_or(""), b.file_id.as_str());
                    tr_to_go.insert(b.file_id.as_str(), blocks_by_id.get(go_fid.as_str()).map(|x| x.file_id.as_str()).unwrap_or(""));
                    let father_fid = find_field(b, "m_Father").and_then(|v| extract_inline_ref(v).0).unwrap_or_else(|| "0".to_string());
                    if father_fid == "0" || !blocks_by_id.contains_key(father_fid.as_str()) {
                        if let Some(gb) = blocks_by_id.get(go_fid.as_str()) {
                            root_go_ids.push(gb.file_id.as_str());
                        }
                    }
                }
            }
        } else if b.root_type == "PrefabInstance" {
            let (parent_fid, _, _) = parse_prefab_modifications(b, guid_map, &local_labels);
            if let Some(pfid) = parent_fid.filter(|id| blocks_by_id.contains_key(id.as_str())) {
                prefabs_by_parent_tr.entry(pfid).or_default().push(b);
            } else {
                root_prefabs.push(b);
            }
        }
    }

    let mut tree = Vec::new();
    let mut visited = HashSet::new();
    for go_id in root_go_ids {
        if go_id.is_empty() {
            continue;
        }
        if let Some(node) = build_go_hierarchy_recursive(
            go_id,
            &blocks_by_id,
            &go_to_tr,
            &tr_to_go,
            &prefabs_by_parent_tr,
            guid_map,
            &local_labels,
            &mut visited,
        ) {
            tree.push(node);
        }
    }

    for pb in root_prefabs {
        let (_, source_prefab, mod_props) = parse_prefab_modifications(pb, guid_map, &local_labels);
        let pname = source_prefab
            .as_deref()
            .and_then(|p| p.split('/').last())
            .map(|s| s.trim_end_matches(".prefab").to_string())
            .unwrap_or_else(|| "PrefabInstance".to_string());
        tree.push(SemanticHierarchyNode {
            file_id: pb.file_id.clone(),
            name: pname,
            node_kind: "PrefabInstance".to_string(),
            active: true,
            tag: String::new(),
            layer: String::new(),
            prefab_source: source_prefab,
            components: vec![SemanticComponent {
                file_id: pb.file_id.clone(),
                kind: "Prefab 覆写参数".to_string(),
                script_path: None,
                props: mod_props,
            }],
            children: Vec::new(),
        });
    }

    // 处理独立资源（如 ScriptableObject .asset、Material .mat、AnimatorController 等无 GameObject 节点）
    if tree.is_empty() {
        for b in &blocks {
            if b.root_type.is_empty() {
                continue;
            }
            let comp = build_component(b, guid_map, &local_labels);
            let name = find_field(b, "m_Name")
                .map(|s| s.to_string())
                .unwrap_or_else(|| rel_path.split('/').last().unwrap_or(rel_path).to_string());
            tree.push(SemanticHierarchyNode {
                file_id: b.file_id.clone(),
                name,
                node_kind: "Asset".to_string(),
                active: true,
                tag: String::new(),
                layer: String::new(),
                prefab_source: None,
                components: vec![comp],
                children: Vec::new(),
            });
        }
    }

    let mut body = String::new();
    format_ai_nodes(&tree, 0, &mut body);
    let clean_body_lines = body.lines().count();
    let reduction_pct = if raw_lines > 0 && raw_lines > clean_body_lines {
        (((raw_lines - clean_body_lines) as f64 / raw_lines as f64) * 100.0).round() as u8
    } else {
        0
    };
    let ai_clean_yaml = format!(
        "# Unity 语义上下文: {} (原始 {} 行 -> 清洗后 {} 行, 精简 {}%)\n{}",
        rel_path, raw_lines, clean_body_lines, reduction_pct, body
    );

    SemanticInspectResult {
        rel_path: rel_path.to_string(),
        is_yaml: true,
        raw_lines,
        clean_lines: clean_body_lines,
        reduction_pct,
        object_count: blocks.len(),
        tree,
        ai_clean_yaml,
    }
}

fn block_prop_map(
    block: &RawYamlBlock,
    guid_map: &HashMap<String, String>,
    local_labels: &HashMap<String, String>,
) -> (String, String, BTreeMap<String, String>) {
    let comp = build_component(block, guid_map, local_labels);
    let mut props = BTreeMap::new();

    if block.root_type == "GameObject" {
        for k in ["m_Name", "m_IsActive", "m_TagString", "m_Layer"] {
            if let Some(v) = find_field(block, k) {
                props.insert(k.to_string(), v.to_string());
            }
        }
        return (
            find_field(block, "m_Name").unwrap_or("GameObject").to_string(),
            "GameObject".to_string(),
            props,
        );
    }

    if block.root_type == "PrefabInstance" {
        let (_, src, mod_props) = parse_prefab_modifications(block, guid_map, local_labels);
        let node_name = src.unwrap_or_else(|| "PrefabInstance".to_string());
        for p in mod_props {
            props.insert(p.key, p.value);
        }
        return (node_name, "PrefabInstance".to_string(), props);
    }

    let node_name = find_field(block, "m_GameObject")
        .and_then(|v| extract_inline_ref(v).0)
        .and_then(|fid| local_labels.get(&fid).cloned())
        .or_else(|| find_field(block, "m_Name").map(|s| s.to_string()))
        .unwrap_or_else(|| "RootAsset".to_string());

    for p in comp.props {
        props.insert(p.key, p.value);
    }
    (node_name, comp.kind, props)
}

pub fn diff_semantic_yaml(
    rel_path: &str,
    old_text: &str,
    new_text: &str,
    git_status: &str,
    raw_diff: String,
    guid_map: &HashMap<String, String>,
) -> SemanticDiffResult {
    let is_yaml = is_unity_yaml_text(old_text) || is_unity_yaml_text(new_text);
    if !is_yaml {
        return SemanticDiffResult {
            rel_path: rel_path.to_string(),
            is_unity_yaml: false,
            git_status: git_status.to_string(),
            summary: "非 UnityYAML 文本文件，展示原始行差异".to_string(),
            node_diffs: Vec::new(),
            raw_diff,
        };
    }

    let old_blocks = parse_yaml_blocks(old_text);
    let new_blocks = parse_yaml_blocks(new_text);
    let old_labels = build_local_labels(&old_blocks, guid_map);
    let new_labels = build_local_labels(&new_blocks, guid_map);

    let old_map: HashMap<&str, &RawYamlBlock> = old_blocks.iter().map(|b| (b.file_id.as_str(), b)).collect();

    let mut node_diffs = Vec::new();
    let mut seen_ids = HashSet::new();

    for nb in &new_blocks {
        seen_ids.insert(nb.file_id.as_str());
        let (node_name, comp_kind, new_props) = block_prop_map(nb, guid_map, &new_labels);
        if let Some(ob) = old_map.get(nb.file_id.as_str()) {
            let (_, _, old_props) = block_prop_map(ob, guid_map, &old_labels);
            let mut prop_diffs = Vec::new();
            for (k, nv) in &new_props {
                match old_props.get(k) {
                    None => prop_diffs.push(SemanticPropDiff {
                        key: k.clone(),
                        change_type: "added".to_string(),
                        old_value: None,
                        new_value: Some(nv.clone()),
                    }),
                    Some(ov) if ov != nv => prop_diffs.push(SemanticPropDiff {
                        key: k.clone(),
                        change_type: "modified".to_string(),
                        old_value: Some(ov.clone()),
                        new_value: Some(nv.clone()),
                    }),
                    _ => {}
                }
            }
            for (k, ov) in &old_props {
                if !new_props.contains_key(k) {
                    prop_diffs.push(SemanticPropDiff {
                        key: k.clone(),
                        change_type: "removed".to_string(),
                        old_value: Some(ov.clone()),
                        new_value: None,
                    });
                }
            }
            if !prop_diffs.is_empty() {
                node_diffs.push(SemanticNodeDiff {
                    file_id: nb.file_id.clone(),
                    node_name,
                    component_kind: comp_kind,
                    change_type: "modified".to_string(),
                    prop_diffs,
                });
            }
        } else {
            let prop_diffs = new_props
                .into_iter()
                .map(|(k, v)| SemanticPropDiff {
                    key: k,
                    change_type: "added".to_string(),
                    old_value: None,
                    new_value: Some(v),
                })
                .collect();
            node_diffs.push(SemanticNodeDiff {
                file_id: nb.file_id.clone(),
                node_name,
                component_kind: comp_kind,
                change_type: "added".to_string(),
                prop_diffs,
            });
        }
    }

    for ob in &old_blocks {
        if seen_ids.contains(ob.file_id.as_str()) {
            continue;
        }
        let (node_name, comp_kind, old_props) = block_prop_map(ob, guid_map, &old_labels);
        let prop_diffs = old_props
            .into_iter()
            .map(|(k, v)| SemanticPropDiff {
                key: k,
                change_type: "removed".to_string(),
                old_value: Some(v),
                new_value: None,
            })
            .collect();
        node_diffs.push(SemanticNodeDiff {
            file_id: ob.file_id.clone(),
            node_name,
            component_kind: comp_kind,
            change_type: "removed".to_string(),
            prop_diffs,
        });
    }

    let added = node_diffs.iter().filter(|d| d.change_type == "added").count();
    let modified = node_diffs.iter().filter(|d| d.change_type == "modified").count();
    let removed = node_diffs.iter().filter(|d| d.change_type == "removed").count();
    let summary = if node_diffs.is_empty() {
        "未检测到暴露属性变化（可能仅序列化格式或编辑器内部标记变动）".to_string()
    } else {
        format!("新增 {} 节点 · 修改 {} 组件 · 移除 {} 节点", added, modified, removed)
    };

    SemanticDiffResult {
        rel_path: rel_path.to_string(),
        is_unity_yaml: true,
        git_status: git_status.to_string(),
        summary,
        node_diffs,
        raw_diff,
    }
}

const SMART_MERGE_EXTS: &[&str] = &["*.unity", "*.prefab", "*.asset", "*.mat", "*.controller", "*.anim"];

fn find_unity_yaml_merge_exe(root: &Path) -> Option<String> {
    let ver = fs::read_to_string(root.join("ProjectSettings").join("ProjectVersion.txt"))
        .ok()
        .and_then(|t| {
            t.lines()
                .find_map(|l| l.trim().strip_prefix("m_EditorVersion:"))
                .map(|v| v.trim().to_string())
        });

    #[cfg(target_os = "windows")]
    {
        if let Some(ref v) = ver {
            let exact = PathBuf::from(format!(
                r"C:\Program Files\Unity\Hub\Editor\{}\Editor\Data\Tools\UnityYAMLMerge.exe",
                v
            ));
            if exact.exists() {
                return Some(exact.to_string_lossy().to_string());
            }
        }
        let hub_root = PathBuf::from(r"C:\Program Files\Unity\Hub\Editor");
        if let Ok(entries) = fs::read_dir(&hub_root) {
            for e in entries.flatten() {
                let candidate = e.path().join("Editor").join("Data").join("Tools").join("UnityYAMLMerge.exe");
                if candidate.exists() {
                    return Some(candidate.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}

pub fn check_smart_merge_status(root: &Path) -> SmartMergeStatus {
    let has_git_repo = root.join(".git").exists();
    let attrs_text = fs::read_to_string(root.join(".gitattributes")).unwrap_or_default();
    let mut missing_extensions = Vec::new();
    for ext in SMART_MERGE_EXTS {
        let has_rule = attrs_text
            .lines()
            .any(|l| !l.trim_start().starts_with('#') && l.contains(ext) && l.contains("merge=unityyamlmerge"));
        if !has_rule {
            missing_extensions.push((*ext).to_string());
        }
    }

    let git_driver_configured = if has_git_repo {
        Command::new("git")
            .args(["config", "--get", "merge.unityyamlmerge.driver"])
            .current_dir(root)
            .output()
            .map(|o| o.status.success() && !String::from_utf8_lossy(&o.stdout).trim().is_empty())
            .unwrap_or(false)
    } else {
        false
    };

    let unity_yaml_merge_path = find_unity_yaml_merge_exe(root);
    let exe_placeholder = unity_yaml_merge_path
        .as_deref()
        .unwrap_or(r"C:\Program Files\Unity\Hub\Editor\<版本>\Editor\Data\Tools\UnityYAMLMerge.exe")
        .replace('\\', "/");

    let recommended_git_config = format!(
        "git config merge.unityyamlmerge.name \"Unity SmartMerge\" && git config merge.unityyamlmerge.driver \"'{}' merge -p %O %B %A %A\"",
        exe_placeholder
    );

    SmartMergeStatus {
        has_git_repo,
        gitattributes_configured: missing_extensions.is_empty(),
        missing_extensions,
        git_driver_configured,
        unity_yaml_merge_path,
        recommended_git_config,
    }
}

pub fn apply_gitattributes_smart_merge(root: &Path) -> Result<SmartMergeStatus, String> {
    let attrs_path = root.join(".gitattributes");
    let mut current = fs::read_to_string(&attrs_path).unwrap_or_default();
    let status = check_smart_merge_status(root);
    if !status.missing_extensions.is_empty() {
        if !current.is_empty() && !current.ends_with('\n') {
            current.push('\n');
        }
        if !current.contains("# Unity SmartMerge") {
            current.push_str("\n# Unity SmartMerge (generated by Unity Forge)\n");
        }
        for ext in &status.missing_extensions {
            current.push_str(&format!("{} merge=unityyamlmerge\n", ext));
        }
        fs::write(&attrs_path, current).map_err(|e| e.to_string())?;
    }
    Ok(check_smart_merge_status(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_PREFAB_OLD: &str = r#"%YAML 1.1
%TAG !u! tag:unity3d.com,2011:
--- !u!1 &100
GameObject:
  m_ObjectHideFlags: 0
  m_Name: Player
  m_Layer: 6
  m_TagString: Player
  m_IsActive: 1
  m_Component:
  - component: {fileID: 101}
  - component: {fileID: 102}
--- !u!4 &101
Transform:
  m_GameObject: {fileID: 100}
  m_LocalPosition: {x: 0, y: 0, z: 0}
  m_Children: []
  m_Father: {fileID: 0}
--- !u!114 &102
MonoBehaviour:
  m_ObjectHideFlags: 0
  m_GameObject: {fileID: 100}
  m_Script: {fileID: 11500000, guid: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, type: 3}
  moveSpeed: 5
  weapon: {fileID: 11400000, guid: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, type: 2}
"#;

    const SAMPLE_PREFAB_NEW: &str = r#"%YAML 1.1
%TAG !u! tag:unity3d.com,2011:
--- !u!1 &100
GameObject:
  m_ObjectHideFlags: 0
  m_Name: Player
  m_Layer: 6
  m_TagString: Player
  m_IsActive: 1
  m_Component:
  - component: {fileID: 101}
  - component: {fileID: 102}
--- !u!4 &101
Transform:
  m_GameObject: {fileID: 100}
  m_LocalPosition: {x: 0, y: 2, z: 0}
  m_Children: []
  m_Father: {fileID: 0}
--- !u!114 &102
MonoBehaviour:
  m_ObjectHideFlags: 0
  m_GameObject: {fileID: 100}
  m_Script: {fileID: 11500000, guid: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa, type: 3}
  moveSpeed: 7.5
  dashCooldown: 1.2
  weapon: {fileID: 11400000, guid: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, type: 2}
"#;

    #[test]
    fn semantic_inspect_builds_hierarchy_and_cleans_noise() {
        let mut guids = HashMap::new();
        guids.insert("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(), "Assets/Scripts/PlayerController.cs".to_string());
        guids.insert("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string(), "Assets/Data/IronSword.asset".to_string());

        let res = inspect_unity_yaml_semantic("Assets/Prefabs/Player.prefab", SAMPLE_PREFAB_OLD, &guids);
        assert!(res.is_yaml);
        assert_eq!(res.tree.len(), 1);
        assert_eq!(res.tree[0].name, "Player");
        assert_eq!(res.tree[0].components.len(), 2);
        assert_eq!(res.tree[0].components[1].kind, "PlayerController");
        assert!(!res.ai_clean_yaml.contains("m_ObjectHideFlags"));
        assert!(res.ai_clean_yaml.contains("IronSword.asset"));
    }

    #[test]
    fn semantic_diff_tracks_modified_properties() {
        let mut guids = HashMap::new();
        guids.insert("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(), "Assets/Scripts/PlayerController.cs".to_string());
        guids.insert("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string(), "Assets/Data/IronSword.asset".to_string());

        let diff = diff_semantic_yaml(
            "Assets/Prefabs/Player.prefab",
            SAMPLE_PREFAB_OLD,
            SAMPLE_PREFAB_NEW,
            "M",
            String::new(),
            &guids,
        );
        assert!(diff.is_unity_yaml);
        assert_eq!(diff.node_diffs.len(), 2);
        let script_diff = diff
            .node_diffs
            .iter()
            .find(|d| d.component_kind == "PlayerController")
            .unwrap();
        assert_eq!(script_diff.node_name, "Player");
        assert!(script_diff.prop_diffs.iter().any(|p| p.key == "moveSpeed" && p.old_value.as_deref() == Some("5") && p.new_value.as_deref() == Some("7.5")));
        assert!(script_diff.prop_diffs.iter().any(|p| p.key == "dashCooldown" && p.change_type == "added"));
    }
}
