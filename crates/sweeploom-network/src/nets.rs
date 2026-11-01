//! Operator of an address when reverse DNS has no name.
//!
//! Ranges are the published Cloudflare list, Google's allocated IPv6 blocks,
//! and Apple's 17.0.0.0/8. Anything else stays a bare address.

use std::net::{IpAddr, Ipv6Addr};

/// Network name, when this address sits in a range we know.
pub(super) fn owner(ip: IpAddr) -> Option<&'static str> {
    match ip {
        IpAddr::V4(addr) => v4(u32::from(addr)),
        IpAddr::V6(addr) => v6(&addr.octets()),
    }
}

type V4Net = ((u8, u8, u8, u8), u32, &'static str);

fn v4(ip: u32) -> Option<&'static str> {
    const ROWS: &[V4Net] = &[
        ((17, 0, 0, 0), 8, "Apple"),
        ((103, 21, 244, 0), 22, "Cloudflare"),
        ((103, 22, 200, 0), 22, "Cloudflare"),
        ((103, 31, 4, 0), 22, "Cloudflare"),
        ((104, 16, 0, 0), 13, "Cloudflare"),
        ((104, 24, 0, 0), 14, "Cloudflare"),
        ((108, 162, 192, 0), 18, "Cloudflare"),
        ((131, 0, 72, 0), 22, "Cloudflare"),
        ((141, 101, 64, 0), 18, "Cloudflare"),
        ((162, 158, 0, 0), 15, "Cloudflare"),
        ((172, 64, 0, 0), 13, "Cloudflare"),
        ((173, 245, 48, 0), 20, "Cloudflare"),
        ((188, 114, 96, 0), 20, "Cloudflare"),
        ((190, 93, 240, 0), 20, "Cloudflare"),
        ((197, 234, 240, 0), 22, "Cloudflare"),
        ((198, 41, 128, 0), 17, "Cloudflare"),
    ];
    ROWS.iter().find_map(|(addr, bits, name)| {
        let mask = u32::MAX << (32 - bits);
        let net = u32::from_be_bytes([addr.0, addr.1, addr.2, addr.3]) & mask;
        (ip & mask == net).then_some(*name)
    })
}

fn v6(octets: &[u8; 16]) -> Option<&'static str> {
    const ROWS: &[(&str, u32, &str)] = &[
        ("2400:cb00::", 32, "Cloudflare"),
        ("2405:8100::", 32, "Cloudflare"),
        ("2405:b500::", 32, "Cloudflare"),
        ("2606:4700::", 32, "Cloudflare"),
        ("2803:f800::", 32, "Cloudflare"),
        ("2a06:98c0::", 29, "Cloudflare"),
        ("2c0f:f248::", 32, "Cloudflare"),
        ("2001:4860::", 32, "Google"),
        ("2404:6800::", 32, "Google"),
        ("2404:f340::", 32, "Google"),
        ("2607:f8b0::", 32, "Google"),
        ("2800:3f0::", 32, "Google"),
        ("2a00:1450::", 32, "Google"),
        ("2c0f:fb50::", 32, "Google"),
    ];
    ROWS.iter().find_map(|(text, bits, name)| {
        let prefix: Ipv6Addr = text.parse().ok()?;
        contains(octets, &prefix.octets(), *bits).then_some(*name)
    })
}

fn contains(addr: &[u8; 16], prefix: &[u8; 16], bits: u32) -> bool {
    let full = (bits / 8) as usize;
    let extra = bits % 8;
    if addr[..full] != prefix[..full] {
        return false;
    }
    if extra == 0 {
        return true;
    }
    let mask = 0xff_u8 << (8 - extra);
    addr[full] & mask == prefix[full] & mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_ranges_name_the_operator() {
        let cloudflare: IpAddr = "2a06:98c1:3101::6812:202f".parse().unwrap();
        let edge: IpAddr = "2606:4700::6812:1cea".parse().unwrap();
        let outside: IpAddr = "2a06:98c8::1".parse().unwrap();
        let google: IpAddr = "2a00:1450:400c:c04::bc".parse().unwrap();
        let apple: IpAddr = "17.23.18.34".parse().unwrap();
        let unknown: IpAddr = "116.203.99.11".parse().unwrap();
        assert_eq!(owner(cloudflare), Some("Cloudflare"));
        assert_eq!(owner(edge), Some("Cloudflare"));
        assert_eq!(owner(outside), None);
        assert_eq!(owner(google), Some("Google"));
        assert_eq!(owner(apple), Some("Apple"));
        assert_eq!(owner(unknown), None);
    }
}
