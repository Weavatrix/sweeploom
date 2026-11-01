//! Interface name from the socket buffer. A radio is named only when the kernel says so.

use std::ffi::CStr;
use std::sync::Mutex;

const KIND_IN: i32 = 1;
const KIND_TCP: i32 = 2;
const KIND_NDRV: i32 = 4;
const KIND_KCTL: i32 = 6;
const NDRV_NAME: usize = 272;
const KCTL_NAME: usize = 288;
const VFLAG: usize = 288;
const LADDR6: usize = 312;
const LADDR4: usize = 324;
const IFINDEX: usize = 340;
const INI_IPV4: u8 = 1;
const INI_IPV6: u8 = 2;
const IFM_NMASK: i32 = 0xe0;
const IFM_IEEE80211: i32 = 0x80;
const SIOCGIFXMEDIA: u64 = 3_224_136_008; // _IOWR('i', 72, ifmediareq)

struct Ifaces {
    v4: Vec<([u8; 4], String)>,
    v6: Vec<([u8; 16], String)>,
}

static IFACES: Mutex<Ifaces> = Mutex::new(Ifaces {
    v4: Vec::new(),
    v6: Vec::new(),
});

/// Reload interface addresses once per socket scan.
pub(super) fn refresh() {
    if let Ok(mut guard) = IFACES.lock() {
        *guard = load_ifaces();
    }
}

/// `None` when this socket does not name an interface or a control socket.
pub(super) fn link_of(info: &[u8], kind: i32) -> Option<String> {
    let name = raw_name(info, kind)?;
    Some(qualify(&name, media_of(&name)))
}

fn raw_name(info: &[u8], kind: i32) -> Option<String> {
    if kind == KIND_NDRV {
        return text_at(info, NDRV_NAME, 16);
    }
    if kind == KIND_KCTL {
        return text_at(info, KCTL_NAME, 96);
    }
    if kind == KIND_IN || kind == KIND_TCP {
        return ip_name(info);
    }
    None
}

fn ip_name(info: &[u8]) -> Option<String> {
    let flag = *info.get(VFLAG)?;
    if flag & INI_IPV4 == INI_IPV4 {
        let oct: [u8; 4] = info.get(LADDR4..LADDR4 + 4)?.try_into().ok()?;
        if oct == [0, 0, 0, 0] {
            return None;
        }
        if oct[0] == 127 {
            return Some("loopback".to_owned());
        }
        return one_match(v4_names(&oct));
    }
    if flag & INI_IPV6 == INI_IPV6 {
        let oct: [u8; 16] = info.get(LADDR6..LADDR6 + 16)?.try_into().ok()?;
        if oct == [0; 16] {
            return None;
        }
        if oct[15] == 1 && oct[..15] == [0; 15] {
            return Some("loopback".to_owned());
        }
        let index = u16::from_le_bytes(info.get(IFINDEX..IFINDEX + 2)?.try_into().ok()?);
        if index > 0 {
            return if_name(u32::from(index));
        }
        return one_match(v6_names(&oct));
    }
    None
}

fn one_match(names: Vec<String>) -> Option<String> {
    if names.len() == 1 {
        names.into_iter().next()
    } else {
        None
    }
}

fn v4_names(oct: &[u8; 4]) -> Vec<String> {
    IFACES.lock().map_or(Vec::new(), |guard| {
        guard
            .v4
            .iter()
            .filter(|(addr, _)| addr == oct)
            .map(|(_, name)| name.clone())
            .collect()
    })
}

fn v6_names(oct: &[u8; 16]) -> Vec<String> {
    IFACES.lock().map_or(Vec::new(), |guard| {
        guard
            .v6
            .iter()
            .filter(|(addr, _)| addr == oct)
            .map(|(_, name)| name.clone())
            .collect()
    })
}

/// Wi-Fi and Bluetooth are words only when the kernel name or media type uses them.
pub(super) fn qualify(name: &str, media: Option<i32>) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.contains("bluetooth") {
        return format!("Bluetooth ({name})");
    }
    if media.is_some_and(|value| value & IFM_NMASK == IFM_IEEE80211)
        || lower.contains("wifi")
        || lower.contains("wi-fi")
        || lower.contains("wlan")
    {
        return format!("Wi-Fi ({name})");
    }
    name.to_owned()
}

fn media_of(name: &str) -> Option<i32> {
    if name == "loopback" || name.contains('.') || name.len() > 15 {
        return None;
    }
    let fd = unsafe { socket(2, 2, 0) };
    if fd < 0 {
        return None;
    }
    let mut buf = [0_u8; 44];
    buf[..name.len()].copy_from_slice(name.as_bytes());
    let rc = unsafe { ioctl(fd, SIOCGIFXMEDIA, buf.as_mut_ptr()) };
    unsafe { close(fd) };
    if rc != 0 {
        return None;
    }
    let bytes: [u8; 4] = buf[16..20].try_into().ok()?;
    Some(i32::from_ne_bytes(bytes))
}

