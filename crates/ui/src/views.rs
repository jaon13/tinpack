//! Expanded Design B Spatial Sheet views (all 11 installer/maintenance/backup/update screens).

use std::time::Instant;

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    TextureHandle, ViewportCommand, vec2,
};
use tinpack_core::archive::read_manifest_from_packed_exe;
use tinpack_core::backup;
use tinpack_core::container::{ContainerKind, inspect_container};
use tinpack_core::manifest::InstallScope;

use crate::modals::{pick_folder_native, with_native_dialog};
use crate::runner::{WorkerBridge, launch_installed_app};
use crate::state::{
    DiffContext, DiffModalState, DiffTab, FolderTarget, Preset, RunKind, UiState, View,
};
use crate::theme::Palette;

/// Render the expanded Spatial Sheet window (header, active view body, toast, adaptive dock).
pub fn render_sheet(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    logo_tex: Option<&TextureHandle>,
    worker: &WorkerBridge,
) {
    render_header(ui, state, palette, logo_tex);
    ui.add_space(4.0);

    let dock_tabs = state.effective_dock_tabs();
    let show_dock = dock_tabs.len() > 1
        && (matches!(
            state.view,
            View::Install | View::Options | View::Backup | View::Update
        ) || (state.is_installed() && state.view == View::Maintenance));
    let toast_active = state
        .toast
        .as_ref()
        .is_some_and(|t| Instant::now() < t.expires_at);
    let reserved_bottom =
        (if show_dock { 54.0 } else { 0.0 }) + (if toast_active { 40.0 } else { 0.0 });
    let scroll_height = (ui.available_height() - reserved_bottom).max(120.0);

    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), scroll_height),
        Layout::top_down(Align::LEFT),
        |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(scroll_height)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match state.view {
                        View::Install => render_install(ui, state, palette, worker),
                        View::Options => render_options(ui, state, palette),
                        View::Backup => render_backup(ui, state, palette, worker),
                        View::Update => render_update(ui, state, palette, worker),
                        View::Running => render_running(ui, state, palette),
                        View::Lock => render_lock(ui, state, palette, worker),
                        View::Error => render_error(ui, state, palette, worker),
                        View::Done => render_done(ui, state, palette),
                        View::Maintenance => render_maintenance(ui, state, palette, worker),
                        View::Modify => render_modify(ui, state, palette, worker),
                        View::Uninstall => render_uninstall(ui, state, palette, worker),
                    }
                });
        },
    );

    // Transient soft toast
    if let Some(ref toast) = state.toast {
        if Instant::now() < toast.expires_at {
            ui.add_space(4.0);
            Frame::new()
                .fill(Palette::tint(toast.color, 26))
                .stroke(Stroke::new(1.0f32, Palette::tint(toast.color, 95)))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(&toast.message).color(toast.color));
                });
        } else {
            state.toast = None;
        }
    }

    if show_dock {
        ui.add_space(6.0);
        render_dock(ui, state, palette);
    }
}

fn render_header(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    logo_tex: Option<&TextureHandle>,
) {
    let s = state.locale.strings();
    // Drag grip handle
    let (grip_rect, grip_resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::drag());
    if grip_resp.drag_started() && !state.embedded_preview && state.floating_mode {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let bar = egui::Rect::from_center_size(grip_rect.center(), vec2(40.0, 4.0));
    ui.painter()
        .rect_filled(bar, 2.0, Palette::tint(palette.text_muted, 95));

    ui.horizontal(|ui| {
        if let Some(tex) = logo_tex {
            ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(32.0, 32.0)));
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(
                RichText::new(&state.manifest.app.name)
                    .strong()
                    .color(palette.text),
            );
            ui.label(
                RichText::new(format!(
                    "{} {}",
                    s.version_prefix, state.manifest.app.version
                ))
                .small()
                .color(palette.text_muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if close_icon_button(ui, s.close_tooltip, palette) && !state.embedded_preview {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
            if state.floating_mode && minimize_icon_button(ui, s.minimize_tooltip, palette) {
                state.pinned = false;
                state.expanded = false;
            }
            if state.floating_mode && pin_icon_button(ui, state.pinned, s.pin_tooltip, palette) {
                state.pinned = !state.pinned;
            }
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(s.lang_toggle)
                            .small()
                            .color(palette.text_muted),
                    )
                    .fill(palette.surface_subtle)
                    .stroke(Stroke::new(1.0f32, palette.border_soft))
                    .corner_radius(CornerRadius::same(12)),
                )
                .clicked()
            {
                state.locale = state.locale.toggle();
            }
        });
    });
}

