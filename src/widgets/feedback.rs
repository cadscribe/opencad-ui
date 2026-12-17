//! Feedback: notices (inline, in a tone), toasts (transient, stacked in a
//! corner, fading), empty states, progress bars and spinners.

use egui::{
    Align2, Area, Frame, Id, Margin, Order, Rect, Response, Role, Sense, Shape, Stroke, Ui, Vec2,
    pos2, vec2,
};

use crate::icon::{self, Icon};
use crate::state;
use crate::text::{self, Type};
use crate::theme::{self, colors};
use crate::tokens::{Elevation, Tone, motion, radius, space};

crate::messages! {
    enum Msg {
        Dismiss: "Dismiss", "Schließen";
        Loading: "Loading", "Wird geladen";
    }
}

/// The icon of a tone.
pub fn tone_icon(tone: Tone) -> Icon {
    match tone {
        Tone::Neutral | Tone::Info => Icon::Info,
        Tone::Success => Icon::Success,
        Tone::Warning => Icon::Warning,
        Tone::Danger => Icon::Error,
    }
}

/// A notice across the available width: the tone's icon and text on its
/// tint; an optional bold lead ("Found:").
pub fn notice(ui: &mut Ui, tone: Tone, lead: &str, text_: &str) -> Response {
    let c = colors(ui);
    let t = c.tone(tone);
    let r = Frame::new()
        .fill(t.tint)
        .corner_radius(radius::MENU)
        .inner_margin(Margin::symmetric(space::XL as i8, space::LG as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = space::LG;
                let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icon::paint(ui.painter(), ir, tone_icon(tone), t.solid);
                let mut job = egui::text::LayoutJob::default();
                if !lead.is_empty() {
                    job.append(lead, 0.0, Type::BodyStrong.format(t.text));
                    job.append(" ", 0.0, Type::Body.format(t.text));
                }
                job.append(text_, 0.0, Type::Body.format(t.text));
                job.wrap.max_width = ui.available_width();
                let g = ui.painter().layout_job(job);
                let (gr, _) = ui.allocate_exact_size(g.size(), Sense::hover());
                ui.painter().galley(gr.min, g, t.text);
            });
        });
    state::a11y(&r.response, Role::Alert, text_);
    r.response
}

/// A transient message.
#[derive(Debug, Clone)]
pub struct Toast {
    pub tone: Tone,
    pub text: String,
    /// Seconds on screen (`None`: until dismissed).
    pub duration: Option<f64>,
    shown_at: Option<f64>,
    id: u64,
}

/// The toast stack of a window (bottom right).
#[derive(Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next: u64,
}

impl Toasts {
    pub fn push(&mut self, tone: Tone, text: impl Into<String>, duration: Option<f64>) {
        self.next += 1;
        self.items.push(Toast {
            tone,
            text: text.into(),
            duration,
            shown_at: None,
            id: self.next,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Shows the toasts; call once per frame.
    pub fn show(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let dark = ctx.global_style().visuals.dark_mode;
        let mut y = -space::X3L;
        let mut gone = Vec::new();
        for t in self.items.iter_mut().rev() {
            let shown = *t.shown_at.get_or_insert(now);
            let age = now - shown;
            let fade_in = ((age as f32) / motion::SLOW).clamp(0.0, 1.0);
            let fade_out = t
                .duration
                .map_or(1.0, |d| (((d - age) as f32) / motion::SLOW).clamp(0.0, 1.0));
            if t.duration.is_some_and(|d| age > d) {
                gone.push(t.id);
                continue;
            }
            ctx.request_repaint();
            let alpha = fade_in.min(fade_out);
            let id = Id::unique(("opencad_ui_toast", t.id));
            let resp = Area::new(id)
                .order(Order::Tooltip)
                .anchor(
                    Align2::RIGHT_BOTTOM,
                    vec2(-space::X3L, y + 8.0 * (1.0 - fade_in)),
                )
                .show(ctx, |ui| {
                    ui.set_style(theme::style(dark));
                    ui.multiply_opacity(alpha);
                    toast_body(ui, t.tone, &t.text)
                });
            if resp.inner {
                gone.push(t.id);
            }
            y -= resp.response.rect.height() + space::MD;
        }
        self.items.retain(|t| !gone.contains(&t.id));
    }
}

/// One toast's surface (also drawn inline by the gallery). `true` when
/// its close button was clicked.
pub fn toast_body(ui: &mut Ui, tone: Tone, text_: &str) -> bool {
    let c = colors(ui);
    let t = c.tone(tone);
    let mut close = false;
    Frame::new()
        .fill(c.surface_raised)
        .stroke(Stroke::new(1.0, c.ring))
        .corner_radius(radius::CARD)
        .inner_margin(Margin::symmetric(space::XL as i8, space::LG as i8))
        .shadow(Elevation::Popover.shadow(c.dark))
        .show(ui, |ui| {
            ui.set_max_width(340.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::LG;
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                icon::paint(ui.painter(), ir, tone_icon(tone), t.solid);
                ui.add(egui::Label::new(text::rich(text_, Type::Body, c.text)).wrap());
                let x = ui.add(
                    super::button::IconButton::new(Icon::Close, crate::i18n::tr(Msg::Dismiss))
                        .size(Vec2::splat(20.0))
                        .icon_size(12.0),
                );
                close = x.clicked();
            });
        });
    close
}

/// An empty state: an icon in a tinted circle, a title, an explanation and
/// an optional action button (returned when clicked).
pub fn empty_state(
    ui: &mut Ui,
    icon_: Icon,
    title: &str,
    text_: &str,
    action: Option<&str>,
) -> Option<Response> {
    let c = colors(ui);
    let mut out = None;
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = space::MD;
        ui.add_space(space::X4L);
        let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 28.0, c.accent_tint);
        icon::paint(
            ui.painter(),
            Rect::from_center_size(r.center(), Vec2::splat(26.0)),
            icon_,
            c.accent,
        );
        ui.add_space(space::XS);
        ui.label(text::rich(title, Type::Title, c.text));
        ui.add(egui::Label::new(text::rich(text_, Type::Body, c.text_secondary)).wrap());
        if let Some(a) = action {
            ui.add_space(space::XS);
            out = Some(ui.add(super::button::Button::primary(a)));
        }
        ui.add_space(space::X4L);
    });
    out
}

