//! `sweeploom osv` — known vulnerabilities for packages on this machine.

use sweeploom_osv::Report;
use sweeploom_platform::UserLocations;

pub(crate) fn run() {
    let home = UserLocations::current().home;
    match sweeploom_osv::check(&home) {
        Ok(report) => print_report(&report),
        Err(error) => {
            eprintln!("osv failed: {error}");
            std::process::exit(1);
        }
    }
}

fn print_report(report: &Report) {
    for note in &report.notes {
        println!("{note}");
    }
    if report.hits.is_empty() {
        println!("No known OSV advisories for the packages SweepLoom could name.");
        return;
    }
    println!("package\tversion\tsource\tid\tseverity\tsummary");
    for hit in &report.hits {
        let severity = if hit.severity.is_empty() {
            "-"
        } else {
            hit.severity.as_str()
        };
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            hit.package, hit.version, hit.source, hit.id, severity, hit.summary
        );
    }
}
