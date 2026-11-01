//! Per-process TCP/UDP sockets via libproc. Byte counters stay unavailable.
//!
//! `proc_listallpids` on this OS returns a pid count, not a byte count.
//! The scan runs off the UI thread and replaces the whole map each pass.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use super::Endpoint;

const FD_INFO: usize = 8;
const SOCKET_INFO: usize = 792;
const MAX_FDS: i32 = 256 * FD_INFO as i32;
const SOCK_KIND: usize = 256;
const TCP_STATE: usize = 344;
const LOCAL_PORT: usize = 268;
const REMOTE_PORT: usize = 264;
const VFLAG: usize = 288;
const REMOTE_V4: usize = 308;
/// `insi_faddr` inside `socket_fdinfo`. Confirmed with `offsetof` on this SDK.
const REMOTE_V6: usize = 296;
const INI_IPV4: u8 = 0x1;
const INI_IPV6: u8 = 0x2;
const KIND_TCP: i32 = 2;
const KIND_IN: i32 = 1;
/// `SOCKINFO_NDRV` and `SOCKINFO_KERN_CTL` in `proc_info.h`.
const KIND_NDRV: i32 = 4;
const KIND_KCTL: i32 = 6;
const LISTEN: i32 = 1;
const FD_SOCKET: u32 = 2;
const MAX_SOCKETS: usize = 32;
const MAX_SIDE_LINKS: usize = 8;

static CACHE: Mutex<Option<HashMap<u32, Vec<Endpoint>>>> = Mutex::new(None);
static STARTED: OnceLock<()> = OnceLock::new();

pub(super) fn ready() -> bool {
    CACHE.lock().map(|guard| guard.is_some()).unwrap_or(false)
}

pub(super) fn load() -> HashMap<u32, Vec<Endpoint>> {
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("sweeploom-net".into())
            .spawn(|| {
                loop {
                    let next = scan();
                    if let Ok(mut guard) = CACHE.lock() {
                        *guard = Some(next);
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            });
    });
    CACHE
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_default()
}

fn scan() -> HashMap<u32, Vec<Endpoint>> {
    super::macos_link::refresh();
    let mut out = HashMap::new();
    for pid in list_pids() {
        let sockets = sockets_of(pid);
        if !sockets.is_empty() {
            out.insert(pid, sockets);
        }
    }
    out
}

fn list_pids() -> Vec<u32> {
    let hint = unsafe { proc_listallpids(std::ptr::null_mut(), 0) };
    if hint <= 0 || hint > 16_384 {
        return Vec::new();
    }
    let mut raw = vec![0_i32; hint as usize + 32];
    let bytes = (raw.len() * 4) as i32;
    let got = unsafe { proc_listallpids(raw.as_mut_ptr().cast(), bytes) };
    if got <= 0 {
        return Vec::new();
    }
    raw.truncate((got as usize).min(raw.len()));
    raw.into_iter()
        .filter(|pid| *pid > 0)
        .map(|pid| pid as u32)
        .collect()
}

fn sockets_of(pid: u32) -> Vec<Endpoint> {
    let fds = fd_bytes(pid as i32);
    let mut out = Vec::new();
    let mut traffic = 0_usize;
    let mut sides = 0_usize;
    for chunk in fds.chunks_exact(FD_INFO) {
        if traffic == MAX_SOCKETS {
            break;
        }
        let fd = i32::from_le_bytes(chunk[0..4].try_into().unwrap_or([0; 4]));
        let kind = u32::from_le_bytes(chunk[4..8].try_into().unwrap_or([0; 4]));
        if kind != FD_SOCKET {
            continue;
        }
        let Some(endpoint) = socket_endpoint(pid as i32, fd) else {
            continue;
        };
        if side_only(&endpoint) {
            if sides < MAX_SIDE_LINKS {
                sides += 1;
                out.push(endpoint);
            }
            continue;
        }
        traffic += 1;
        out.push(endpoint);
    }
    out
}

/// A control or driver socket. It names a link and is not a port.
fn side_only(endpoint: &Endpoint) -> bool {
    endpoint.local_port == 0 && endpoint.remote.is_none() && !endpoint.listening
}

fn fd_bytes(pid: i32) -> Vec<u8> {
    let need = unsafe { proc_pidinfo(pid, 1, 0, std::ptr::null_mut(), 0) };
    if need <= 0 {
        return Vec::new();
    }
    let size = need.min(MAX_FDS);
    let mut buf = vec![0_u8; size as usize];
    let got = unsafe { proc_pidinfo(pid, 1, 0, buf.as_mut_ptr().cast(), size) };
    if got <= 0 {
        return Vec::new();
    }
    buf.truncate((got as usize).min(buf.len()));
    buf
}

fn socket_endpoint(pid: i32, fd: i32) -> Option<Endpoint> {
    let mut info = [0_u8; SOCKET_INFO];
    let got = unsafe { proc_pidfdinfo(pid, fd, 3, info.as_mut_ptr().cast(), SOCKET_INFO as i32) };
    if got < TCP_STATE as i32 + 4 {
        return None;
    }
    endpoint_from_socket(&info)
}

