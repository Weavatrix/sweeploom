//! Print host load and a space summary for this computer, bounded to two minutes.
//!
//! `cargo run --release -p sweeploom-workstation --example summary [project...]`

use std::path::PathBuf;
use std::time::{Duration, Instant};

use sweeploom_platform::UserLocations;
use sweeploom_workstation::{SpaceOptions, host_load, space_summary};

fn main() {
    let projects: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let load = host_load(Duration::from_millis(200), &projects, 6);
    let gib = |bytes: u64| bytes as f64 / 1_073_741_824.0;
    println!(
        "memory {:.1}/{:.1} GiB, swap {:.1}/{:.1} GiB, cpu {:.0}% of {} cores",
        gib(load.memory.used_bytes),
        gib(load.memory.total_bytes),
        gib(load.memory.swap_used_bytes),
        gib(load.memory.swap_total_bytes),
        load.cpu_percent,
        load.logical_cores
    );
    for volume in &load.volumes {
        let free = gib(volume.available_bytes);
        println!(
            "volume {} free {free:.1} of {:.1} GiB",
            volume.mount.display(),
            gib(volume.total_bytes)
        );
    }
    for session in &load.sessions {
        println!(
            "  {} {} ×{} {:.1} GiB {:.0}%",
            session.kind,
            session.name.as_deref().unwrap_or("-"),
            session.processes,
            gib(session.rss_bytes),
            session.cpu_percent
        );
    }
    let options = SpaceOptions {
        deadline: Some(Instant::now() + Duration::from_secs(120)),
        project_roots: projects,
        ..SpaceOptions::default()
    };
    let summary = space_summary(&UserLocations::current(), &options);
    println!(
        "space in {:?}, complete {}",
        summary.duration, summary.complete
    );
    for group in &summary.groups {
        println!(
            "{} {:.1} GiB (regenerable {:.1})",
            group.title,
            gib(group.bytes),
            gib(group.regenerable_bytes)
        );
        for item in &group.items {
            println!(
                "    {:>6.1} {} [{}]",
                gib(item.bytes),
                item.title,
                item.kind.id()
            );
        }
    }
}