fn render_install(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    worker: &WorkerBridge,
) {
    let s = state.locale.strings();
    let req = state.required_space_bytes();
    let avail = state.available_space_bytes();
    let low_space = avail < req;
    let status_color = if low_space {
        palette.error
    } else {
        palette.success
    };

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "● {}",
                if low_space {
                    s.low_space_title
                } else {
                    s.ready_line
                }
            ))
            .color(status_color)
            .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "{} {} ({} {})",
                    UiState::format_bytes(avail),
                    s.free_word,
                    s.required_word,
                    UiState::format_bytes(req)
                ))
                .small()
                .color(if low_space {
                    palette.error
                } else {
                    palette.text_muted
                }),
            );
        });
    });

    let (change_clicked, _) = folder_card(
        ui,
        s.folder_label,
        &state.install_dir.to_string_lossy(),
        Some(s.change_btn),
        None,
        palette,
    );
    if change_clicked {
        pick_folder_native(state, FolderTarget::Install);
    }

    if low_space {
        Frame::new()
            .fill(Palette::tint(palette.error, 26))
            .stroke(Stroke::new(1.0f32, Palette::tint(palette.error, 100)))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.label(RichText::new(s.low_space_hint).color(palette.error));
            });
    }

    if state.is_installed() && state.flags.show_backup {
        card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(s.auto_backup_label).color(palette.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    toggle_switch(ui, &mut state.auto_backup, palette);
                });
            });
        });
    }

    if state.flags.show_eula {
        ui.horizontal(|ui| {
            ui.checkbox(&mut state.eula_accepted, s.eula_agree);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .link(RichText::new(s.eula_view).color(palette.accent))
                    .clicked()
                {
                    state.eula_modal_open = true;
                }
            });
        });
    }

    let can_start = state.can_start_install();
    if primary_button(ui, s.start_install, can_start, palette.accent, palette) {
        state.begin_run(RunKind::Install, s.step_1_install);
        worker.start_install_like(state, RunKind::Install, false);
    }

    if state.existing_receipt.is_some() {
        ui.vertical_centered(|ui| {
            if ui
                .link(RichText::new(s.maint_link).color(palette.text_muted))
                .clicked()
            {
                state.view = View::Maintenance;
            }
        });
    }
}

fn render_options(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette) {
    let s = state.locale.strings();
    if state.flags.show_presets {
        if state.flags.show_service {
            let presets = [
                (s.preset_std, state.preset == Preset::Standard),
                (s.preset_svc, state.preset == Preset::WithService),
                (s.preset_min, state.preset == Preset::Minimal),
            ];
            if let Some(idx) = segmented_pill_track(ui, &presets, true, palette) {
                state.apply_preset(match idx {
                    0 => Preset::Standard,
                    1 => Preset::WithService,
                    _ => Preset::Minimal,
                });
            }
        } else {
            let presets = [
                (s.preset_std, state.preset != Preset::Minimal),
                (s.preset_min, state.preset == Preset::Minimal),
            ];
            if let Some(idx) = segmented_pill_track(ui, &presets, true, palette) {
                state.apply_preset(if idx == 0 {
                    Preset::Standard
                } else {
                    Preset::Minimal
                });
            }
        }
    }

    if state.flags.show_data_dir {
        let (data_change_clicked, _) = folder_card(
            ui,
            s.data_folder_label,
            &state.data_dir.to_string_lossy(),
            Some(s.change_btn),
            None,
            palette,
        );
        if data_change_clicked {
            pick_folder_native(state, FolderTarget::Data);
        }
    }

    if state.flags.show_scope || state.flags.show_service {
        card_frame(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if state.flags.show_scope {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.scope_label).color(palette.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let lbl = match state.scope {
                            InstallScope::PerMachine => s.all_users,
                            InstallScope::PerUser => s.current_user,
                        };
                        if compact_pill_button(ui, lbl, palette) {
                            state.scope = match state.scope {
                                InstallScope::PerMachine => InstallScope::PerUser,
                                InstallScope::PerUser => InstallScope::PerMachine,
                            };
                        }
                    });
                });
            }
            if state.flags.show_scope && state.flags.show_service {
                ui.separator();
            }
            if state.flags.show_service {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.port_label).color(palette.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_sized(
                            [90.0, 26.0],
                            egui::TextEdit::singleline(&mut state.port)
                                .margin(Margin::symmetric(8, 4)),
                        );
                    });
                });
            }
        });
    }

    if state.flags.show_config || state.flags.show_db {
        card_frame(palette).show(ui, |ui| {
            if state.flags.show_config {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.merge_cfg_label).color(palette.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        toggle_switch(ui, &mut state.merge_config, palette);
                    });
                });
            }
            if state.flags.show_db {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.auto_db_label).color(palette.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        toggle_switch(ui, &mut state.auto_db, palette);
                    });
                });
            }
            if state.flags.show_backup && state.flags.show_db {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.backup_db_label).color(palette.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        toggle_switch(ui, &mut state.backup_db, palette);
                    });
                });
            }
        });
    }
}

