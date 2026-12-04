//! Bluetooth HID -> virtual Xbox 360 bridge. Runs on its own high-priority thread:
//! blocking HID read -> parse -> ViGEm update, with nothing else on the hot path.
use crate::map::{btn, Layout, Parsed};
use crate::settings::Settings;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};

#[derive(Clone, Serialize, Default)]
pub struct Snapshot {
    pub connected: bool,
    pub status: String,
    pub pad_active: bool,
    pub pad_error: Option<String>,
    /// XInput player slot (1-4) of the virtual pad
    pub pad_slot: Option<u32>,
    #[serde(skip)]
    pub buttons_mask: u32,
    pub raw: [u16; 4],
    /// stick output after deadzone, -1..1 (lx, ly, rx, ry)
    pub sticks: [f32; 4],
    pub status_byte: u8,
    /// 0..=4 (empty, critical, low, medium, full) from the high nibble of status byte
    pub battery_level: Option<u8>,
    pub battery_pct: Option<u8>,
    pub charging: bool,
    pub hz: f32,
    pub interval_ms: f32,
    /// time from report received -> virtual pad updated (microseconds)
    pub proc_us_avg: f32,
    pub proc_us_max: f32,
    pub reports: u64,
    pub product: String,
    pub manufacturer: String,
    pub last_report: String,
}

pub struct Shared {
    pub settings: RwLock<Settings>,
    pub snap: Mutex<Snapshot>,
    pub service_on: AtomicBool,
    pub quit: AtomicBool,
}

impl Shared {
    fn set<F: FnOnce(&mut Snapshot)>(&self, f: F) {
        if let Ok(mut s) = self.snap.lock() {
            f(&mut s);
        }
    }
}

struct Pad {
    target: Xbox360Wired<Client>,
    last: XGamepad,
    slot: Option<u32>,
}

/// A fresh ViGEm pad shows junk stick values in XInput until a report that actually
/// differs is delivered (measured on this PC). Nudge, zero, then read it back through
/// XInput and repeat until the sticks really read 0.
fn settle(target: &mut Xbox360Wired<Client>, slot: Option<u32>) -> bool {
    use windows_sys::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_STATE};
    let nudge = XGamepad { thumb_lx: 1, thumb_ly: 1, ..Default::default() };
    let zero = XGamepad::default();
    for _ in 0..20 {
        let _ = target.update(&nudge);
        std::thread::sleep(Duration::from_millis(15));
        let _ = target.update(&zero);
        std::thread::sleep(Duration::from_millis(15));
        let Some(i) = slot else { return false };
        let mut st: XINPUT_STATE = unsafe { std::mem::zeroed() };
        if unsafe { XInputGetState(i, &mut st) } == 0 {
            let g = st.Gamepad;
            if g.sThumbLX == 0 && g.sThumbLY == 0 && g.sThumbRX == 0 && g.sThumbRY == 0 && g.wButtons == 0 {
                return true;
            }
        }
    }
    false
}

