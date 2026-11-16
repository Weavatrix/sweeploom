//! Vault screen. Names and sync results only. Secrets are not drawn.

use std::time::Duration;

use eframe::egui::{self, TextEdit};

use crate::app::SweepLoomApp;
use crate::widgets::{self, page_title};

use super::vault_work::token_name;

/// Encrypted folder, tokens, and fast-forward pins.
pub fn ui_vault(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    page_title(ui, "Vault", vault_subtitle());
    widgets::caption(ui, vault_caption());
    app.vault.load_saved();
    if app.vault.poll() {
        ui.ctx().request_repaint_after(Duration::from_millis(200));
    }
    folder_row(app, ui);
    passphrase_row(app, ui);
    if !crate::edition::STORE {
        passkey_row(app, ui);
    }
    status(app, ui);
    if app.vault.unlocked {
        items_block(app, ui);
        pin_block(app, ui);
    }
}

fn vault_subtitle() -> &'static str {
    if crate::edition::STORE {
        "The folder stays encrypted. A passphrase opens it. Sync fast-forwards pinned files and stops if the copies diverge."
    } else {
        "The folder stays encrypted. A passphrase or a platform passkey opens it. Sync fast-forwards pinned files and stops if the copies diverge."
    }
}

fn vault_caption() -> &'static str {
    if crate::edition::STORE {
        "Names are listed. Secrets are not. Copy keeps a token on the clipboard for 30 seconds."
    } else {
        "Names are listed. Secrets and passkey private keys are not. Copy keeps a token on the clipboard for 30 seconds. Bind passkey lets this Mac open the same vault. The system passkey picker is not this screen."
    }
}

fn folder_row(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label("Folder");
        ui.add(
            TextEdit::singleline(&mut app.vault.folder)
                .desired_width(ui.available_width() - 96.0)
                .hint_text("Vault folder"),
        );
        if widgets::button(ui, "Choose", !app.vault.busy()).clicked() {
            choose(app);
        }
    });
}

fn passphrase_row(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    let busy = app.vault.busy();
    ui.horizontal(|ui| {
        ui.label("Passphrase");
        ui.add(
            TextEdit::singleline(&mut app.vault.passphrase)
                .password(true)
                .desired_width(220.0),
        );
        if widgets::button(ui, "Create", !busy).clicked() {
            app.vault.create();
        }
        if widgets::button(ui, "Unlock", !busy).clicked() {
            app.vault.unlock();
        }
        if widgets::button(ui, "Lock", app.vault.unlocked && !busy).clicked() {
            app.vault.lock();
        }
    });
    if busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Working…");
        });
    }
}

fn passkey_row(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    let busy = app.vault.busy();
    ui.horizontal(|ui| {
        if widgets::button(ui, "Bind passkey", app.vault.unlocked && !busy).clicked() {
            app.vault.bind_passkey();
        }
        if widgets::button(ui, "Unlock with passkey", !busy).clicked() {
            app.vault.unlock_passkey();
        }
    });
}

fn status(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    if let Some(error) = &app.vault.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    if !app.vault.note.is_empty() {
        widgets::caption(ui, app.vault.note.clone());
    }
}

fn items_block(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.label("Items");
    if app.vault.items.is_empty() {
        ui.label("No items yet.");
    }
    let rows = app.vault.items.clone();
    let busy = app.vault.busy();
    for row in rows {
        ui.horizontal(|ui| {
            ui.label(&row);
            if let Some(name) = token_name(&row)
                && widgets::button(ui, "Copy", !busy).clicked()
            {
                app.vault.copy_token(name);
            }
        });
    }
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut app.vault.token_name)
                .desired_width(140.0)
                .hint_text("Token name"),
        );
        ui.add(
            TextEdit::singleline(&mut app.vault.token_secret)
                .password(true)
                .desired_width(180.0)
                .hint_text("Secret"),
        );
        if widgets::button(ui, "Store token", !busy).clicked() {
            app.vault.store_token();
        }
    });
}

fn pin_block(app: &mut SweepLoomApp, ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.label("Pins");
    if app.vault.pins.is_empty() {
        ui.label("No pins yet.");
    }
    for row in &app.vault.pins {
        ui.label(row);
    }
    let busy = app.vault.busy();
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut app.vault.pin_name)
                .desired_width(100.0)
                .hint_text("Name"),
        );
        ui.add(
            TextEdit::singleline(&mut app.vault.pin_repo)
                .desired_width(ui.available_width())
                .hint_text("Repo path"),
        );
    });
    ui.horizontal(|ui| {
        ui.add(
            TextEdit::singleline(&mut app.vault.pin_paths)
                .desired_width(ui.available_width() - 150.0)
                .hint_text("Relative paths, or ."),
        );
        if widgets::button(ui, "Pin", !busy).clicked() {
            app.vault.pin();
        }
        if widgets::button(ui, "Sync", !busy).clicked() {
            app.vault.sync();
        }
    });
    let mut watch = app.vault.watch;
    ui.horizontal(|ui| {
        if widgets::check(ui, &mut watch).changed() {
            app.vault.set_watch(watch);
        }
        ui.label("Sync when the vault folder appears");
    });
}

fn choose(app: &mut SweepLoomApp) {
    if crate::edition::STORE {
        if let Some(path) = app.grant_folder(None).into_iter().next() {
            app.vault.folder = path.display().to_string();
        }
        return;
    }
    let request = sweeploom_macos::FolderRequest {
        message: "Choose the folder that will hold the encrypted vault.".to_owned(),
        prompt: "Use Folder".to_owned(),
        start: None,
        show_hidden: true,
        multiple: false,
    };
    match sweeploom_macos::pick_folders(&request) {
        Ok(picked) => {
            if let Some(folder) = picked.first() {
                app.vault.folder = folder.path.display().to_string();
            }
        }
        Err(error) => app.vault.error = Some(error.to_string()),
    }
}
