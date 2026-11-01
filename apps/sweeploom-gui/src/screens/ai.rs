//! Inspect-first AI stores. Cache/log rows can be cleaned one at a time.

use std::time::SystemTime;

use eframe::egui::{self, RichText};
use egui_extras::Column;
use sweeploom_ai::ContextAdvice;
use sweeploom_core::DeletionStrategy;

use crate::app::SweepLoomApp;
use crate::format::{format_bytes, short_path};
use crate::sort::{Col, header_cell};
use crate::theme;
use crate::widgets::{self, page_title, table_scroll_height};

use super::ai_rows::{self, Line};

#[path = "ai_bar.rs"]
mod bar;

pub fn ui_ai(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    page_title(
        ui,
        "AI",
        "Select rows to inspect in Finder. Clean regenerable caches/logs or explicitly move history and generated media to Trash. Credentials, databases and managed worktrees remain protected.",
    );
    bar::toolbar(app, ui);
    if app.ai_offers.is_none() && !app.ai_listing {
        app.run_ai_listing();
    }
    if app.ai_listing {
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new("Sizing AI stores…").strong());
            });
            widgets::caption(
                ui,
                "Large session stores (Codex, Claude, Cursor) can take a minute to measure. Rows appear when sizing finishes.",
            );
        });
        ui.add_space(theme::MD);
    }
    if app.ai_offers.as_ref().is_some_and(Vec::is_empty) {
        ui.label(if crate::edition::STORE {
            "No AI session stores in the folders you granted."
        } else {
            "No local AI session stores were found under the home directory."
        });
        return;
    }
    draw_table(app, ui);
}

fn draw_table(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    let mut sort = app.ai_sort;
    let group = app.ai_group;
    let collapsed = app.collapsed_ai_groups.clone();
    let mut toggle = None;
    let mut action = None;
    {
        let Some(offers) = app.ai_offers.as_mut() else {
            return;
        };
        let lines = ai_rows::table_lines(offers, sort, group);
        let visible = ai_rows::visible_lines(&lines, &collapsed);
        let row_count = visible.len();
        let height = table_scroll_height(ui);
        crate::widgets::table(ui, "ai-grid")
            .striped(true)
            .resizable(true)
            .sense(egui::Sense::click())
            .min_scrolled_height(height)
            .max_scroll_height(height)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::exact(34.0).clip(true).resizable(false))
            .column(Column::remainder().at_least(140.0).clip(true))
            .column(Column::exact(80.0).clip(true))
            .column(Column::exact(72.0).clip(true))
            .column(Column::exact(100.0).clip(true))
            .column(Column::exact(56.0).clip(true))
            .column(Column::exact(96.0).clip(true))
            .header(30.0, |mut header| {
                header.col(|ui| {
                    let mut all = offers
                        .iter()
                        .flat_map(|offer| &offer.entries)
                        .all(|entry| entry.selected);
                    if widgets::check(ui, &mut all).changed() {
                        for entry in offers.iter_mut().flat_map(|offer| &mut offer.entries) {
                            entry.selected = all;
                        }
                    }
                });
                header.col(|ui| header_cell(ui, &mut sort, Col::Name, "Name"));
                header.col(|ui| header_cell(ui, &mut sort, Col::Status, "Kind"));
                header.col(|ui| header_cell(ui, &mut sort, Col::Size, "Size"));
                header.col(|ui| {
                    ui.strong("Change");
                });
                header.col(|ui| header_cell(ui, &mut sort, Col::Procs, "Files"));
                header.col(|ui| header_cell(ui, &mut sort, Col::Safety, "Policy"));
            })
            .body(|body| {
                body.rows(widgets::TABLE_ROW, row_count, |mut row| {
                    match visible.get(row.index()) {
                        Some(line @ Line::Group { key, .. }) => {
                            let open = !collapsed.contains(key);
                            bar::group_row(&mut row, &lines, line, key, offers, open, &mut toggle);
                        }
                        Some(Line::Item(offer, entry)) => {
                            fill_item(
                                offers,
                                &mut row,
                                *offer,
                                *entry,
                                &mut action,
                                &app.scan_history,
                            );
                        }
                        None => {}
                    }
                });
            });
    }
    app.ai_sort = sort;
    if let Some(action) = action {
        app.path_action(action);
    }
    if let Some(key) = toggle
        && !app.collapsed_ai_groups.remove(&key)
    {
        app.collapsed_ai_groups.insert(key);
    }
}

