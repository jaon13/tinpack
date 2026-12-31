//! Pure Rust `egui`/`eframe` Design B (Aura Orb & Spatial Sheet) UI for TinPack.

pub mod capture;
pub mod i18n;
pub mod modals;
pub mod orb;
pub mod runner;
pub mod state;
pub mod theme;
pub mod views;

use std::sync::Arc;
use std::time::Duration;

use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;
use egui::{
    CornerRadius, Frame, Margin, Stroke, TextureHandle, TextureOptions, ViewportBuilder,
    ViewportCommand,
};
use tinpack_core::manifest::TinPackManifest;
use tinpack_core::win32;
use tinpack_core::{Result, TinPackError};

use crate::modals::render_active_modal;
use crate::orb::{SHEET_SIZE, render_orb, sync_viewport_size};
use crate::runner::{WorkerBridge, WorkerEvent};
use crate::state::View;
pub use crate::state::{UiLaunchConfig, UiState};
use crate::theme::{
    Palette, SEALED_TINPACK_64_PNG, SEALED_TINPACK_256_PNG, apply_brand_theme, decode_rgba_image,
    load_system_fonts, rgba_to_color_image,
};
use crate::views::render_sheet;

/// Build a simulated installed receipt for `--ui-demo-installed`.
#[must_use]
pub fn demo_installed_receipt(manifest: &TinPackManifest) -> tinpack_core::receipt::InstallReceipt {
    tinpack_core::receipt::InstallReceipt::new(
        manifest.app.id.clone(),
        manifest.app.version.clone(),
        manifest.install.default_scope,
        std::env::var("LOCALAPPDATA")
            .map(|p| format!("{p}\\{}", manifest.app.name))
            .unwrap_or_else(|_| manifest.app.name.clone()),
        manifest.default_selected_components(),
        std::collections::BTreeMap::new(),
        Vec::new(),
    )
}

/// Build a demo [`TinPackManifest`] with all optional Design B features enabled for `--ui-demo`.
#[must_use]
pub fn demo_manifest() -> TinPackManifest {
    let toml = r##"
[app]
id = "com.example.tinpackdemo"
name = "MyProduct"
version = "1.4.0"
publisher = "Example Corp."

[install]
scope = "selectable"
default_scope = "per_user"
launch_exe = "MyProduct.exe"
required_space_mb = 148
license_ko = "assets/EULA.ko.txt"
license_en = "assets/EULA.en.txt"

[ui]
mode = "floating_pod"
style = "aura_orb"
always_on_top = true
keep_open_on_input = true
auto_collapse_on_run = true

[branding]
accent_color = "#2563EB"
theme = "system"

[backup]
enabled = true
auto_before_upgrade = true
auto_before_uninstall = true
max_snapshots = 5
allow_ui_store_dir_edit = true
allow_ui_retention_edit = true
include_db = true

[update]
enabled = true

[[components]]
id = "core"
name_ko = "핵심 프로그램"
name_en = "Core Application"
source = "dist/core"
required = true

[[components]]
id = "agent_service"
name_ko = "백그라운드 서비스"
name_en = "Background Service"
source = "dist/service"
required = false
default_selected = true

[[config_updates]]
id = "app_cfg"
path = "config/appsettings.json"
format = "json"
source = "config/defaults.json"

[[db_migrations]]
id = "main_db"
engine = "sqlite"
db_path = "${install_dir}\\data\\app.db"
migrations_dir = "migrations/db"

[[services]]
id = "agent"
name = "MyProductAgent"
binary = "${install_dir}\\agent.exe"
"##;
    TinPackManifest::from_toml_str(toml).unwrap_or_else(|_| TinPackManifest {
        app: tinpack_core::manifest::AppSection {
            id: "com.example.tinpackdemo".to_owned(),
            name: "MyProduct".to_owned(),
            version: "1.4.0".to_owned(),
            publisher: "Example Corp.".to_owned(),
            description_ko: String::new(),
            description_en: String::new(),
            homepage: String::new(),
            support_url: String::new(),
        },
        install: Default::default(),
        ui: Default::default(),
        branding: Default::default(),
        i18n: Default::default(),
        components: Vec::new(),
        wizard: Default::default(),
        templates: Vec::new(),
        config_updates: Vec::new(),
        db_migrations: Vec::new(),
        prerequisites: Vec::new(),
        services: Vec::new(),
        firewall: Vec::new(),
        shortcuts: Vec::new(),
        registry: Vec::new(),
        env: Vec::new(),
        associations: Vec::new(),
        hooks: Vec::new(),
        autostart: Vec::new(),
        backup: Default::default(),
        signing: Default::default(),
        update: Default::default(),
    })
}

