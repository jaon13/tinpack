//! Main `eframe::App` shell for TinPack Studio: top bar, sidebar, center editor, live right preview.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, TextureHandle,
    TextureOptions, ViewportCommand, pos2, vec2,
};
use tinpack_core::manifest::TinPackManifest;
use tinpack_ui::orb::{ORB_WIDE_SIZE, SHEET_SIZE};
use tinpack_ui::runner::WorkerBridge;
use tinpack_ui::theme::{
    Palette, SEALED_TINPACK_64_PNG, apply_brand_theme, decode_rgba_image, load_system_fonts,
    parse_hex_color, rgba_to_color_image,
};
use tinpack_ui::views::segmented_pill_track;
use tinpack_ui::{UiLaunchConfig, UiState, render_embedded_orb, render_embedded_preview};

use crate::builder::{BuildBridge, BuildEvent, BuildRequest};
use crate::capture::StudioCaptureController;
use crate::i18n::{StudioStrings, studio_strings};
use crate::model::{
    PreviewMode, PreviewScreen, StudioState, StudioTab, StudioTheme, available_preview_screens,
    build_manifest_toml, default_studio_manifest, sync_preview_state,
};
use crate::tabs::render_active_tab;

/// Root `eframe` application hosting TinPack Studio and its live Design B preview.
pub struct StudioApp {
    state: StudioState,
    preview_state: UiState,
    preview_worker: WorkerBridge,
    build_bridge: BuildBridge,
    logo_tex: Option<TextureHandle>,
    preview_logo_tex: Option<TextureHandle>,
    preview_logo_key: Option<String>,
    capture: Option<StudioCaptureController>,
}