fn render_backup(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette, worker: &WorkerBridge) {
    let s = state.locale.strings();
    ui.horizontal(|ui| {
        let save_w = 68.0;
        let spacing = ui.spacing().item_spacing.x;
        let edit_w = (ui.available_width() - save_w - spacing).max(120.0);
        ui.add_sized(
            [edit_w, 30.0],
            egui::TextEdit::singleline(&mut state.new_backup_tag)
                .hint_text(s.backup_tag_hint)
                .margin(Margin::symmetric(10, 6)),
        );
        if ui
            .add_sized(
                [save_w, 30.0],
                egui::Button::new(RichText::new(s.backup_save_btn).color(palette.accent_fg))
                    .fill(palette.accent)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(15)),
            )
            .clicked()
        {
            let tag = state.new_backup_tag.trim().to_owned();
            state.new_backup_tag.clear();
            worker.start_backup_create(state, tag);
        }
    });

    let primary_lbl = if state.manifest.backup.allow_ui_store_dir_edit {
        Some(s.change_btn)
    } else {
        None
    };
    let (change_clicked, import_clicked) = folder_card(
        ui,
        s.backup_folder_label,
        &state.backup_dir.to_string_lossy(),
        primary_lbl,
        Some(s.import_btn),
        palette,
    );
    if change_clicked {
        pick_folder_native(state, FolderTarget::Backup);
    }
    if import_clicked
        && let Some(file) = with_native_dialog(state, || {
            rfd::FileDialog::new()
                .add_filter("Backup", &["tpbak"])
                .pick_file()
        })
    {
        let id = file.to_string_lossy().into_owned();
        state.diff_modal = Some(DiffModalState {
            context: DiffContext::Restore {
                snapshot_id: id.clone(),
            },
            tab: DiffTab::Summary,
        });
        worker.start_restore_diff(state, id);
    }

    if state.manifest.backup.allow_ui_retention_edit {
        ui.horizontal(|ui| {
            ui.label(RichText::new(s.max_keep_label).color(palette.text_muted));
            let values = [3usize, 5, 10, 0];
            let labels = ["3", "5", "10", s.unlimited];
            let items: Vec<(&str, bool)> = values
                .iter()
                .zip(labels)
                .map(|(&n, lbl)| (lbl, state.max_snapshots == n))
                .collect();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let track_w = (ui.available_width() - 8.0).clamp(160.0, 280.0);
                ui.allocate_ui_with_layout(
                    vec2(track_w, 34.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(track_w);
                        if let Some(idx) = segmented_pill_track(ui, &items, true, palette) {
                            let n = values[idx];
                            state.max_snapshots = n;
                            if !state.demo_mode {
                                if let Err(err) = backup::prune_snapshots(&state.backup_dir, n) {
                                    state.push_toast(err.to_string(), palette.error);
                                }
                                state.refresh_snapshots();
                            }
                        }
                    },
                );
            });
        });
    }

    if state.snapshots.is_empty() {
        card_frame(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(s.no_backups_yet).color(palette.text_muted));
            });
            ui.add_space(12.0);
        });
        return;
    }

    let list = state.snapshots.clone();
    for snap in list {
        card_frame(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(format!("{} (v{})", snap.tag, snap.version))
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(UiState::format_bytes(snap.archive_size_bytes))
                            .small()
                            .color(palette.text_muted),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if snap.locked {
                        ui.label(
                            RichText::new(s.protected_badge)
                                .small()
                                .color(palette.warning),
                        );
                    }
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if compact_pill_button(ui, s.lock_btn, palette) {
                    worker.toggle_snapshot_lock(state, snap.id.clone(), !snap.locked);
                }
                if compact_pill_button(ui, s.compare_btn, palette) {
                    state.diff_modal = Some(DiffModalState {
                        context: DiffContext::Restore {
                            snapshot_id: snap.id.clone(),
                        },
                        tab: DiffTab::Summary,
                    });
                    worker.start_restore_diff(state, snap.id.clone());
                }
                if compact_pill_button(ui, s.export_btn, palette)
                    && let Some(dir) =
                        with_native_dialog(state, || rfd::FileDialog::new().pick_folder())
                {
                    match backup::export_snapshot(&state.backup_dir, &snap.id, &dir) {
                        Ok(_) => state.push_toast(s.export_btn, palette.success),
                        Err(err) => state.push_toast(err.to_string(), palette.error),
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(s.restore_btn)
                                    .small()
                                    .strong()
                                    .color(palette.accent_fg),
                            )
                            .fill(palette.accent)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(13))
                            .min_size(vec2(64.0, 24.0)),
                        )
                        .clicked()
                    {
                        state.begin_run(RunKind::Restore, s.step_1_install);
                        worker.start_restore(state, snap.id);
                    }
                });
            });
        });
    }
}

