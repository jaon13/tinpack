//! Native Windows Explorer folder/file picker helper and in-sheet Diff, Log, and EULA modals.

use std::fs;
use std::path::{Path, PathBuf};

use egui::{Align, CornerRadius, Layout, RichText, ScrollArea, Sense, ViewportCommand, vec2};
use tinpack_core::config_merge::ConfigDiffKind;
use tinpack_core::win32;

use crate::i18n::Locale;
use crate::runner::WorkerBridge;
use crate::state::{DiffContext, DiffTab, FolderTarget, RunKind, UiState};
use crate::theme::Palette;
use crate::views::{card_frame, close_icon_button, secondary_pill_button, segmented_pill_track};

/// Temporarily drop `TOPMOST` while a native Windows Explorer dialog is open, then restore it.
pub fn with_native_dialog<T>(state: &UiState, f: impl FnOnce() -> T) -> T {
    let restore = state.floating_mode && state.manifest.ui.always_on_top;
    if restore {
        win32::set_window_topmost_by_title(&state.window_title, false);
    }
    let result = f();
    if restore {
        win32::set_window_topmost_by_title(&state.window_title, true);
    }
    result
}

/// Open the native Windows Explorer folder picker directly for `target`.
pub fn pick_folder_native(state: &mut UiState, target: FolderTarget) {
    let s = state.locale.strings();
    let (title, current) = match target {
        FolderTarget::Install => (s.fp_title_install, state.install_dir.clone()),
        FolderTarget::Data => (s.fp_title_data, state.data_dir.clone()),
        FolderTarget::Backup => (s.fp_title_backup, state.backup_dir.clone()),
    };
    let start_dir = nearest_existing_dir(&current);
    let picked = with_native_dialog(state, || {
        let mut dialog = rfd::FileDialog::new().set_title(title);
        if let Some(ref dir) = start_dir {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_folder()
    });
    let Some(mut chosen) = picked else {
        return;
    };

    if target == FolderTarget::Install {
        let app_name = state.manifest.app.name.trim();
        if !app_name.is_empty()
            && !chosen
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(app_name))
        {
            chosen = chosen.join(app_name);
        }
        state.install_dir = chosen;
    } else if target == FolderTarget::Data {
        state.data_dir = chosen;
    } else {
        state.backup_dir = chosen;
        state.refresh_snapshots();
    }
}

/// Render whichever in-sheet modal overlay is currently active.
pub fn render_active_modal(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    worker: &WorkerBridge,
) {
    if state.diff_modal.is_some() {
        render_diff_modal(ui, state, palette, worker);
    } else if state.log_modal_open {
        render_log_modal(ui, state, palette);
    } else if state.eula_modal_open {
        render_eula_modal(ui, state, palette);
    }
}

fn render_modal_header(
    ui: &mut egui::Ui,
    title: &str,
    close_tooltip: &str,
    palette: &Palette,
    allow_drag: bool,
) -> bool {
    let (grip_rect, grip_resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::drag());
    if allow_drag && grip_resp.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let bar = egui::Rect::from_center_size(grip_rect.center(), vec2(40.0, 4.0));
    ui.painter()
        .rect_filled(bar, 2.0, Palette::tint(palette.text_muted, 95));

    let mut closed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().color(palette.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if close_icon_button(ui, close_tooltip, palette) {
                closed = true;
            }
        });
    });
    ui.separator();
    closed
}