impl StudioApp {
    /// Construct a new Studio application instance.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        state: StudioState,
        capture_dir: Option<PathBuf>,
    ) -> Self {
        load_system_fonts(&cc.egui_ctx);

        let logo_tex = decode_rgba_image(SEALED_TINPACK_64_PNG)
            .ok()
            .map(|(px, w, h)| {
                let img = rgba_to_color_image(&px, w, h);
                cc.egui_ctx
                    .load_texture("studio_tinpack_logo", img, TextureOptions::LINEAR)
            });

        let mut preview_state = UiState::from_config(UiLaunchConfig {
            exe_path: PathBuf::from("Setup.exe"),
            manifest: state.manifest.clone(),
            existing_receipt: None,
            initial_dir: None,
            initial_scope: None,
            initial_backup_dir: None,
            force_warp: true,
            demo_mode: true,
            smoke_exit_ms: None,
            capture_dir: None,
            brand_logo_bytes: None,
        });
        sync_preview_state(&state, &mut preview_state);

        Self {
            state,
            preview_state,
            preview_worker: WorkerBridge::default(),
            build_bridge: BuildBridge::default(),
            logo_tex,
            preview_logo_tex: None,
            preview_logo_key: None,
            capture: capture_dir.map(StudioCaptureController::new),
        }
    }

    fn refresh_preview_logo_texture(&mut self, ctx: &egui::Context) {
        let logo_raw = self.state.manifest.branding.logo.trim();
        let resolved_path = if logo_raw.is_empty() {
            None
        } else {
            let base = self
                .state
                .manifest_path
                .as_deref()
                .and_then(|p| p.parent())
                .unwrap_or_else(|| std::path::Path::new("."));
            let p = base.join(logo_raw);
            p.is_file().then_some(p)
        };
        let key = resolved_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        if key == self.preview_logo_key {
            return;
        }
        self.preview_logo_key = key;
        self.preview_logo_tex = resolved_path.and_then(|path| {
            let bytes = fs::read(path).ok()?;
            let (px, w, h) = decode_rgba_image(&bytes).ok()?;
            let img = rgba_to_color_image(&px, w, h);
            Some(ctx.load_texture("studio_preview_brand_logo", img, TextureOptions::LINEAR))
        });
    }

    /// Open a manifest file on startup when `--open <tinpack.toml>` is supplied.
    pub fn load_manifest_from_path(&mut self, path: PathBuf) {
        let s = studio_strings(self.state.locale);
        match fs::read_to_string(&path) {
            Ok(raw) => match TinPackManifest::from_toml_str(&raw) {
                Ok(manifest) => {
                    self.state.manifest = manifest;
                    self.state.manifest_path = Some(path);
                    self.state.dirty = false;
                    self.state.refresh_derived();
                    self.state.push_toast(s.toast_loaded, false);
                }
                Err(err) => self.state.push_toast(err.to_string(), true),
            },
            Err(err) => self.state.push_toast(err.to_string(), true),
        }
    }

    fn save_manifest(&mut self, save_as: bool) {
        let s = studio_strings(self.state.locale);
        let target = if save_as || self.state.manifest_path.is_none() {
            rfd::FileDialog::new()
                .add_filter("TinPack Manifest", &["toml"])
                .set_file_name("tinpack.toml")
                .save_file()
        } else {
            self.state.manifest_path.clone()
        };
        let Some(path) = target else {
            return;
        };
        match build_manifest_toml(&self.state.manifest) {
            Ok(text) => match fs::write(&path, text) {
                Ok(()) => {
                    self.state.manifest_path = Some(path);
                    self.state.dirty = false;
                    self.state.push_toast(s.toast_saved, false);
                }
                Err(err) => self.state.push_toast(err.to_string(), true),
            },
            Err(err) => self.state.push_toast(err, true),
        }
    }

    fn start_build(&mut self) {
        if self.state.build_running {
            return;
        }
        let s = studio_strings(self.state.locale);
        if !self.state.is_valid() {
            let msg = self
                .state
                .validation_errors
                .first()
                .cloned()
                .unwrap_or_else(|| "manifest invalid".to_owned());
            self.state.push_toast(msg, true);
            return;
        }

        let base_dir = self
            .state
            .manifest_path
            .as_ref()
            .and_then(|p| p.parent())
            .map_or_else(|| PathBuf::from("."), PathBuf::from);
        let updater_path = {
            let trimmed = self.state.updater_path.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            }
        };
        let sign_cmd = {
            let trimmed = self.state.sign_cmd.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        };

        self.state.tab = StudioTab::Build;
        self.state.build_running = true;
        self.state.build_progress = 0;
        self.state.build_logs.clear();
        self.state.build_logs.push(format!(
            "Starting build for {}…",
            self.state.manifest.app.name
        ));

        let req = BuildRequest {
            manifest: self.state.manifest.clone(),
            base_dir,
            stub_path: PathBuf::from(self.state.stub_path.trim()),
            updater_path,
            output_exe_path: PathBuf::from(self.state.output_exe_path.trim()),
            zstd_level: self.state.zstd_level,
            sign_cmd,
        };
        self.build_bridge.start_build(req);
        let _toast_hint = s.btn_building;
    }

    fn drain_build_events(&mut self) {
        let s = studio_strings(self.state.locale);
        for ev in self.build_bridge.try_recv_all() {
            match ev {
                BuildEvent::Progress(pct) => {
                    self.state.build_progress = pct;
                }
                BuildEvent::Log(line) => {
                    self.state.build_logs.push(line);
                }
                BuildEvent::Finished { out_path, summary } => {
                    self.state.build_running = false;
                    self.state.build_progress = 100;
                    self.state
                        .build_logs
                        .push(format!("Output: {} ({summary})", out_path.display()));
                    self.state.push_toast(s.toast_build_ok, false);
                }
                BuildEvent::Failed(err) => {
                    self.state.build_running = false;
                    self.state.build_logs.push(format!("ERROR: {err}"));
                    self.state.push_toast(err, true);
                }
            }
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, palette: &Palette) {
        let s = studio_strings(self.state.locale);
        egui::TopBottomPanel::top("studio_top_bar")
            .exact_height(52.0)
            .frame(
                Frame::new()
                    .fill(palette.surface_elevated)
                    .stroke(Stroke::new(1.0f32, palette.border_soft))
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(ref tex) = self.logo_tex {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(26.0, 26.0)));
                    }
                    ui.label(
                        RichText::new(s.app_title)
                            .strong()
                            .size(15.5)
                            .color(palette.text),
                    );
                    ui.separator();

                    if toolbar_btn(ui, s.btn_new, palette) {
                        let mut manifest = default_studio_manifest();
                        manifest.i18n.default_locale = match self.state.locale {
                            tinpack_ui::i18n::Locale::Ko => "ko",
                            tinpack_ui::i18n::Locale::En => "en",
                        }
                        .to_owned();
                        self.state.manifest = manifest;
                        self.state.manifest_path = None;
                        self.state.dirty = false;
                        self.state.refresh_derived();
                        self.state.push_toast(s.toast_new, false);
                    }
                    if toolbar_btn(ui, s.btn_open, palette)
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("TinPack Manifest", &["toml"])
                            .pick_file()
                    {
                        self.load_manifest_from_path(path);
                    }
                    if toolbar_btn(ui, s.btn_save, palette) {
                        self.save_manifest(false);
                    }
                    if toolbar_btn(ui, s.btn_save_as, palette) {
                        self.save_manifest(true);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let cta_label = if self.state.build_running {
                            s.btn_building
                        } else {
                            s.btn_build_cta
                        };
                        let cta_enabled = !self.state.build_running && self.state.is_valid();
                        let cta_fill = if cta_enabled {
                            palette.accent
                        } else {
                            palette.disabled_fill
                        };
                        let cta_fg = if cta_enabled {
                            palette.accent_fg
                        } else {
                            palette.disabled_text
                        };
                        if ui
                            .add_enabled(
                                cta_enabled,
                                egui::Button::new(RichText::new(cta_label).strong().color(cta_fg))
                                    .fill(cta_fill)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(16))
                                    .min_size(vec2(126.0, 32.0)),
                            )
                            .clicked()
                        {
                            self.start_build();
                        }

                        let theme_lbl = match self.state.theme {
                            StudioTheme::Dark => s.theme_light,
                            StudioTheme::Light => s.theme_dark,
                        };
                        if toolbar_btn(ui, theme_lbl, palette) {
                            self.state.theme = self.state.theme.toggle();
                        }
                        if toolbar_btn(ui, s.btn_lang, palette) {
                            self.state.locale = self.state.locale.toggle();
                        }

                        let (status_text, status_color) = if self.state.is_valid() {
                            (format!("● {}", s.status_valid), palette.success)
                        } else {
                            (
                                format!(
                                    "● {} ({})",
                                    s.status_invalid,
                                    self.state.validation_errors.len()
                                ),
                                palette.error,
                            )
                        };
                        let pill = Frame::new()
                            .fill(Palette::tint(status_color, 26))
                            .stroke(Stroke::new(1.0f32, Palette::tint(status_color, 110)))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(status_text)
                                        .small()
                                        .strong()
                                        .color(status_color),
                                );
                            })
                            .response;
                        if !self.state.is_valid() {
                            pill.on_hover_text(self.state.validation_errors.join("\n"));
                        }
                    });
                });
            });
    }

    fn render_sidebar(&mut self, ctx: &egui::Context, palette: &Palette) {
        let s = studio_strings(self.state.locale);
        egui::SidePanel::left("studio_sidebar")
            .exact_width(172.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(palette.surface_subtle)
                    .stroke(Stroke::new(1.0f32, palette.border_soft))
                    .inner_margin(Margin::same(10)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for tab in StudioTab::ALL {
                    let label = match tab {
                        StudioTab::Branding => s.tab_branding,
                        StudioTab::Components => s.tab_components,
                        StudioTab::ConfigDb => s.tab_config_db,
                        StudioTab::Backup => s.tab_backup,
                        StudioTab::Update => s.tab_update,
                        StudioTab::Build => s.tab_build,
                    };
                    let active = self.state.tab == tab;
                    let fill = if active {
                        Palette::tint(palette.accent, 34)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if active {
                        Stroke::new(1.0f32, Palette::tint(palette.accent, 110))
                    } else {
                        Stroke::NONE
                    };
                    let fg = if active {
                        palette.accent
                    } else {
                        palette.text_muted
                    };
                    if ui
                        .add_sized(
                            [ui.available_width(), 34.0],
                            egui::Button::new(RichText::new(label).strong().color(fg))
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::same(11)),
                        )
                        .clicked()
                    {
                        self.state.tab = tab;
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    let file_label = self
                        .state
                        .manifest_path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map_or_else(
                            || "unsaved".to_owned(),
                            |n| n.to_string_lossy().into_owned(),
                        );
                    let marker = if self.state.dirty { " *" } else { "" };
                    ui.label(
                        RichText::new(format!("{file_label}{marker}"))
                            .small()
                            .color(palette.text_muted),
                    );
                });
            });
    }

    fn render_preview_pane(&mut self, ctx: &egui::Context, studio_palette: &Palette) {
        let s = studio_strings(self.state.locale);
        let preview_accent = parse_hex_color(&self.state.manifest.branding.accent_color);
        let preview_palette =
            Palette::build(ctx, preview_accent, &self.state.manifest.branding.theme);

        egui::SidePanel::right("studio_preview_pane")
            .exact_width(448.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(studio_palette.surface_subtle)
                    .stroke(Stroke::new(1.0f32, studio_palette.border_soft))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(s.preview_title)
                        .strong()
                        .color(studio_palette.text),
                );
                ui.add_space(6.0);

                // Mode switcher: [Fresh | Installed | Orb]
                let modes = [
                    (
                        s.mode_fresh,
                        self.state.preview_mode == PreviewMode::FreshInstall,
                    ),
                    (
                        s.mode_installed,
                        self.state.preview_mode == PreviewMode::Installed,
                    ),
                    (
                        s.mode_orb,
                        self.state.preview_mode == PreviewMode::FloatingOrb,
                    ),
                ];
                if let Some(idx) = segmented_pill_track(ui, &modes, true, studio_palette) {
                    self.state.preview_mode = match idx {
                        0 => PreviewMode::FreshInstall,
                        1 => PreviewMode::Installed,
                        _ => PreviewMode::FloatingOrb,
                    };
                    self.state.refresh_derived();
                }

                // Adaptive screen buttons filtered by manifest flags
                let screens =
                    available_preview_screens(&self.state.manifest, self.state.preview_mode);
                if !screens.is_empty() {
                    ui.add_space(6.0);
                    let items: Vec<(&str, bool)> = screens
                        .iter()
                        .map(|&scr| (screen_label(scr, s), self.state.preview_screen == scr))
                        .collect();
                    if let Some(idx) = segmented_pill_track(ui, &items, false, studio_palette) {
                        self.state.preview_screen = screens[idx];
                        self.preview_state.diff_modal = None;
                    }
                }

                ui.add_space(12.0);
                self.refresh_preview_logo_texture(ctx);
                sync_preview_state(&self.state, &mut self.preview_state);
                let active_preview_logo = self.preview_logo_tex.as_ref().or(self.logo_tex.as_ref());

                // Keep embedded preview visuals faithful to manifest theme independently of Studio chrome.
                let prev_visuals = ui.ctx().style().visuals.clone();
                let scoped_visuals = build_preview_visuals(&preview_palette);
                ui.ctx().set_visuals(scoped_visuals.clone());

                if self.state.preview_mode == PreviewMode::FloatingOrb {
                    render_orb_stage(
                        ui,
                        s.orb_hint,
                        studio_palette,
                        &preview_palette,
                        &scoped_visuals,
                        &mut self.preview_state,
                        active_preview_logo,
                    );
                } else {
                    let preview_w = SHEET_SIZE.x;
                    let preview_h = SHEET_SIZE.y;
                    let avail_w = ui.available_width();
                    let pad_x = ((avail_w - preview_w) * 0.5).max(0.0);
                    let (slot_rect, _) =
                        ui.allocate_exact_size(vec2(avail_w, preview_h), egui::Sense::hover());
                    let sheet_rect = egui::Rect::from_min_size(
                        pos2(slot_rect.left() + pad_x, slot_rect.top()),
                        vec2(preview_w, preview_h),
                    );
                    let mut sheet_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(sheet_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    // ui.new_child inherits parent SidePanel's ui.style(), not ctx.style().
                    sheet_ui.style_mut().visuals = scoped_visuals;
                    sheet_ui.set_min_size(vec2(preview_w, preview_h));
                    sheet_ui.set_max_size(vec2(preview_w, preview_h));
                    render_embedded_preview(
                        &mut sheet_ui,
                        &mut self.preview_state,
                        &preview_palette,
                        active_preview_logo,
                        &self.preview_worker,
                    );
                }

                ui.ctx().set_visuals(prev_visuals);
            });
    }
}

