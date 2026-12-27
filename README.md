# ActiveScreen (Rust)

Rust port of `src/ActiveScreen.cs` (v1.14.0.0) from `ZhangSan-CN/active-screen`.
Behavior, registry keys, mutex name, injected-input marker, log format and
external integrations follow `repo/docs/RUST_REFACTORING_PLAN.md`.

## Layout

```text
Cargo.toml                  workspace manifest (Dependi reads this)
Cargo.lock                  committed lockfile
rust-toolchain.toml         stable toolchain, rustfmt + clippy
.cargo/config.toml          x86_64-pc-windows-msvc target
crates/
  activescreen-core/        pure logic, unit-testable on any OS
    keys.rs                 VK constants, swallowed-key table, elevated cache
    mru.rs                  MRU ordering and pruning
    layout.rs               switcher layout, highlight/fade interpolation
    config.rs               settings names, touchpad three-state rules
    log_rotate.rs           64 KB half-truncation policy
  activescreen/             Windows tray executable (bin name: ActiveScreen)
    src/main.rs             single instance mutex, PerMonitorV2 DPI, args
    src/app.rs              hidden message window, timers, event dispatch
    src/tray.rs             drawn 32x32 tray icon and context menu
    src/settings.rs         HKCU settings + Run key autostart
    src/logging.rs          %LOCALAPPDATA%\ActiveScreen\activescreen.log
    src/input.rs            WH_KEYBOARD_LL thread, state machine, event queue
    src/start_launcher.rs   UIA StartButton click, fast/careful paths, retry
    src/switcher/           Alt+Tab panel: controller, MRU tracker, icons, UI
    src/integrations/       Windhawk tasks, PowerToys, touchpad swipes
    src/platform/           raw Win32 FFI + small safe wrappers
build.cmd                   cargo build --release + copy to dist\ActiveScreen.exe
```

## Build and verify

```cmd
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
build.cmd
```

`build.cmd` produces `dist\ActiveScreen.exe`. Development aid:
`ActiveScreen.exe --force-single-monitor` (or `ACTIVESCREEN_FORCE_SINGLE_MONITOR=1`)
behaves as if only one monitor were connected.

## Dependencies and Dependi

The workspace has **no third-party crate dependencies**: all Win32/COM/UIA
bindings are declared as raw `extern "system"` FFI in
`crates/activescreen/src/platform/`, and JSON/regex/time formatting are done
with small in-tree helpers. `Cargo.toml` is therefore Dependi-ready as-is
(Dependi reads the manifest and lockfile; nothing to update today). When
crates are added later, declare explicit semver requirements under
`[workspace.dependencies]` and reference them with `workspace = true`; do not
use `*` or git sources.

## Installer scripts

`setup.ps1`, `windhawk-tasks.ps1` and `windhawk/task-view-on-cursor-monitor.wh.cpp`
are the original installer/scheduled-task helpers and Windhawk mod, kept
unchanged. They consume `dist\ActiveScreen.exe` produced by `build.cmd`; the
Rust binary keeps their contracts (task names, HKLM markers, install path).
Run `setup.ps1` as documented for the original project (options `-SkipTaskbar`,
`-SkipWindhawk`, `-Uninstall`).