/// A progress bar `width` wide: `Some(0..1)` determinate, `None`
/// indeterminate (a sliding segment).
pub fn progress(ui: &mut Ui, value: Option<f32>, width: f32, tone: Tone) -> Response {
    let c = colors(ui);
    let (rect, resp) =
        ui.allocate_exact_size(vec2(width.min(ui.available_width()), 6.0), Sense::hover());
    resp.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(Role::ProgressIndicator, true, crate::i18n::tr(Msg::Loading));
        info.value = value.map(|v| f64::from(v * 100.0));
        info
    });
    let p = ui.painter();
    p.rect_filled(rect, radius::PILL, c.track_strong);
    let fill = match tone {
        Tone::Neutral | Tone::Info => c.accent_fill,
        other => c.tone(other).solid,
    };
    match value {
        Some(v) => {
            let v = ui
                .ctx()
                .animate_value_with_time(resp.id, v.clamp(0.0, 1.0), motion::SLOW);
            if v > 0.0 {
                let r = Rect::from_min_max(
                    rect.min,
                    pos2(rect.left() + rect.width() * v.max(0.02), rect.bottom()),
                );
                p.rect_filled(r, radius::PILL, fill);
            }
        }
        None => {
            ui.ctx().request_repaint();
            let t = (ui.input(|i| i.time) as f32 / (motion::SPIN * 1.4)).fract();
            let seg = rect.width() * 0.3;
            let x0 = rect.left() - seg + (rect.width() + seg) * motion::ease_in_out(t);
            let r = Rect::from_min_max(
                pos2(x0.max(rect.left()), rect.top()),
                pos2((x0 + seg).min(rect.right()), rect.bottom()),
            );
            if r.width() > 0.0 {
                p.rect_filled(r, radius::PILL, fill);
            }
        }
    }
    resp
}

/// Colours along a [`gradient_progress`] bar, from its left end to its
/// right, evenly spaced: blue, purple, pink, orange (the system colours of
/// the theme). The gradient always spans the whole bar.
fn gradient_stops(dark: bool) -> [egui::Color32; 4] {
    use egui::Color32;
    if dark {
        [
            Color32::from_rgb(0x0A, 0x84, 0xFF),
            Color32::from_rgb(0xBF, 0x5A, 0xF2),
            Color32::from_rgb(0xFF, 0x37, 0x5F),
            Color32::from_rgb(0xFF, 0x9F, 0x0A),
        ]
    } else {
        [
            Color32::from_rgb(0x00, 0x7A, 0xFF),
            Color32::from_rgb(0xAF, 0x52, 0xDE),
            Color32::from_rgb(0xFF, 0x2D, 0x55),
            Color32::from_rgb(0xFF, 0x95, 0x00),
        ]
    }
}
/// Share of the bar an indeterminate segment covers.
const GRADIENT_SEGMENT: f32 = 0.33;
/// How fast the indeterminate segment sweeps (radians per second).
const GRADIENT_SWEEP: f64 = 2.2;
/// Width of the sheen that travels along the fill, and seconds per pass.
const SHEEN_WIDTH: f32 = 90.0;
const SHEEN_PASS: f64 = 1.6;
/// Brightness the sheen adds at its middle.
const SHEEN_PEAK: f32 = 0.45;
/// Height of the bar under [`progress_status`].
const STATUS_BAR_HEIGHT: f32 = 8.0;

