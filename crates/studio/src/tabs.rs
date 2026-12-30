//! The 6 scrollable center-pane editor tabs for TinPack Studio.

use std::path::Path;

use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, vec2};
use tinpack_core::manifest::{InstallScope, InstallScopeMode, UiMode};
use tinpack_ui::theme::{Palette, parse_hex_color};
use tinpack_ui::views::{compact_pill_button, segmented_pill_track};
use tinpack_update::crypto::write_keypair_files;

use crate::i18n::{StudioStrings, studio_strings};
use crate::model::{ACCENT_SWATCHES, CONFIG_FORMATS, DB_ENGINES, StudioState, StudioTab};

/// Render the currently selected editor tab in the scrollable center pane.
///
/// Returns `true` when any manifest field changed and derived caches need refresh.
pub fn render_active_tab(ui: &mut egui::Ui, state: &mut StudioState, palette: &Palette) -> bool {
    let s = studio_strings(state.locale);
    let mut changed = false;

    ScrollArea::vertical()
        .id_salt(("studio_center_scroll", state.tab as usize))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match state.tab {
                StudioTab::Branding => changed |= render_branding_tab(ui, state, s, palette),
                StudioTab::Components => changed |= render_components_tab(ui, state, s, palette),
                StudioTab::ConfigDb => changed |= render_config_db_tab(ui, state, s, palette),
                StudioTab::Backup => changed |= render_backup_tab(ui, state, s, palette),
                StudioTab::Update => changed |= render_update_tab(ui, state, s, palette),
                StudioTab::Build => render_build_tab(ui, state, s, palette),
            }
            ui.add_space(16.0);
        });

    if changed {
        state.dirty = true;
    }
    changed
}

fn render_branding_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    s: &StudioStrings,
    palette: &Palette,
) -> bool {
    let mut changed = false;

    section_card(ui, s.sec_app_meta, palette, |ui| {
        changed |= labeled_text(ui, s.lbl_app_id, &mut state.manifest.app.id, palette);
        changed |= labeled_text(ui, s.lbl_app_name, &mut state.manifest.app.name, palette);
        ui.columns(2, |cols| {
            cols[0].label(
                RichText::new(s.lbl_version)
                    .small()
                    .color(palette.text_muted),
            );
            let w0 = cols[0].available_width();
            changed |= styled_singleline(&mut cols[0], &mut state.manifest.app.version, w0);
            cols[1].label(
                RichText::new(s.lbl_publisher)
                    .small()
                    .color(palette.text_muted),
            );
            let w1 = cols[1].available_width();
            changed |= styled_singleline(&mut cols[1], &mut state.manifest.app.publisher, w1);
        });
        changed |= labeled_text(
            ui,
            s.lbl_launch_exe,
            &mut state.manifest.install.launch_exe,
            palette,
        );
    });

    ui.add_space(10.0);
    section_card(ui, s.sec_appearance, palette, |ui| {
        ui.label(
            RichText::new(s.lbl_accent)
                .small()
                .color(palette.text_muted),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for hex in ACCENT_SWATCHES {
                let swatch = parse_hex_color(hex);
                let active = state
                    .manifest
                    .branding
                    .accent_color
                    .trim()
                    .eq_ignore_ascii_case(hex);
                let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 11.0, swatch);
                if active {
                    ui.painter().circle_stroke(
                        rect.center(),
                        13.0,
                        Stroke::new(2.0f32, palette.text),
                    );
                }
                if resp.on_hover_text(hex).clicked() {
                    state.manifest.branding.accent_color = hex.to_owned();
                    changed = true;
                }
            }
            ui.add_space(6.0);
            changed |= styled_singleline(ui, &mut state.manifest.branding.accent_color, 108.0);
        });

        ui.add_space(4.0);
        ui.columns(2, |cols| {
            cols[0].label(RichText::new(s.lbl_theme).small().color(palette.text_muted));
            let cur = state.manifest.branding.theme.as_str();
            let items = [
                ("system", cur == "system"),
                ("dark", cur == "dark"),
                ("light", cur == "light"),
            ];
            if let Some(idx) = segmented_pill_track(&mut cols[0], &items, true, palette) {
                state.manifest.branding.theme = items[idx].0.to_owned();
                changed = true;
            }
            cols[1].label(
                RichText::new(s.lbl_locale)
                    .small()
                    .color(palette.text_muted),
            );
            let cur_loc = state.manifest.i18n.default_locale.as_str();
            let loc_items = [("ko", cur_loc == "ko"), ("en", cur_loc == "en")];
            if let Some(idx) = segmented_pill_track(&mut cols[1], &loc_items, true, palette) {
                state.manifest.i18n.default_locale = loc_items[idx].0.to_owned();
                changed = true;
            }
        });

        ui.add_space(4.0);
        ui.label(
            RichText::new(s.lbl_ui_mode)
                .small()
                .color(palette.text_muted),
        );
        let mode_items = [
            (s.ui_mode_pod, state.manifest.ui.mode == UiMode::FloatingPod),
            (s.ui_mode_classic, state.manifest.ui.mode == UiMode::Window),
        ];
        if let Some(idx) = segmented_pill_track(ui, &mode_items, true, palette) {
            state.manifest.ui.mode = if idx == 0 {
                UiMode::FloatingPod
            } else {
                UiMode::Window
            };
            changed = true;
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            changed |= ui
                .checkbox(&mut state.manifest.ui.always_on_top, s.lbl_always_on_top)
                .changed();
            ui.add_space(12.0);
            changed |= ui
                .checkbox(
                    &mut state.manifest.ui.auto_collapse_on_run,
                    s.lbl_auto_collapse,
                )
                .changed();
        });
    });

    ui.add_space(10.0);
    section_card(ui, s.sec_license, palette, |ui| {
        changed |= path_picker_row(
            ui,
            s.lbl_license_ko,
            &mut state.manifest.install.license_ko,
            s.btn_browse,
            false,
            &["txt", "md"],
            palette,
        );
        changed |= path_picker_row(
            ui,
            s.lbl_license_en,
            &mut state.manifest.install.license_en,
            s.btn_browse,
            false,
            &["txt", "md"],
            palette,
        );
    });

    changed
}