fn endpoint_from_socket(info: &[u8]) -> Option<Endpoint> {
    if info.len() < SOCKET_INFO {
        return None;
    }
    let kind = i32_at(info, SOCK_KIND)?;
    if kind == KIND_NDRV || kind == KIND_KCTL {
        let link = super::macos_link::link_of(info, kind)?;
        return Some(Endpoint {
            local_port: 0,
            remote: None,
            listening: false,
            link: Some(link),
        });
    }
    let local = port_at(info, LOCAL_PORT)?;
    if local == 0 {
        return None;
    }
    let link = super::macos_link::link_of(info, kind);
    if kind == KIND_IN {
        return Some(Endpoint {
            local_port: local,
            remote: None,
            listening: true,
            link,
        });
    }
    if kind != KIND_TCP {
        return None;
    }
    let state = i32_at(info, TCP_STATE)?;
    let listening = state == LISTEN;
    let remote = if listening {
        None
    } else {
        let port = port_at(info, REMOTE_PORT)?;
        (port > 0).then(|| remote_label(info, port))
    };
    Some(Endpoint {
        local_port: local,
        remote,
        listening,
        link,
    })
}

fn remote_label(info: &[u8], port: u16) -> String {
    let flag = info.get(VFLAG).copied().unwrap_or(0);
    if flag & INI_IPV4 == INI_IPV4 {
        let oct = info.get(REMOTE_V4..REMOTE_V4 + 4).unwrap_or(&[0; 4]);
        return format!("{}.{}.{}.{}:{port}", oct[0], oct[1], oct[2], oct[3]);
    }
    if flag & INI_IPV6 == INI_IPV6
        && let Some(label) = ipv6_label(info, port)
    {
        return label;
    }
    format!("v6:{port}")
}

fn ipv6_label(info: &[u8], port: u16) -> Option<String> {
    let bytes: [u8; 16] = info.get(REMOTE_V6..REMOTE_V6 + 16)?.try_into().ok()?;
    Some(format!("[{}]:{port}", std::net::Ipv6Addr::from(bytes)))
}

fn port_at(info: &[u8], at: usize) -> Option<u16> {
    let raw = i32_at(info, at)?;
    Some(u16::from_be(raw as u16))
}

fn i32_at(info: &[u8], at: usize) -> Option<i32> {
    let bytes: [u8; 4] = info.get(at..at + 4)?.try_into().ok()?;
    Some(i32::from_le_bytes(bytes))
}

// libproc is part of libSystem. The buffer sizes match `proc_info.h`.
#[link(name = "proc")]
unsafe extern "C" {
    fn proc_listallpids(buffer: *mut std::ffi::c_void, buffersize: i32) -> i32;
    fn proc_pidinfo(
        pid: i32,
        flavor: i32,
        arg: u64,
        buffer: *mut std::ffi::c_void,
        buffersize: i32,
    ) -> i32;
    fn proc_pidfdinfo(
        pid: i32,
        fd: i32,
        flavor: i32,
        buffer: *mut std::ffi::c_void,
        buffersize: i32,
    ) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listen_port_uses_network_order() {
        let mut info = vec![0_u8; SOCKET_INFO];
        info[SOCK_KIND..SOCK_KIND + 4].copy_from_slice(&KIND_TCP.to_le_bytes());
        info[TCP_STATE..TCP_STATE + 4].copy_from_slice(&LISTEN.to_le_bytes());
        let stored = i32::from(u16::to_be(443));
        info[LOCAL_PORT..LOCAL_PORT + 4].copy_from_slice(&stored.to_le_bytes());
        let endpoint = endpoint_from_socket(&info).expect("listen");
        assert!(endpoint.listening);
        assert_eq!(endpoint.local_port, 443);
        assert!(endpoint.remote.is_none());
    }

    #[test]
    fn established_tcp_keeps_the_remote() {
        let mut info = vec![0_u8; SOCKET_INFO];
        info[SOCK_KIND..SOCK_KIND + 4].copy_from_slice(&KIND_TCP.to_le_bytes());
        info[TCP_STATE..TCP_STATE + 4].copy_from_slice(&4_i32.to_le_bytes());
        let local = i32::from(u16::to_be(51000));
        let remote = i32::from(u16::to_be(443));
        info[LOCAL_PORT..LOCAL_PORT + 4].copy_from_slice(&local.to_le_bytes());
        info[REMOTE_PORT..REMOTE_PORT + 4].copy_from_slice(&remote.to_le_bytes());
        info[VFLAG] = 1;
        info[REMOTE_V4..REMOTE_V4 + 4].copy_from_slice(&[1, 2, 3, 4]);
        let endpoint = endpoint_from_socket(&info).expect("tcp");
        assert!(!endpoint.listening);
        assert_eq!(endpoint.remote.as_deref(), Some("1.2.3.4:443"));
    }

    #[test]
    fn established_tcp_formats_ipv6() {
        let mut info = vec![0_u8; SOCKET_INFO];
        info[SOCK_KIND..SOCK_KIND + 4].copy_from_slice(&KIND_TCP.to_le_bytes());
        info[TCP_STATE..TCP_STATE + 4].copy_from_slice(&4_i32.to_le_bytes());
        let local = i32::from(u16::to_be(51000));
        let remote = i32::from(u16::to_be(443));
        info[LOCAL_PORT..LOCAL_PORT + 4].copy_from_slice(&local.to_le_bytes());
        info[REMOTE_PORT..REMOTE_PORT + 4].copy_from_slice(&remote.to_le_bytes());
        info[VFLAG] = INI_IPV6;
        let mut addr = [0_u8; 16];
        addr[0] = 0x20;
        addr[1] = 0x01;
        addr[2] = 0x0d;
        addr[3] = 0xb8;
        addr[15] = 1;
        info[REMOTE_V6..REMOTE_V6 + 16].copy_from_slice(&addr);
        let endpoint = endpoint_from_socket(&info).expect("tcp6");
        assert_eq!(endpoint.remote.as_deref(), Some("[2001:db8::1]:443"));
    }
}
