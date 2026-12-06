//! Application layer: `StudioController` holding panel draft fields, job queue,
//! and non-blocking background dispatch so egui frame rendering never stalls on I/O.

use crate::domain::{
    JobRecord, JobStatus, ServiceHealth, StudioTab, ToolCallSpec, TreeData, TreeItem,
    build_inspect_project_tree, extract_output_path, parse_tree_response, validate_rel_path,
};
use crate::ports::StudioBackend;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

const MAX_CONCURRENT_JOBS: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub enum StudioUiAction {
    /// Ask FilmCraft to import a generated media file into the active project bin.
    ImportMedia(String),
    /// Seek FilmCraft's active sequence playhead to the given time in seconds.
    SeekPlayhead(f64),
    /// Show a brief status message in FilmCraft's status bar.
    Status(String),
}

enum WorkerEvent {
    Health(ServiceHealth),
    JobFinished {
        id: u64,
        result: Result<serde_json::Value, String>,
    },
}

pub struct StudioController {
    pub active_tab: StudioTab,
    pub brand: String,
    pub preset: String,

    // Tab 1: Research & Beats
    pub research_topic: String,

    // Tab 2: AI Audio
    pub music_prompt: String,
    pub music_output: String,
    pub music_clip_only: bool,
    pub denoise_input: String,
    pub denoise_output: String,
    pub tts_text: String,
    pub tts_voice: String,
    pub tts_style: String,
    pub tts_output: String,

    // Tab 3: Visuals & Reframe
    pub caption_transcript: String,
    pub caption_output: String,
    pub caption_style: String,
    pub reframe_input: String,
    pub reframe_output: String,
    pub mg_template: String,
    pub mg_title: String,
    pub mg_subtitle: String,
    pub mg_output: String,

    // Tab 4: Cartoon & 3D Shot Director
    pub char_id: String,
    pub char_desc: String,
    pub shot_id: String,
    pub shot_workflow: String,
    pub shot_frames: u32,
    pub shot_prompt: String,

    // Tab 5: Export & Publish
    pub publish_media: String,
    pub publish_caption: String,
    pub publish_channel: String,

    // Tab 6: Project Tree & Prompt Provenance
    pub tree_project_dir: String,
    pub tree_data: Option<TreeData>,
    pub selected_tree_asset: Option<String>,
    pub regen_prompt: String,
    pub regen_style: String,
    pub regen_voice: String,

    pub health: ServiceHealth,
    pub last_error: Option<String>,
    pub jobs: Vec<JobRecord>,
    next_job_id: u64,
    health_checked: bool,
    health_in_flight: bool,

    backend: Arc<dyn StudioBackend>,
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
}

impl std::fmt::Debug for StudioController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StudioController")
            .field("active_tab", &self.active_tab)
            .field("brand", &self.brand)
            .field("preset", &self.preset)
            .field("health", &self.health)
            .field("jobs_len", &self.jobs.len())
            .finish()
    }
}

impl Clone for StudioController {
    fn clone(&self) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            active_tab: self.active_tab,
            brand: self.brand.clone(),
            preset: self.preset.clone(),
            research_topic: self.research_topic.clone(),
            music_prompt: self.music_prompt.clone(),
            music_output: self.music_output.clone(),
            music_clip_only: self.music_clip_only,
            denoise_input: self.denoise_input.clone(),
            denoise_output: self.denoise_output.clone(),
            tts_text: self.tts_text.clone(),
            tts_voice: self.tts_voice.clone(),
            tts_style: self.tts_style.clone(),
            tts_output: self.tts_output.clone(),
            caption_transcript: self.caption_transcript.clone(),
            caption_output: self.caption_output.clone(),
            caption_style: self.caption_style.clone(),
            reframe_input: self.reframe_input.clone(),
            reframe_output: self.reframe_output.clone(),
            mg_template: self.mg_template.clone(),
            mg_title: self.mg_title.clone(),
            mg_subtitle: self.mg_subtitle.clone(),
            mg_output: self.mg_output.clone(),
            char_id: self.char_id.clone(),
            char_desc: self.char_desc.clone(),
            shot_id: self.shot_id.clone(),
            shot_workflow: self.shot_workflow.clone(),
            shot_frames: self.shot_frames,
            shot_prompt: self.shot_prompt.clone(),
            publish_media: self.publish_media.clone(),
            publish_caption: self.publish_caption.clone(),
            publish_channel: self.publish_channel.clone(),
            tree_project_dir: self.tree_project_dir.clone(),
            tree_data: self.tree_data.clone(),
            selected_tree_asset: self.selected_tree_asset.clone(),
            regen_prompt: self.regen_prompt.clone(),
            regen_style: self.regen_style.clone(),
            regen_voice: self.regen_voice.clone(),
            health: self.health,
            last_error: self.last_error.clone(),
            jobs: self.jobs.clone(),
            next_job_id: self.next_job_id,
            health_checked: false,
            health_in_flight: false,
            backend: Arc::clone(&self.backend),
            tx,
            rx,
        }
    }
}

