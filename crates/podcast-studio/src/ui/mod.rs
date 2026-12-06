//! egui presentation layer for the dockable **AI & Podcast Studio** panel.

use crate::application::{StudioController, StudioUiAction};
use crate::domain::{
    BRAND_PRESETS, JobStatus, MOTION_TEMPLATES, PLATFORM_PRESETS, SHOT_WORKFLOWS, StudioTab,
    TreeItem, build_auto_reframe, build_caption_overlay_prores, build_character_pack,
    build_coordinate_shot, build_denoise_voice, build_generate_music, build_inspect_project_tree,
    build_motion_graphic, build_publish_dry_run, build_rebuild_stale, build_regenerate_asset,
    build_research_brief, build_restore_take, build_tts_gemini, format_timecode,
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
                StudioTab::ProjectTree => show_project_tree_tab(ui, ctrl, &mut actions),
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

fn show_project_tree_tab(
    ui: &mut egui::Ui,
    ctrl: &mut StudioController,
    actions: &mut Vec<StudioUiAction>,
) {
    ui.strong("Project Timeframe Tree & Prompt Provenance");
    ui.horizontal(|ui| {
        ui.label("Project:");
        ui.text_edit_singleline(&mut ctrl.tree_project_dir);
        if ui.button("Load Tree").clicked() {
            let spec = build_inspect_project_tree(&ctrl.tree_project_dir);
            ctrl.dispatch(spec);
        }
    });

    let Some(tree) = ctrl.tree_data.clone() else {
        ui.weak("Click 'Load Tree' to inspect Acts, timeframes, prompts, and fresh/stale dependencies.");
        return;
    };

    ui.horizontal_wrapped(|ui| {
        ui.small(format!(
            "{} ({}f @ {}fps)",
            format_timecode(tree.duration_s),
            tree.total_frames,
            tree.fps
        ));
        ui.colored_label(
            egui::Color32::from_rgb(80, 200, 120),
            format!("● Fresh: {}", tree.fresh_count),
        );
        ui.colored_label(
            egui::Color32::from_rgb(235, 175, 60),
            format!("● Stale: {}", tree.stale_count),
        );
        if tree.stale_count > 0
            && ui
                .button(format!("Rebuild Stale ({})", tree.stale_count))
                .clicked()
        {
            let spec = build_rebuild_stale(&ctrl.tree_project_dir);
            ctrl.dispatch(spec);
        }
    });
    ui.add_space(4.0);

    let mut picked: Option<TreeItem> = None;
    let selected_path = ctrl.selected_tree_asset.clone();

    let mut draw_item_row = |ui: &mut egui::Ui, item: &TreeItem| {
        let short = item
            .output
            .rsplit('/')
            .next()
            .unwrap_or(item.output.as_str());
        let is_sel = selected_path.as_deref() == Some(item.output.as_str());
        let dot_col = if item.status == "fresh" {
            egui::Color32::from_rgb(80, 200, 120)
        } else {
            egui::Color32::from_rgb(235, 175, 60)
        };
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(dot_col, "●");
            let range = format!(
                "[{}–{}]",
                format_timecode(item.start_s),
                format_timecode(item.end_s)
            );
            let track = if item.track.is_empty() {
                String::new()
            } else {
                format!("{} ", item.track)
            };
            if ui
                .selectable_label(is_sel, format!("{track}{range} {short}"))
                .clicked()
            {
                picked = Some(item.clone());
            }
            if ui.small_button("Seek").clicked() {
                actions.push(StudioUiAction::SeekPlayhead(item.start_s));
                picked = Some(item.clone());
            }
        });
    };

    for act in &tree.acts {
        let hdr = format!(
            "{} [{}–{}]",
            act.name,
            format_timecode(act.start_s),
            format_timecode(act.end_s)
        );
        egui::CollapsingHeader::new(hdr)
            .default_open(true)
            .show(ui, |ui| {
                for item in &act.items {
                    draw_item_row(ui, item);
                }
            });
    }

    if !tree.spanning.is_empty() {
        egui::CollapsingHeader::new("Spanning & Master Layers")
            .default_open(false)
            .show(ui, |ui| {
                for item in &tree.spanning {
                    draw_item_row(ui, item);
                }
            });
    }

    if let Some(item) = picked {
        ctrl.select_tree_item(&item);
    }

    if let Some(sel_path) = ctrl.selected_tree_asset.clone() {
        let sel_item = tree
            .acts
            .iter()
            .flat_map(|a| a.items.iter())
            .chain(tree.spanning.iter())
            .find(|i| i.output == sel_path);

        if let Some(item) = sel_item {
            ui.separator();
            ui.strong(format!("Inspector: {}", item.output));
            ui.small(format!(
                "Tool: {} · Model: {} · Takes: {}",
                item.tool,
                if item.model.is_empty() { "—" } else { &item.model },
                item.takes_count
            ));
            if !item.takes.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.small("Takes:");
                    for t in &item.takes {
                        let tip = if t.prompt.is_empty() {
                            format!("sha256: {}", t.sha256_short)
                        } else {
                            format!("{} ({})", t.prompt, t.sha256_short)
                        };
                        if ui
                            .small_button(format!("Restore v{:03}", t.take))
                            .on_hover_text(tip)
                            .clicked()
                        {
                            let spec = build_restore_take(&sel_path, t.take);
                            ctrl.dispatch(spec);
                        }
                    }
                });
            }
            if let Some(reason) = &item.stale_reason {
                ui.colored_label(
                    egui::Color32::from_rgb(235, 175, 60),
                    format!("Stale: {reason}"),
                );
            }
            ui.label("Prompt / Script:");
            ui.text_edit_multiline(&mut ctrl.regen_prompt);
            ui.horizontal(|ui| {
                ui.label("Voice:");
                ui.text_edit_singleline(&mut ctrl.regen_voice);
                ui.label("Style:");
                ui.text_edit_singleline(&mut ctrl.regen_style);
            });
            ui.horizontal(|ui| {
                if ui.button("Regenerate (Save Take)").clicked() {
                    let spec = build_regenerate_asset(
                        &sel_path,
                        &ctrl.regen_prompt,
                        &ctrl.regen_style,
                        &ctrl.regen_voice,
                    );
                    ctrl.dispatch(spec);
                }
                if ui.small_button("Import to Project").clicked() {
                    match ctrl.resolve_import_path(&sel_path) {
                        Ok(full) => actions.push(StudioUiAction::ImportMedia(full)),
                        Err(e) => ctrl.last_error = Some(e),
                    }
                }
            });
        }
    }
}