fn render_components_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    s: &StudioStrings,
    palette: &Palette,
) -> bool {
    let mut changed = false;

    section_card(ui, s.sec_install_opts, palette, |ui| {
        ui.label(
            RichText::new(s.lbl_scope_mode)
                .small()
                .color(palette.text_muted),
        );
        let scope_items = [
            (
                "per_user",
                state.manifest.install.scope == InstallScopeMode::PerUser,
            ),
            (
                "per_machine",
                state.manifest.install.scope == InstallScopeMode::PerMachine,
            ),
            (
                "selectable",
                state.manifest.install.scope == InstallScopeMode::Selectable,
            ),
        ];
        if let Some(idx) = segmented_pill_track(ui, &scope_items, true, palette) {
            state.manifest.install.scope = match idx {
                0 => InstallScopeMode::PerUser,
                1 => InstallScopeMode::PerMachine,
                _ => InstallScopeMode::Selectable,
            };
            changed = true;
        }

        ui.add_space(4.0);
        ui.columns(2, |cols| {
            cols[0].label(
                RichText::new(s.lbl_default_scope)
                    .small()
                    .color(palette.text_muted),
            );
            let def_items = [
                (
                    "per_user",
                    state.manifest.install.default_scope == InstallScope::PerUser,
                ),
                (
                    "per_machine",
                    state.manifest.install.default_scope == InstallScope::PerMachine,
                ),
            ];
            if let Some(idx) = segmented_pill_track(&mut cols[0], &def_items, true, palette) {
                state.manifest.install.default_scope = if idx == 0 {
                    InstallScope::PerUser
                } else {
                    InstallScope::PerMachine
                };
                changed = true;
            }
            cols[1].label(
                RichText::new(s.lbl_req_space_mb)
                    .small()
                    .color(palette.text_muted),
            );
            let mut mb = state.manifest.install.required_space_mb;
            if cols[1]
                .add(
                    egui::DragValue::new(&mut mb)
                        .range(0..=1_000_000)
                        .speed(1.0),
                )
                .changed()
            {
                state.manifest.install.required_space_mb = mb;
                changed = true;
            }
        });
    });

    ui.add_space(10.0);
    let mut add_clicked = false;
    let mut remove_idx: Option<usize> = None;

    ui.horizontal(|ui| {
        ui.label(RichText::new(s.sec_components).strong().color(palette.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if compact_pill_button(ui, s.btn_add, palette) {
                add_clicked = true;
            }
        });
    });

    for (idx, comp) in state.manifest.components.iter_mut().enumerate() {
        ui.add_space(6.0);
        card_frame(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("#{}  {}", idx + 1, comp.id))
                        .strong()
                        .color(palette.accent),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(s.btn_remove).small().color(palette.error),
                            )
                            .fill(Palette::tint(palette.error, 20))
                            .stroke(Stroke::new(1.0f32, Palette::tint(palette.error, 80)))
                            .corner_radius(CornerRadius::same(10)),
                        )
                        .clicked()
                    {
                        remove_idx = Some(idx);
                    }
                });
            });
            ui.columns(3, |cols| {
                cols[0].label(
                    RichText::new(s.lbl_comp_id)
                        .small()
                        .color(palette.text_muted),
                );
                let w0 = cols[0].available_width();
                changed |= styled_singleline(&mut cols[0], &mut comp.id, w0);
                cols[1].label(
                    RichText::new(s.lbl_comp_name_ko)
                        .small()
                        .color(palette.text_muted),
                );
                let w1 = cols[1].available_width();
                changed |= styled_singleline(&mut cols[1], &mut comp.name_ko, w1);
                cols[2].label(
                    RichText::new(s.lbl_comp_name_en)
                        .small()
                        .color(palette.text_muted),
                );
                let w2 = cols[2].available_width();
                changed |= styled_singleline(&mut cols[2], &mut comp.name_en, w2);
            });
            changed |= path_picker_row(
                ui,
                s.lbl_comp_source,
                &mut comp.source,
                s.btn_browse,
                true,
                &[],
                palette,
            );
            ui.horizontal(|ui| {
                changed |= ui
                    .checkbox(&mut comp.required, s.lbl_comp_required)
                    .changed();
                ui.add_space(12.0);
                changed |= ui
                    .checkbox(&mut comp.default_selected, s.lbl_comp_default)
                    .changed();
            });
        });
    }

    if let Some(idx) = remove_idx {
        state.manifest.components.remove(idx);
        changed = true;
    }
    if add_clicked {
        state.add_component();
        changed = true;
    }

    changed
}

