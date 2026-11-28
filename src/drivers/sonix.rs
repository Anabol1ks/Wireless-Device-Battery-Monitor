//! SONiX keyboards on their 2.4 GHz dongle: AULA F108 Pro and AJAZZ AK820 MAX (05AC:024F, Apple's
//! vendor id reused), AJAZZ AK980 V2 (0C45:FEFE), AJAZZ AK820 Pro (0C45:FDFD or 0C45:FEFE).
//!
//! Protocol as documented by sonix-keyboard-studio (github.com/donglover69/sonix-keyboard-studio,
//! README "2.4G dongles"), ak820-rs (github.com/deddroid/ak820-rs) and ak820-studio
//! (github.com/usharik/ak820-studio), as used by the original C++ BatteryHub (GPL-3.0,
//! src/drivers/sonix.cpp, tested on an AK820 MAX and an EPOMAKER EA75); implemented here from those
//! facts. The dongle's vendor collection on interface 3 (usage page FF60, usage 0061, 33-byte input
//! and output reports: report id 0 + 32 bytes):
//!
//!   request  20 01 00 ... SS      SS (byte 31) = sum of bytes 0..30
//!   reply    20 01 00 LL ...      LL = level in percent; 0 = keyboard off, out of range or not in 2.4G mode
//!
//! The reply is recognised by its echoed first three bytes. Read-only; no charging indication. Other
//! keyboards on 05AC:024F (no FF60 collection on interface 3) are not touched.
//!
//! When 20 01 gets no answer on 0C45:FEFE, the device-info read is asked there (HaloBattery, MIT,
//! docs/protocols.md "GANSS GS3075T"; BrimDeck, github.com/MoFeng2223/BrimDeck, SonixQuery.cs, from
//! AJAZZ's web driver):
//!
//!   request  AA 10 18 00 ...
//!   reply    55 10 18 00 00 ... [25] = level %, [26] = 1 full on the cable, 2 charging
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::{self, HidColl, HidDev};
use crate::util::{Deadline, hex4};

const DONGLES: [(u16, u16); 3] = [(0x05AC, 0x024F), (0x0C45, 0xFEFE), (0x0C45, 0xFDFD)];
const IFACE: i32 = 3;
const LEN: usize = 32;
const REPLY_MS: u64 = 800;
/// Only this receiver also gets the second read below.
const INFO_DONGLE: (u16, u16) = (0x0C45, 0xFEFE);

/// The output report, report id 0 first.
pub fn request() -> [u8; LEN + 1] {
    let mut r = [0u8; LEN + 1];
    r[1] = 0x20;
    r[2] = 0x01;
    r[LEN] = r[1..LEN].iter().fold(0u8, |a, &b| a.wrapping_add(b));
    r
}

/// The level byte of a reply (report id 0 already stripped by the reader).
pub fn parse(r: &[u8]) -> Option<u8> {
    (r.len() >= 4 && r[..3] == [0x20, 0x01, 0x00]).then(|| r[3])
}

/// The second read on 0C45:FEFE, for keyboards that do not answer 20 01 (AULA F87 Pro V2, IO
/// Type 84 Pro): the vendors' web drivers' device info, first packet only.
pub fn info_request() -> [u8; LEN + 1] {
    let mut r = [0u8; LEN + 1];
    r[1..4].copy_from_slice(&[0xAA, 0x10, 0x18]);
    r
}

/// `(level, on external power)` from `55 10 18 00 00 ..`: byte 25 level, byte 26 1 / 2 on power.
pub fn parse_info(r: &[u8]) -> Option<(i32, bool)> {
    (r.len() > 26 && r[..2] == [0x55, 0x10] && r[2] >= 19 && r[3..5] == [0, 0] && (1..=100).contains(&r[25]))
        .then(|| (r[25] as i32, matches!(r[26], 1 | 2)))
}