impl eframe::App for StudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(ref mut cap) = self.capture {
            cap.handle_events(ctx);
            if cap.is_finished() {
                return;
            }
            cap.stage_current(&mut self.state);
        }

        self.drain_build_events();
        if self.state.build_running {
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        if let Some(exit_ms) = self.state.smoke_exit_ms {
            if self.state.started_at.elapsed() >= Duration::from_millis(exit_ms) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        let studio_accent = Color32::from_rgb(0x25, 0x63, 0xEB);
        let palette = apply_brand_theme(ctx, studio_accent, self.state.theme.as_str());

        self.render_top_bar(ctx, &palette);
        self.render_sidebar(ctx, &palette);
        self.render_preview_pane(ctx, &palette);

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                let changed = render_active_tab(ui, &mut self.state, &palette);
                if changed {
                    self.state.refresh_derived();
                }

                if let Some(ref toast) = self.state.toast {
                    if Instant::now() < toast.expires_at {
                        let color = StudioState::toast_color(toast.is_error);
                        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                            Frame::new()
                                .fill(Palette::tint(color, 28))
                                .stroke(Stroke::new(1.0f32, Palette::tint(color, 110)))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::symmetric(12, 6))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(&toast.message).color(color));
                                });
                        });
                    } else {
                        self.state.toast = None;
                    }
                }
            });

        if let Some(ref mut cap) = self.capture {
            cap.step_frame(ctx);
        }
    }
}

