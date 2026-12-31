//! `tinpack-studio.exe` — Visual GUI builder & live Design B previewer for TinPack installers.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod app;
mod builder;
mod capture;
mod i18n;
mod model;
mod tabs;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu;
use egui::{ViewportBuilder, vec2};
use tinpack_ui::i18n::Locale;
use tinpack_ui::theme::{SEALED_TINPACK_256_PNG, decode_rgba_image};

use crate::app::StudioApp;
use crate::model::{StudioState, StudioTheme};

#[derive(Debug, Parser)]
#[command(
    name = "tinpack-studio",
    about = "TinPack Studio visual installer builder with live Floating UI preview"
)]
struct Cli {
    /// Open an existing `tinpack.toml` manifest on launch.
    #[arg(long)]
    open: Option<PathBuf>,
    /// Studio outer chrome theme (`dark`, `light`, or `system`).
    #[arg(long, default_value = "dark")]
    theme: String,
    /// Initial Studio UI locale (`ko` or `en`).
    #[arg(long, default_value = "ko")]
    lang: String,
    /// Force software WARP rendering adapter instead of hardware GPU.
    #[arg(long)]
    force_warp: bool,
    /// Auto-exit cleanly after N milliseconds (for smoke testing).
    #[arg(long)]
    smoke_exit_ms: Option<u64>,
    /// Capture 4 Studio PNG screenshots into `<DIR>` and exit cleanly.
    #[arg(long)]
    capture_dir: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let force_warp = cli.force_warp
        || std::env::var("TINPACK_FORCE_WARP")
            .is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    let res = run_with_renderer(&cli, force_warp);
    if res.is_ok() || force_warp {
        return match res {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        };
    }

    eprintln!("warning: hardware GPU renderer failed ({res:?}); retrying with software WARP");
    match run_with_renderer(&cli, true) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_with_renderer(cli: &Cli, use_warp: bool) -> Result<(), String> {
    let theme = StudioTheme::from_flag(&cli.theme);
    let locale = Locale::from_manifest_or_system(&cli.lang);
    let open_path = cli.open.clone();
    let capture_dir = cli.capture_dir.clone();
    let smoke_exit_ms = cli.smoke_exit_ms;

    let mut viewport = ViewportBuilder::default()
        .with_title("TinPack Studio")
        .with_inner_size(vec2(1220.0, 760.0))
        .with_min_inner_size(vec2(1040.0, 660.0))
        .with_resizable(true);

    if let Ok((rgba, width, height)) = decode_rgba_image(SEALED_TINPACK_256_PNG) {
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

    eframe::run_native(
        "TinPack Studio",
        native_options,
        Box::new(move |cc| {
            let state = StudioState::new(theme, locale, smoke_exit_ms);
            let mut app = StudioApp::new(cc, state, capture_dir);
            if let Some(path) = open_path {
                app.load_manifest_from_path(path);
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|err| format!("eframe failed to start: {err}"))
}
