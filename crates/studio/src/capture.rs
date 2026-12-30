//! Automated framebuffer screenshot sequencer (`--capture-dir <DIR>`) for TinPack Studio.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{PreviewMode, PreviewScreen, StudioState, StudioTab};

/// Curated Studio views captured in `--capture-dir` mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioShot {
    Branding,
    Backup,
    Update,
    Build,
}

impl StudioShot {
    pub const ALL: [Self; 4] = [Self::Branding, Self::Backup, Self::Update, Self::Build];

    /// Output PNG filename for this shot.
    #[must_use]
    pub const fn filename(self) -> &'static str {
        match self {
            Self::Branding => "studio_branding.png",
            Self::Backup => "studio_backup.png",
            Self::Update => "studio_update.png",
            Self::Build => "studio_build.png",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Warmup(u8),
    AwaitScreenshot,
    Done,
}

/// Drives deterministic 4-shot PNG capture for Studio visual verification and docs.
pub struct StudioCaptureController {
    out_dir: PathBuf,
    idx: usize,
    phase: Phase,
}

impl StudioCaptureController {
    /// Construct a new capture controller writing PNGs into `out_dir`.
    #[must_use]
    pub fn new(out_dir: PathBuf) -> Self {
        Self {
            out_dir,
            idx: 0,
            phase: Phase::Warmup(8),
        }
    }

    /// Return the currently staged shot, if capture is still active.
    #[must_use]
    pub fn current(&self) -> Option<StudioShot> {
        StudioShot::ALL.get(self.idx).copied()
    }

    /// Return `true` when all shots have been saved or capture aborted.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.phase == Phase::Done
    }

    /// Stage Studio's tab and right-pane preview mode/screen for the active shot.
    pub fn stage_current(&self, state: &mut StudioState) {
        let Some(shot) = self.current() else {
            return;
        };
        state.toast = None;
        match shot {
            StudioShot::Branding => {
                state.tab = StudioTab::Branding;
                state.preview_mode = PreviewMode::FreshInstall;
                state.preview_screen = PreviewScreen::Install;
            }
            StudioShot::Backup => {
                state.tab = StudioTab::Backup;
                state.manifest.backup.enabled = true;
                state.preview_mode = PreviewMode::Installed;
                state.preview_screen = PreviewScreen::Backup;
            }
            StudioShot::Update => {
                state.tab = StudioTab::Update;
                state.manifest.update.enabled = true;
                state.preview_mode = PreviewMode::Installed;
                state.preview_screen = PreviewScreen::Update;
            }
            StudioShot::Build => {
                state.tab = StudioTab::Build;
                state.preview_mode = PreviewMode::FloatingOrb;
            }
        }
        state.refresh_derived();
    }

    /// Process any incoming `egui::Event::Screenshot` from the renderer.
    pub fn handle_events(&mut self, ctx: &egui::Context) {
        if self.phase != Phase::AwaitScreenshot {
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
        let Some(shot) = self.current() else {
            self.phase = Phase::Done;
            return;
        };
        let path = self.out_dir.join(shot.filename());
        match save_color_image_png(&path, &image) {
            Ok(()) => {
                self.idx += 1;
                if self.idx >= StudioShot::ALL.len() {
                    self.phase = Phase::Done;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    self.phase = Phase::Warmup(6);
                }
            }
            Err(err) => {
                eprintln!("studio capture error: {err}");
                self.phase = Phase::Done;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Advance warmup frames and request a screenshot once layout settles.
    pub fn step_frame(&mut self, ctx: &egui::Context) {
        match self.phase {
            Phase::Warmup(rem) => {
                if rem <= 1 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::UserData::default(),
                    ));
                    self.phase = Phase::AwaitScreenshot;
                } else {
                    self.phase = Phase::Warmup(rem - 1);
                }
                ctx.request_repaint();
            }
            Phase::AwaitScreenshot => {
                ctx.request_repaint();
            }
            Phase::Done => {}
        }
    }
}

/// Encode an `egui::ColorImage` to a crisp lossless RGB PNG file.
pub fn save_color_image_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating screenshot dir '{}': {e}", parent.display()))?;
    }
    let width = u32::try_from(image.size[0])
        .map_err(|_| format!("screenshot width overflow: {}", image.size[0]))?;
    let height = u32::try_from(image.size[1])
        .map_err(|_| format!("screenshot height overflow: {}", image.size[1]))?;
    if width == 0 || height == 0 {
        return Err("refusing to save empty 0x0 screenshot".to_owned());
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn encodes_valid_png_signature() {
        let img = egui::ColorImage::new([4, 3], egui::Color32::from_rgb(37, 99, 235));
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let tmp = std::env::temp_dir().join(format!("tinpack_studio_cap_{ts}.png"));
        let res = save_color_image_png(&tmp, &img);
        assert!(res.is_ok(), "save failed: {res:?}");
        let bytes = fs::read(&tmp);
        let _removed = fs::remove_file(&tmp);
        assert!(bytes.is_ok());
        if let Ok(data) = bytes {
            assert!(data.len() >= 8);
            assert_eq!(&data[..8], b"\x89PNG\r\n\x1a\n");
        }
    }
}
