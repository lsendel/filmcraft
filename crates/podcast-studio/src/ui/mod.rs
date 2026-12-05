//! egui presentation layer for the dockable **AI & Podcast Studio** panel.

use crate::application::{StudioController, StudioUiAction};
use crate::domain::{
    BRAND_PRESETS, JobStatus, MOTION_TEMPLATES, PLATFORM_PRESETS, SHOT_WORKFLOWS, StudioTab,
    build_auto_reframe, build_caption_overlay_prores, build_character_pack,
    build_coordinate_shot, build_denoise_voice, build_generate_music, build_motion_graphic,
    build_publish_dry_run, build_research_brief, build_tts_gemini,
};

pub fn show(ui: &mut egui::Ui, ctrl: &mut StudioController) -> Vec<StudioUiAction> {
    ctrl.ensure_initial_health_check();
    let mut actions = ctrl.poll_events();
    if ctrl.has_in_flight() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(120));
    }

    egui::ScrollArea::vertical()
        .id_salt("podcastStudio.scroll")
        .show(ui, |ui| {
            // Header + service status pills
            ui.horizontal_wrapped(|ui| {
                ui.strong("AI & Podcast Studio");
                ui.separator();
                status_pill(ui, "MCP :8787", ctrl.health.podcast_mcp);
                status_pill(ui, "Blender :9876", ctrl.health.blender_mcp);
                status_pill(ui, "Postiz :5000", ctrl.health.postiz);
                if ui.small_button("Refresh").clicked() {
                    ctrl.refresh_health();
                }
            });

            // Brand & platform selector bar
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label("Brand:");
                egui::ComboBox::from_id_salt("podcastStudio.brand")
                    .selected_text(&ctrl.brand)
                    .show_ui(ui, |ui| {
                        for b in BRAND_PRESETS {
                            ui.selectable_value(&mut ctrl.brand, b.to_string(), b);
                        }
                    });
                ui.label("Preset:");
                egui::ComboBox::from_id_salt("podcastStudio.preset")
                    .selected_text(&ctrl.preset)
                    .show_ui(ui, |ui| {
                        for p in PLATFORM_PRESETS {
                            ui.selectable_value(&mut ctrl.preset, p.to_string(), p);
                        }
                    });
            });

            ui.separator();

            // 5 workflow tabs
            ui.horizontal_wrapped(|ui| {
                for tab in StudioTab::ALL {
                    let selected = ctrl.active_tab == tab;
                    if ui.selectable_label(selected, tab.label()).clicked() {
                        ctrl.active_tab = tab;
                    }
                }
            });

            ui.separator();

            if let Some(err) = &ctrl.last_error {
                ui.colored_label(egui::Color32::from_rgb(235, 95, 95), err);
                ui.add_space(4.0);
            }

            match ctrl.active_tab {
                StudioTab::ResearchBeats => show_research_tab(ui, ctrl),
                StudioTab::AiAudio => show_audio_tab(ui, ctrl),
                StudioTab::VisualsReframe => show_visuals_tab(ui, ctrl),
                StudioTab::CartoonShotDirector => show_cartoon_3d_tab(ui, ctrl),
                StudioTab::ExportPublish => show_export_tab(ui, ctrl),
            }

            ui.add_space(8.0);
            ui.separator();
            ui.strong("Recent Studio Jobs");
            if ctrl.jobs.is_empty() {
                ui.weak("No jobs dispatched yet.");
            } else {
                let mut import_requests: Vec<Result<String, String>> = Vec::new();
                for job in &ctrl.jobs {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            let (badge, color) = match job.status {
                                JobStatus::Running => ("RUNNING", egui::Color32::from_rgb(230, 180, 60)),
                                JobStatus::Succeeded => ("DONE", egui::Color32::from_rgb(80, 200, 120)),
                                JobStatus::Failed => ("FAILED", egui::Color32::from_rgb(235, 95, 95)),
                            };
                            ui.colored_label(color, badge);
                            ui.strong(&job.summary);
                            if let Some(out_rel) = &job.output_path {
                                if job.status == JobStatus::Succeeded
                                    && ui.small_button("Import to Project").clicked()
                                {
                                    import_requests.push(ctrl.resolve_import_path(out_rel));
                                }
                            }
                        });
                        if job.status == JobStatus::Failed {
                            ui.small(&job.detail);
                        }
                    });
                }
                for res in import_requests {
                    match res {
                        Ok(path) => actions.push(StudioUiAction::ImportMedia(path)),
                        Err(e) => ctrl.last_error = Some(e),
                    }
                }
            }
        });

    actions
}

