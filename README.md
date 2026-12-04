<p align="center">
  <img src="voyee-port-rs/src-tauri/icons/icon.png" width="128" alt="Voyee Port logo" />
</p>

<h1 align="center">Voyee Port</h1>

<p align="center">
  Use the <b>Voyee S08</b> controller on Windows over <b>Bluetooth</b>.<br/>
  Voyee Port reads the controller directly and presents it to games as an <b>Xbox 360 controller</b>.
</p>

<p align="center">
  <img src="docs/screenshot.png" width="820" alt="Voyee Port overview screen" />
</p>

---

## Why this exists

The Voyee S08 works on Windows over **USB-C** and on **Android** over Bluetooth. When you pair it with a Windows PC over Bluetooth, it connects, but **no input reaches games**.

Over Bluetooth the S08 identifies itself as a Nintendo **"Pro Controller"** (`VID 057E`, `PID 2009`). It sends 64-byte input reports (ID `0x30`) about 60–67 times a second. Windows has no driver that understands that format, so the input is ignored.

Voyee Port reads those raw reports, decodes them with a button map **measured from a real S08**, and feeds a virtual **Xbox 360 controller** through [ViGEmBus](https://github.com/nefarius/ViGEmBus). Every game that supports XInput / Xbox controllers then works as normal. It's the same approach DS4Windows uses for PlayStation controllers.

## Supported controller

| | |
|---|---|
| **Controller** | **Voyee S08** wireless controller |
| **Connection** | Bluetooth, paired with Windows. It shows up as **"Pro Controller"**. |
| **Reports as** | `Nintendo / Wireless Gamepad`, VID `0x057E`, PID `0x2009`, report ID `0x30` |
| **USB-C** | Not needed. Windows already supports the S08 over the cable. |

> This app was built and tested with the **Voyee S08 only**. Other controllers that pair as a "Pro Controller" *may* work if they use the same report layout, but that hasn't been tested.

## Tested on

| Component | Version |
|---|---|
| OS | Windows 11 Pro 25H2 (build 26200), x64 |
| Bluetooth adapter | MediaTek Bluetooth Adapter (MT7921 combo card) |
| Virtual gamepad driver | ViGEmBus 1.17.333.0 |
| WebView2 Runtime | 158.0.4370 |
| Controller | Voyee S08 over Bluetooth (Pro Controller mode) |
| Measured input rate | ~67 Hz (15 ms report interval) |

## Features

- **Bluetooth → Xbox 360 bridge** with a dedicated high-priority input thread. Each report goes straight from HID read to parse to virtual pad update, so the app adds well under a millisecond of delay.
- **Live dashboard**: connection, battery level, input report interval, and processing latency measured on your machine.
- **Live input view** of every button and both sticks, plus a raw report hex dump.
- **Stick tuning**: per-stick inner deadzone, a shared outer deadzone, and a live preview.
- **Button mapping options**: swap A/B and X/Y (map by position instead of printed label), and choose what the Capture button sends.
- **Battery level** in the app and in the tray tooltip.
- **Runs from the system tray**: minimize or close to the tray, start minimized, start with Windows.
- **Handles disconnects cleanly**:
  - The virtual pad only appears when the controller actually sends input.
  - If the controller goes quiet, all inputs are released within 2 s.
  - The pad is removed once after 10 s of silence, so there are no repeated Windows connect/disconnect sounds.
- **Single instance**: launching it twice just brings the existing window forward.

## Installation

1. **Install ViGEmBus** (the virtual gamepad driver) from its [releases page](https://github.com/nefarius/ViGEmBus/releases) and reboot if asked.
2. **Download** `VoyeePort-1.0.0-windows-x64.zip` from [Releases](https://github.com/osm-zrl/VoyeeS08Port/releases) and extract it anywhere. No installer is needed.
3. **Pair the S08** in *Settings → Bluetooth & devices → Add device*. It appears as **Pro Controller**.
4. **Run `Voyee Port.exe`.** The dot in the status bar turns on and Overview shows *Ready*.
5. Optional: check the virtual pad with **Open Windows Controller Test** in the sidebar.

WebView2 is built into Windows 11. On Windows 10, install the [Evergreen WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if the window stays blank.

## Button mapping

Each entry below was measured from the S08's own Bluetooth reports. A guided wizard recorded each control while it was held and compared it with the controller at rest.

| Voyee S08 | Report signal | Xbox 360 output |
|---|---|---|
| A / B / X / Y | byte 3, bits 3 / 2 / 1 / 0 | A / B / X / Y *(optional position swap)* |
| L / R | byte 5 bit 6 / byte 3 bit 6 | LB / RB |
| ZL / ZR | byte 5 bit 7 / byte 3 bit 7 | LT / RT (0 or 255) |
| − / + | byte 4, bits 0 / 1 | Back / Start |
| Home | byte 4 bit 4 | Guide |
| Capture | byte 4 bit 5 | configurable: none / Guide / Back / Start |
| L3 / R3 | byte 4, bits 3 / 2 | Left / right stick click |
| D-pad ↓ ↑ → ← | byte 5, bits 0 / 1 / 2 / 3 | D-pad |
| Left stick | bytes 6–8, 12-bit X/Y | Left stick (with deadzone) |
| Right stick | bytes 9–11, 12-bit X/Y | Right stick (with deadzone) |
| Battery | byte 2, high nibble | shown in the app and tray |

The full layout is in [`voyee-port-rs/src-tauri/voyee_s08_map.json`](voyee-port-rs/src-tauri/voyee_s08_map.json) and is built into the app.

## Known limitations

- **Triggers are digital.** In Bluetooth Pro Controller mode, the S08 only sends an on/off bit for ZL/ZR. A slow-squeeze capture confirmed there's no analog value, so LT/RT jump from 0 to full. The point where the press registers is set by the controller's hardware.
- **M1 / M2 back buttons** are reported by the controller as L / R, so they always act as LB / RB.
- **Battery** is reported in 25% steps (5 levels). The charging flag is decoded but hasn't been confirmed on hardware.
- **Not supported yet:** rumble, gyro/motion, more than one S08 at a time.
- If a game sees both the S08 and the virtual pad, hide the original device with [HidHide](https://github.com/nefarius/HidHide).

## Building from source

Requirements:
- [Rust](https://rustup.rs/) (stable, MSVC toolchain)
- Visual Studio 2022 Build Tools with the *Desktop development with C++* workload
- Windows 10/11 with WebView2

No Node.js or bundler is needed; the UI is plain HTML/CSS/JS.

```powershell
git clone https://github.com/osm-zrl/VoyeeS08Port.git
cd VoyeeS08Port\voyee-port-rs\src-tauri
cargo build --release
```

The output is `target\release\voyee-port.exe`, a single self-contained exe with the UI embedded.

### Project layout

```
voyee-port-rs/
├─ src-tauri/
│  ├─ src/main.rs          app setup, tray, window controls, commands
│  ├─ src/bridge.rs        HID read → parse → ViGEm update (high-priority thread), pad lifecycle
│  ├─ src/map.rs           report layout, compiled in from voyee_s08_map.json
│  ├─ src/settings.rs      %APPDATA%\VoyeePort\settings.json, Start with Windows (HKCU Run key)
│  ├─ voyee_s08_map.json   measured S08 button/stick layout
│  ├─ icons/               app icon
│  └─ tauri.conf.json
└─ ui/                     index.html, style.css, app.js
```

## Disclaimer

Voyee Port is an independent community project. It isn't affiliated with, endorsed by, or sponsored by Voyee, Nintendo or Microsoft. "Voyee", "Nintendo", "Pro Controller", "Xbox" and related names and logos are trademarks of their respective owners and are used here only to describe compatibility.

## License

[MIT](LICENSE) © 2026 osm-zrl