fn build_preview_visuals(preview_palette: &Palette) -> egui::Visuals {
    let mut visuals = if preview_palette.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.window_fill = Color32::TRANSPARENT;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_stroke = Stroke::NONE;
    visuals.extreme_bg_color = preview_palette.surface;
    visuals.faint_bg_color = preview_palette.surface_subtle;
    visuals.override_text_color = None;
    visuals.hyperlink_color = preview_palette.accent;
    visuals.widgets.noninteractive.bg_fill = preview_palette.surface_subtle;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0f32, preview_palette.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0f32, preview_palette.border_soft);
    visuals.widgets.inactive.bg_fill = preview_palette.surface_elevated;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0f32, preview_palette.text);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0f32, preview_palette.border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(12);
    visuals.widgets.hovered.bg_fill = Palette::tint(preview_palette.accent, 26);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0f32, preview_palette.text);
    visuals.widgets.hovered.bg_stroke =
        Stroke::new(1.0f32, Palette::tint(preview_palette.accent, 110));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(12);
    visuals.widgets.active.bg_fill = Palette::tint(preview_palette.accent, 48);
    visuals.widgets.active.corner_radius = CornerRadius::same(12);
    visuals.selection.bg_fill = Palette::tint(preview_palette.accent, 72);
    visuals.selection.stroke = Stroke::new(1.0f32, preview_palette.accent);
    visuals
}