fn render_update(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette, worker: &WorkerBridge) {
    let s = state.locale.strings();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(s.update_verified)
                .color(palette.success)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(s.update_quick).color(palette.text_muted));
        });
    });
    card_frame(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(&state.manifest.app.name)
                .strong()
                .color(palette.text),
        );
        ui.label(RichText::new(s.update_note_default).color(palette.text_muted));
        if compact_pill_button(ui, s.diff_btn, palette) {
            state.diff_modal = Some(DiffModalState {
                context: DiffContext::Install,
                tab: DiffTab::Summary,
            });
            worker.start_install_diff(state);
        }
    });
    if let Some(ref note) = state.local_update_note {
        ui.label(RichText::new(note).color(palette.accent));
    }
    if state.is_installed() && state.flags.show_backup {
        card_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(s.auto_backup_label).color(palette.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    toggle_switch(ui, &mut state.auto_backup, palette);
                });
            });
        });
    }
    if primary_button(ui, s.update_prepare_btn, true, palette.accent, palette) {
        state.diff_modal = Some(DiffModalState {
            context: DiffContext::Install,
            tab: DiffTab::Summary,
        });
        worker.start_install_diff(state);
    }
    ui.vertical_centered(|ui| {
        if ui.link(s.update_local_btn).clicked()
            && let Some(exe) = with_native_dialog(state, || {
                rfd::FileDialog::new()
                    .add_filter("Installer", &["exe"])
                    .pick_file()
            })
        {
            match inspect_container(&exe) {
                Ok(ContainerKind::Packed { footer, .. }) => {
                    match read_manifest_from_packed_exe(&exe, &footer) {
                        Ok(m) => {
                            state.local_update_note =
                                Some(format!("{} v{}", m.app.name, m.app.version));
                        }
                        Err(err) => state.push_toast(err.to_string(), palette.error),
                    }
                }
                _ => state.push_toast("Not a valid installer package", palette.error),
            }
        }
    });
}