fn text_at(info: &[u8], at: usize, len: usize) -> Option<String> {
    let bytes = info.get(at..at + len)?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let text = std::str::from_utf8(&bytes[..end]).ok()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn if_name(index: u32) -> Option<String> {
    let mut buf = [0_i8; 16];
    let ptr = unsafe { if_indextoname(index, buf.as_mut_ptr()) };
    if ptr.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    (!text.is_empty()).then_some(text)
}

fn load_ifaces() -> Ifaces {
    let mut out = Ifaces {
        v4: Vec::new(),
        v6: Vec::new(),
    };
    let mut head: *mut IfAddrs = std::ptr::null_mut();
    if unsafe { getifaddrs(&mut head) } != 0 || head.is_null() {
        return out;
    }
    let mut cursor = head;
    while !cursor.is_null() {
        unsafe {
            if let Some(name) = c_name((*cursor).name) {
                push_addr(&mut out, &name, (*cursor).addr);
            }
            cursor = (*cursor).next;
        }
    }
    unsafe { freeifaddrs(head) };
    out
}

fn push_addr(out: &mut Ifaces, name: &str, addr: *const SockAddr) {
    let Some(kind) = read_addr(addr) else {
        return;
    };
    match kind {
        Addr::V4(oct) => out.v4.push((oct, name.to_owned())),
        Addr::V6(oct) => out.v6.push((oct, name.to_owned())),
    }
}

fn read_addr(addr: *const SockAddr) -> Option<Addr> {
    if addr.is_null() {
        return None;
    }
    unsafe {
        let family = (*addr).family;
        let raw = addr.cast::<u8>();
        if family == 2 {
            let mut oct = [0_u8; 4];
            std::ptr::copy_nonoverlapping(raw.add(4), oct.as_mut_ptr(), 4);
            return Some(Addr::V4(oct));
        }
        if family == 30 {
            let mut oct = [0_u8; 16];
            std::ptr::copy_nonoverlapping(raw.add(8), oct.as_mut_ptr(), 16);
            return Some(Addr::V6(oct));
        }
    }
    None
}

fn c_name(ptr: *const i8) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned();
    (!text.is_empty()).then_some(text)
}

enum Addr {
    V4([u8; 4]),
    V6([u8; 16]),
}

#[repr(C)]
struct IfAddrs {
    next: *mut IfAddrs,
    name: *const i8,
    flags: u32,
    addr: *const SockAddr,
}

#[repr(C)]
struct SockAddr {
    len: u8,
    family: u8,
}

unsafe extern "C" {
    fn getifaddrs(ifap: *mut *mut IfAddrs) -> i32;
    fn freeifaddrs(ifa: *mut IfAddrs);
    fn if_indextoname(index: u32, name: *mut i8) -> *mut i8;
    fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
    fn ioctl(fd: i32, request: u64, arg: *mut u8) -> i32;
    fn close(fd: i32) -> i32;
}

#[cfg(test)]
mod tests {
    use super::{KCTL_NAME, KIND_KCTL, KIND_TCP, LADDR4, VFLAG, link_of, qualify};

    #[test]
    fn wifi_needs_the_media_type_or_the_kernel_name() {
        assert_eq!(qualify("en0", Some(0x20)), "en0");
        assert_eq!(qualify("en0", Some(0x80)), "Wi-Fi (en0)");
        assert_eq!(qualify("en0", None), "en0");
        assert_eq!(qualify("wlan0", None), "Wi-Fi (wlan0)");
    }

    #[test]
    fn bluetooth_comes_from_the_control_name() {
        let mut info = vec![0_u8; 792];
        info[256..260].copy_from_slice(&KIND_KCTL.to_le_bytes());
        let name = b"com.apple.bluetooth";
        info[KCTL_NAME..KCTL_NAME + name.len()].copy_from_slice(name);
        assert_eq!(
            link_of(&info, KIND_KCTL).as_deref(),
            Some("Bluetooth (com.apple.bluetooth)")
        );
    }

    #[test]
    fn plain_control_and_loopback_are_not_radios() {
        assert_eq!(
            qualify("com.apple.net.utun_control", None),
            "com.apple.net.utun_control"
        );
        let mut info = vec![0_u8; 792];
        info[VFLAG] = 1;
        info[LADDR4..LADDR4 + 4].copy_from_slice(&[127, 0, 0, 1]);
        assert_eq!(link_of(&info, KIND_TCP).as_deref(), Some("loopback"));
    }
}
