//! Live framebuffer screenshot sequencer (`--capture-dir <dir>`) for visual QA and documentation.
//!
//! Steps the Design B Spatial Sheet across 6 curated views plus the collapsed `156×64` floating
//! Aura Orb (`ui_orb.png`), captures crisp PNGs via `egui::ViewportCommand::Screenshot`, writes
//! them to disk, and exits cleanly.

use std::fs;
use std::path::{Path, PathBuf};

use crate::demo_installed_receipt;
use crate::runner::demo_change_preview;
use crate::state::{DiffContext, DiffModalState, DiffTab, RunKind, UiState, View};

const ORB_MAX_WAIT_FRAMES: u8 = 30;

/// Named screenshot targets captured in `--capture-dir` mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureShot {
    Install,
    Options,
    Manage,
    Backup,
    Update,
    Diff,
    Orb,
}

impl CaptureShot {
    pub const ALL: [Self; 7] = [
        Self::Install,
        Self::Options,
        Self::Manage,
        Self::Backup,
        Self::Update,
        Self::Diff,
        Self::Orb,
    ];

    /// Output PNG filename for this shot.
    #[must_use]
    pub const fn filename(self) -> &'static str {
        match self {
            Self::Install => "ui_install.png",
            Self::Options => "ui_options.png",
            Self::Manage => "ui_manage.png",
            Self::Backup => "ui_backup.png",
            Self::Update => "ui_update.png",
            Self::Diff => "ui_diff.png",
            Self::Orb => "ui_orb.png",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotPhase {
    Warmup(u8),
    AwaitResize(u8),
    AwaitScreenshot,
    Done,
}

/// Drives deterministic multi-shot PNG capture in `--capture-dir` mode.
pub struct CaptureController {
    out_dir: PathBuf,
    shot_idx: usize,
    phase: ShotPhase,
    captured: Vec<PathBuf>,
    last_error: Option<String>,
}

impl CaptureController {
    /// Create a new capture controller writing PNGs into `out_dir`.
    #[must_use]
    pub fn new(out_dir: PathBuf) -> Self {
        Self {
            out_dir,
            shot_idx: 0,
            phase: ShotPhase::Warmup(8),
            captured: Vec::new(),
            last_error: None,
        }
    }

    /// Return the active shot being staged, if capture is still in progress.
    #[must_use]
    pub fn current_shot(&self) -> Option<CaptureShot> {
        CaptureShot::ALL.get(self.shot_idx).copied()
    }

    /// Return `true` once all screenshots have been written or a fatal error occurred.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.phase == ShotPhase::Done
    }

    /// Return any fatal capture error message.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Stage the UI state for the currently active shot.
    pub fn stage_current(&self, state: &mut UiState) {
        let Some(shot) = self.current_shot() else {
            return;
        };
        state.pinned = false;
        state.log_modal_open = false;
        state.eula_modal_open = false;
        state.toast = None;

        match shot {
            CaptureShot::Install => {
                state.expanded = true;
                state.existing_receipt = None;
                state.auto_backup = false;
                state.eula_accepted = true;
                state.diff_modal = None;
                state.current_diff = None;
                state.snapshots.clear();
                state.view = View::Install;
            }
            CaptureShot::Options => {
                state.expanded = true;
                state.existing_receipt = None;
                state.auto_backup = false;
                state.diff_modal = None;
                state.current_diff = None;
                state.snapshots.clear();
                state.view = View::Options;
            }
            CaptureShot::Manage => {
                state.expanded = true;
                state.existing_receipt = Some(demo_installed_receipt(&state.manifest));
                state.auto_backup = state.flags.show_backup;
                state.diff_modal = None;
                state.current_diff = None;
                state.view = View::Maintenance;
            }
            CaptureShot::Backup => {
                state.expanded = true;
                state.existing_receipt = Some(demo_installed_receipt(&state.manifest));
                state.auto_backup = state.flags.show_backup;
                state.seed_demo_snapshots();
                state.diff_modal = None;
                state.current_diff = None;
                state.view = View::Backup;
            }
            CaptureShot::Update => {
                state.expanded = true;
                state.existing_receipt = Some(demo_installed_receipt(&state.manifest));
                state.auto_backup = state.flags.show_backup;
                state.diff_modal = None;
                state.current_diff = None;
                state.view = View::Update;
            }
            CaptureShot::Diff => {
                state.expanded = true;
                state.existing_receipt = Some(demo_installed_receipt(&state.manifest));
                state.auto_backup = state.flags.show_backup;
                state.current_diff = Some(demo_change_preview("1.5.0"));
                state.diff_modal = Some(DiffModalState {
                    context: DiffContext::Install,
                    tab: DiffTab::Config,
                });
                state.view = View::Update;
            }
            CaptureShot::Orb => {
                state.existing_receipt = None;
                state.diff_modal = None;
                state.current_diff = None;
                state.run_kind = RunKind::Install;
                state.progress_pct = 64;
                state.view = View::Running;
                state.expanded = false;
            }
        }
    }

    /// Process any incoming `egui::Event::Screenshot` from the previous frame.
    pub fn handle_events(&mut self, ctx: &egui::Context) {
        if self.phase != ShotPhase::AwaitScreenshot {
            return;
        }
        let received = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        let Some(image) = received else {
            return;
        };
        let Some(shot) = self.current_shot() else {
            self.phase = ShotPhase::Done;
            return;
        };

        let out_path = self.out_dir.join(shot.filename());
        let result = if shot == CaptureShot::Orb {
            save_color_image_png_rounded(&out_path, &image)
        } else {
            save_color_image_png(&out_path, &image)
        };
        match result {
            Ok(()) => {
                self.captured.push(out_path);
                self.shot_idx += 1;
                if self.shot_idx >= CaptureShot::ALL.len() {
                    self.phase = ShotPhase::Done;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    self.phase = if self.current_shot() == Some(CaptureShot::Orb) {
                        ShotPhase::AwaitResize(ORB_MAX_WAIT_FRAMES)
                    } else {
                        ShotPhase::Warmup(6)
                    };
                }
            }
            Err(err) => {
                eprintln!("error: {err}");
                self.last_error = Some(err);
                self.phase = ShotPhase::Done;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Advance warmup frames and request a framebuffer screenshot when ready.
    pub fn step_frame(&mut self, ctx: &egui::Context) {
        match self.phase {
            ShotPhase::AwaitResize(rem) => {
                let rect = ctx.screen_rect();
                if (rect.width() <= 180.0 && rect.height() <= 90.0) || rem <= 1 {
                    self.phase = ShotPhase::Warmup(6);
                } else {
                    self.phase = ShotPhase::AwaitResize(rem - 1);
                }
                ctx.request_repaint();
            }
            ShotPhase::Warmup(rem) => {
                if rem <= 1 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::UserData::default(),
                    ));
                    self.phase = ShotPhase::AwaitScreenshot;
                } else {
                    self.phase = ShotPhase::Warmup(rem - 1);
                }
                ctx.request_repaint();
            }
            ShotPhase::AwaitScreenshot => {
                ctx.request_repaint();
            }
            ShotPhase::Done => {}
        }
    }
}

/// Encode an `egui::ColorImage` to a crisp lossless RGB PNG file using `image`.
pub fn save_color_image_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating screenshot dir '{}': {e}", parent.display()))?;
    }
    let (width, height) = validate_dims(image)?;

    let mut rgb = Vec::with_capacity(image.pixels.len().saturating_mul(3));
    for px in &image.pixels {
        rgb.push(px.r());
        rgb.push(px.g());
        rgb.push(px.b());
    }

    let img = image::RgbImage::from_raw(width, height, rgb)
        .ok_or_else(|| "screenshot pixel buffer size mismatch".to_owned())?;
    img.save(path)
        .map_err(|e| format!("failed saving PNG '{}': {e}", path.display()))
}