impl Default for StudioController {
    fn default() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let backend: Arc<dyn StudioBackend> = Arc::new(crate::adapters::LoopbackMcpBackend::new());
        #[cfg(target_arch = "wasm32")]
        let backend: Arc<dyn StudioBackend> = Arc::new(crate::ports::NoopWebBackend);

        Self::with_backend(backend)
    }
}

impl StudioController {
    pub fn with_backend(backend: Arc<dyn StudioBackend>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            active_tab: StudioTab::ResearchBeats,
            brand: "families_care".into(),
            preset: "youtube_shorts".into(),
            research_topic: String::new(),
            music_prompt: "Warm acoustic lo-fi podcast intro, 96 BPM, gentle guitar".into(),
            music_output: "audio/intro_music.wav".into(),
            music_clip_only: true,
            denoise_input: "raw/host.wav".into(),
            denoise_output: "audio/host_clean.wav".into(),
            tts_text: String::new(),
            tts_voice: "Kore".into(),
            tts_style: "warm conversational podcast host".into(),
            tts_output: "audio/host_tts.wav".into(),
            caption_transcript: "raw/host.wav.transcript.json".into(),
            caption_output: "overlays/captions_4444.mov".into(),
            caption_style: "pop".into(),
            reframe_input: "raw/episode.mp4".into(),
            reframe_output: "exports/short_9x16.mp4".into(),
            mg_template: "lower_third".into(),
            mg_title: "Families.Care".into(),
            mg_subtitle: "Senior Care Guide".into(),
            mg_output: "overlays/lower_third_4444.mov".into(),
            char_id: "studio_mascot".into(),
            char_desc: "Friendly cartoon owl host wearing studio headphones".into(),
            shot_id: "shot_01".into(),
            shot_workflow: "3d_toon".into(),
            shot_frames: 60,
            shot_prompt: String::new(),
            publish_media: "exports/short_9x16.mp4".into(),
            publish_caption: String::new(),
            publish_channel: "youtube".into(),
            tree_project_dir: "tiger_we_are_here".into(),
            tree_data: None,
            selected_tree_asset: None,
            regen_prompt: String::new(),
            regen_style: String::new(),
            regen_voice: String::new(),
            health: ServiceHealth::default(),
            last_error: None,
            jobs: Vec::new(),
            next_job_id: 1,
            health_checked: false,
            health_in_flight: false,
            backend,
            tx,
            rx,
        }
    }

    /// Drain completed background events; call once per frame from `ui::show`.
    pub fn poll_events(&mut self) -> Vec<StudioUiAction> {
        let mut actions = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                WorkerEvent::Health(h) => {
                    self.health = h;
                    self.health_in_flight = false;
                }
                WorkerEvent::JobFinished { id, result } => {
                    let mut finished_tool: Option<String> = None;
                    let mut parsed_tree: Option<TreeData> = None;
                    if let Some(job) = self.jobs.iter_mut().find(|j| j.id == id) {
                        match result {
                            Ok(val) => {
                                job.status = JobStatus::Succeeded;
                                job.output_path = extract_output_path(&val);
                                job.detail = serde_json::to_string_pretty(&val)
                                    .unwrap_or_else(|_| "ok".into());
                                finished_tool = Some(job.tool.clone());
                                if job.tool == "inspect_project_tree" {
                                    if let Ok(td) = parse_tree_response(&val) {
                                        parsed_tree = Some(td);
                                    }
                                }
                                actions.push(StudioUiAction::Status(format!(
                                    "Podcast Studio: {} finished",
                                    job.summary
                                )));
                            }
                            Err(e) => {
                                job.status = JobStatus::Failed;
                                job.detail = e.clone();
                                self.last_error = Some(e);
                            }
                        }
                    }
                    if let Some(td) = parsed_tree {
                        self.tree_data = Some(td);
                    }
                    if matches!(
                        finished_tool.as_deref(),
                        Some("regenerate_asset" | "rebuild_stale" | "restore_take")
                    ) {
                        let dir = self.tree_project_dir.clone();
                        self.dispatch(build_inspect_project_tree(&dir));
                    }
                }
            }
        }
        actions
    }

    pub fn select_tree_item(&mut self, item: &TreeItem) {
        self.selected_tree_asset = Some(item.output.clone());
        self.regen_prompt = item.prompt.clone();
        self.regen_style = item.style.clone();
        self.regen_voice = item.voice.clone();
    }

    pub fn has_in_flight(&self) -> bool {
        self.health_in_flight || self.jobs.iter().any(|j| j.status == JobStatus::Running)
    }

    pub fn ensure_initial_health_check(&mut self) {
        if !self.health_checked {
            self.health_checked = true;
            self.refresh_health();
        }
    }

    pub fn refresh_health(&mut self) {
        if self.health_in_flight {
            return;
        }
        self.health_in_flight = true;
        let backend = Arc::clone(&self.backend);
        let tx = self.tx.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if std::thread::Builder::new()
                .name("podcast-studio-health".into())
                .spawn(move || {
                    let h = backend.check_health();
                    let _ = tx.send(WorkerEvent::Health(h));
                })
                .is_err()
            {
                self.health_in_flight = false;
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = tx.send(WorkerEvent::Health(backend.check_health()));
        }
    }

    pub fn dispatch(&mut self, spec: Result<ToolCallSpec, String>) {
        let spec = match spec {
            Ok(s) => s,
            Err(e) => {
                self.last_error = Some(e);
                return;
            }
        };
        let running = self.jobs.iter().filter(|j| j.status == JobStatus::Running).count();
        if running >= MAX_CONCURRENT_JOBS {
            self.last_error = Some(format!(
                "Too many studio jobs running ({running}/{MAX_CONCURRENT_JOBS}); wait for one to finish."
            ));
            return;
        }
        self.last_error = None;
        let id = self.next_job_id;
        self.next_job_id = self.next_job_id.saturating_add(1);
        self.jobs.insert(
            0,
            JobRecord {
                id,
                tool: spec.tool.clone(),
                summary: spec.label.clone(),
                status: JobStatus::Running,
                output_path: None,
                detail: "Running...".into(),
            },
        );
        if self.jobs.len() > 40 {
            self.jobs.truncate(40);
        }

        let backend = Arc::clone(&self.backend);
        let tx = self.tx.clone();
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Err(e) = std::thread::Builder::new()
                .name(format!("podcast-studio-job-{id}"))
                .spawn(move || {
                    let result = backend.call_tool(&spec);
                    let _ = tx.send(WorkerEvent::JobFinished { id, result });
                })
            {
                let msg = format!("Failed to start studio worker thread: {e}");
                if let Some(j) = self.jobs.iter_mut().find(|j| j.id == id) {
                    j.status = JobStatus::Failed;
                    j.detail = msg.clone();
                }
                self.last_error = Some(msg);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let result = backend.call_tool(&spec);
            let _ = tx.send(WorkerEvent::JobFinished { id, result });
        }
    }

    /// Resolve and sandbox-verify a relative media path inside `PODCAST_MCP_MEDIA_DIR`
    /// before passing it to FilmCraft `file.import`.
    pub fn resolve_import_path(&self, rel: &str) -> Result<String, String> {
        let safe_rel = validate_rel_path(rel, "Import path")?;
        let base_str = self
            .backend
            .media_dir()
            .ok_or_else(|| "PODCAST_MCP_MEDIA_DIR is not configured".to_string())?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let base = std::path::PathBuf::from(&base_str)
                .canonicalize()
                .map_err(|_| "media directory does not exist".to_string())?;
            let target = base
                .join(&safe_rel)
                .canonicalize()
                .map_err(|_| format!("output file not found: {safe_rel}"))?;
            if !target.starts_with(&base) {
                return Err("refusing to import file outside PODCAST_MCP_MEDIA_DIR".into());
            }
            Ok(target.display().to_string())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let trimmed = base_str.trim_end_matches('/');
            Ok(format!("{trimmed}/{safe_rel}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::NoopWebBackend;

    #[test]
    fn controller_records_validation_errors_without_panicking() {
        let mut c = StudioController::with_backend(Arc::new(NoopWebBackend));
        c.dispatch(crate::domain::build_research_brief("", "families_care"));
        assert!(c.last_error.is_some());
        assert!(c.jobs.is_empty());
    }
}
