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
}

impl StudioTab {
    pub const ALL: [Self; 5] = [
        Self::ResearchBeats,
        Self::AiAudio,
        Self::VisualsReframe,
        Self::CartoonShotDirector,
        Self::ExportPublish,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ResearchBeats => "Research & Beats",
            Self::AiAudio => "AI Audio",
            Self::VisualsReframe => "Visuals & Reframe",
            Self::CartoonShotDirector => "Cartoon & 3D",
            Self::ExportPublish => "Export & Publish",
        }
    }

    pub fn id_slug(self) -> &'static str {
        match self {
            Self::ResearchBeats => "podcastStudio.tab.research",
            Self::AiAudio => "podcastStudio.tab.audio",
            Self::VisualsReframe => "podcastStudio.tab.visuals",
            Self::CartoonShotDirector => "podcastStudio.tab.cartoon3d",
            Self::ExportPublish => "podcastStudio.tab.export",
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
}