fn status_pill(ui: &mut egui::Ui, label: &str, online: bool) {
    let color = if online {
        egui::Color32::from_rgb(80, 200, 120)
    } else {
        egui::Color32::from_rgb(150, 150, 160)
    };
    let dot = if online { "●" } else { "○" };
    ui.colored_label(color, format!("{dot} {label}"));
}

fn show_research_tab(ui: &mut egui::Ui, ctrl: &mut StudioController) {
    ui.label("Topic / YouTube Outlier Research:");
    ui.text_edit_singleline(&mut ctrl.research_topic);
    if ui.button("Run Research Brief").clicked() {
        let spec = build_research_brief(&ctrl.research_topic, &ctrl.brand);
        ctrl.dispatch(spec);
    }
}

fn show_audio_tab(ui: &mut egui::Ui, ctrl: &mut StudioController) {
    ui.strong("Lyria 3.5 AI Music");
    ui.text_edit_multiline(&mut ctrl.music_prompt);
    ui.horizontal(|ui| {
        ui.label("Out:");
        ui.text_edit_singleline(&mut ctrl.music_output);
        ui.checkbox(&mut ctrl.music_clip_only, "30s clip");
    });
    if ui.button("Generate Music (Lyria)").clicked() {
        let spec = build_generate_music(&ctrl.music_prompt, &ctrl.music_output, ctrl.music_clip_only);
        ctrl.dispatch(spec);
    }

    ui.separator();
    ui.strong("DeepFilterNet3 48 kHz Speech Isolation (Offline)");
    ui.horizontal(|ui| {
        ui.label("In:");
        ui.text_edit_singleline(&mut ctrl.denoise_input);
    });
    ui.horizontal(|ui| {
        ui.label("Out:");
        ui.text_edit_singleline(&mut ctrl.denoise_output);
    });
    if ui.button("Denoise Voice (DeepFilterNet3)").clicked() {
        let spec = build_denoise_voice(&ctrl.denoise_input, &ctrl.denoise_output);
        ctrl.dispatch(spec);
    }

    ui.separator();
    ui.strong("Gemini 3.8 Flash TTS");
    ui.text_edit_multiline(&mut ctrl.tts_text);
    ui.horizontal(|ui| {
        ui.label("Voice:");
        ui.text_edit_singleline(&mut ctrl.tts_voice);
        ui.label("Out:");
        ui.text_edit_singleline(&mut ctrl.tts_output);
    });
    ui.horizontal(|ui| {
        ui.label("Style:");
        ui.text_edit_singleline(&mut ctrl.tts_style);
    });
    if ui.button("Synthesize Voice (Gemini TTS)").clicked() {
        let spec = build_tts_gemini(&ctrl.tts_text, &ctrl.tts_voice, &ctrl.tts_style, &ctrl.tts_output);
        ctrl.dispatch(spec);
    }
}

