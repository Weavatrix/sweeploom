//! How one socket is written in the table and in the open card.

use sweeploom_core::NetPeer;

pub(super) fn same(left: &NetPeer, right: &NetPeer) -> bool {
    left.host == right.host
        && left.address == right.address
        && left.port == right.port
        && left.local_port == right.local_port
        && left.remote_port == right.remote_port
        && left.link == right.link
}

pub(super) fn line(peer: &NetPeer, count: usize, with_address: bool) -> String {
    let host = bracket_ip(&peer.host);
    let who = if with_address && peer.host != peer.address {
        format!("{host} · {}", bracket_ip(&peer.address))
    } else {
        host
    };
    let service = service(peer.port)
        .map(|name| format!(" · {name}"))
        .unwrap_or_default();
    let times = if count > 1 {
        format!(" ×{count}")
    } else {
        String::new()
    };
    let link = peer
        .link
        .as_ref()
        .filter(|_| with_address)
        .map(|item| format!(" · {item}"))
        .unwrap_or_default();
    if with_address && peer.local_port > 0 {
        return route(&who, peer, &service, &times, &link);
    }
    if peer.inbound {
        format!("{who} on :{}{service}{times}", peer.port)
    } else {
        format!("{who}:{}{service}{times}", peer.port)
    }
}

fn route(who: &str, peer: &NetPeer, service: &str, times: &str, link: &str) -> String {
    if peer.inbound {
        format!(
            "{who}:{} → local {}{service}{times}{link}",
            peer.remote_port, peer.local_port
        )
    } else {
        format!(
            "local {} → {who}:{}{service}{times}{link}",
            peer.local_port, peer.remote_port
        )
    }
}

fn bracket_ip(host: &str) -> String {
    if host.contains(':') {
        format!("[{host}]")
    } else {
        host.to_owned()
    }
}

fn service(port: u16) -> Option<&'static str> {
    match port {
        80 => Some("HTTP"),
        443 => Some("HTTPS"),
        22 => Some("SSH"),
        53 => Some("DNS"),
        5223 => Some("Apple push"),
        5228 => Some("Google"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::line;
    use sweeploom_core::NetPeer;

    fn peer(inbound: bool) -> NetPeer {
        NetPeer {
            inbound,
            host: "Cloudflare".to_owned(),
            address: "1.2.3.4".to_owned(),
            port: 443,
            local_port: if inbound { 443 } else { 54000 },
            remote_port: if inbound { 51000 } else { 443 },
            link: Some("Wi-Fi (en0)".to_owned()),
        }
    }

    #[test]
    fn open_card_shows_both_ports_and_a_proven_link() {
        let out = line(&peer(false), 1, true);
        assert_eq!(
            out,
            "local 54000 → Cloudflare · 1.2.3.4:443 · HTTPS · Wi-Fi (en0)"
        );
        let inn = line(&peer(true), 1, true);
        assert_eq!(
            inn,
            "Cloudflare · 1.2.3.4:51000 → local 443 · HTTPS · Wi-Fi (en0)"
        );
    }
}