struct TinPackApp {
    state: UiState,
    worker: WorkerBridge,
    logo_tex: Option<TextureHandle>,
    palette: Palette,
    window_title: String,
    centered_once: bool,
    last_region_key: Option<(i32, i32, i32)>,
    capture: Option<capture::CaptureController>,
}

impl TinPackApp {
    fn new(cc: &eframe::CreationContext<'_>, config: UiLaunchConfig, window_title: String) -> Self {
        load_system_fonts(&cc.egui_ctx);
        let capture = config
            .capture_dir
            .clone()
            .map(capture::CaptureController::new);
        let custom_logo = config.brand_logo_bytes.clone();
        let state = UiState::from_config(config);
        let palette = apply_brand_theme(&cc.egui_ctx, state.accent, &state.manifest.branding.theme);

        let logo_tex = custom_logo
            .as_deref()
            .and_then(|bytes| decode_rgba_image(bytes).ok())
            .map(|(px, w, h)| {
                let img = rgba_to_color_image(&px, w, h);
                cc.egui_ctx
                    .load_texture("tinpack_brand_logo", img, TextureOptions::LINEAR)
            })
            .or_else(|| {
                decode_rgba_image(SEALED_TINPACK_64_PNG)
                    .ok()
                    .map(|(px, w, h)| {
                        let img = rgba_to_color_image(&px, w, h);
                        cc.egui_ctx.load_texture(
                            "tinpack_default_logo",
                            img,
                            TextureOptions::LINEAR,
                        )
                    })
            });

        Self {
            state,
            worker: WorkerBridge::default(),
            logo_tex,
            palette,
            window_title,
            centered_once: false,
            last_region_key: None,
            capture,
        }
    }

    fn drain_worker_events(&mut self) {
        for ev in self.worker.try_recv_all() {
            match ev {
                WorkerEvent::Progress { pct, message } => {
                    self.state.progress_pct = pct;
                    self.state.progress_message = message;
                }
                WorkerEvent::Log(line) => {
                    self.state.log_lines.push(line);
                }
                WorkerEvent::DiffReady(preview) => {
                    self.state.current_diff = Some(preview);
                }
                WorkerEvent::SnapshotsLoaded(list) => {
                    self.state.snapshots = list;
                }
                WorkerEvent::LockedApps(list) => {
                    self.state.locked_processes = list;
                    self.state.view = View::Lock;
                    self.state.expanded = true;
                }
                WorkerEvent::Finished {
                    kind,
                    exit_code,
                    reboot_required,
                    summary,
                } => {
                    self.state.run_kind = kind;
                    self.state.exit_code = exit_code;
                    self.state.reboot_required = reboot_required;
                    self.state.progress_pct = 100;
                    self.state.log_lines.push(format!("[INFO] {summary}"));
                    self.state.refresh_snapshots();
                    self.state.view = View::Done;
                    self.state.expanded = true;
                }
                WorkerEvent::Failed { summary } => {
                    self.state.error_summary.clone_from(&summary);
                    self.state.log_lines.push(format!("[ERROR] {summary}"));
                    self.state.exit_code = tinpack_core::exit_code::FATAL_ERROR;
                    self.state.view = View::Error;
                    self.state.expanded = true;
                }
            }
        }
    }
}

impl eframe::App for TinPackApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(self.palette.surface).to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(ref mut cap) = self.capture {
            cap.handle_events(ctx);
            if cap.is_finished() {
                return;
            }
            cap.stage_current(&mut self.state);
        }
        self.drain_worker_events();
        sync_viewport_size(ctx, &mut self.state);

        if self.state.floating_mode {
            let screen = ctx.screen_rect();
            let ppp = ctx.pixels_per_point().max(1.0);
            let w_px = (screen.width() * ppp).round() as i32;
            let h_px = (screen.height() * ppp).round() as i32;
            let radius_px = if !self.state.expanded {
                h_px / 2
            } else {
                (22.0 * ppp).round() as i32
            };
            let key = (w_px, h_px, radius_px);
            if self.last_region_key != Some(key)
                && win32::apply_rounded_window_region_by_title(&self.window_title, radius_px)
            {
                self.last_region_key = Some(key);
            }
            if !self.centered_once && win32::center_window_in_work_area_by_title(&self.window_title)
            {
                self.centered_once = true;
            }
        }

        if let Some(exit_ms) = self.state.smoke_exit_ms {
            if self.state.started_at.elapsed() >= Duration::from_millis(exit_ms) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(self.palette.surface))
            .show(ctx, |ui| {
                if self.state.floating_mode && !self.state.expanded {
                    render_orb(ui, &mut self.state, &self.palette, self.logo_tex.as_ref());
                    return;
                }

                Frame::new()
                    .fill(self.palette.surface)
                    .stroke(Stroke::new(1.0f32, self.palette.border))
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        if self.state.has_modal() {
                            render_active_modal(ui, &mut self.state, &self.palette, &self.worker);
                        } else {
                            render_sheet(
                                ui,
                                &mut self.state,
                                &self.palette,
                                self.logo_tex.as_ref(),
                                &self.worker,
                            );
                        }
                    });
            });

        if let Some(ref mut cap) = self.capture {
            cap.step_frame(ctx);
        }
    }
}