fn show_visuals_tab(ui: &mut egui::Ui, ctrl: &mut StudioController) {
    ui.strong("ProRes 4444 Alpha Captions (Native FilmCraft Track V3)");
    ui.horizontal(|ui| {
        ui.label("Transcript:");
        ui.text_edit_singleline(&mut ctrl.caption_transcript);
    });
    ui.horizontal(|ui| {
        ui.label("Out (.mov):");
        ui.text_edit_singleline(&mut ctrl.caption_output);
    });
    ui.horizontal(|ui| {
        ui.label("Style:");
        for st in ["pop", "pill", "card", "glow"] {
            ui.selectable_value(&mut ctrl.caption_style, st.to_string(), st);
        }
    });
    if ui.button("Render ProRes 4444 Captions").clicked() {
        let spec = build_caption_overlay_prores(
            &ctrl.caption_transcript,
            &ctrl.caption_output,
            &ctrl.caption_style,
            &ctrl.brand,
            &ctrl.preset,
        );
        ctrl.dispatch(spec);
    }

    ui.separator();
    ui.strong("Scene-Aware Auto Reframe");
    ui.horizontal(|ui| {
        ui.label("In:");
        ui.text_edit_singleline(&mut ctrl.reframe_input);
    });
    ui.horizontal(|ui| {
        ui.label("Out:");
        ui.text_edit_singleline(&mut ctrl.reframe_output);
    });
    if ui.button("Run Auto Reframe").clicked() {
        let spec = build_auto_reframe(&ctrl.reframe_input, &ctrl.reframe_output, &ctrl.preset);
        ctrl.dispatch(spec);
    }

    ui.separator();
    ui.strong("EffectCraft Motion Graphic (ProRes 4444 RGBA)");
    ui.horizontal(|ui| {
        ui.label("Template:");
        egui::ComboBox::from_id_salt("podcastStudio.mgTemplate")
            .selected_text(&ctrl.mg_template)
            .show_ui(ui, |ui| {
                for tpl in MOTION_TEMPLATES {
                    ui.selectable_value(&mut ctrl.mg_template, tpl.to_string(), tpl);
                }
            });
    });
    ui.horizontal(|ui| {
        ui.label("Title:");
        ui.text_edit_singleline(&mut ctrl.mg_title);
    });
    ui.horizontal(|ui| {
        ui.label("Subtitle:");
        ui.text_edit_singleline(&mut ctrl.mg_subtitle);
    });
    ui.horizontal(|ui| {
        ui.label("Out (.mov):");
        ui.text_edit_singleline(&mut ctrl.mg_output);
    });
    if ui.button("Render EffectCraft Graphic (ProRes 4444)").clicked() {
        let spec = build_motion_graphic(
            &ctrl.mg_template,
            &ctrl.mg_title,
            &ctrl.mg_subtitle,
            &ctrl.mg_output,
            &ctrl.brand,
            &ctrl.preset,
        );
        ctrl.dispatch(spec);
    }
}

fn show_cartoon_3d_tab(ui: &mut egui::Ui, ctrl: &mut StudioController) {
    ui.strong("2D Cartoon Character Pack (Preston Blair 9-Viseme)");
    ui.horizontal(|ui| {
        ui.label("Char ID:");
        ui.text_edit_singleline(&mut ctrl.char_id);
    });
    ui.text_edit_multiline(&mut ctrl.char_desc);
    if ui.button("Generate Character Pack").clicked() {
        let spec = build_character_pack(&ctrl.char_id, &ctrl.char_desc);
        ctrl.dispatch(spec);
    }

    ui.separator();
    ui.strong("Blender 5.3 <-> AI Video Shot Director");
    ui.horizontal(|ui| {
        ui.label("Shot ID:");
        ui.text_edit_singleline(&mut ctrl.shot_id);
        ui.label("Frames:");
        ui.add(egui::DragValue::new(&mut ctrl.shot_frames).range(1..=3600));
    });
    ui.horizontal(|ui| {
        ui.label("Workflow:");
        egui::ComboBox::from_id_salt("podcastStudio.workflow")
            .selected_text(&ctrl.shot_workflow)
            .show_ui(ui, |ui| {
                for wf in SHOT_WORKFLOWS {
                    ui.selectable_value(&mut ctrl.shot_workflow, wf.to_string(), wf);
                }
            });
    });
    ui.label("Optional AI Prompt (for 3d_to_ai_video / manipulate_video):");
    ui.text_edit_singleline(&mut ctrl.shot_prompt);
    if ui.button("Coordinate & Render Shot").clicked() {
        let spec = build_coordinate_shot(
            &ctrl.shot_id,
            &ctrl.shot_workflow,
            &ctrl.brand,
            &ctrl.preset,
            ctrl.shot_frames,
            &ctrl.shot_prompt,
        );
        ctrl.dispatch(spec);
    }
}

fn show_export_tab(ui: &mut egui::Ui, ctrl: &mut StudioController) {
    ui.strong("Postiz / Social Publish (Safe Dry-Run First)");
    ui.horizontal(|ui| {
        ui.label("Media:");
        ui.text_edit_singleline(&mut ctrl.publish_media);
    });
    ui.horizontal(|ui| {
        ui.label("Channel:");
        for ch in ["youtube", "tiktok", "instagram", "facebook"] {
            ui.selectable_value(&mut ctrl.publish_channel, ch.to_string(), ch);
        }
    });
    ui.label("Caption:");
    ui.text_edit_multiline(&mut ctrl.publish_caption);
    if ui.button("Preview Publish (Dry-Run)").clicked() {
        let spec = build_publish_dry_run(&ctrl.publish_media, &ctrl.publish_caption, &ctrl.publish_channel, &ctrl.preset);
        ctrl.dispatch(spec);
    }
}
