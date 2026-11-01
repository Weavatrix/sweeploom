//! Operating-system file icons. A missing icon falls back to the drawn glyph.

use std::path::Path;

use eframe::egui;

/// Draw the system icon for `path`. False when the system has none.
pub fn show(ui: &mut egui::Ui, path: &Path, size: f32) -> bool {
    // A bare executable or an iOS bundle has no Mac icon. NSWorkspace then
    // returns a generic or prohibited mark, which would hide the real fallback.
    if path.extension().is_none_or(|ext| ext != "app") {
        return false;
    }
    let id = format!("file:{}", path.display());
    if let Some(handle) = crate::brand::cached_texture(ui.ctx(), &id) {
        crate::brand::paint_handle(ui, &handle, size);
        return true;
    }
    // NSWorkspace icon export stalls the UI thread. A moving list keeps the
    // glyph. Cached textures still paint above, so a loaded icon does not flip.
    if scrolling(ui) {
        return false;
    }
    let miss = egui::Id::new(("sweeploom-file-icon-miss", path));
    if ui.ctx().data(|data| data.get_temp::<bool>(miss)) == Some(true) {
        return false;
    }
    // AppKit icon export stays on the UI thread. One new icon per idle frame:
    // two at once, or a fetch during a flick, is the scroll hitch.
    let budget = egui::Id::new("sweeploom-icon-budget");
    let time = ui.input(|input| input.time);
    let used = ui
        .ctx()
        .data(|data| data.get_temp::<(f64, u32)>(budget))
        .filter(|slot| slot.0 == time)
        .map(|slot| slot.1)
        .unwrap_or(0);
    if used >= 1 {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
        return false;
    }
    ui.ctx()
        .data_mut(|data| data.insert_temp(budget, (time, used + 1)));
    let Some(bytes) = sweeploom_macos::app_icon_png(path).filter(|bytes| bytes.len() > 8) else {
        ui.ctx().data_mut(|data| data.insert_temp(miss, true));
        return false;
    };
    crate::brand::paint_png(ui, &id, &bytes, size);
    true
}

/// Remember that a table's content is still moving. Wheel packets often skip
/// frames, and kinetic scroll keeps going after the delta is zero.
pub fn note_motion(ui: &egui::Ui, offset: egui::Vec2, velocity: egui::Vec2) {
    let now = ui.input(|input| input.time);
    let previous = ui
        .ctx()
        .data(|data| data.get_temp::<egui::Vec2>(offset_id()));
    let moved = previous.is_some_and(|previous| (previous - offset).length_sq() > 0.25_f32);
    ui.ctx()
        .data_mut(|data| data.insert_temp(offset_id(), offset));
    if moved || velocity.length_sq() > 1.0_f32 {
        hold(ui, now);
    }
}

fn scrolling(ui: &egui::Ui) -> bool {
    let (now, since) = ui.input(|input| (input.time, input.time_since_last_scroll()));
    if since < 0.35_f32 {
        hold(ui, now);
        return true;
    }
    ui.ctx()
        .data(|data| data.get_temp::<f64>(until_id()))
        .is_some_and(|until| now < until)
}

fn hold(ui: &egui::Ui, now: f64) {
    ui.ctx()
        .data_mut(|data| data.insert_temp(until_id(), now + 0.35));
}

fn until_id() -> egui::Id {
    egui::Id::new("sweeploom-scroll-until")
}

fn offset_id() -> egui::Id {
    egui::Id::new("sweeploom-scroll-offset")
}