/// Render the Design B Spatial Sheet safely embedded inside a host UI (such as TinPack Studio).
///
/// Guarantees `embedded_preview = true` and `floating_mode = false` so no OS viewport commands
/// (`Close`, `StartDrag`, `InnerSize`, `OuterPosition`) are sent to the host window.
pub fn render_embedded_preview(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    logo_tex: Option<&TextureHandle>,
    worker: &WorkerBridge,
) {
    state.embedded_preview = true;
    state.floating_mode = false;
    state.expanded = true;
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(1.0f32, palette.border))
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if state.has_modal() {
                render_active_modal(ui, state, palette, worker);
            } else {
                render_sheet(ui, state, palette, logo_tex, worker);
            }
        });
}

/// Render the collapsed Design B Aura Orb safely embedded inside a host UI preview area.
///
/// Guarantees `embedded_preview = true` and `floating_mode = false` so no OS viewport commands
/// are ever sent to the host window.
pub fn render_embedded_orb(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    logo_tex: Option<&TextureHandle>,
) {
    state.embedded_preview = true;
    state.floating_mode = false;
    render_orb(ui, state, palette, logo_tex);
}

/// Launch the Design B `egui`/`eframe` installer UI with hardware-first + WARP fallback.
pub fn launch_installer_ui(config: UiLaunchConfig) -> Result<i32> {
    let force_warp = config.force_warp
        || std::env::var("TINPACK_FORCE_WARP")
            .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    let res = run_with_renderer(config.clone(), force_warp);
    if res.is_ok() || force_warp {
        return res;
    }
    // Automatic Microsoft WARP software adapter fallback when hardware GPU init fails.
    eprintln!("warning: hardware GPU renderer failed ({res:?}); retrying with software WARP");
    run_with_renderer(config, true)
}

fn run_with_renderer(config: UiLaunchConfig, use_warp: bool) -> Result<i32> {
    let floating = config.manifest.ui.mode == tinpack_core::manifest::UiMode::FloatingPod;
    let title = format!("{} Installer", config.manifest.app.name);
    let mut viewport = ViewportBuilder::default()
        .with_title(&title)
        .with_inner_size(SHEET_SIZE)
        .with_decorations(!floating)
        .with_transparent(false)
        .with_resizable(false);

    if config.manifest.ui.always_on_top {
        viewport = viewport.with_always_on_top();
    }
    let icon_decoded = config
        .brand_logo_bytes
        .as_deref()
        .and_then(|bytes| decode_rgba_image(bytes).ok())
        .or_else(|| decode_rgba_image(SEALED_TINPACK_256_PNG).ok());
    if let Some((rgba, width, height)) = icon_decoded {
        viewport = viewport.with_icon(Arc::new(egui::IconData {
            rgba,
            width,
            height,
        }));
    }

    let mut wgpu_options = WgpuConfiguration::default();
    if use_warp {
        wgpu_options.wgpu_setup = WgpuSetup::CreateNew(WgpuSetupCreateNew {
            power_preference: wgpu::PowerPreference::LowPower,
            native_adapter_selector: Some(Arc::new(|adapters, surface| {
                // Prefer software/WARP adapter; fall back to any compatible adapter.
                let is_compatible =
                    |a: &wgpu::Adapter| surface.is_none_or(|s| a.is_surface_supported(s));
                if let Some(sw) = adapters.iter().find(|a| {
                    let info = a.get_info();
                    let name = info.name.to_ascii_lowercase();
                    is_compatible(a)
                        && (info.device_type == wgpu::DeviceType::Cpu
                            || name.contains("warp")
                            || name.contains("basic render")
                            || name.contains("software"))
                }) {
                    return Ok(sw.clone());
                }
                adapters
                    .iter()
                    .find(|a| is_compatible(a))
                    .cloned()
                    .ok_or_else(|| "no suitable wgpu adapter found".to_owned())
            })),
            ..WgpuSetupCreateNew::default()
        });
    }

    let native_options = eframe::NativeOptions {
        viewport,
        wgpu_options,
        centered: true,
        ..Default::default()
    };

    let launch_cfg = config;
    let app_title = title.clone();
    eframe::run_native(
        &title,
        native_options,
        Box::new(move |cc| Ok(Box::new(TinPackApp::new(cc, launch_cfg, app_title)))),
    )
    .map_err(|err| TinPackError::Win32(format!("eframe failed to start: {err}")))?;

    Ok(0)
}