fn render_running(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette) {
    let s = state.locale.strings();
    let frac = (f32::from(state.progress_pct) / 100.0).clamp(0.0, 1.0);
    let step_idx = ((frac * 4.0) as usize).min(3);
    let step_msg = match step_idx {
        0 => s.step_1_install,
        1 => s.step_2_install,
        2 => s.step_3_install,
        _ => s.step_4_install,
    };
    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(format!("{}%", state.progress_pct))
                .size(28.0)
                .strong()
                .color(palette.accent),
        );
        ui.add(egui::ProgressBar::new(frac).animate(true));
        ui.add_space(6.0);
        ui.label(RichText::new(step_msg).color(palette.text));
        if !state.progress_message.is_empty() {
            ui.label(
                RichText::new(&state.progress_message)
                    .small()
                    .color(palette.text_muted),
            );
        }
    });
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        if state.floating_mode && secondary_pill_button(ui, s.minimize_btn, palette) {
            state.pinned = false;
            state.expanded = false;
        }
        if secondary_pill_button(ui, s.view_logs_btn, palette) {
            state.log_modal_open = true;
        }
    });
}

fn render_lock(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette, worker: &WorkerBridge) {
    let s = state.locale.strings();
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(s.lock_title).strong().color(palette.warning));
        ui.label(RichText::new(s.lock_sub).color(palette.text_muted));
    });
    card_frame(palette).show(ui, |ui| {
        if state.locked_processes.is_empty() {
            ui.label(RichText::new(&state.manifest.app.name).color(palette.text));
        } else {
            for proc_info in &state.locked_processes {
                ui.label(
                    RichText::new(format!("• {} ({})", proc_info.app_name, proc_info.pid))
                        .color(palette.text),
                );
            }
        }
    });
    if primary_button(ui, s.lock_close_and_go, true, palette.accent, palette) {
        state.begin_run(state.run_kind, s.step_1_install);
        worker.start_install_like(state, state.run_kind, true);
    }
}

fn render_error(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette, worker: &WorkerBridge) {
    let s = state.locale.strings();
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(s.error_title).strong().color(palette.error));
        ui.label(RichText::new(s.error_sub).color(palette.text_muted));
    });
    card_frame(palette).show(ui, |ui| {
        ui.label(RichText::new(&state.error_summary).color(palette.error));
    });
    ui.horizontal(|ui| {
        if secondary_pill_button(ui, s.view_logs_btn, palette) {
            state.log_modal_open = true;
        }
        if primary_button(ui, s.retry_btn, true, palette.accent, palette) {
            state.begin_run(RunKind::Install, s.step_1_install);
            worker.start_install_like(state, RunKind::Install, false);
        }
    });
}