impl Pad {
    fn new() -> Result<Pad, String> {
        let client = Client::connect().map_err(|e| format!("ViGEmBus not available: {e}"))?;
        let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
        target.plugin().map_err(|e| format!("could not plug in virtual pad: {e}"))?;
        target.wait_ready().map_err(|e| format!("virtual pad not ready: {e}"))?;
        // Windows' XInput driver attaches a moment after the bus says "ready"; the user
        // index only becomes available once it has. Updates sent before that are lost.
        let mut slot = None;
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(3) {
            if let Ok(i) = target.get_user_index() {
                slot = Some(i);
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let zero = XGamepad::default();
        settle(&mut target, slot);
        Ok(Pad { target, last: zero, slot })
    }

    #[inline]
    fn send(&mut self, g: &XGamepad) -> bool {
        if *g == self.last {
            return false;
        }
        let _ = self.target.update(g);
        self.last = *g;
        true
    }

    fn release_all(&mut self) {
        self.send(&XGamepad::default());
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        let _ = self.target.unplug();
    }
}

#[inline]
fn deadzone(x: f32, y: f32, inner: f32, outer: f32) -> (f32, f32) {
    let mag = (x * x + y * y).sqrt();
    if mag <= inner {
        return (0.0, 0.0);
    }
    let scaled = ((mag - inner) / (1.0 - outer - inner).max(1e-6)).min(1.0);
    (x / mag * scaled, y / mag * scaled)
}

#[inline]
fn to_i16(v: f32) -> i16 {
    (v * 32767.0).round().clamp(-32768.0, 32767.0) as i16
}

#[inline]
fn build(p: &Parsed, s: &Settings, l: &Layout) -> (XGamepad, [f32; 4]) {
    let mut b = p.buttons;
    if s.swap_ab_xy {
        let (a, bb, x, y) = (b & btn::A, b & btn::B, b & btn::X, b & btn::Y);
        b &= !(btn::A | btn::B | btn::X | btn::Y);
        if a != 0 { b |= btn::B; }
        if bb != 0 { b |= btn::A; }
        if x != 0 { b |= btn::Y; }
        if y != 0 { b |= btn::X; }
    }
    const MAP: [(u32, u16); 15] = [
        (btn::A, XButtons::A),
        (btn::B, XButtons::B),
        (btn::X, XButtons::X),
        (btn::Y, XButtons::Y),
        (btn::L, XButtons::LB),
        (btn::R, XButtons::RB),
        (btn::MINUS, XButtons::BACK),
        (btn::PLUS, XButtons::START),
        (btn::HOME, XButtons::GUIDE),
        (btn::L3, XButtons::LTHUMB),
        (btn::R3, XButtons::RTHUMB),
        (btn::UP, XButtons::UP),
        (btn::DOWN, XButtons::DOWN),
        (btn::LEFT, XButtons::LEFT),
        (btn::RIGHT, XButtons::RIGHT),
    ];
    let mut raw = 0u16;
    for (f, x) in MAP {
        if b & f != 0 {
            raw |= x;
        }
    }
    if b & btn::CAPTURE != 0 {
        raw |= match s.capture_action.as_str() {
            "guide" => XButtons::GUIDE,
            "back" => XButtons::BACK,
            "start" => XButtons::START,
            _ => 0,
        };
    }
    let (lx, ly) = deadzone(l.normalize(p.raw[0]), l.normalize(p.raw[1]), s.deadzone_left, s.outer_deadzone);
    let (rx, ry) = deadzone(l.normalize(p.raw[2]), l.normalize(p.raw[3]), s.deadzone_right, s.outer_deadzone);
    let g = XGamepad {
        buttons: XButtons { raw },
        left_trigger: if b & btn::ZL != 0 { 255 } else { 0 },
        right_trigger: if b & btn::ZR != 0 { 255 } else { 0 },
        thumb_lx: to_i16(lx),
        thumb_ly: to_i16(ly),
        thumb_rx: to_i16(rx),
        thumb_ry: to_i16(ry),
    };
    (g, [lx, ly, rx, ry])
}

fn raise_priority() {
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
    }
}

/// No data for this long: release every input on the virtual pad (nothing stays held).
const STALE: Duration = Duration::from_secs(2);
/// No data for this long: reopen the HID handle (recovers a stale handle after a BT reconnect).
/// Reopening never touches the virtual pad.
const REOPEN: Duration = Duration::from_secs(6);
/// No data for this long: remove the virtual pad, once. Short Bluetooth dropouts inside this
/// window keep the same pad, so games and Windows never see a disconnect/reconnect.
const PAD_GRACE: Duration = Duration::from_secs(10);

const MSG_NOT_PAIRED: &str = "Controller not found. Pair it over Bluetooth (Pro Controller mode).";
const MSG_SILENT: &str = "Controller is off or out of range. Turn it on to connect.";

/// Plug in the virtual pad. Only called after the controller has actually sent input.
/// Returns true if a pad was created by this call.
fn create_pad(shared: &Shared, pad: &mut Option<Pad>, last_err: &mut Instant) -> bool {
    if pad.is_some() || last_err.elapsed() < Duration::from_secs(3) {
        return false; // already there, or the driver just failed: don't hammer it
    }
    match Pad::new() {
        Ok(p) => {
            let slot = p.slot;
            *pad = Some(p);
            shared.set(|s| {
                s.pad_active = true;
                s.pad_error = None;
                s.pad_slot = slot.map(|i| i + 1);
            });
            true
        }
        Err(e) => {
            *last_err = Instant::now();
            shared.set(|s| {
                s.pad_active = false;
                s.pad_error = Some(e);
            });
            false
        }
    }
}

fn remove_pad(shared: &Shared, pad: &mut Option<Pad>) {
    if pad.take().is_some() {
        shared.set(|s| {
            s.pad_active = false;
            s.pad_slot = None;
        });
    }
}

/// Remove the pad if output is turned off, or the controller has been silent past the grace period.
fn retire_pad(shared: &Shared, pad: &mut Option<Pad>, want: bool, last_input: Option<Instant>) {
    let silent = last_input.map_or(true, |t| t.elapsed() > PAD_GRACE);
    if pad.is_some() && (!want || silent) {
        remove_pad(shared, pad);
    }
}

fn set_waiting(shared: &Shared, status: &str) {
    shared.set(|s| {
        s.connected = false;
        s.hz = 0.0;
        s.buttons_mask = 0;
        s.battery_level = None;
        s.battery_pct = None;
        s.charging = false;
        s.status = status.into();
    });
}

pub fn run(shared: Arc<Shared>, layout: Layout) {
    raise_priority();
    let api = loop {
        match hidapi::HidApi::new() {
            Ok(a) => break a,
            Err(e) => {
                shared.set(|s| s.status = format!("HID error: {e}"));
                if shared.quit.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    };
    let mut pad: Option<Pad> = None;
    let mut pad_err = Instant::now() - Duration::from_secs(10);
    // When the controller last sent a valid input report. Lives outside the device handle,
    // so reopening the handle doesn't reset it.
    let mut last_input: Option<Instant> = None;

    while !shared.quit.load(Ordering::Relaxed) {
        let want = shared.settings.read().unwrap().enabled;
        if !shared.service_on.load(Ordering::Relaxed) {
            remove_pad(&shared, &mut pad);
            last_input = None;
            set_waiting(&shared, "Service stopped");
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        retire_pad(&shared, &mut pad, want, last_input);

        // A paired Bluetooth controller usually stays "openable" even while it is switched off,
        // so a successful open means nothing by itself: only real input reports count.
        let dev = match api.open(layout.vid, layout.pid) {
            Ok(d) => d,
            Err(_) => {
                set_waiting(&shared, MSG_NOT_PAIRED);
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
        };
        let product = dev.get_product_string().ok().flatten().unwrap_or_default();
        let manufacturer = dev.get_manufacturer_string().ok().flatten().unwrap_or_default();
        shared.set(|s| {
            s.product = product.clone();
            s.manufacturer = manufacturer.clone();
        });
        let mut live = last_input.map_or(false, |t| t.elapsed() < STALE);
        if !live {
            set_waiting(&shared, MSG_SILENT);
        }

        let opened = Instant::now();
        let mut buf = [0u8; 64];
        let mut window_start = Instant::now();
        let (mut count, mut proc_sum, mut proc_n, mut proc_max) = (0u32, 0f32, 0u32, 0f32);

        loop {
            if shared.quit.load(Ordering::Relaxed) || !shared.service_on.load(Ordering::Relaxed) {
                break;
            }
            let settings = shared.settings.read().unwrap().clone();
            if !settings.enabled {
                remove_pad(&shared, &mut pad);
            }

            match dev.read_timeout(&mut buf, 250) {
                Ok(n) if n > 0 => {
                    let t0 = Instant::now();
                    let Some(p) = layout.parse(&buf[..n]) else { continue };
                    last_input = Some(t0);
                    // first real input after (re)connecting: this is when the pad appears
                    let fresh = settings.enabled && pad.is_none() && create_pad(&shared, &mut pad, &mut pad_err);
                    let (g, sticks) = build(&p, &settings, &layout);
                    let sent = pad.as_mut().map(|pd| pd.send(&g)).unwrap_or(false);
                    let dt = t0.elapsed().as_secs_f32() * 1e6;
                    // ---- hot path ends here; the rest is bookkeeping for the UI ----
                    if sent && !fresh {
                        proc_sum += dt;
                        proc_n += 1;
                        proc_max = proc_max.max(dt);
                    }
                    count += 1;
                    let hi = p.status >> 4;
                    let hex: String = buf[..n].iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
                    let now = Instant::now();
                    let roll = now.duration_since(window_start) >= Duration::from_secs(1);
                    let became_live = !live;
                    shared.set(|s| {
                        if became_live {
                            s.connected = true;
                            s.status = "Connected".into();
                        }
                        s.buttons_mask = p.buttons;
                        s.raw = p.raw;
                        s.sticks = sticks;
                        s.status_byte = p.status;
                        s.battery_level = Some((hi >> 1).min(4));
                        s.battery_pct = Some((hi >> 1).min(4) * 25);
                        s.charging = hi & 1 == 1;
                        s.reports += 1;
                        s.last_report = hex;
                        if roll {
                            let secs = now.duration_since(window_start).as_secs_f32();
                            s.hz = count as f32 / secs;
                            s.interval_ms = if count > 0 { secs * 1000.0 / count as f32 } else { 0.0 };
                            if proc_n > 0 {
                                s.proc_us_avg = proc_sum / proc_n as f32;
                                s.proc_us_max = proc_max;
                            }
                        }
                    });
                    live = true;
                    if roll {
                        window_start = now;
                        count = 0;
                        proc_sum = 0.0;
                        proc_n = 0;
                        proc_max = 0.0;
                    }
                }
                Ok(_) => {
                    // silence since the last real input (or since opening, if none came yet)
                    let quiet = last_input.map_or(opened.elapsed(), |t| t.elapsed());
                    if live && last_input.map_or(true, |t| t.elapsed() > STALE) {
                        live = false;
                        if let Some(pd) = pad.as_mut() {
                            pd.release_all();
                        }
                        set_waiting(&shared, MSG_SILENT);
                    }
                    retire_pad(&shared, &mut pad, settings.enabled, last_input);
                    if quiet > REOPEN && opened.elapsed() > REOPEN {
                        break; // reopen the handle; the virtual pad is left alone
                    }
                }
                Err(_) => break,
            }
        }
        drop(dev);
        if let Some(pd) = pad.as_mut() {
            pd.release_all();
        }
        if last_input.map_or(true, |t| t.elapsed() > STALE) {
            set_waiting(&shared, MSG_SILENT);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    drop(pad);
}
