//! Human-readable sizes for CLI output.

/// One gibibyte in bytes. Matches the units in [`format_bytes`].
pub const GIB_BYTES: u64 = 1024 * 1024 * 1024;

/// Convert a `--free-ram` gigabyte count to bytes (binary GiB, same as RSS labels).
#[must_use]
pub fn free_ram_target_bytes(gb: f64) -> u64 {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    (gb * GIB) as u64
}

/// Format bytes as KB/MB/GB for humans.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GIB {
        format!("{:.1} GB", value / GIB)
    } else if value >= MIB {
        format!("{:.1} MB", value / MIB)
    } else if value >= KIB {
        format!("{:.1} KB", value / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Failure mode: `--free-ram 1` used 1e9 bytes while session RSS is labeled with
    /// binary GiB, so a "1.0 GB" session needed ~1.07 GB on the flag to enter the plan.
    #[test]
    fn free_ram_target_matches_format_bytes_gib() {
        assert_eq!(free_ram_target_bytes(1.0), GIB_BYTES);
        assert_eq!(free_ram_target_bytes(4.0), 4 * GIB_BYTES);
        assert_ne!(free_ram_target_bytes(1.0), 1_000_000_000);
    }
}