fn render_config_db_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    s: &StudioStrings,
    palette: &Palette,
) -> bool {
    let mut changed = false;

    // Config updates
    let mut add_cfg = false;
    let mut remove_cfg: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(s.sec_config_updates)
                .strong()
                .color(palette.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if compact_pill_button(ui, s.btn_add, palette) {
                add_cfg = true;
            }
        });
    });
    if state.manifest.config_updates.is_empty() {
        empty_card(ui, s.empty_list_hint, palette);
    }
    for (idx, cfg) in state.manifest.config_updates.iter_mut().enumerate() {
        ui.add_space(6.0);
        card_frame(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} ({})", cfg.id, cfg.format))
                        .strong()
                        .color(palette.accent),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(s.btn_remove).small().color(palette.error),
                            )
                            .fill(Palette::tint(palette.error, 20))
                            .stroke(Stroke::new(1.0f32, Palette::tint(palette.error, 80)))
                            .corner_radius(CornerRadius::same(10)),
                        )
                        .clicked()
                    {
                        remove_cfg = Some(idx);
                    }
                });
            });
            ui.columns(2, |cols| {
                cols[0].label(
                    RichText::new(s.lbl_cfg_id)
                        .small()
                        .color(palette.text_muted),
                );
                let w0 = cols[0].available_width();
                changed |= styled_singleline(&mut cols[0], &mut cfg.id, w0);
                cols[1].label(
                    RichText::new(s.lbl_cfg_format)
                        .small()
                        .color(palette.text_muted),
                );
                egui::ComboBox::from_id_salt(("cfg_fmt", idx))
                    .width(cols[1].available_width().max(100.0))
                    .selected_text(&cfg.format)
                    .show_ui(&mut cols[1], |ui| {
                        for fmt in CONFIG_FORMATS {
                            if ui.selectable_label(cfg.format == fmt, fmt).clicked() {
                                cfg.format = fmt.to_owned();
                                changed = true;
                            }
                        }
                    });
            });
            changed |= labeled_text(ui, s.lbl_cfg_path, &mut cfg.path, palette);
            changed |= path_picker_row(
                ui,
                s.lbl_cfg_source,
                &mut cfg.source,
                s.btn_browse,
                false,
                &["json", "yaml", "yml", "toml", "ini", "xml"],
                palette,
            );
        });
    }
    if let Some(idx) = remove_cfg {
        state.manifest.config_updates.remove(idx);
        changed = true;
    }
    if add_cfg {
        state.add_config_update();
        changed = true;
    }

    ui.add_space(14.0);

    // DB Migrations
    let mut add_db = false;
    let mut remove_db: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(s.sec_db_migrations)
                .strong()
                .color(palette.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if compact_pill_button(ui, s.btn_add, palette) {
                add_db = true;
            }
        });
    });
    if state.manifest.db_migrations.is_empty() {
        empty_card(ui, s.empty_list_hint, palette);
    }
    for (idx, db) in state.manifest.db_migrations.iter_mut().enumerate() {
        ui.add_space(6.0);
        card_frame(palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} ({})", db.id, db.engine))
                        .strong()
                        .color(palette.accent),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(s.btn_remove).small().color(palette.error),
                            )
                            .fill(Palette::tint(palette.error, 20))
                            .stroke(Stroke::new(1.0f32, Palette::tint(palette.error, 80)))
                            .corner_radius(CornerRadius::same(10)),
                        )
                        .clicked()
                    {
                        remove_db = Some(idx);
                    }
                });
            });
            ui.columns(2, |cols| {
                cols[0].label(RichText::new(s.lbl_db_id).small().color(palette.text_muted));
                let w0 = cols[0].available_width();
                changed |= styled_singleline(&mut cols[0], &mut db.id, w0);
                cols[1].label(
                    RichText::new(s.lbl_db_engine)
                        .small()
                        .color(palette.text_muted),
                );
                egui::ComboBox::from_id_salt(("db_eng", idx))
                    .width(cols[1].available_width().max(100.0))
                    .selected_text(&db.engine)
                    .show_ui(&mut cols[1], |ui| {
                        for eng in DB_ENGINES {
                            if ui.selectable_label(db.engine == eng, eng).clicked() {
                                db.engine = eng.to_owned();
                                changed = true;
                            }
                        }
                    });
            });
            changed |= labeled_text(ui, s.lbl_db_path, &mut db.db_path, palette);
            changed |= path_picker_row(
                ui,
                s.lbl_db_mig_dir,
                &mut db.migrations_dir,
                s.btn_browse,
                true,
                &[],
                palette,
            );
        });
    }
    if let Some(idx) = remove_db {
        state.manifest.db_migrations.remove(idx);
        changed = true;
    }
    if add_db {
        state.add_db_migration();
        changed = true;
    }

    changed
}

