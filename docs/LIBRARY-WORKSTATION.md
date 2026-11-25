# Workstation library

[README](../README.md) · [All docs](../README.md#documentation) · [Library](LIBRARY.md)

Crate: `sweeploom-workstation`. For an application that embeds SweepLoom to tell a
person how loaded the computer is and where its disk space went, without the
desktop app, the CLI, the vault or any network code. GrantTap's Engine uses it.

```toml
[dependencies]
sweeploom-workstation = { git = "https://github.com/Weavatrix/sweeploom", rev = "<commit>" }
sweeploom-platform = { git = "https://github.com/Weavatrix/sweeploom", rev = "<commit>" }
```

## Host load

One process-table walk; no file is read.

```rust
use std::time::Duration;
use sweeploom_workstation::host_load;

let load = host_load(Duration::from_millis(200), &[], 6);
println!(
    "ram {}/{} swap {}/{} cpu {:.0}% cores {}",
    load.memory.used_bytes, load.memory.total_bytes,
    load.memory.swap_used_bytes, load.memory.swap_total_bytes,
    load.cpu_percent, load.logical_cores,
);
for volume in &load.volumes {
    println!("{} free {}", volume.mount.display(), volume.available_bytes);
}
for session in &load.sessions {
    println!("{} ×{} rss={} cpu={:.0}%", session.kind, session.processes, session.rss_bytes, session.cpu_percent);
}
```

Sessions are the heaviest first (resident memory, then CPU). `name` is what a
person would call one: the outer `.app` bundle or executable of its largest
member, or `iOS Simulator`. Pass project directories to attribute a session to
its project.

## Space summary

Measures, in this order, until the deadline:

1. coding-agent stores (`~/.claude`, `~/.codex`, Claude Desktop, Cursor, …),
   each child classified by name only;
2. iOS Simulator devices, Simulator caches, the Docker Desktop disk, Downloads
   and the Trash;
3. the storage [`catalog`](../crates/sweeploom-workstation/src/catalog.rs) the
   desktop Cleanup tabs use (package and build caches, models, archives, logs,
   toolchains);
4. build output inside the projects the caller names.

```rust
use std::time::{Duration, Instant};
use sweeploom_platform::UserLocations;
use sweeploom_workstation::{space_summary, SpaceItemKind, SpaceOptions};

let options = SpaceOptions {
    deadline: Some(Instant::now() + Duration::from_secs(120)),
    project_roots: vec!["/Users/you/dev/app".into()],
    ..SpaceOptions::default()
};
let summary = space_summary(&UserLocations::current(), &options);
for group in &summary.groups {
    println!("{} {} regenerable={}", group.title, group.bytes, group.regenerable_bytes);
    for item in &group.items {
        assert!(item.kind != SpaceItemKind::Regenerable || group.regenerable_bytes > 0);
    }
}
if !summary.complete {
    println!("stopped at the deadline after {:?}", summary.duration);
}
```

Sizes are allocated blocks. A group's `bytes` sums every measured item; `items`
lists the largest (8 by default, 1 MiB and up), and groups under that floor are
dropped. Chat history is `History`,
credentials and databases are `Protected`, always-on rules and skills are
`Context`: none of them is ever `Regenerable`. Build output that a live process
uses, or whose project has uncommitted work, is `Inspect`. Symlinks and paths
outside the home folder are not followed.

The deadline is checked between locations: one location already being walked is
finished, so a summary can overrun by the time one large store takes. The
summary measures and never deletes. On this author's Mac, with three
projects, the whole summary took about 30 seconds; most of it is the Codex
store. Callers decide when a walk of that size is welcome.

`cargo run --release -p sweeploom-workstation --example summary [project…]`
prints both for this computer.