fn render_diff_modal(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    worker: &WorkerBridge,
) {
    let s = state.locale.strings();
    let Some(mut modal) = state.diff_modal.take() else {
        return;
    };
    let is_restore = matches!(modal.context, DiffContext::Restore { .. });
    let title = if is_restore {
        s.diff_title_restore
    } else {
        s.diff_title_update
    };
    let mut keep_open =
        !render_modal_header(ui, title, s.close_tooltip, palette, !state.embedded_preview);

    // Adaptive Diff Tabs inside a shared pill track
    let mut tab_entries: Vec<(DiffTab, &str)> = vec![(DiffTab::Summary, s.diff_tab_summary)];
    if state.flags.show_config {
        tab_entries.push((DiffTab::Config, s.diff_tab_config));
    }
    if state.flags.show_db {
        tab_entries.push((DiffTab::Db, s.diff_tab_db));
    }
    let track_items: Vec<(&str, bool)> = tab_entries
        .iter()
        .map(|&(tab, lbl)| (lbl, modal.tab == tab))
        .collect();
    if let Some(idx) = segmented_pill_track(ui, &track_items, true, palette) {
        modal.tab = tab_entries[idx].0;
    }
    ui.add_space(6.0);

    let footer_reserved = 54.0;
    let body_h = (ui.available_height() - footer_reserved).max(120.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), body_h),
        Layout::top_down(Align::LEFT),
        |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(body_h)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let Some(ref preview) = state.current_diff else {
                        empty_state_card(ui, "…", palette);
                        return;
                    };
                    if preview.files.is_empty()
                        && preview.configs.is_empty()
                        && preview.db.is_empty()
                    {
                        empty_state_card(ui, s.diff_empty_all, palette);
                        return;
                    }
                    match modal.tab {
                        DiffTab::Summary => {
                            if preview.files.is_empty() {
                                empty_state_card(ui, s.diff_empty_files, palette);
                            } else {
                                card_frame(palette).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new(format!(
                                            "{} -> {}",
                                            preview.from_version.as_deref().unwrap_or("—"),
                                            preview.to_version
                                        ))
                                        .small()
                                        .color(palette.text_muted),
                                    );
                                    ui.add_space(4.0);
                                    for file in &preview.files {
                                        ui.label(
                                            RichText::new(format!("• {}", file.rel_path))
                                                .color(palette.text),
                                        );
                                    }
                                });
                            }
                        }
                        DiffTab::Config => {
                            if preview.configs.is_empty() {
                                empty_state_card(ui, s.diff_empty_config, palette);
                            } else {
                                card_frame(palette).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    for (idx, cfg) in preview.configs.iter().enumerate() {
                                        if idx > 0 {
                                            ui.separator();
                                        }
                                        let (tag, color) = match cfg.kind {
                                            ConfigDiffKind::Added => {
                                                (s.diff_added, palette.success)
                                            }
                                            ConfigDiffKind::Modified => {
                                                (s.diff_modified, palette.warning)
                                            }
                                            ConfigDiffKind::Kept => {
                                                (s.diff_kept, palette.text_muted)
                                            }
                                            ConfigDiffKind::Removed => {
                                                (s.diff_removed, palette.error)
                                            }
                                        };
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(tag).small().color(color).strong(),
                                            );
                                            ui.label(RichText::new(&cfg.key_path).strong());
                                            if let Some(ref val) = cfg.new_value {
                                                ui.with_layout(
                                                    Layout::right_to_left(Align::Center),
                                                    |ui| {
                                                        ui.label(
                                                            RichText::new(val)
                                                                .color(palette.text_muted),
                                                        );
                                                    },
                                                );
                                            }
                                        });
                                    }
                                });
                            }
                        }
                        DiffTab::Db => {
                            if preview.db.is_empty() {
                                empty_state_card(ui, s.diff_empty_db, palette);
                            } else {
                                card_frame(palette).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    for (idx, entry) in preview.db.iter().enumerate() {
                                        if idx > 0 {
                                            ui.separator();
                                        }
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&entry.object_name).strong());
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(&entry.detail)
                                                            .color(palette.text_muted),
                                                    );
                                                },
                                            );
                                        });
                                    }
                                });
                            }
                        }
                    }
                });
        },
    );
    ui.separator();
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let cta = if is_restore {
                s.diff_apply_restore
            } else {
                s.diff_apply_install
            };
            if ui
                .add(
                    egui::Button::new(RichText::new(cta).strong().color(palette.accent_fg))
                        .fill(palette.accent)
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(CornerRadius::same(18))
                        .min_size(vec2(96.0, 32.0)),
                )
                .clicked()
            {
                match modal.context.clone() {
                    DiffContext::Install => {
                        state.begin_run(RunKind::Install, s.step_1_install);
                        worker.start_install_like(state, RunKind::Install, false);
                    }
                    DiffContext::Restore { snapshot_id } => {
                        state.begin_run(RunKind::Restore, s.step_1_install);
                        worker.start_restore(state, snapshot_id);
                    }
                }
                keep_open = false;
            }
            if secondary_pill_button(ui, s.close_btn, palette) {
                keep_open = false;
            }
        });
    });

    if keep_open {
        state.diff_modal = Some(modal);
    }
}