fn render_done(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette) {
    let s = state.locale.strings();
    let title = if state.reboot_required {
        s.done_reboot_title
    } else {
        match state.run_kind {
            RunKind::Install | RunKind::Update => s.done_install_title,
            RunKind::Restore => s.done_restore_title,
            RunKind::Repair => s.done_repair_title,
            RunKind::Modify => s.done_modify_title,
            RunKind::Uninstall => s.done_uninstall_title,
        }
    };
    let sub = if state.reboot_required {
        s.done_reboot_sub
    } else if state.run_kind == RunKind::Uninstall {
        if state.purge_user_data {
            s.done_uninstall_purged
        } else {
            s.done_uninstall_kept
        }
    } else {
        s.done_sub
    };
    ui.add_space(18.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(if state.reboot_required { "!" } else { "✓" })
                .size(34.0)
                .color(if state.reboot_required {
                    palette.warning
                } else {
                    palette.success
                }),
        );
        ui.label(RichText::new(title).strong().color(palette.text));
        ui.label(RichText::new(sub).color(palette.text_muted));
    });
    ui.add_space(14.0);
    if state.reboot_required {
        ui.horizontal(|ui| {
            if secondary_pill_button(ui, s.restart_later_btn, palette) && !state.embedded_preview {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
            if primary_button(ui, s.restart_now_btn, true, palette.accent, palette)
                && !state.embedded_preview
            {
                ui.ctx().send_viewport_cmd(ViewportCommand::Close);
            }
        });
    } else if state.run_kind == RunKind::Uninstall {
        if primary_button(ui, s.close_btn, true, palette.accent, palette) && !state.embedded_preview
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    } else {
        if primary_button(ui, s.launch_exit_btn, true, palette.accent, palette)
            && !state.embedded_preview
        {
            launch_installed_app(state);
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if state.flags.show_backup && state.run_kind != RunKind::Uninstall {
            ui.vertical_centered(|ui| {
                if ui.link(s.open_backups_btn).clicked() {
                    state.view = View::Backup;
                    state.refresh_snapshots();
                }
            });
        }
    }
}

fn render_maintenance(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    worker: &WorkerBridge,
) {
    let s = state.locale.strings();
    if action_card(
        ui,
        s.maint_modify,
        s.maint_modify_sub,
        palette.accent,
        palette,
    ) {
        state.view = View::Modify;
    }
    if action_card(
        ui,
        s.maint_repair,
        s.maint_repair_sub,
        palette.success,
        palette,
    ) {
        state.begin_run(RunKind::Repair, s.step_1_install);
        worker.start_install_like(state, RunKind::Repair, false);
    }
    if action_card(
        ui,
        s.maint_uninstall,
        s.maint_uninstall_sub,
        palette.error,
        palette,
    ) {
        state.view = View::Uninstall;
    }
    if !state.is_installed() {
        ui.vertical_centered(|ui| {
            if ui.link(s.back_btn).clicked() {
                state.view = View::Install;
            }
        });
    }
}

fn render_modify(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette, worker: &WorkerBridge) {
    let s = state.locale.strings();
    card_frame(palette).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(s.modify_core_label)
                    .strong()
                    .color(palette.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(s.required_badge)
                        .small()
                        .color(palette.text_muted),
                );
            });
        });
        for comp in &state.manifest.components {
            if comp.required {
                continue;
            }
            let mut checked = state.selected_components.contains(&comp.id);
            let label = match state.locale {
                crate::i18n::Locale::Ko if !comp.name_ko.is_empty() => &comp.name_ko,
                _ if !comp.name_en.is_empty() => &comp.name_en,
                _ => &comp.id,
            };
            if ui.checkbox(&mut checked, label).changed() {
                if checked {
                    state.selected_components.insert(comp.id.clone());
                } else {
                    state.selected_components.remove(&comp.id);
                }
            }
        }
    });
    ui.horizontal(|ui| {
        if secondary_pill_button(ui, s.cancel_btn, palette) {
            state.view = View::Maintenance;
        }
        if primary_button(ui, s.modify_apply_btn, true, palette.accent, palette) {
            state.begin_run(RunKind::Modify, s.step_1_install);
            worker.start_install_like(state, RunKind::Modify, false);
        }
    });
}

fn render_uninstall(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    worker: &WorkerBridge,
) {
    let s = state.locale.strings();
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new(s.uninstall_prompt)
                .strong()
                .color(palette.text),
        );
    });
    card_frame(palette).show(ui, |ui| {
        if state.flags.show_backup {
            ui.horizontal(|ui| {
                ui.label(RichText::new(s.uninstall_backup_toggle).color(palette.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    toggle_switch(ui, &mut state.backup_before_uninstall, palette);
                });
            });
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(s.uninstall_purge_toggle).color(palette.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                toggle_switch(ui, &mut state.purge_user_data, palette);
            });
        });
    });
    if state.purge_user_data {
        ui.label(RichText::new(s.uninstall_purge_warn).color(palette.warning));
    }
    ui.horizontal(|ui| {
        if secondary_pill_button(ui, s.cancel_btn, palette) {
            state.view = View::Maintenance;
        }
        if primary_button(ui, s.uninstall_start_btn, true, palette.error, palette) {
            state.begin_run(RunKind::Uninstall, s.step_1_install);
            worker.start_uninstall(state);
        }
    });
}

