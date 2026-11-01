//! Sunburst painting. Geometry lives in `disk_map_geom`.

use std::f32::consts::TAU;
use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Shape, Stroke};
use sweeploom_storage::DirectoryNode;

use super::disk_map::Volume;
use super::disk_map_geom::{self as geom, Kind, Rings, Slice};
use crate::format::format_bytes;

const COLORS: [Color32; 12] = [
    Color32::from_rgb(196, 140, 48),
    Color32::from_rgb(47, 111, 176),
    Color32::from_rgb(46, 125, 92),
    Color32::from_rgb(176, 78, 58),
    Color32::from_rgb(108, 84, 162),
    Color32::from_rgb(42, 132, 148),
    Color32::from_rgb(168, 112, 48),
    Color32::from_rgb(70, 98, 150),
    Color32::from_rgb(140, 72, 96),
    Color32::from_rgb(64, 122, 78),
    Color32::from_rgb(150, 96, 52),
    Color32::from_rgb(88, 88, 96),
];

pub(super) struct Hover {
    pub caption: String,
    pub open: Option<PathBuf>,
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    response: &egui::Response,
    center: Pos2,
    radius: f32,
    node: &DirectoryNode,
    built: &Rings,
    volume: Option<Volume>,
) -> Option<Hover> {
    let mut hit = None;
    let painter = ui.painter();
    paint_ring(
        painter,
        response,
        center,
        radius * 0.34,
        radius * 0.66,
        &built.inner,
        &mut hit,
    );
    paint_ring(
        painter,
        response,
        center,
        radius * 0.70,
        radius,
        &built.outer,
        &mut hit,
    );
    painter.circle_filled(center, radius * 0.30, crate::theme::card_fill(ui));
    let color = ui.visuals().text_color();
    painter.text(
        center - egui::vec2(0.0, 8.0),
        Align2::CENTER_CENTER,
        geom::label(&node.path),
        FontId::proportional(16.0),
        color,
    );
    painter.text(
        center + egui::vec2(0.0, 12.0),
        Align2::CENTER_CENTER,
        format_bytes(node.disk_bytes()),
        FontId::proportional(13.0),
        crate::theme::muted(ui),
    );
    if built.mixed
        && radius > 150.0
        && let Some(volume) = volume
    {
        painter.text(
            center + egui::vec2(0.0, 30.0),
            Align2::CENTER_CENTER,
            format!("{} free", format_bytes(volume.available)),
            FontId::proportional(12.0),
            crate::theme::muted(ui),
        );
    }
    hit
}

fn paint_ring(
    painter: &egui::Painter,
    response: &egui::Response,
    center: Pos2,
    r0: f32,
    r1: f32,
    slices: &[Slice],
    hit: &mut Option<Hover>,
) {
    let pointer = response.hover_pos();
    for slice in slices {
        let hot = pointer.is_some_and(|pos| inside(pos, center, r0, r1, slice.start, slice.end));
        wedge(painter, center, r0, r1, slice, hot);
        if hot {
            *hit = Some(hover_of(slice, response.clicked()));
        }
    }
}

fn hover_of(slice: &Slice, clicked: bool) -> Hover {
    let open = if clicked && slice.kind == Kind::Folder {
        slice.path.clone()
    } else {
        None
    };
    Hover {
        caption: format!("{} · {}", slice.name, format_bytes(slice.bytes)),
        open,
    }
}

fn wedge(painter: &egui::Painter, center: Pos2, r0: f32, r1: f32, slice: &Slice, hot: bool) {
    let steps = ((slice.end - slice.start) / 0.08).clamp(2.0, 28.0) as usize;
    let mut points = Vec::with_capacity(steps * 2 + 2);
    for step in 0..=steps {
        let angle = slice.start + (slice.end - slice.start) * (step as f32 / steps as f32);
        points.push(polar(center, r1, angle));
    }
    for step in (0..=steps).rev() {
        let angle = slice.start + (slice.end - slice.start) * (step as f32 / steps as f32);
        points.push(polar(center, r0, angle));
    }
    let stroke = if hot {
        Stroke::new(2.0_f32, Color32::WHITE)
    } else {
        Stroke::new(1.0_f32, Color32::from_black_alpha(40))
    };
    painter.add(Shape::convex_polygon(points, fill(slice), stroke));
    if slice.kind == Kind::Folder && slice.end - slice.start > 0.5 {
        let mid = (slice.start + slice.end) * 0.5;
        painter.text(
            polar(center, (r0 + r1) * 0.5, mid),
            Align2::CENTER_CENTER,
            short(&slice.name),
            FontId::proportional(11.0),
            Color32::WHITE,
        );
    }
}

fn fill(slice: &Slice) -> Color32 {
    match slice.kind {
        Kind::Folder => COLORS[slice.tone % COLORS.len()],
        Kind::Files => COLORS[slice.tone % COLORS.len()].gamma_multiply(0.72),
        Kind::Other => Color32::from_rgb(120, 116, 108),
        Kind::Free => Color32::from_rgb(186, 190, 196),
        Kind::Unread => Color32::from_rgb(96, 104, 116),
    }
}

fn inside(pos: Pos2, center: Pos2, r0: f32, r1: f32, start: f32, end: f32) -> bool {
    let delta = pos - center;
    let radius = delta.length();
    if !(r0..=r1).contains(&radius) {
        return false;
    }
    let mut angle = delta.y.atan2(delta.x);
    if angle < start {
        angle += TAU;
    }
    let stop = if end < start { end + TAU } else { end };
    (start..=stop).contains(&angle)
}

fn polar(center: Pos2, radius: f32, angle: f32) -> Pos2 {
    Pos2::new(
        center.x + angle.cos() * radius,
        center.y + angle.sin() * radius,
    )
}

fn short(name: &str) -> String {
    let mut chars = name.chars();
    let head: String = chars.by_ref().take(14).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
