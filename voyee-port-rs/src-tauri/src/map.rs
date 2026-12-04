//! Controller layout, loaded from the measured map file (single source of truth).
use serde::Deserialize;
use std::collections::HashMap;

pub const MAP_JSON: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/voyee_s08_map.json"));

#[derive(Deserialize)]
struct RawMap {
    vid: u16,
    pid: u16,
    report_id: u8,
    buttons: HashMap<String, [usize; 2]>,
    sticks: RawSticks,
}

#[derive(Deserialize)]
struct RawSticks {
    left: [usize; 3],
    right: [usize; 3],
    min: u16,
    max: u16,
    center: u16,
}

/// Buttons in a fixed order; index = bit in `Buttons` mask.
pub const BUTTON_NAMES: [&str; 18] = [
    "A", "B", "X", "Y", "L", "R", "ZL", "ZR", "MINUS", "PLUS", "HOME", "CAPTURE", "L3", "R3",
    "DPAD_UP", "DPAD_DOWN", "DPAD_LEFT", "DPAD_RIGHT",
];

pub mod btn {
    pub const A: u32 = 1 << 0;
    pub const B: u32 = 1 << 1;
    pub const X: u32 = 1 << 2;
    pub const Y: u32 = 1 << 3;
    pub const L: u32 = 1 << 4;
    pub const R: u32 = 1 << 5;
    pub const ZL: u32 = 1 << 6;
    pub const ZR: u32 = 1 << 7;
    pub const MINUS: u32 = 1 << 8;
    pub const PLUS: u32 = 1 << 9;
    pub const HOME: u32 = 1 << 10;
    pub const CAPTURE: u32 = 1 << 11;
    pub const L3: u32 = 1 << 12;
    pub const R3: u32 = 1 << 13;
    pub const UP: u32 = 1 << 14;
    pub const DOWN: u32 = 1 << 15;
    pub const LEFT: u32 = 1 << 16;
    pub const RIGHT: u32 = 1 << 17;
}

pub struct Layout {
    pub vid: u16,
    pub pid: u16,
    pub report_id: u8,
    /// (byte, bit mask, button flag)
    bits: Vec<(usize, u8, u32)>,
    left: [usize; 3],
    right: [usize; 3],
    pub min: f32,
    pub max: f32,
    pub center: f32,
    pub min_len: usize,
}

#[derive(Clone, Copy, Default)]
pub struct Parsed {
    pub buttons: u32,
    /// raw 12-bit lx, ly, rx, ry
    pub raw: [u16; 4],
    pub status: u8,
}

impl Layout {
    pub fn load() -> Layout {
        let m: RawMap = serde_json::from_str(MAP_JSON).expect("voyee_s08_map.json is invalid");
        let mut bits = Vec::new();
        let mut min_len = 12;
        for (i, name) in BUTTON_NAMES.iter().enumerate() {
            let [byte, bit] = *m.buttons.get(*name).unwrap_or_else(|| panic!("map is missing button {name}"));
            bits.push((byte, 1u8 << bit, 1u32 << i));
            min_len = min_len.max(byte + 1);
        }
        for b in m.sticks.left.iter().chain(m.sticks.right.iter()) {
            min_len = min_len.max(b + 1);
        }
        Layout {
            vid: m.vid,
            pid: m.pid,
            report_id: m.report_id,
            bits,
            left: m.sticks.left,
            right: m.sticks.right,
            min: m.sticks.min as f32,
            max: m.sticks.max as f32,
            center: m.sticks.center as f32,
            min_len,
        }
    }

    #[inline]
    pub fn parse(&self, r: &[u8]) -> Option<Parsed> {
        if r.len() < self.min_len || r[0] != self.report_id {
            return None;
        }
        let mut buttons = 0u32;
        for &(byte, mask, flag) in &self.bits {
            if r[byte] & mask != 0 {
                buttons |= flag;
            }
        }
        let stick = |b: [usize; 3]| -> (u16, u16) {
            let x = r[b[0]] as u16 | ((r[b[1]] as u16 & 0x0F) << 8);
            let y = (r[b[1]] as u16 >> 4) | ((r[b[2]] as u16) << 4);
            (x, y)
        };
        let (lx, ly) = stick(self.left);
        let (rx, ry) = stick(self.right);
        Some(Parsed { buttons, raw: [lx, ly, rx, ry], status: r[2] })
    }

    #[inline]
    pub fn normalize(&self, raw: u16) -> f32 {
        let v = raw as f32;
        let n = if v >= self.center {
            (v - self.center) / (self.max - self.center)
        } else {
            (v - self.center) / (self.center - self.min)
        };
        n.clamp(-1.0, 1.0)
    }
}

pub fn names(mask: u32) -> Vec<&'static str> {
    BUTTON_NAMES.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, n)| *n).collect()
}
