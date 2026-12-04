# Changelog

## [1.0.0] - 2026-12-04

First public release.

### Added
- Bluetooth bridge for the **Voyee S08** (Pro Controller mode, `057E:2009`) to a virtual **Xbox 360** controller through ViGEmBus.
- Button and stick layout measured from real S08 reports: all face buttons, D-pad, L/R, ZL/ZR, −/+, Home, Capture, L3/R3 and both 12-bit sticks.
- Dedicated high-priority input thread; the time from report to virtual pad update is measured and shown in the app.
- Dashboard with connection status, battery level (5 steps), report interval and processing latency.
- Live Input view, Stick Tuning (inner and outer deadzones), Button Mapping (A/B–X/Y swap, Capture action) and Device Details with a raw report view.
- System tray: minimize or close to tray, tooltip with battery level, Show / Stop service / Quit menu.
- Settings: start minimized, start with Windows.
- Single-instance guard.
- Clean disconnect handling:
  - The virtual pad appears only when the controller actually sends input.
  - Inputs are released after 2 s of silence.
  - The pad is removed once after a 10 s grace period, so there's no repeating connect/disconnect sound.

### Known limitations
- ZL/ZR are digital in Bluetooth Pro Controller mode (confirmed by capture).
- M1/M2 back buttons mirror L/R (done inside the controller).
- No rumble, gyro, or multi-controller support yet.

[1.0.0]: https://github.com/osm-zrl/VoyeeS08Port/releases/tag/v1.0.0