fn render_log_modal(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette) {
    let s = state.locale.strings();
    let mut keep_open = !render_modal_header(
        ui,
        s.log_title,
        s.close_tooltip,
        palette,
        !state.embedded_preview,
    );
    let full_text = if state.log_lines.is_empty() {
        "No log lines recorded yet.".to_owned()
    } else {
        state.log_lines.join("\n")
    };
    let footer_reserved = 54.0;
    let body_h = (ui.available_height() - footer_reserved).max(120.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), body_h),
        Layout::top_down(Align::LEFT),
        |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(body_h)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(
                        RichText::new(&full_text)
                            .monospace()
                            .small()
                            .color(palette.text),
                    ));
                });
        },
    );
    ui.separator();
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if secondary_pill_button(ui, s.close_btn, palette) {
                keep_open = false;
            }
            if secondary_pill_button(ui, s.copy_btn, palette) {
                ui.ctx().copy_text(full_text.clone());
                state.push_toast(s.copied_btn, palette.success);
            }
        });
    });
    state.log_modal_open = keep_open;
}

fn render_eula_modal(ui: &mut egui::Ui, state: &mut UiState, palette: &Palette) {
    let s = state.locale.strings();
    let mut keep_open = !render_modal_header(
        ui,
        s.eula_title,
        s.close_tooltip,
        palette,
        !state.embedded_preview,
    );
    let path_str = match state.locale {
        Locale::Ko if !state.manifest.install.license_ko.is_empty() => {
            &state.manifest.install.license_ko
        }
        _ => &state.manifest.install.license_en,
    };
    let body = fs::read_to_string(path_str).unwrap_or_else(|_| {
        format!(
            "{} v{} — {}",
            state.manifest.app.name, state.manifest.app.version, s.eula_title
        )
    });
    let footer_reserved = 54.0;
    let body_h = (ui.available_height() - footer_reserved).max(120.0);
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), body_h),
        Layout::top_down(Align::LEFT),
        |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(body_h)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(body).color(palette.text_muted));
                });
        },
    );
    ui.separator();
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(s.eula_accept_btn)
                            .strong()
                            .color(palette.accent_fg),
                    )
                    .fill(palette.accent)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(CornerRadius::same(18))
                    .min_size(vec2(110.0, 32.0)),
                )
                .clicked()
            {
                state.eula_accepted = true;
                keep_open = false;
            }
            if secondary_pill_button(ui, s.close_btn, palette) {
                keep_open = false;
            }
        });
    });
    state.eula_modal_open = keep_open;
}

fn empty_state_card(ui: &mut egui::Ui, message: &str, palette: &Palette) {
    card_frame(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(message).color(palette.text_muted));
        });
        ui.add_space(16.0);
    });
}

fn nearest_existing_dir(path: &Path) -> Option<PathBuf> {
    let mut cur = path;
    loop {
        if cur.is_dir() {
            return Some(cur.to_path_buf());
        }
        match cur.parent() {
            Some(parent) if parent != cur => cur = parent,
            _ => return None,
        }
    }
}