fn render_backup_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    s: &StudioStrings,
    palette: &Palette,
) -> bool {
    let mut changed = false;

    section_card(ui, s.sec_backup, palette, |ui| {
        changed |= ui
            .checkbox(&mut state.manifest.backup.enabled, s.lbl_backup_enabled)
            .changed();
        ui.separator();
        changed |= ui
            .checkbox(
                &mut state.manifest.backup.auto_before_upgrade,
                s.lbl_backup_upgrade,
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut state.manifest.backup.auto_before_uninstall,
                s.lbl_backup_uninstall,
            )
            .changed();
        changed |= ui
            .checkbox(&mut state.manifest.backup.include_db, s.lbl_backup_db)
            .changed();
        ui.add_space(4.0);
        changed |= labeled_text(
            ui,
            s.lbl_backup_store,
            &mut state.manifest.backup.store_dir,
            palette,
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(s.lbl_backup_max)
                .small()
                .color(palette.text_muted),
        );
        let vals = [3usize, 5, 10, 0];
        let labels = ["3", "5", "10", s.lbl_backup_all];
        let items: Vec<(&str, bool)> = vals
            .iter()
            .zip(labels)
            .map(|(&v, lbl)| (lbl, state.manifest.backup.max_snapshots == v))
            .collect();
        if let Some(idx) = segmented_pill_track(ui, &items, true, palette) {
            state.manifest.backup.max_snapshots = vals[idx];
            changed = true;
        }
        ui.add_space(6.0);
        changed |= ui
            .checkbox(
                &mut state.manifest.backup.allow_ui_store_dir_edit,
                s.lbl_backup_ui_dir,
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut state.manifest.backup.allow_ui_retention_edit,
                s.lbl_backup_ui_ret,
            )
            .changed();
    });

    changed
}