fn fill_group(
    row: &mut egui_extras::TableRow<'_, '_>,
    line: &Line,
    expanded: bool,
    toggle: &mut Option<String>,
    selected: &mut bool,
) {
    let Line::Group {
        key,
        title,
        bytes,
        files,
        count,
    } = line
    else {
        return;
    };
    row.set_selected(*selected);
    row.col(|ui| {
        widgets::check(ui, selected);
    });
    row.col(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if crate::widgets::disclose(ui, expanded, theme::muted(ui)) {
            *toggle = Some(key.to_owned());
        }
        crate::brand::show_tool(ui, title, 16.0);
        let label = ui.add(
            egui::Label::new(RichText::new(title.as_str()).strong()).sense(egui::Sense::click()),
        );
        ui.label(
            RichText::new(format!("{count} items"))
                .size(12.0)
                .color(theme::muted(ui)),
        );
        if label.clicked() {
            *toggle = Some(key.to_owned());
        }
    });
    row.col(|_ui| {});
    row.col(|ui| {
        ui.label(RichText::new(format_bytes(*bytes)).strong());
    });
    row.col(|_ui| {});
    row.col(|ui| {
        ui.label(files.to_string());
    });
    row.col(|_ui| {});
}

fn fill_item(
    offers: &mut [sweeploom_ai::AiOffer],
    row: &mut egui_extras::TableRow<'_, '_>,
    offer: usize,
    entry: usize,
    action: &mut Option<crate::disk_actions::PathAction>,
    history: &crate::scan_history::ScanHistory,
) {
    let Some(item) = offers.get(offer).and_then(|item| item.entries.get(entry)) else {
        return;
    };
    let name = item.relative.clone();
    let class = item.class.label();
    let size = format_bytes(
        item.candidate
            .allocated_bytes
            .unwrap_or(item.candidate.logical_bytes),
    );
    let candidate_path = item.candidate.path.clone();
    let files = item.candidate.file_count;
    let path = short_path(&item.candidate.path);
    let policy = if item.candidate.deletion == DeletionStrategy::InspectOnly {
        if item.candidate.safety.is_blocked() {
            "blocked"
        } else {
            "manual Trash"
        }
    } else {
        "cleanable"
    };
    let hover = item.class.is_prompt_context().then(|| {
        let tokens = sweeploom_ai::estimated_prompt_tokens_with_files(
            item.class,
            &item.relative,
            item.candidate.logical_bytes,
            item.candidate.file_count,
        );
        let idle = item
            .candidate
            .activity
            .latest_any_modified
            .and_then(|stamp| SystemTime::now().duration_since(stamp).ok());
        match sweeploom_ai::advise_context(&item.relative, item.class, idle) {
            ContextAdvice::SuggestPark => format!(
                "~{tokens} always-on tokens. Stale skill/plugin index (30+ days idle). Review before parking — SweepLoom will not disable it."
            ),
            ContextAdvice::Keep | ContextAdvice::LeaveAlone => format!(
                "~{tokens} always-on tokens (capped; archive/history not counted). Keep."
            ),
        }
    });
    let mut selected = item.selected;
    row.set_selected(selected);
    row.col(|ui| {
        widgets::check(ui, &mut selected);
    });
    row.col(|ui| {
        ui.add(
            egui::Label::new(RichText::new(name))
                .truncate()
                .selectable(false)
                .sense(egui::Sense::click()),
        )
        .on_hover_text(path)
        .clicked()
        .then(|| selected = !selected);
    });
    row.col(|ui| {
        let kind = ui.label(class);
        if let Some(hover) = hover.as_deref() {
            kind.on_hover_text(hover);
        }
    });
    row.col(|ui| {
        ui.label(size);
    });
    row.col(|ui| {
        crate::scan_history::trend(
            ui,
            history,
            crate::scan_history::Source::Ai,
            &candidate_path,
        );
    });
    row.col(|ui| {
        ui.label(files.to_string());
    });
    row.col(|ui| {
        policy_pill(ui, policy);
    });
    crate::disk_actions::menu(&row.response(), &candidate_path, action, true);
    if let Some(item) = offers
        .get_mut(offer)
        .and_then(|offer| offer.entries.get_mut(entry))
    {
        item.selected = selected;
    }
}

fn policy_pill(ui: &mut egui::Ui, policy: &str) {
    let tone = match policy {
        "cleanable" => theme::Tone::Ok,
        "manual Trash" => theme::Tone::Caution,
        _ => theme::Tone::Muted,
    };
    widgets::pill(ui, policy, tone);
}