/// Encode an `egui::ColorImage` as an RGBA PNG with smooth anti-aliased pill-shaped alpha masking.
pub fn save_color_image_png_rounded(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating screenshot dir '{}': {e}", parent.display()))?;
    }
    let (width, height) = validate_dims(image)?;
    let w = width as f32;
    let h = height as f32;
    let r = h * 0.5;
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let inner_x = (half_w - r).max(0.0);

    let mut rgba = Vec::with_capacity(image.pixels.len().saturating_mul(4));
    for y in 0..height {
        let dy = ((y as f32 + 0.5) - half_h).abs();
        for x in 0..width {
            let idx = (y as usize)
                .saturating_mul(width as usize)
                .saturating_add(x as usize);
            let px = image.pixels[idx];
            let dx = (((x as f32 + 0.5) - half_w).abs() - inner_x).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() - r;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            let alpha = (cov * 255.0).round() as u8;
            rgba.push(px.r());
            rgba.push(px.g());
            rgba.push(px.b());
            rgba.push(alpha);
        }
    }

    let img = image::RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| "rounded screenshot pixel buffer size mismatch".to_owned())?;
    img.save(path)
        .map_err(|e| format!("failed saving rounded PNG '{}': {e}", path.display()))
}

fn validate_dims(image: &egui::ColorImage) -> Result<(u32, u32), String> {
    let width = u32::try_from(image.size[0])
        .map_err(|_| format!("screenshot width overflow: {}", image.size[0]))?;
    let height = u32::try_from(image.size[1])
        .map_err(|_| format!("screenshot height overflow: {}", image.size[1]))?;
    if width == 0 || height == 0 {
        return Err("refusing to write empty 0x0 screenshot".to_owned());
    }
    Ok((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn encodes_valid_png_signature() {
        let img = egui::ColorImage::new([4, 3], egui::Color32::from_rgb(30, 60, 90));
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let tmp = std::env::temp_dir().join(format!("tinpack_ui_cap_{ts}.png"));
        let res = save_color_image_png(&tmp, &img);
        assert!(res.is_ok(), "save failed: {res:?}");
        let bytes = fs::read(&tmp);
        let _rm = fs::remove_file(&tmp);
        assert!(bytes.is_ok());
        if let Ok(data) = bytes {
            assert!(data.len() >= 8);
            assert_eq!(&data[..8], b"\x89PNG\r\n\x1a\n");
        }
    }

    #[test]
    fn rounded_pill_png_masks_corners_transparent() {
        let img = egui::ColorImage::new([156, 64], egui::Color32::from_rgb(24, 26, 32));
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let tmp = std::env::temp_dir().join(format!("tinpack_ui_orb_{ts}.png"));
        let res = save_color_image_png_rounded(&tmp, &img);
        assert!(res.is_ok(), "rounded save failed: {res:?}");
        let loaded = image::open(&tmp).map(|i| i.to_rgba8());
        let _rm = fs::remove_file(&tmp);
        assert!(loaded.is_ok());
        if let Ok(rgba) = loaded {
            assert_eq!(rgba.get_pixel(0, 0).0[3], 0);
            assert_eq!(rgba.get_pixel(78, 32).0[3], 255);
        }
    }
}
