//! Pure domain types and MCP tool-call request builders for AI & Podcast Studio.
//! Zero I/O, zero OS APIs, 100% WASM-compatible.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudioTab {
    #[default]
    ResearchBeats,
    AiAudio,
    VisualsReframe,
    CartoonShotDirector,
    ExportPublish,
    ProjectTree,
}

impl StudioTab {
    pub const ALL: [Self; 6] = [
        Self::ResearchBeats,
        Self::AiAudio,
        Self::VisualsReframe,
        Self::CartoonShotDirector,
        Self::ExportPublish,
        Self::ProjectTree,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ResearchBeats => "Research & Beats",
            Self::AiAudio => "AI Audio",
            Self::VisualsReframe => "Visuals & Reframe",
            Self::CartoonShotDirector => "Cartoon & 3D",
            Self::ExportPublish => "Export & Publish",
            Self::ProjectTree => "Project Tree",
        }
    }

    pub fn id_slug(self) -> &'static str {
        match self {
            Self::ResearchBeats => "podcastStudio.tab.research",
            Self::AiAudio => "podcastStudio.tab.audio",
            Self::VisualsReframe => "podcastStudio.tab.visuals",
            Self::CartoonShotDirector => "podcastStudio.tab.cartoon3d",
            Self::ExportPublish => "podcastStudio.tab.export",
            Self::ProjectTree => "podcastStudio.tab.tree",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServiceHealth {
    pub podcast_mcp: bool,
    pub blender_mcp: bool,
    pub postiz: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobStatus {
    Running,
    Succeeded,
    Failed,
}

#[derive(Clone, Debug)]
pub struct JobRecord {
    pub id: u64,
    pub tool: String,
    pub summary: String,
    pub status: JobStatus,
    pub output_path: Option<String>,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct ToolCallSpec {
    pub tool: String,
    pub arguments: Value,
    pub label: String,
}

pub const BRAND_PRESETS: [&str; 3] = ["families_care", "2yolks", "tech_blog"];
pub const PLATFORM_PRESETS: [&str; 6] = [
    "youtube_long",
    "youtube_shorts",
    "tiktok",
    "instagram_reel",
    "facebook_reel",
    "podcast_audio",
];
pub const SHOT_WORKFLOWS: [&str; 5] = [
    "3d_toon",
    "2d_grease_pencil",
    "plate_to_3d",
    "3d_to_ai_video",
    "manipulate_video",
];
pub const MOTION_TEMPLATES: [&str; 4] = [
    "lower_third",
    "title_card",
    "callout_badge",
    "chapter_bumper",
];

/// Validate a relative output file path (no `..` segment, non-empty, no control chars or drive prefixes).
pub fn validate_rel_path(path: &str, field: &str) -> Result<String, String> {
    let t = path.trim();
    if t.is_empty() {
        return Err(format!("{field} is required"));
    }
    if t.len() > 260 {
        return Err(format!("{field} exceeds 260 characters"));
    }
    if t.starts_with('/') || t.starts_with('\\') || t.contains(':') {
        return Err(format!("{field} must be a relative path inside the media folder"));
    }
    if t.split(['/', '\\']).any(|seg| seg == "..") {
        return Err(format!("{field} must not contain '..' path segments"));
    }
    if t.chars().any(|c| c.is_control()) {
        return Err(format!("{field} contains control characters"));
    }
    Ok(t.to_string())
}

pub fn build_research_brief(topic: &str, brand: &str) -> Result<ToolCallSpec, String> {
    let t = topic.trim();
    if t.is_empty() {
        return Err("Enter a topic for research_brief".into());
    }
    Ok(ToolCallSpec {
        tool: "research_brief".into(),
        arguments: json!({ "topic": t, "brand": brand, "max_results": 8 }),
        label: format!("Research: {t}"),
    })
}

pub fn build_generate_music(prompt: &str, output: &str, clip_only: bool) -> Result<ToolCallSpec, String> {
    let p = prompt.trim();
    if p.is_empty() {
        return Err("Enter a music prompt for Lyria 3.5".into());
    }
    let out = validate_rel_path(output, "Music output")?;
    let model = if clip_only { "lyria-3-clip-preview" } else { "lyria-3.5" };
    Ok(ToolCallSpec {
        tool: "generate_music".into(),
        arguments: json!({ "prompt": p, "output": out, "model": model }),
        label: format!("Lyria ({model}) -> {out}"),
    })
}

pub fn build_denoise_voice(input: &str, output: &str) -> Result<ToolCallSpec, String> {
    let src = validate_rel_path(input, "Input media")?;
    let dst = validate_rel_path(output, "Denoised output")?;
    Ok(ToolCallSpec {
        tool: "denoise_voice".into(),
        arguments: json!({ "path": src, "output": dst }),
        label: format!("DeepFilterNet3 -> {dst}"),
    })
}

pub fn build_tts_gemini(text: &str, voice: &str, style: &str, output: &str) -> Result<ToolCallSpec, String> {
    let txt = text.trim();
    if txt.is_empty() {
        return Err("Enter script text for TTS".into());
    }
    let out = validate_rel_path(output, "TTS output")?;
    let mut args = json!({
        "text": txt,
        "engine": "gemini",
        "voice": voice.trim(),
        "output": out,
    });
    if !style.trim().is_empty() {
        args["style"] = json!(style.trim());
    }
    Ok(ToolCallSpec {
        tool: "tts_segment".into(),
        arguments: args,
        label: format!("Gemini TTS ({voice}) -> {out}"),
    })
}

pub fn build_caption_overlay_prores(
    transcript: &str,
    output: &str,
    style: &str,
    brand: &str,
    preset: &str,
) -> Result<ToolCallSpec, String> {
    let tr = validate_rel_path(transcript, "Transcript JSON")?;
    let out = validate_rel_path(output, "Caption overlay output")?;
    Ok(ToolCallSpec {
        tool: "render_caption_overlay".into(),
        arguments: json!({
            "transcript": tr,
            "output": out,
            "style": style,
            "brand": brand,
            "preset": preset,
            "codec": "prores_4444",
        }),
        label: format!("ProRes 4444 Captions -> {out}"),
    })
}

pub fn build_auto_reframe(input: &str, output: &str, preset: &str) -> Result<ToolCallSpec, String> {
    let src = validate_rel_path(input, "Input video")?;
    let dst = validate_rel_path(output, "Reframed output")?;
    Ok(ToolCallSpec {
        tool: "auto_reframe".into(),
        arguments: json!({ "path": src, "output": dst, "preset": preset }),
        label: format!("Auto Reframe ({preset}) -> {dst}"),
    })
}

pub fn build_motion_graphic(
    template: &str,
    title: &str,
    subtitle: &str,
    output: &str,
    brand: &str,
    preset: &str,
) -> Result<ToolCallSpec, String> {
    if !MOTION_TEMPLATES.contains(&template) {
        return Err(format!("Unknown motion template '{template}'"));
    }
    let t = title.trim();
    if t.is_empty() || t.chars().count() > 120 {
        return Err("Title must be 1 to 120 characters".into());
    }
    let sub = subtitle.trim();
    if sub.chars().count() > 160 {
        return Err("Subtitle must be at most 160 characters".into());
    }
    let out = validate_rel_path(output, "Motion graphic output")?;
    let lower = out.to_ascii_lowercase();
    if !(lower.ends_with(".mov") || lower.ends_with(".webm")) {
        return Err("Motion graphic output must end in .mov or .webm".into());
    }
    let mut args = json!({
        "template": template,
        "title": t,
        "output": out,
        "brand": brand,
        "preset": preset,
    });
    if !sub.is_empty() {
        args["subtitle"] = json!(sub);
    }
    Ok(ToolCallSpec {
        tool: "render_motion_graphic".into(),
        arguments: args,
        label: format!("EffectCraft ({template}) -> {out}"),
    })
}

pub fn build_character_pack(character_id: &str, description: &str) -> Result<ToolCallSpec, String> {
    let cid = character_id.trim();
    if cid.is_empty() || !cid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("Character ID must be alphanumeric with '-' or '_'".into());
    }
    let desc = description.trim();
    if desc.is_empty() {
        return Err("Enter a character description".into());
    }
    Ok(ToolCallSpec {
        tool: "generate_character_pack".into(),
        arguments: json!({ "character_id": cid, "description": desc }),
        label: format!("Character Pack: {cid}"),
    })
}

pub fn build_coordinate_shot(
    shot_id: &str,
    workflow: &str,
    brand: &str,
    preset: &str,
    frame_count: u32,
    prompt: &str,
) -> Result<ToolCallSpec, String> {
    let sid = shot_id.trim();
    if sid.is_empty() || !sid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("Shot ID must be alphanumeric with '-' or '_'".into());
    }
    let mut args = json!({
        "shot_id": sid,
        "workflow": workflow,
        "brand": brand,
        "preset": preset,
        "frame_count": frame_count.clamp(1, 3600),
    });
    if !prompt.trim().is_empty() {
        args["prompt"] = json!(prompt.trim());
    }
    Ok(ToolCallSpec {
        tool: "coordinate_shot".into(),
        arguments: args,
        label: format!("Shot {sid} ({workflow})"),
    })
}

pub fn build_publish_dry_run(
    media: &str,
    caption: &str,
    channel: &str,
    preset: &str,
) -> Result<ToolCallSpec, String> {
    let m = validate_rel_path(media, "Media path")?;
    let c = caption.trim();
    if c.is_empty() {
        return Err("Enter a post caption".into());
    }
    let title: String = c.lines().next().unwrap_or(c).chars().take(70).collect();
    Ok(ToolCallSpec {
        tool: "publish_post".into(),
        arguments: json!({
            "path": m,
            "preset": preset,
            "platform": channel.trim(),
            "title": title,
            "content": c,
            "dry_run": true,
        }),
        label: format!("Publish Dry-Run ({channel})"),
    })
}

/// Extract a media output path from a `podcast-mcp` tool result JSON, if present.
pub fn extract_output_path(result: &Value) -> Option<String> {
    for key in ["output", "first_frame", "ai_video", "video", "project", "transcript_file"] {
        if let Some(s) = result.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeEntry {
    pub take: u32,
    pub prompt: String,
    pub sha256_short: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TreeItem {
    pub output: String,
    pub tool: String,
    pub model: String,
    pub prompt: String,
    pub style: String,
    pub voice: String,
    pub track: String,
    pub start_s: f64,
    pub end_s: f64,
    pub status: String,
    pub stale_reason: Option<String>,
    pub takes_count: usize,
    pub takes: Vec<TakeEntry>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TreeAct {
    pub name: String,
    pub start_s: f64,
    pub end_s: f64,
    pub items: Vec<TreeItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TreeData {
    pub project_dir: String,
    pub fps: u32,
    pub duration_s: f64,
    pub total_frames: u32,
    pub fresh_count: usize,
    pub stale_count: usize,
    pub acts: Vec<TreeAct>,
    pub spanning: Vec<TreeItem>,
}

pub fn format_timecode(sec: f64) -> String {
    let clamped = if sec.is_finite() && sec > 0.0 { sec } else { 0.0 };
    let total_tenths = (clamped * 10.0).round() as u64;
    let mins = total_tenths / 600;
    let rem_tenths = total_tenths % 600;
    let whole_s = rem_tenths / 10;
    let tenths = rem_tenths % 10;
    format!("{mins:02}:{whole_s:02}.{tenths}")
}

fn parse_tree_item(v: &Value) -> Option<TreeItem> {
    let output = v.get("output").and_then(Value::as_str)?.to_string();
    let tf = v.get("timeframe");
    let start_s = tf
        .and_then(|t| t.get("start_s"))
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let end_s = tf
        .and_then(|t| t.get("end_s"))
        .and_then(Value::as_f64)
        .or_else(|| v.get("duration_s").and_then(Value::as_f64))
        .unwrap_or(start_s);
    Some(TreeItem {
        output,
        tool: v
            .get("tool")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string(),
        model: v
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        prompt: v
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        style: v
            .get("style")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        voice: v
            .get("voice")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        track: tf
            .and_then(|t| t.get("track"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        start_s,
        end_s,
        status: v
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("fresh")
            .to_string(),
        stale_reason: v
            .get("stale_reason")
            .and_then(Value::as_str)
            .map(str::to_string),
        takes_count: v
            .get("takes")
            .and_then(Value::as_array)
            .map_or(0, Vec::len),
        takes: v
            .get("takes")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| {
                        let take = t.get("take").and_then(Value::as_u64)? as u32;
                        let prompt = t
                            .get("prompt")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let sha = t.get("sha256").and_then(Value::as_str).unwrap_or("");
                        let sha256_short: String = sha.chars().take(8).collect();
                        Some(TakeEntry {
                            take,
                            prompt,
                            sha256_short,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    })
}

pub fn parse_tree_response(val: &Value) -> Result<TreeData, String> {
    let project_dir = val
        .get("project_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| "inspect_project_tree response missing project_dir".to_string())?
        .to_string();
    let fps = val.get("fps").and_then(Value::as_u64).unwrap_or(24) as u32;
    let duration_s = val.get("duration_s").and_then(Value::as_f64).unwrap_or(60.0);
    let total_frames = val
        .get("total_frames")
        .and_then(Value::as_u64)
        .unwrap_or((duration_s * f64::from(fps)).round() as u64) as u32;
    let fresh_count = val.get("fresh_count").and_then(Value::as_u64).unwrap_or(0) as usize;
    let stale_count = val.get("stale_count").and_then(Value::as_u64).unwrap_or(0) as usize;

    let mut acts = Vec::new();
    if let Some(arr) = val.get("acts").and_then(Value::as_array) {
        for a in arr {
            let name = a
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("Act")
                .to_string();
            let start_s = a.get("start_s").and_then(Value::as_f64).unwrap_or(0.0);
            let end_s = a.get("end_s").and_then(Value::as_f64).unwrap_or(start_s);
            let items = a
                .get("assets")
                .and_then(Value::as_array)
                .map(|xs| xs.iter().filter_map(parse_tree_item).collect())
                .unwrap_or_default();
            acts.push(TreeAct {
                name,
                start_s,
                end_s,
                items,
            });
        }
    }
    let spanning = val
        .get("spanning_assets")
        .and_then(Value::as_array)
        .map(|xs| xs.iter().filter_map(parse_tree_item).collect())
        .unwrap_or_default();

    Ok(TreeData {
        project_dir,
        fps,
        duration_s,
        total_frames,
        fresh_count,
        stale_count,
        acts,
        spanning,
    })
}

pub fn build_inspect_project_tree(project_dir: &str) -> Result<ToolCallSpec, String> {
    let dir = validate_rel_path(project_dir, "Project folder")?;
    Ok(ToolCallSpec {
        tool: "inspect_project_tree".into(),
        arguments: json!({ "project_dir": dir, "write_html": true }),
        label: format!("Load Tree: {dir}"),
    })
}

pub fn build_rebuild_stale(project_dir: &str) -> Result<ToolCallSpec, String> {
    let dir = validate_rel_path(project_dir, "Project folder")?;
    Ok(ToolCallSpec {
        tool: "rebuild_stale".into(),
        arguments: json!({ "project_dir": dir, "keep_take": true }),
        label: format!("Rebuild Stale: {dir}"),
    })
}

pub fn build_restore_take(path: &str, take: u32) -> Result<ToolCallSpec, String> {
    if take == 0 {
        return Err("Take number must be >= 1".into());
    }
    let p = validate_rel_path(path, "Asset path")?;
    Ok(ToolCallSpec {
        tool: "restore_take".into(),
        arguments: json!({ "path": p, "take": take, "keep_current": true }),
        label: format!("Restore v{take:03}: {p}"),
    })
}

pub fn build_regenerate_asset(
    path: &str,
    prompt: &str,
    style: &str,
    voice: &str,
) -> Result<ToolCallSpec, String> {
    let p = validate_rel_path(path, "Asset path")?;
    let mut args = json!({ "path": p, "keep_take": true });
    if !prompt.trim().is_empty() {
        args["prompt"] = json!(prompt.trim());
    }
    if !style.trim().is_empty() {
        args["style"] = json!(style.trim());
    }
    if !voice.trim().is_empty() {
        args["voice"] = json!(voice.trim());
    }
    Ok(ToolCallSpec {
        tool: "regenerate_asset".into(),
        arguments: args,
        label: format!("Regenerate: {p}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_relative_paths_and_rejects_traversal() {
        assert_eq!(validate_rel_path("clips/intro.wav", "out").unwrap(), "clips/intro.wav");
        assert_eq!(validate_rel_path("clips/take..final.wav", "out").unwrap(), "clips/take..final.wav");
        assert!(validate_rel_path("../etc/passwd", "out").is_err());
        assert!(validate_rel_path("a/../b.wav", "out").is_err());
        assert!(validate_rel_path("/etc/passwd", "out").is_err());
        assert!(validate_rel_path("C:\\evil.wav", "out").is_err());
        assert!(validate_rel_path("", "out").is_err());
    }

    #[test]
    fn builds_valid_tool_call_specs() {
        let m = build_generate_music("warm acoustic", "music/intro.wav", false).unwrap();
        assert_eq!(m.tool, "generate_music");
        assert_eq!(m.arguments["model"], "lyria-3.5");

        let s = build_coordinate_shot("shot_01", "3d_toon", "families_care", "youtube_shorts", 30, "").unwrap();
        assert_eq!(s.tool, "coordinate_shot");
        assert_eq!(s.arguments["workflow"], "3d_toon");

        let p = build_publish_dry_run("exports/short.mp4", "Senior care tips", "youtube", "youtube_shorts").unwrap();
        assert_eq!(p.arguments["platform"], "youtube");
        assert_eq!(p.arguments["content"], "Senior care tips");
        assert_eq!(p.arguments["title"], "Senior care tips");
    }

    #[test]
    fn parses_project_tree_and_builds_regen_spec() {
        assert_eq!(format_timecode(54.5), "00:54.5");
        let raw = json!({
            "project_dir": "tiger_we_are_here",
            "fps": 24,
            "duration_s": 60.0,
            "total_frames": 1440,
            "fresh_count": 2,
            "stale_count": 1,
            "acts": [{
                "name": "Finale",
                "start_s": 54.5,
                "end_s": 56.96,
                "assets": [{
                    "output": "tiger_we_are_here/line5.wav",
                    "tool": "tts_segment",
                    "model": "gemini-3.8-flash-tts",
                    "prompt": "We are here!",
                    "voice": "Puck",
                    "status": "fresh",
                    "timeframe": {"start_s": 54.5, "end_s": 56.96, "track": "A1"},
                    "takes": [{"take": 1, "prompt": "Original take", "sha256": "abcdef1234567890"}]
                }]
            }],
            "spanning_assets": []
        });
        let td = parse_tree_response(&raw).unwrap();
        assert_eq!(td.acts.len(), 1);
        assert_eq!(td.acts[0].items[0].prompt, "We are here!");
        assert_eq!(td.acts[0].items[0].takes.len(), 1);
        assert_eq!(td.acts[0].items[0].takes[0].take, 1);
        assert_eq!(td.acts[0].items[0].takes[0].sha256_short, "abcdef12");
        let reg = build_regenerate_asset("tiger_we_are_here/line5.wav", "We are here now!", "bold", "Puck").unwrap();
        assert_eq!(reg.tool, "regenerate_asset");
        assert_eq!(reg.arguments["keep_take"], true);

        let rb = build_rebuild_stale("tiger_we_are_here").unwrap();
        assert_eq!(rb.tool, "rebuild_stale");
        assert_eq!(rb.arguments["project_dir"], "tiger_we_are_here");
        assert_eq!(rb.arguments["keep_take"], true);

        let rt = build_restore_take("tiger_we_are_here/line5.wav", 1).unwrap();
        assert_eq!(rt.tool, "restore_take");
        assert_eq!(rt.arguments["take"], 1);
        assert!(build_restore_take("tiger_we_are_here/line5.wav", 0).is_err());
    }
}
