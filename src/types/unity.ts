export type AppView = "overview" | "live" | "workflow" | "docs" | "scenes" | "assets" | "so" | "ai";

export type RoadmapStatus = "todo" | "doing" | "review" | "done";

export interface UnityAsset {
  id: string;
  guid: string;
  name: string;
  rel_path: string;
  asset_type: string;
  size_bytes: number;
  status: string;
  issue: string | null;
  deps: string[];
  refs: string[];
  yaml_preview: string;
}

export interface SoEnumOption {
  name: string;
  label: string;
  value: number;
}

export interface SoFieldDef {
  key: string;
  label: string;
  field_type: string;
  raw_type?: string;
  header?: string | null;
  tooltip?: string | null;
  range_min?: number | null;
  range_max?: number | null;
  enum_options?: SoEnumOption[];
}

export interface SoInstance {
  id: string;
  guid: string;
  rel_path: string;
  values: Record<string, string>;
  resolved_refs: Record<string, string>;
}

export interface SoSchema {
  name: string;
  cs_path: string;
  script_guid: string;
  is_editor?: boolean;
  is_abstract?: boolean;
  is_third_party?: boolean;
  fields: SoFieldDef[];
  instances: SoInstance[];
}

export interface DocItem {
  id: string;
  filename: string;
  rel_path: string;
  title: string;
  content: string;
  is_root_readme: boolean;
}

export interface RoadmapTask {
  id: number;
  milestone: string;
  title: string;
  status: RoadmapStatus;
  tag: string;
  ref_kind: string;
  ref_id: string;
  done: boolean;
}

export interface ProjectSettingsSummary {
  tags: string[];
  layers: string[];
  build_scenes: string[];
  packages: string[];
}

export interface GitChange {
  status: string;
  path: string;
}

export interface MetaAuditItem {
  rel_path: string;
  level: string;
  message: string;
}

export interface PlacedPrefabInfo {
  rel_path: string;
  name: string;
  count: number;
}

export interface SceneEnvironmentSummary {
  camera_count: number;
  light_count: number;
  directional_light_count: number;
  directional_light_color_hex: string | null;
  directional_light_intensity: number | null;
  canvas_count: number;
  audio_listener_count: number;
  audio_source_count: number;
  collider_count: number;
  particle_count: number;
  terrain_count: number;
  fog_color_hex: string | null;
  fog_density: number | null;
  ambient_color_hex: string | null;
  skybox_material_path: string | null;
  skybox_is_builtin: boolean;
}

export interface UnitySceneSummary {
  rel_path: string;
  name: string;
  guid: string;
  size_bytes: number;
  in_build: boolean;
  build_enabled: boolean;
  build_index: number | null;
  game_object_count: number;
  prefab_instance_count: number;
  placed_prefabs: PlacedPrefabInfo[];
  script_refs: string[];
  deps: string[];
  has_fog: boolean;
  environment?: SceneEnvironmentSummary;
}

export interface GitCommitDay {
  date: string;
  count: number;
  subjects: string[];
}

export interface RecentFileEvent {
  rel_path: string;
  mtime_secs: number;
  kind: string;
}

export interface AgentActivityLog {
  timestamp_secs: number;
  protocol: string;
  method: string;
  action: string;
  detail: string;
  ok: boolean;
}

export interface AgentBridgeInfo {
  running: boolean;
  port: number;
  base_url: string;
  mcp_url: string;
  active_project: string | null;
  recent_logs: AgentActivityLog[];
}

export interface UnityProjectData {
  name: string;
  root_path: string;
  unity_version: string;
  serialization_mode: string;
  unity_running?: boolean;
  assets: UnityAsset[];
  scenes: UnitySceneSummary[];
  so_schemas: SoSchema[];
  docs: DocItem[];
  roadmap: RoadmapTask[];
  settings: ProjectSettingsSummary;
  git_changes: GitChange[];
  meta_audits: MetaAuditItem[];
  git_commits_daily?: GitCommitDay[];
  recent_file_events?: RecentFileEvent[];
}

export interface LlmConfig {
  baseUrl: string;
  model: string;
  apiKey: string;
}

export interface RecentProjectRecord {
  name: string;
  root_path: string;
  unity_version: string;
  asset_count: number;
  so_count: number;
  last_opened_at: number;
}

export interface ScanProgress {
  stage: string;
  detail: string;
  percent: number;
}

export interface SemanticProp {
  key: string;
  value: string;
  resolved_ref: string | null;
  ref_kind: string | null;
}