fn render_update_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    s: &StudioStrings,
    palette: &Palette,
) -> bool {
    let mut changed = false;

    section_card(ui, s.sec_update, palette, |ui| {
        changed |= ui
            .checkbox(&mut state.manifest.update.enabled, s.lbl_update_enabled)
            .changed();
        ui.separator();
        changed |= labeled_text(
            ui,
            s.lbl_feed_url,
            &mut state.manifest.update.feed_url,
            palette,
        );
        changed |= labeled_text(
            ui,
            s.lbl_channel,
            &mut state.manifest.update.channel,
            palette,
        );
        changed |= labeled_text(
            ui,
            s.lbl_pubkey,
            &mut state.manifest.update.public_key_ed25519,
            palette,
        );
        changed |= ui
            .checkbox(
                &mut state.manifest.update.install_updater_sidecar,
                s.lbl_sidecar,
            )
            .changed();

        ui.add_space(8.0);
        if ui
            .add(
                egui::Button::new(
                    RichText::new(s.btn_keygen)
                        .strong()
                        .color(palette.accent_fg),
                )
                .fill(palette.accent)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(14))
                .min_size(vec2(180.0, 30.0)),
            )
            .clicked()
            && let Some(dir) = rfd::FileDialog::new().pick_folder()
        {
            match write_keypair_files(&dir) {
                Ok((pair, key_path, pub_path)) => {
                    state.manifest.update.public_key_ed25519 = pair.public_b64;
                    state.push_toast(
                        format!(
                            "{}: {}, {}",
                            s.keygen_ok,
                            key_path
                                .file_name()
                                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                            pub_path
                                .file_name()
                                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                        ),
                        false,
                    );
                    changed = true;
                }
                Err(err) => {
                    state.push_toast(err.to_string(), true);
                }
            }
        }
        ui.add_space(2.0);
        ui.label(
            RichText::new(s.keygen_hint)
                .small()
                .color(palette.text_muted),
        );
    });

    changed
}

fn render_build_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    s: &StudioStrings,
    palette: &Palette,
) {
    section_card(ui, s.sec_build_cfg, palette, |ui| {
        let _stub_chg = path_picker_row(
            ui,
            s.lbl_stub_exe,
            &mut state.stub_path,
            s.btn_browse,
            false,
            &["exe"],
            palette,
        );
        let _upd_chg = path_picker_row(
            ui,
            s.lbl_updater_exe,
            &mut state.updater_path,
            s.btn_browse,
            false,
            &["exe"],
            palette,
        );
        save_path_picker_row(
            ui,
            s.lbl_out_exe,
            &mut state.output_exe_path,
            s.btn_browse,
            palette,
        );
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(s.lbl_zstd_level)
                    .small()
                    .color(palette.text_muted),
            );
            ui.add(egui::Slider::new(&mut state.zstd_level, 1..=19));
        });
        let _sign_chg = labeled_text(ui, s.lbl_sign_cmd, &mut state.sign_cmd, palette);
    });

    ui.add_space(10.0);
    card_frame(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(s.sec_toml_preview)
                    .strong()
                    .color(palette.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if compact_pill_button(ui, s.btn_copy, palette) {
                    ui.ctx().copy_text(state.toml_preview.clone());
                    state.push_toast(s.btn_copied, false);
                }
            });
        });
        ui.add_space(4.0);
        Frame::new()
            .fill(palette.surface_elevated)
            .stroke(Stroke::new(1.0f32, palette.border_soft))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("studio_toml_preview_scroll")
                    .max_height(210.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut preview_copy = state.toml_preview.clone();
                        ui.add(
                            egui::TextEdit::multiline(&mut preview_copy)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .interactive(true)
                                .frame(false),
                        );
                    });
            });
    });

    ui.add_space(10.0);
    card_frame(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(s.sec_build_log).strong().color(palette.text));
            if state.build_running || state.build_progress > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}%", state.build_progress))
                            .small()
                            .color(palette.accent),
                    );
                });
            }
        });
        if state.build_running || state.build_progress > 0 {
            ui.add(
                egui::ProgressBar::new(f32::from(state.build_progress) / 100.0)
                    .animate(state.build_running),
            );
        }
        ui.add_space(4.0);
        ScrollArea::vertical()
            .id_salt("studio_build_log_scroll")
            .max_height(110.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if state.build_logs.is_empty() {
                    ui.label(RichText::new(s.log_empty).small().color(palette.text_muted));
                } else {
                    for line in &state.build_logs {
                        let color = if line.starts_with("ERROR") {
                            palette.error
                        } else if line.starts_with("DONE") {
                            palette.success
                        } else {
                            palette.text_muted
                        };
                        ui.label(RichText::new(line).monospace().small().color(color));
                    }
                }
            });
    });
}

