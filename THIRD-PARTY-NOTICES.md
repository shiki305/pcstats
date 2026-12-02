# Third-party notices

## PawnIO

- Driver: <https://pawnio.eu>, by namazso. Signed, scriptable kernel driver.
  Distributed by the user, installed from the vendor site; **not** redistributed
  with this project.
- Modules repository: <https://github.com/namazso/PawnIO.Modules>.
- Modules used:
  - `AMDFamily17.bin` — `crates/pawnio-modules/modules/AMDFamily17.bin`
  - `RyzenSMU.bin` — `crates/pawnio-modules/modules/RyzenSMU.bin`
- License: **LGPL-2.1**. The full text is at
  `crates/pawnio-modules/third_party/COPYING`, and the Pawn source for
  `AMDFamily17` is at `crates/pawnio-modules/third_party/AMDFamily17.p`.
- Source tag: `PawnIO.Modules` release `0.2.12` (published 2026-11-17).
- These `.bin` files are redistributed unmodified, as the LGPL permits.

## risemode-temp

- <https://github.com/Jaimedsf/risemode-temp>, MIT.
- The `kernel32` binding pattern in `crates/pawnio/src/win.rs` (the `wide`
  helper, `load_library`, and the generic `symbol` resolver) and the overall
  shape of the module client in `crates/pawnio/src/lib.rs` are adapted from its
  `src/win.rs` and `src/pawnio.rs`.

## LibreHardwareMonitor

- <https://github.com/LibreHardwareMonitor/LibreHardwareMonitor>, MPL-2.0.
- The `Tctl`/`Tdie` decode in `crates/sensor-ryzen/src/lib.rs` (the register
  address, the 0.125 °C resolution, the range-select and `TJ_SEL` flag handling
  and the 49 °C correction) follows the logic in
  `LibreHardwareMonitorLib/Hardware/Cpu/Amd17Cpu.cs`. The MSR decodes there
  (clock from `MSR_HARDWARE_PSTATE_STATUS`, VID to volts, and package energy
  from `MSR_PKG_ENERGY_STAT` with the `0.5^ESU` unit) follow the same file. No
  code was copied; the register facts are reimplemented from that reference.

## egui / eframe

- <https://github.com/emilk/egui>, MIT OR Apache-2.0. Used here under the MIT
  option.
- Draws the window in `crates/pc-monitor`.

## nvml-wrapper

- <https://github.com/Cldfire/nvml-wrapper>, MIT.
- Safe bindings over `nvml.dll`, used in `crates/sensor-nvml` (readings and the
  power-limit ceiling).

## egui_plot

- <https://github.com/emilk/egui_plot>, MIT OR Apache-2.0. Used here under the
  MIT option.
- Draws the history charts in `crates/pc-monitor`.

## raw-window-handle

- <https://github.com/rust-windowing/raw-window-handle>, MIT OR Apache-2.0.
- Used here under the MIT option.
- Carries the OS window handle from eframe to the overlay bounds check in
  `crates/pc-monitor/src/screen.rs`.

## Windows APIs

- The bindings for PawnIO, the MSRs, the PDH counters, `GlobalMemoryStatusEx`,
  the overlay window, the native menu, the global hotkey and the notification
  area are written by hand in this project (`crates/pawnio/src/win.rs`,
  `crates/sensor-cpu-use`, `crates/sensor-memory`,
  `crates/pc-monitor/src/{screen,menu,hotkey,tray}.rs`). No third-party Windows
  wrapper crate is used; the APIs themselves are documented at
  <https://learn.microsoft.com/windows/win32/>.

## Lucide

- <https://lucide.dev>, ISC licence.
- The icon geometry vendored in `crates/lucide` (24 x 24 outlines for the
  sidebar, the overlay buttons and the settings rows) is copied from Lucide's
  SVG files and rendered by the project's own path parser and painter. No icon
  font is redistributed.