export interface SemanticComponent {
  file_id: string;
  kind: string;
  script_path: string | null;
  props: SemanticProp[];
}

export interface SemanticHierarchyNode {
  file_id: string;
  name: string;
  node_kind: string;
  active: boolean;
  tag: string;
  layer: string;
  prefab_source: string | null;
  components: SemanticComponent[];
  children: SemanticHierarchyNode[];
}

export interface SemanticInspectResult {
  rel_path: string;
  is_yaml: boolean;
  raw_lines: number;
  clean_lines: number;
  reduction_pct: number;
  object_count: number;
  tree: SemanticHierarchyNode[];
  ai_clean_yaml: string;
}

export interface SemanticPropDiff {
  key: string;
  change_type: string;
  old_value: string | null;
  new_value: string | null;
}

export interface SemanticNodeDiff {
  file_id: string;
  node_name: string;
  component_kind: string;
  change_type: string;
  prop_diffs: SemanticPropDiff[];
}

export interface SemanticDiffResult {
  rel_path: string;
  is_unity_yaml: boolean;
  git_status: string;
  summary: string;
  node_diffs: SemanticNodeDiff[];
  raw_diff: string;
}

export interface SmartMergeStatus {
  has_git_repo: boolean;
  gitattributes_configured: boolean;
  missing_extensions: string[];
  git_driver_configured: boolean;
  unity_yaml_merge_path: string | null;
  recommended_git_config: string;
}

export interface AsmdefNode {
  name: string;
  rel_path: string;
  guid: string;
  root_namespace: string;
  is_editor: boolean;
  references: string[];
  raw_references: string[];
  external_refs: string[];
  script_count: number;
  large_script_count: number;
  total_cs_lines: number;
  allow_unsafe: boolean;
  auto_referenced: boolean;
}

export interface AsmdefIssue {
  level: string;
  kind: string;
  title: string;
  message: string;
  asmdef_path: string;
}

export interface AsmdefAnalysisResult {
  nodes: AsmdefNode[];
  edges: Array<[string, string]>;
  cycles: string[][];
  issues: AsmdefIssue[];
  loose_script_count: number;
  total_cs_lines: number;
}

export interface InstalledUnityEditor {
  version: string;
  alias: string;
  architecture: string;
  location: string | null;
  is_default: boolean;
}

export interface RunningEditorInstance {
  project_name: string;
  project_path: string;
  pid: number;
  port: number | null;
  editor_version: string;
  state: string;
  is_reachable: boolean;
  has_pipeline_package: boolean;
  pipeline_version: string | null;
  pipeline_compatible: boolean;
  update_available: boolean;
  safe_mode_errors: string[];
  blocked_by: string | null;
}

export interface UnityCliEnvReport {
  cli_installed: boolean;
  cli_version: string;
  cli_path: string | null;
  cli_source?: string;
  cli_error: string | null;
  installed_editors: InstalledUnityEditor[];
  target_project_path: string | null;
  project_unity_version: string | null;
  matching_editor_installed: boolean;
  pipeline_in_manifest: string | null;
  pipeline_compatible: boolean;
  pipeline_latest_version: string | null;
  running_instances: RunningEditorInstance[];
  active_instance: RunningEditorInstance | null;
  can_execute_live_commands: boolean;
  blocking_reason: string | null;
}

export interface UnityCmdParamDef {
  name: string;
  description: string;
  param_type: string;
  required: boolean;
  default_value: unknown;
}

export interface UnityLiveCommandDef {
  name: string;
  group?: string;
  description: string;
  main_thread_required: boolean;
  runtime_only: boolean;
  method_name: string;
  is_custom: boolean;
  parameters: UnityCmdParamDef[];
}

export interface UnityLiveCommandCatalog {
  server_version: string;
  port: number | null;
  project_path: string;
  commands: UnityLiveCommandDef[];
}

export interface UnityCliExecResult {
  success: boolean;
  exit_code: number;
  command: string;
  data: unknown;
  errors: string[];
  warnings: string[];
  raw_stdout: string;
  raw_stderr: string;
  duration_ms: number;
}

export interface MaterialVisualMeta {
  color_rgba: string | null;
  color_hex: string | null;
  color_prop?: string | null;
  alpha?: number | null;
  emission_hex: string | null;
  main_tex_guid: string | null;
  metallic: number | null;
  smoothness: number | null;
}

export interface TextureImportMeta {
  texture_type: string;
  sprite_pixels_per_unit: number;
  max_texture_size: number;
  texture_compression: string;
  filter_mode: string;
  mipmap_enabled: boolean;
  is_readable: boolean;
}