fn section_card(
    ui: &mut egui::Ui,
    title: &str,
    palette: &Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    card_frame(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).strong().color(palette.text));
        ui.add_space(4.0);
        add_contents(ui);
    });
}

fn card_frame(palette: &Palette) -> Frame {
    Frame::new()
        .fill(palette.surface_subtle)
        .stroke(Stroke::new(1.0f32, palette.border_soft))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
}

fn empty_card(ui: &mut egui::Ui, msg: &str, palette: &Palette) {
    ui.add_space(4.0);
    card_frame(palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(msg).small().color(palette.text_muted));
        });
    });
}

fn labeled_text(ui: &mut egui::Ui, label: &str, value: &mut String, palette: &Palette) -> bool {
    ui.label(RichText::new(label).small().color(palette.text_muted));
    styled_singleline(ui, value, ui.available_width())
}

fn styled_singleline(ui: &mut egui::Ui, value: &mut String, width: f32) -> bool {
    ui.add_sized(
        [width.max(40.0), 26.0],
        egui::TextEdit::singleline(value).margin(Margin::symmetric(8, 4)),
    )
    .changed()
}

fn path_picker_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    browse_lbl: &str,
    is_folder: bool,
    extensions: &[&str],
    palette: &Palette,
) -> bool {
    let mut changed = false;
    ui.label(RichText::new(label).small().color(palette.text_muted));
    ui.horizontal(|ui| {
        let btn_w = 68.0;
        let edit_w = (ui.available_width() - btn_w - 6.0).max(80.0);
        changed |= styled_singleline(ui, value, edit_w);
        if ui
            .add_sized(
                [btn_w, 26.0],
                egui::Button::new(RichText::new(browse_lbl).small().color(palette.text))
                    .fill(palette.surface_elevated)
                    .stroke(Stroke::new(1.0f32, palette.border))
                    .corner_radius(CornerRadius::same(12)),
            )
            .clicked()
        {
            let picked = if is_folder {
                rfd::FileDialog::new().pick_folder()
            } else {
                let mut dlg = rfd::FileDialog::new();
                if !extensions.is_empty() {
                    dlg = dlg.add_filter("Files", extensions);
                }
                dlg.pick_file()
            };
            if let Some(p) = picked {
                *value = display_path(&p);
                changed = true;
            }
        }
    });
    changed
}

fn save_path_picker_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    browse_lbl: &str,
    palette: &Palette,
) {
    ui.label(RichText::new(label).small().color(palette.text_muted));
    ui.horizontal(|ui| {
        let btn_w = 68.0;
        let edit_w = (ui.available_width() - btn_w - 6.0).max(80.0);
        let _chg = styled_singleline(ui, value, edit_w);
        if ui
            .add_sized(
                [btn_w, 26.0],
                egui::Button::new(RichText::new(browse_lbl).small().color(palette.text))
                    .fill(palette.surface_elevated)
                    .stroke(Stroke::new(1.0f32, palette.border))
                    .corner_radius(CornerRadius::same(12)),
            )
            .clicked()
            && let Some(p) = rfd::FileDialog::new()
                .add_filter("Installer", &["exe"])
                .set_file_name("Setup.exe")
                .save_file()
        {
            *value = display_path(&p);
        }
    });
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
