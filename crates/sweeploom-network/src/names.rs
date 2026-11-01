//! Reverse names for peer addresses. Lookup never runs on the UI thread.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Hit {
    name: Option<String>,
    at: Instant,
}

struct State {
    cache: HashMap<IpAddr, Hit>,
    queue: Vec<IpAddr>,
    queued: HashSet<IpAddr>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Display name. Starts a background lookup when the address is still numeric.
pub(super) fn present(host: &str) -> String {
    if let Some(label) = literal(host) {
        return label;
    }
    let Ok(ip) = host.parse::<IpAddr>() else {
        return host.to_owned();
    };
    if let Some(label) = literal_ip(ip) {
        return label;
    }
    if let Some(name) = cached_name(ip) {
        return name;
    }
    enqueue(ip);
    super::nets::owner(ip)
        .map(str::to_owned)
        .unwrap_or_else(|| ip.to_string())
}

fn literal(host: &str) -> Option<String> {
    host.parse::<IpAddr>().ok().and_then(literal_ip)
}

fn literal_ip(ip: IpAddr) -> Option<String> {
    if ip.is_loopback() {
        return Some("this Mac".to_owned());
    }
    if link_local(ip) {
        return Some("local link".to_owned());
    }
    None
}

fn link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(addr) => addr.octets()[0] == 169 && addr.octets()[1] == 254,
        IpAddr::V6(addr) => (addr.segments()[0] & 0xffc0) == 0xfe80,
    }
}

fn cached_name(ip: IpAddr) -> Option<String> {
    let guard = STATE.lock().ok()?;
    let hit = guard.as_ref()?.cache.get(&ip)?;
    if !fresh(hit) {
        return None;
    }
    hit.name.clone()
}

fn enqueue(ip: IpAddr) {
    let Ok(mut guard) = STATE.lock() else {
        return;
    };
    let state = guard.get_or_insert_with(|| {
        std::thread::Builder::new()
            .name("sweeploom-ptr".into())
            .spawn(worker)
            .ok();
        State {
            cache: HashMap::new(),
            queue: Vec::new(),
            queued: HashSet::new(),
        }
    });
    if state.cache.get(&ip).is_some_and(fresh) || !state.queued.insert(ip) {
        return;
    }
    state.queue.push(ip);
}

fn fresh(hit: &Hit) -> bool {
    let ttl = if hit.name.is_some() {
        Duration::from_secs(30 * 60)
    } else {
        Duration::from_secs(2 * 60)
    };
    hit.at.elapsed() <= ttl
}

fn worker() {
    loop {
        let next = STATE
            .lock()
            .ok()
            .and_then(|mut guard| guard.as_mut().and_then(|state| state.queue.pop()));
        let Some(ip) = next else {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        };
        let name = lookup(ip);
        if let Ok(mut guard) = STATE.lock()
            && let Some(state) = guard.as_mut()
        {
            state.queued.remove(&ip);
            state.cache.insert(
                ip,
                Hit {
                    name,
                    at: Instant::now(),
                },
            );
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn lookup(_ip: IpAddr) -> Option<String> {
    None
}

#[cfg(target_os = "macos")]
fn lookup(ip: IpAddr) -> Option<String> {
    let (buf, len) = sockaddr(ip)?;
    let mut host = [0_u8; 256];
    let rc = unsafe {
        getnameinfo(
            buf.as_ptr(),
            len,
            host.as_mut_ptr(),
            host.len() as u32,
            std::ptr::null_mut(),
            0,
            4,
        )
    };
    if rc != 0 {
        return None;
    }
    let end = host
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(host.len());
    let name = std::str::from_utf8(&host[..end])
        .ok()?
        .trim_end_matches('.');
    if name.is_empty() || name.parse::<IpAddr>().is_ok() {
        return None;
    }
    Some(name.to_owned())
}

#[cfg(target_os = "macos")]
fn sockaddr(ip: IpAddr) -> Option<([u8; 28], u32)> {
    let mut buf = [0_u8; 28];
    match ip {
        IpAddr::V4(addr) => {
            buf[0] = 16;
            buf[1] = 2;
            buf[4..8].copy_from_slice(&addr.octets());
            Some((buf, 16))
        }
        IpAddr::V6(addr) => {
            buf[0] = 28;
            buf[1] = 30;
            buf[8..24].copy_from_slice(&addr.octets());
            Some((buf, 28))
        }
    }
}

#[cfg(target_os = "macos")]
#[link(name = "c")]
unsafe extern "C" {
    fn getnameinfo(
        sa: *const u8,
        salen: u32,
        host: *mut u8,
        hostlen: u32,
        serv: *mut u8,
        servlen: u32,
        flags: i32,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_addresses_do_not_start_a_lookup() {
        assert_eq!(present("127.0.0.1"), "this Mac");
        assert_eq!(present("::1"), "this Mac");
        assert_eq!(present("fe80::1"), "local link");
        assert_eq!(present("169.254.1.1"), "local link");
        assert_eq!(present("api.example"), "api.example");
    }
}