/// A progress bar for a long run the window waits on (indexing, scanning
/// a disk), `size` large (at most as wide as the space there is): a
/// capsule filled with a gradient that spans the whole bar, so the fill
/// uncovers it as it grows, with a sheen travelling along the fill while
/// it works. `Some(0..1)` is determinate; `None` sweeps a third of the bar
/// to and fro while the total is unknown.
pub fn gradient_progress(ui: &mut Ui, value: Option<f32>, size: Vec2) -> Response {
    let c = colors(ui);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(size.x.min(ui.available_width()), size.y),
        Sense::hover(),
    );
    resp.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(Role::ProgressIndicator, true, crate::i18n::tr(Msg::Loading));
        info.value = value.map(|v| f64::from(v.clamp(0.0, 1.0) * 100.0));
        info
    });
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    // Both kinds move all the time: the sheen, or the sweeping segment.
    ui.ctx().request_repaint();
    let time = ui.input(|i| i.time);
    let stops = gradient_stops(ui.visuals().dark_mode);
    let p = ui.painter();
    p.rect_filled(rect, radius::PILL, c.track_strong);
    let fill = match value {
        Some(v) => {
            let v = ui
                .ctx()
                .animate_value_with_time(resp.id, v.clamp(0.0, 1.0), 0.3);
            // Never narrower than it is high, so a start still shows.
            let least = rect.height() / rect.width().max(1.0);
            let sheen = ((time % SHEEN_PASS) / SHEEN_PASS) as f32;
            let sheen = -SHEEN_WIDTH + (rect.width() + SHEEN_WIDTH) * sheen;
            (v > 0.0).then(|| gradient_pill(rect, 0.0, v.max(least), &stops, Some(sheen)))
        }
        None => {
            let phase = (((time * GRADIENT_SWEEP).sin() + 1.0) / 2.0) as f32;
            let start = (1.0 - GRADIENT_SEGMENT) * phase;
            Some(gradient_pill(
                rect,
                start,
                start + GRADIENT_SEGMENT,
                &stops,
                None,
            ))
        }
    };
    if let Some(fill) = fill {
        p.add(fill);
    }
    p.rect_stroke(
        rect,
        radius::PILL,
        Stroke::new(1.0, egui::Color32::from_white_alpha(20)),
        egui::StrokeKind::Inside,
    );
    resp
}

/// A [`gradient_progress`] bar as wide as the space there is, with what
/// it counts under it: the share in bold, then `detail` ("23 % · 7.295 of
/// 20.297 documents"), digits all as wide as each other so the line does
/// not jitter as they change; `title`, if any, above it. Without a
/// `value` the bar sweeps and only `detail` is shown under it.
pub fn progress_status(ui: &mut Ui, title: Option<&str>, value: Option<f32>, detail: &str) {
    let c = colors(ui);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = space::XS;
        if let Some(title) = title {
            text::label(ui, title, Type::CaptionStrong, c.text_secondary);
        }
        gradient_progress(ui, value, vec2(ui.available_width(), STATUS_BAR_HEIGHT));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if let Some(v) = value {
                let share = crate::i18n::lang().percent(v);
                text::tabular(ui, &share, Type::CaptionStrong, c.text, None);
                if !detail.is_empty() {
                    text::label(ui, " · ", Type::Caption, c.text_tertiary);
                }
            }
            if !detail.is_empty() {
                text::tabular(ui, detail, Type::Caption, c.text_secondary, None);
            }
        });
    });
}

