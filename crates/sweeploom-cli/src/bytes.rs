//! Human-readable sizes for CLI output.

/// Format bytes as KiB/MiB/GiB for humans.
///
/// Uses binary (base-1024) sizes with proper binary unit labels.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GIB {
        format!("{:.1} GiB", value / GIB)
    } else if value >= MIB {
        format!("{:.1} MiB", value / MIB)
    } else if value >= KIB {
        format!("{:.1} KiB", value / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes_returns_binary_units() {
        // The bug: format_bytes was using binary (1024-based) sizes but displaying
        // decimal labels (KB, MB, GB). This test verifies the fix uses correct
        // binary unit labels (KiB, MiB, GiB).

        // Test bytes formatting
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");

        // Test KiB threshold (1024 bytes)
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(2048), "2.0 KiB");

        // Test MiB threshold (1024 * 1024 bytes)
        assert_eq!(format_bytes(1024 * 1024), "1.0 MiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");

        // Test GiB threshold (1024 * 1024 * 1024 bytes)
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.0 GiB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GiB");

        // Test rounding
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_bytes(1024 * 1024 + 512 * 1024), "1.5 MiB");
    }

    #[test]
    fn test_format_bytes_uses_correct_labels() {
        // Verify that units are labeled as binary (KiB/MiB/GiB), not decimal (KB/MB/GB)
        let kib_output = format_bytes(1024);
        assert!(kib_output.contains("KiB"), "Should use 'KiB' not 'KB': {}", kib_output);

        let mib_output = format_bytes(1024 * 1024);
        assert!(mib_output.contains("MiB"), "Should use 'MiB' not 'MB': {}", mib_output);

        let gib_output = format_bytes(1024 * 1024 * 1024);
        assert!(gib_output.contains("GiB"), "Should use 'GiB' not 'GB': {}", gib_output);
    }

    #[test]
    fn test_format_bytes_boundary_kib_to_mib() {
        // Test boundary between KiB and MiB
        let just_below_mib = 1024 * 1024 - 1;
        let output = format_bytes(just_below_mib);
        assert!(output.contains("KiB"), "Value just below 1 MiB should be in KiB: {}", output);

        let just_at_mib = 1024 * 1024;
        let output = format_bytes(just_at_mib);
        assert!(output.contains("MiB"), "Value at exactly 1 MiB should be in MiB: {}", output);
        assert_eq!(output, "1.0 MiB", "Exactly 1 MiB should format to '1.0 MiB'");
    }
}