fn query(d: &HidDev) -> Option<u8> {
    d.flush();
    if !d.write(&request()) {
        return None;
    }
    let end = Deadline::in_ms(REPLY_MS);
    while !end.passed() {
        if let Some(l) = d.read(end.left_ms()).and_then(|r| parse(&r)) {
            return Some(l);
        }
    }
    None
}

/// `(level, charging)`; level 0 = keyboard off, out of range or not in 2.4G mode.
fn read(c: &HidColl) -> Option<(u8, bool)> {
    let d = HidDev::open(c)?;
    // The first request can go unanswered while the 2.4 GHz link wakes up.
    if let Some(level) = query(&d).or_else(|| query(&d)) {
        return Some((level, false));
    }
    if (c.vid, c.pid) != INFO_DONGLE {
        return None;
    }
    let ask = || d.ask(&info_request(), REPLY_MS, parse_info);
    ask().or_else(ask).map(|(level, power)| (level as u8, power))
}

fn name(c: &HidColl) -> String {
    let n = hid::product_string(c);
    let n = n.trim().trim_end_matches(" 2.4G").trim();
    if n.is_empty() || n.eq_ignore_ascii_case("usb dongle") || n.to_ascii_lowercase().ends_with("dongle") { "Wireless keyboard".into() } else { n.to_string() }
}

pub fn poll(ctx: &mut PollContext) {
    for (vid, pid) in DONGLES {
        if ctx.is_claimed(vid, pid) {
            continue;
        }
        let colls = ctx.find(vid, pid, |c| {
            c.iface == IFACE && c.page() == 0xFF60 && c.usage() == 0x0061 && c.out_len() as usize == LEN + 1 && c.in_len() as usize == LEN + 1
        });
        let Some((c, (level, charging))) = colls.iter().find_map(|c| read(c).map(|l| (c, l))) else { continue };
        let base = DeviceStatus {
            key: format!("sonix:{}:{}", hex4(vid), hex4(pid)),
            name: name(c),
            kind: DeviceKind::Keyboard,
            via: "2.4 GHz receiver".into(),
            hw: Some((vid, pid)),
            grace_sec: 1800,
            ..Default::default()
        };
        let s = if (1..=100).contains(&level) { DeviceStatus { percent: level as i32, charging, ..base } } else { DeviceStatus { connected: false, ..base } };
        ctx.add(s, vid, pid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_frame() {
        let r = request();
        assert_eq!(r.len(), 33);
        assert_eq!(&r[..3], &[0x00, 0x20, 0x01]);
        assert_eq!(r[32], 0x21);
        assert!(r[3..32].iter().all(|&b| b == 0));
    }

    #[test]
    fn device_info() {
        assert_eq!(info_request()[..5], [0x00, 0xAA, 0x10, 0x18, 0x00]);
        let mut r = [0u8; 32];
        r[..3].copy_from_slice(&[0x55, 0x10, 0x18]);
        r[25] = 0x27; // the IO Type 84 Pro owner's 39 %
        assert_eq!(parse_info(&r), Some((39, false)));
        r[26] = 2;
        assert_eq!(parse_info(&r), Some((39, true)));
        r[25] = 0;
        assert_eq!(parse_info(&r), None);
        r[25] = 50;
        r[1] = 0x01; // the echo of 20 01 on this report
        assert_eq!(parse_info(&r), None);
        assert_eq!(parse_info(&r[..20]), None);
        assert_eq!(parse_info(&info_request()[1..]), None);
    }

    #[test]
    fn replies() {
        let mut r = vec![0u8; 32];
        r[..4].copy_from_slice(&[0x20, 0x01, 0x00, 87]);
        assert_eq!(parse(&r), Some(87));
        r[3] = 0;
        assert_eq!(parse(&r), Some(0)); // keyboard off / not in 2.4G mode
        assert_eq!(parse(&[0x20, 0x02, 0x00, 50]), None);
        assert_eq!(parse(&[0x21, 0x01, 0x00, 50]), None);
        assert_eq!(parse(&[0x20, 0x01, 0x00]), None);
    }
}