/// The fill between `from` and `to` (shares of `rect`'s width) as a
/// capsule, coloured by the gradient that spans all of `rect`, brightened
/// by a sheen centred `sheen` points right of `rect`'s left edge, if any:
/// thin vertical strips, each edge coloured by where it sits along the bar.
fn gradient_pill(
    rect: Rect,
    from: f32,
    to: f32,
    stops: &[egui::Color32; 4],
    sheen: Option<f32>,
) -> egui::Mesh {
    let left = rect.left() + rect.width() * from;
    let right = rect.left() + rect.width() * to;
    let r = (rect.height() / 2.0).min((right - left) / 2.0);
    let middle = rect.center().y;
    // Fine steps over the round ends, 2 pt ones over the straight part.
    const ENDS: usize = 10;
    let straight = right - left - 2.0 * r;
    let between = (straight / 2.0).ceil().max(1.0) as usize;
    let xs = (0..=ENDS)
        .map(|i| left + r * i as f32 / ENDS as f32)
        .chain((1..between).map(|i| left + r + straight * i as f32 / between as f32))
        .chain((0..=ENDS).map(|i| right - r + r * i as f32 / ENDS as f32));

    let mut mesh = egui::Mesh::default();
    for x in xs {
        let dx = (left + r - x).max(x - (right - r)).max(0.0);
        let reach = (r * r - dx * dx).max(0.0).sqrt();
        let mut colour = gradient_at(stops, (x - rect.left()) / rect.width().max(1.0));
        if let Some(centre) = sheen {
            let off = ((x - rect.left() - centre) / (SHEEN_WIDTH / 2.0)).abs();
            let lift = (1.0 - off).max(0.0) * SHEEN_PEAK;
            colour = lighter(colour, lift);
        }
        let at = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, middle - reach), colour);
        mesh.colored_vertex(pos2(x, middle + reach), colour);
        if at >= 2 {
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at, at + 1);
        }
    }
    mesh
}

/// `colour` with white added at `amount` (0..1), as light adds up.
fn lighter(colour: egui::Color32, amount: f32) -> egui::Color32 {
    let add = (amount * 255.0) as u8;
    egui::Color32::from_rgb(
        colour.r().saturating_add(add),
        colour.g().saturating_add(add),
        colour.b().saturating_add(add),
    )
}

/// The gradient's colour at `share` (0 left, 1 right) of the bar.
fn gradient_at(stops: &[egui::Color32; 4], share: f32) -> egui::Color32 {
    let at = share.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let i = (at.floor() as usize).min(stops.len() - 2);
    stops[i].lerp_to_gamma(stops[i + 1], at - i as f32)
}

/// A spinner (an arc turning once per [`motion::SPIN`]).
pub fn spinner(ui: &mut Ui, size: f32) -> Response {
    let c = colors(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    state::a11y(
        &resp,
        Role::ProgressIndicator,
        crate::i18n::tr(Msg::Loading),
    );
    ui.ctx().request_repaint();
    let time = ui.input(|i| i.time) as f32;
    let start = time / motion::SPIN * std::f32::consts::TAU;
    let r = size / 2.0 - 1.5;
    let width = (size / 9.0).clamp(1.5, 3.0);
    let p = ui.painter();
    p.circle_stroke(rect.center(), r, Stroke::new(width, c.track_strong));
    let n = 24;
    let pts: Vec<_> = (0..=n)
        .map(|i| {
            let a = start + i as f32 / n as f32 * std::f32::consts::TAU * 0.28;
            rect.center() + vec2(a.cos(), a.sin()) * r
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(width, c.accent_fill)));
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gradient_runs_from_blue_to_pink() {
        let stops = gradient_stops(true);
        assert_eq!(gradient_at(&stops, 0.0), stops[0]);
        assert_eq!(gradient_at(&stops, 1.0 / 3.0), stops[1]);
        assert_eq!(gradient_at(&stops, 1.0), stops[3]);
    }

    #[test]
    fn the_fill_stays_inside_the_bar() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 14.0));
        let stops = gradient_stops(false);
        for (from, to) in [(0.0, 0.04), (0.0, 0.5), (0.2, 0.5), (0.0, 1.0)] {
            let mesh = gradient_pill(rect, from, to, &stops, Some(60.0));
            assert!(!mesh.vertices.is_empty());
            for v in &mesh.vertices {
                assert!(rect.expand(0.01).contains(v.pos), "{:?} outside", v.pos);
            }
        }
    }

    #[test]
    fn the_sheen_brightens_only_where_it_passes() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 14.0));
        let stops = gradient_stops(true);
        let plain = gradient_pill(rect, 0.0, 1.0, &stops, None);
        let shone = gradient_pill(rect, 0.0, 1.0, &stops, Some(200.0));
        let brightness = |c: egui::Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
        for (a, b) in plain.vertices.iter().zip(&shone.vertices) {
            if (a.pos.x - 200.0).abs() < 30.0 {
                assert!(brightness(b.color) > brightness(a.color));
            } else if (a.pos.x - 200.0).abs() > SHEEN_WIDTH / 2.0 {
                assert_eq!(a.color, b.color);
            }
        }
    }
}
