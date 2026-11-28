//! 8BitDo Ultimate 2 Wireless on its 2.4 GHz dongle in X-input mode (2DC8:310B). Windows shows an
//! Xbox pad without a level; the dongle's vendor collection is asked instead.
//!
//! The query and the byte positions are from 8bitdo-ultimate2-linux (github.com/MiguelSanzBr, MIT,
//! after 8BitDo's own app), as used by HaloBattery (MIT, providers/eightbitdo_ultimate2.py);
//! implemented here from those facts. Only the FF7A:0001 collection (64-byte reports) is opened,
//! never the XInput one:
//!
//!   request  81 04 21 01 00 00 06 00 ...
//!   reply    02 04 04 00 21 01 ... [18] = level %
//!
//! The answer has no charging flag. Only this query is written. Not confirmed on hardware here.
use crate::device::{DeviceKind, DeviceStatus, PollContext};
use crate::hid::HidDev;

const VID: u16 = 0x2DC8;
const PID: u16 = 0x310B;
const LEN: usize = 64;
const REPLY_MS: u64 = 300;
const REQUEST: [u8; 7] = [0x81, 0x04, 0x21, 0x01, 0x00, 0x00, 0x06];
const ANSWER: [u8; 6] = [0x02, 0x04, 0x04, 0x00, 0x21, 0x01];

/// The level in a reply (report id included).
pub fn parse(r: &[u8]) -> Option<i32> {
    (r.len() > 18 && r[..6] == ANSWER && (1..=100).contains(&r[18])).then(|| r[18] as i32)
}

pub fn poll(ctx: &mut PollContext) {
    if ctx.is_claimed(VID, PID) {
        return;
    }
    let colls = ctx.find(VID, PID, |c| c.page() == 0xFF7A && c.usage() == 0x0001 && c.in_len() as usize == LEN && c.out_len() as usize == LEN);
    let Some(d) = colls.first().and_then(HidDev::open) else { return };
    let base = DeviceStatus {
        key: "8bitdo:310b".into(),
        name: "8BitDo Ultimate 2".into(),
        kind: DeviceKind::Gamepad,
        via: "2.4 GHz receiver".into(),
        hw: Some((VID, PID)),
        grace_sec: 600,
        ..Default::default()
    };
    let s = match d.ask(&REQUEST, REPLY_MS, parse) {
        Some(percent) => DeviceStatus { percent, ..base },
        None => DeviceStatus { connected: false, ..base },
    };
    ctx.add(s, VID, PID);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replies() {
        let mut r = [0u8; LEN];
        r[..6].copy_from_slice(&ANSWER);
        assert_eq!(parse(&r), None); // 0 is no reading
        r[18] = 64;
        assert_eq!(parse(&r), Some(64));
        r[18] = 101;
        assert_eq!(parse(&r), None);
        r[18] = 64;
        r[4] = 0x00; // the device-info answer
        assert_eq!(parse(&r), None);
    }
}