fn render_dock(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette) {
    let s = state.locale.strings();
    let tabs = state.effective_dock_tabs();
    Frame::new()
        .fill(palette.surface_subtle)
        .stroke(Stroke::new(1.0f32, palette.border_soft))
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            ui.columns(tabs.len(), |cols| {
                for (col, tab) in cols.iter_mut().zip(tabs) {
                    let lbl = match tab {
                        View::Install => s.dock_install,
                        View::Maintenance => s.dock_manage,
                        View::Options => s.dock_options,
                        View::Backup => s.dock_backup,
                        View::Update => s.dock_update,
                        _ => "",
                    };
                    let active = state.view == tab;
                    let fill = if active {
                        palette.accent
                    } else {
                        Color32::TRANSPARENT
                    };
                    let fg = if active {
                        palette.accent_fg
                    } else {
                        palette.text_muted
                    };
                    if col
                        .add_sized(
                            [col.available_width(), 30.0],
                            egui::Button::new(RichText::new(lbl).color(fg))
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(18)),
                        )
                        .clicked()
                    {
                        state.view = tab;
                        if tab == View::Backup {
                            state.refresh_snapshots();
                        }
                    }
                }
            });
        });
}

pub(crate) fn card_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.surface_subtle)
        .stroke(Stroke::new(1.0f32, palette.border_soft))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(10))
}

/// Compact outlined pill button shared across cards and inline actions.
pub fn compact_pill_button(ui: &mut egui::Ui, label: &str, palette: &Palette) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).small().color(palette.text))
            .fill(palette.surface_elevated)
            .stroke(Stroke::new(1.0f32, palette.border))
            .corner_radius(CornerRadius::same(13))
            .min_size(vec2(0.0, 24.0)),
    )
    .clicked()
}

/// Consistent two-row path card with non-overlapping header actions and truncated path.
fn folder_card(
    ui: &mut egui::Ui,
    label: &str,
    path: &str,
    primary_btn: Option<&str>,
    extra_btn: Option<&str>,
    palette: &Palette,
) -> (bool, bool) {
    let mut primary_clicked = false;
    let mut extra_clicked = false;
    card_frame(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).small().color(palette.text_muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(btn_label) = primary_btn
                    && compact_pill_button(ui, btn_label, palette)
                {
                    primary_clicked = true;
                }
                if let Some(btn_label) = extra_btn
                    && compact_pill_button(ui, btn_label, palette)
                {
                    extra_clicked = true;
                }
            });
        });
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(path).color(palette.text)).truncate())
            .on_hover_text(path);
    });
    (primary_clicked, extra_clicked)
}

/// Shared pill-track segmented control used in Options presets, Backup retention, and Diff tabs.
pub fn segmented_pill_track(
    ui: &mut egui::Ui,
    items: &[(&str, bool)],
    equal_columns: bool,
    palette: &Palette,
) -> Option<usize> {
    if items.is_empty() {
        return None;
    }
    let mut clicked = None;
    Frame::new()
        .fill(palette.surface_subtle)
        .stroke(Stroke::new(1.0f32, palette.border_soft))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            if equal_columns {
                ui.columns(items.len(), |cols| {
                    for (idx, (col, &(label, active))) in cols.iter_mut().zip(items).enumerate() {
                        if track_pill(col, label, active, Some(col.available_width()), palette) {
                            clicked = Some(idx);
                        }
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (idx, &(label, active)) in items.iter().enumerate() {
                        if track_pill(ui, label, active, None, palette) {
                            clicked = Some(idx);
                        }
                    }
                });
            }
        });
    clicked
}

fn track_pill(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    width: Option<f32>,
    palette: &Palette,
) -> bool {
    let fill = if active {
        palette.accent
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        palette.accent_fg
    } else {
        palette.text_muted
    };
    let btn = egui::Button::new(RichText::new(label).color(fg))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(15))
        .wrap_mode(egui::TextWrapMode::Extend);
    let resp = if let Some(w) = width {
        ui.add_sized([w, 26.0], btn)
    } else {
        ui.add(btn.min_size(vec2(34.0, 26.0)))
    };
    resp.clicked()
}

/// Crisp outlined secondary pill button shared by sheet views and modals.
pub fn secondary_pill_button(ui: &mut egui::Ui, label: &str, palette: &Palette) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).color(palette.text))
            .fill(palette.surface_elevated)
            .stroke(Stroke::new(1.0f32, palette.border))
            .corner_radius(CornerRadius::same(18))
            .min_size(vec2(64.0, 32.0)),
    )
    .clicked()
}

fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    fill: Color32,
    palette: &Palette,
) -> bool {
    let size = vec2(ui.available_width(), 38.0);
    if !enabled {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter();
        p.rect(
            rect,
            19.0,
            palette.disabled_fill,
            Stroke::new(1.0f32, palette.border),
            egui::StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(13.5),
            palette.disabled_text,
        );
        return false;
    }
    let btn = egui::Button::new(RichText::new(label).strong().color(palette.accent_fg))
        .fill(fill)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(19));
    ui.add_sized(size, btn).clicked()
}

/// Crisp borderless circular `×` close button reusable across header and modals.
pub fn close_icon_button(ui: &mut egui::Ui, tooltip: &str, palette: &Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if hovered {
        p.circle_filled(rect.center(), 13.0, Palette::tint(palette.error, 34));
    }
    let stroke_color = if hovered {
        palette.error
    } else {
        palette.text_muted
    };
    let c = rect.center();
    let d = 4.2;
    let st = Stroke::new(1.6f32, stroke_color);
    p.line_segment(
        [egui::pos2(c.x - d, c.y - d), egui::pos2(c.x + d, c.y + d)],
        st,
    );
    p.line_segment(
        [egui::pos2(c.x + d, c.y - d), egui::pos2(c.x - d, c.y + d)],
        st,
    );
    resp.on_hover_text(tooltip).clicked()
}

fn minimize_icon_button(ui: &mut egui::Ui, tooltip: &str, palette: &Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if hovered {
        p.circle_filled(rect.center(), 13.0, Palette::tint(palette.text, 22));
    }
    let stroke_color = if hovered {
        palette.text
    } else {
        palette.text_muted
    };
    let c = rect.center();
    p.line_segment(
        [egui::pos2(c.x - 4.8, c.y), egui::pos2(c.x + 4.8, c.y)],
        Stroke::new(1.6f32, stroke_color),
    );
    resp.on_hover_text(tooltip).clicked()
}

fn pin_icon_button(ui: &mut egui::Ui, active: bool, tooltip: &str, palette: &Palette) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if active {
        p.circle_filled(rect.center(), 13.0, Palette::tint(palette.accent, 34));
    } else if hovered {
        p.circle_filled(rect.center(), 13.0, Palette::tint(palette.text, 22));
    }
    let fg = if active {
        palette.accent
    } else if hovered {
        palette.text
    } else {
        palette.text_muted
    };
    let c = rect.center();
    let st = Stroke::new(1.5f32, fg);
    // Clean minimalist push-pin icon
    p.line_segment(
        [
            egui::pos2(c.x - 3.5, c.y - 4.5),
            egui::pos2(c.x + 3.5, c.y - 4.5),
        ],
        st,
    );
    p.line_segment(
        [
            egui::pos2(c.x - 2.3, c.y - 4.5),
            egui::pos2(c.x - 2.3, c.y + 0.5),
        ],
        st,
    );
    p.line_segment(
        [
            egui::pos2(c.x + 2.3, c.y - 4.5),
            egui::pos2(c.x + 2.3, c.y + 0.5),
        ],
        st,
    );
    p.line_segment(
        [
            egui::pos2(c.x - 4.2, c.y + 0.5),
            egui::pos2(c.x + 4.2, c.y + 0.5),
        ],
        st,
    );
    p.line_segment([egui::pos2(c.x, c.y + 0.5), egui::pos2(c.x, c.y + 5.2)], st);
    resp.on_hover_text(tooltip).clicked()
}

fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, palette: &Palette) {
    let desired = vec2(38.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let track_fill = if *on {
        palette.accent
    } else {
        Palette::tint(palette.text_muted, 72)
    };
    let p = ui.painter();
    p.rect_filled(rect, 11.0, track_fill);
    let thumb_x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    p.circle_filled(egui::pos2(thumb_x, rect.center().y), 8.5, Color32::WHITE);
}

fn action_card(
    ui: &mut egui::Ui,
    title: &str,
    sub: &str,
    accent: Color32,
    palette: &Palette,
) -> bool {
    let resp = card_frame(palette)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().color(accent));
            ui.label(RichText::new(sub).small().color(palette.text_muted));
        })
        .response;
    resp.interact(Sense::click()).clicked()
}