fn render_orb_stage(
    ui: &mut egui::Ui,
    hint: &str,
    studio_palette: &Palette,
    preview_palette: &Palette,
    scoped_visuals: &egui::Visuals,
    preview_state: &mut UiState,
    logo_tex: Option<&TextureHandle>,
) {
    let stage_size = vec2(SHEET_SIZE.x, SHEET_SIZE.y);
    let (stage_rect, _) = ui.allocate_exact_size(stage_size, egui::Sense::hover());
    let p = ui.painter();
    p.rect(
        stage_rect,
        22.0,
        studio_palette.surface,
        Stroke::new(1.0f32, studio_palette.border),
        egui::StrokeKind::Inside,
    );

    // Subtle architectural dot grid backdrop
    let dot_color = Palette::tint(studio_palette.text_muted, 42);
    let step = 20.0;
    let mut y = stage_rect.top() + step;
    while y < stage_rect.bottom() - 8.0 {
        let mut x = stage_rect.left() + step;
        while x < stage_rect.right() - 8.0 {
            p.circle_filled(pos2(x, y), 1.1, dot_color);
            x += step;
        }
        y += step;
    }

    let orb_rect = egui::Rect::from_center_size(stage_rect.center(), ORB_WIDE_SIZE);
    let mut orb_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(orb_rect)
            .layout(Layout::top_down(Align::LEFT)),
    );
    orb_ui.style_mut().visuals = scoped_visuals.clone();
    render_embedded_orb(&mut orb_ui, preview_state, preview_palette, logo_tex);

    ui.painter().text(
        pos2(stage_rect.center().x, orb_rect.bottom() + 26.0),
        egui::Align2::CENTER_CENTER,
        hint,
        egui::FontId::proportional(12.0),
        studio_palette.text_muted,
    );
}

fn toolbar_btn(ui: &mut egui::Ui, label: &str, palette: &Palette) -> bool {
    ui.add(
        egui::Button::new(RichText::new(label).small().color(palette.text))
            .fill(palette.surface_subtle)
            .stroke(Stroke::new(1.0f32, palette.border))
            .corner_radius(CornerRadius::same(12))
            .min_size(vec2(0.0, 28.0)),
    )
    .clicked()
}

const fn screen_label(scr: PreviewScreen, s: &StudioStrings) -> &'static str {
    match scr {
        PreviewScreen::Install => s.scr_install,
        PreviewScreen::Options => s.scr_options,
        PreviewScreen::Manage => s.scr_manage,
        PreviewScreen::Backup => s.scr_backup,
        PreviewScreen::Update => s.scr_update,
        PreviewScreen::Diff => s.scr_diff,
    }
}
