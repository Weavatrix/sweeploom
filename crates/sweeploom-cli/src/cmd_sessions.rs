//! `sweeploom sessions` — live grouping plus optional RAM/CPU/quiet plan.

use std::time::Duration;

use sweeploom_core::{ProjectId, SessionId};
use sweeploom_network::enrich_network;
use sweeploom_platform::UserLocations;
use sweeploom_process::ProcessSampler;
use sweeploom_session::{
    AttributionRoots, plan_free_ram, plan_quiet_workstation, plan_reduce_cpu,
    sessions_from_snapshot,
};

use crate::bytes::format_bytes;

pub fn run(args: impl Iterator<Item = String>) {
    let (free_ram, reduce_cpu, quiet) = match parse(args) {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    let mut sampler = ProcessSampler::new();
    let mut snapshot = sampler.refresh(Duration::from_millis(200));
    snapshot.resolve_parents();
    let capability = enrich_network(&mut snapshot.processes);
    let locations = UserLocations::current();
    let current_project = std::env::current_dir().ok().map(ProjectId);
    let roots = AttributionRoots {
        projects: vec![locations.home.clone()],
        current_project: current_project.clone(),
    };
    let sessions = sessions_from_snapshot(&mut snapshot, &roots);
    println!(
        "processes={} sessions={} rss_total={} net_conn={} net_bytes={}",
        snapshot.processes.len(),
        sessions.len(),
        format_bytes(snapshot.total_rss_bytes),
        capability.connections,
        capability.byte_rates
    );
    let planned = planned_ids(
        &sessions,
        current_project.as_ref(),
        free_ram,
        reduce_cpu,
        quiet,
    );
    for session in sessions.iter().take(20) {
        let project = session
            .project
            .as_ref()
            .map(|item| item.0.display().to_string())
            .unwrap_or_else(|| "-".to_owned());
        let mark = if planned.contains(&session.id) {
            "[x]"
        } else {
            "[ ]"
        };
        println!(
            "{mark} {:<18} proc={:<3} rss={:<10} cpu={:>5.1}%  disk={}/{}  rec={:<16}  {}",
            session.label(),
            session.processes.len(),
            format_bytes(session.rss_bytes),
            session.cpu_percent,
            format_bytes(session.disk.read_bytes),
            format_bytes(session.disk.write_bytes),
            session.recommendation.recommendation.label(),
            project
        );
    }
    if quiet || free_ram.is_some() || reduce_cpu.is_some() {
        println!(
            "plan={} session(s); dry-run only — terminate is not offered on the CLI",
            planned.len()
        );
    }
}

fn planned_ids(
    sessions: &[sweeploom_core::LiveSession],
    current_project: Option<&ProjectId>,
    free_ram: Option<f64>,
    reduce_cpu: Option<f32>,
    quiet: bool,
) -> Vec<SessionId> {
    if quiet {
        return plan_quiet_workstation(sessions, current_project);
    }
    let mut ids = Vec::new();
    if let Some(gb) = free_ram {
        ids.extend(plan_free_ram(sessions, (gb * 1_000_000_000.0) as u64));
    }
    if let Some(cpu) = reduce_cpu {
        for id in plan_reduce_cpu(sessions, cpu) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

pub(crate) fn parse(
    args: impl Iterator<Item = String>,
) -> Result<(Option<f64>, Option<f32>, bool), String> {
    let items: Vec<String> = args.collect();
    let mut free_ram = None;
    let mut reduce_cpu = None;
    let mut quiet = false;
    let mut index = 0;
    while index < items.len() {
        match items[index].as_str() {
            "--free-ram" => {
                free_ram = Some(parse_flag_value(&items, &mut index, "--free-ram")?);
            }
            "--reduce-cpu" => {
                reduce_cpu = Some(parse_flag_value(&items, &mut index, "--reduce-cpu")?);
            }
            "--quiet" => quiet = true,
            other => return Err(format!("unknown sessions flag: {other}")),
        }
        index += 1;
    }
    Ok((free_ram, reduce_cpu, quiet))
}

fn parse_flag_value<T: std::str::FromStr>(
    items: &[String],
    index: &mut usize,
    flag: &str,
) -> Result<T, String> {
    let value = items.get(*index + 1).map(String::as_str).unwrap_or("");
    if value.is_empty() || value.starts_with('-') {
        return Err(format!("missing value for {flag}"));
    }
    *index += 1;
    value
        .parse()
        .map_err(|_| format!("invalid {flag} value: {value}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plan_flags() {
        assert_eq!(
            parse(["--quiet".to_owned()].into_iter()).unwrap(),
            (None, None, true)
        );
        assert_eq!(
            parse(["--free-ram".to_owned(), "4".to_owned()].into_iter()).unwrap(),
            (Some(4.0), None, false)
        );
        assert_eq!(
            parse(
                [
                    "--reduce-cpu".to_owned(),
                    "20".to_owned(),
                    "--quiet".to_owned()
                ]
                .into_iter()
            )
            .unwrap(),
            (None, Some(20.0), true)
        );
    }

    #[test]
    fn missing_flag_value_does_not_swallow_the_next_flag() {
        // Failure mode: `--free-ram` used to consume `--quiet` as its GB token.
        // `parse()` failed, quiet stayed false, and the quiet plan never ran.
        let err = parse(["--free-ram".to_owned(), "--quiet".to_owned()].into_iter())
            .expect_err("must not treat --quiet as a --free-ram value");
        assert!(
            err.contains("--free-ram"),
            "error should name the flag that is missing a value: {err}"
        );

        // `--free-ram --reduce-cpu 20` used to skip `--reduce-cpu` as a bad
        // number, then treat `20` as an unknown flag and abort.
        let err = parse(
            [
                "--free-ram".to_owned(),
                "--reduce-cpu".to_owned(),
                "20".to_owned(),
            ]
            .into_iter(),
        )
        .expect_err("must not consume --reduce-cpu as a RAM value");
        assert!(
            err.contains("--free-ram"),
            "error should name the flag that is missing a value: {err}"
        );
        assert!(
            !err.contains("unknown"),
            "must not report 20 as an unknown flag: {err}"
        );
    }
}
