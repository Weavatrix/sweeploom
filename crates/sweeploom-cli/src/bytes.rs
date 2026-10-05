//! Human-readable sizes for CLI output.

const KIB: f64 = 1024.0;
const MIB: f64 = 1024.0 * 1024.0;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Convert a `--free-ram` value to bytes using the same 1024-based scale as [`format_bytes`].
#[must_use]
pub fn free_ram_gb_to_bytes(gb: f64) -> u64 {
    (gb * GIB) as u64
}

/// Format bytes as KB/MB/GB for humans.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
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

    /// Before the fix, `--free-ram 4` passed 4_000_000_000 bytes into session planning
    /// while RSS lines use binary GiB — the plan stopped ~7% short of the requested headroom.
    #[test]
    fn free_ram_uses_same_gib_scale_as_format_bytes() {
        assert_eq!(free_ram_gb_to_bytes(4.0), 4 * 1024 * 1024 * 1024);
        assert_ne!(free_ram_gb_to_bytes(4.0), 4_000_000_000);
    }
}
