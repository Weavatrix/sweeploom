//! Pin a repo, fast-forward it, and sync again when the vault disk returns.

use std::time::Duration;

use sweeploom_vault::{SyncReport, format_report, store_pin, sync_pins, vault_file};

use super::open_session;

pub(super) fn pin(args: &[String]) -> sweeploom_vault::Result<()> {
    let name = args.first().ok_or_else(|| {
        sweeploom_vault::Error::Bad("usage: vault pin <name> <repo> <path>...".to_owned())
    })?;
    let repo = args
        .get(1)
        .ok_or_else(|| sweeploom_vault::Error::Bad("repo path required".to_owned()))?;
    let paths: Vec<String> = args.iter().skip(2).cloned().collect();
    if paths.is_empty() {
        return Err(sweeploom_vault::Error::Bad(
            "pin needs a relative path, or .".to_owned(),
        ));
    }
    store_pin(name, std::path::Path::new(repo), &paths)?;
    println!("pin stored");
    Ok(())
}

pub(super) fn sync(name: Option<&String>) -> sweeploom_vault::Result<()> {
    let (folder, dek) = open_session()?;
    let batch = sync_pins(&folder, &dek, name.map(String::as_str))?;
    for report in &batch.reports {
        show(report);
    }
    if batch.diverged {
        return Err(sweeploom_vault::Error::Bad(
            "sync diverged; nothing was overwritten".to_owned(),
        ));
    }
    Ok(())
}

pub(super) fn watch() -> sweeploom_vault::Result<()> {
    let (folder, dek) = open_session()?;
    println!("watching {}", folder.display());
    let mut attached = false;
    loop {
        let ready = vault_file(&folder).is_file();
        if ready && !attached {
            println!("vault disk attached");
            let batch = sync_pins(&folder, &dek, None)?;
            for report in &batch.reports {
                show(report);
            }
        } else if !ready && attached {
            println!("vault disk detached");
        }
        attached = ready;
        std::thread::sleep(Duration::from_secs(2));
    }
}

fn show(report: &SyncReport) {
    println!("{}", format_report(report));
}
