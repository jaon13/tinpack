//! Collapsed Design B Aura Orb painter and floating viewport morphing/clamping helpers.

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use egui::{
    Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, TextureHandle, Vec2, ViewportCommand, pos2,
    vec2,
};
use tinpack_core::win32;

use crate::state::{RunKind, UiState, View};
use crate::theme::Palette;

pub const ORB_COLLAPSED_SIZE: Vec2 = vec2(64.0, 64.0);
pub const ORB_WIDE_SIZE: Vec2 = vec2(156.0, 64.0);
pub const SHEET_SIZE: Vec2 = vec2(420.0, 468.0);
pub const SHEET_MODAL_SIZE: Vec2 = vec2(420.0, 468.0);

/// Return `true` when the collapsed orb should widen into a status pill.
#[must_use]
pub const fn is_orb_wide(state: &UiState) -> bool {
    matches!(state.view, View::Running | View::Lock | View::Error)
}

/// Synchronize OS viewport dimensions with collapsed/expanded/modal state.
pub fn sync_viewport_size(ctx: &egui::Context, state: &mut UiState) {
    if !state.floating_mode || state.embedded_preview {
        return;
    }
    let desired = if !state.expanded {
        if is_orb_wide(state) {
            ORB_WIDE_SIZE
        } else {
            ORB_COLLAPSED_SIZE
        }
    } else if state.has_modal() {
        SHEET_MODAL_SIZE
    } else {
        SHEET_SIZE
    };

    let key = (desired.x, desired.y);
    if state.last_viewport_size != Some(key) {
        state.last_viewport_size = Some(key);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(desired));
        clamp_window_to_work_area(ctx, desired);
    }
}

/// Keep the floating window strictly inside the primary monitor work area.
pub fn clamp_window_to_work_area(ctx: &egui::Context, window_size: Vec2) {
    let Some(area) = win32::get_primary_work_area() else {
        return;
    };
    let info = ctx.input(|i| i.viewport().clone());
    let Some(outer) = info.outer_rect else {
        return;
    };
    let ppp = ctx.pixels_per_point().max(1.0);
    let min_x = area.left as f32 / ppp + 8.0;
    let min_y = area.top as f32 / ppp + 8.0;
    let max_x = (area.right as f32 / ppp - window_size.x - 8.0).max(min_x);
    let max_y = (area.bottom as f32 / ppp - window_size.y - 8.0).max(min_y);

    let nx = outer.min.x.clamp(min_x, max_x);
    let ny = outer.min.y.clamp(min_y, max_y);
    if (nx - outer.min.x).abs() > 1.0 || (ny - outer.min.y).abs() > 1.0 {
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(nx, ny)));
    }
}

/// Render the collapsed floating circular/pill Aura Orb.
pub fn render_orb(
    ui: &mut egui::Ui,
    state: &mut UiState,
    palette: &Palette,
    logo_tex: Option<&TextureHandle>,
) {
    let s = state.locale.strings();
    let wide = is_orb_wide(state);

    let (color, ratio, spin, caption, pct_text) = match state.view {
        View::Running => {
            let c = if state.run_kind == RunKind::Uninstall {
                palette.error
            } else {
                palette.accent
            };
            let cap = match state.run_kind {
                RunKind::Install => s.running_install,
                RunKind::Restore => s.running_restore,
                RunKind::Update => s.running_update,
                RunKind::Modify => s.running_modify,
                RunKind::Repair => s.running_repair,
                RunKind::Uninstall => s.running_uninstall,
            };
            (
                c,
                f32::from(state.progress_pct) / 100.0,
                true,
                cap,
                format!("{}%", state.progress_pct),
            )
        }
        View::Lock => (palette.warning, 0.35, false, s.lock_title, "!".to_owned()),
        View::Error => (palette.error, 1.0, false, s.error_sub, "!".to_owned()),
        View::Done if state.reboot_required => (palette.warning, 1.0, false, "", String::new()),
        View::Done | View::Backup => (palette.success, 1.0, false, "", String::new()),
        _ => (palette.accent, 0.14, false, "", String::new()),
    };

    let available = ui.available_rect_before_wrap();
    let pill_rect = available.shrink(1.0);
    let pill_h = pill_rect.height();
    let response = ui.allocate_rect(available, Sense::click_and_drag());

    if response.drag_started() && !state.embedded_preview && state.floating_mode {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    } else if response.clicked() && !state.embedded_preview {
        state.expanded = true;
    }

    let time = ui.input(|i| i.time) as f32;
    let breathe = 0.5 + 0.5 * (time * 2.1).sin();
    let painter = ui.painter();

    // Opaque glass pill shell filling the clipped circular/pill region
    painter.rect(
        pill_rect,
        pill_h * 0.5,
        palette.surface,
        Stroke::new(1.4f32, Palette::tint(color, (110.0 + breathe * 60.0) as u8)),
        egui::StrokeKind::Inside,
    );

    // Orb center sits at the left edge when widened, or centered when circular.
    let orb_center = if wide {
        pos2(pill_rect.left() + pill_h * 0.5, pill_rect.center().y)
    } else {
        pill_rect.center()
    };

    // Track ring
    painter.circle_stroke(orb_center, 22.0, Stroke::new(2.5f32, palette.border));

    // Inner spinning orbit while running
    if spin {
        let base_angle = time * 2.8;
        for seg in 0..4 {
            let start = base_angle + seg as f32 * (TAU / 4.0);
            draw_arc(
                painter,
                orb_center,
                17.0,
                start,
                0.75,
                Stroke::new(1.4f32, Palette::tint(color, 145)),
            );
        }
    }

    // Outer progress arc
    draw_arc(
        painter,
        orb_center,
        22.0,
        -PI * 0.5,
        ratio.clamp(0.0, 1.0) * TAU,
        Stroke::new(3.0f32, color),
    );

    // Center glyph or Sealed Tin Pack logo texture
    match state.view {
        View::Done if !state.reboot_required => {
            painter.text(
                orb_center,
                Align2::CENTER_CENTER,
                "✓",
                FontId::proportional(20.0),
                color,
            );
        }
        View::Lock | View::Error | View::Done => {
            painter.text(
                orb_center,
                Align2::CENTER_CENTER,
                "!",
                FontId::proportional(20.0),
                color,
            );
        }
        _ => {
            if let Some(tex) = logo_tex {
                let icon_rect = Rect::from_center_size(orb_center, vec2(26.0, 26.0));
                painter.image(
                    tex.id(),
                    icon_rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.circle_filled(orb_center, 8.0, color);
            }
        }
    }

    // Wide pill readout
    if wide {
        let tx = orb_center.x + 30.0;
        let ty = pill_rect.center().y;
        painter.text(
            pos2(tx, ty - 7.0),
            Align2::LEFT_CENTER,
            pct_text,
            FontId::proportional(13.0),
            palette.text,
        );
        let short_cap: String = caption.chars().take(10).collect();
        painter.text(
            pos2(tx, ty + 8.0),
            Align2::LEFT_CENTER,
            short_cap,
            FontId::proportional(11.5),
            palette.text_muted,
        );
    }

    ui.ctx().request_repaint_after(Duration::from_millis(50));
}

fn draw_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    sweep: f32,
    stroke: Stroke,
) {
    if sweep <= 0.01 {
        return;
    }
    let steps = ((sweep / TAU) * 48.0).ceil().max(6.0) as usize;
    let points: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start_angle + t * sweep;
            pos2(center.x + a.cos() * radius, center.y + a.sin() * radius)
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
}
