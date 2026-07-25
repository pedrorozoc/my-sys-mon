# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```
cargo build --workspace              # build everything
cargo run -p sysmon-app              # run the GUI
cargo build -p sysmon-core           # build the data-collection crate alone
cargo run -p sysmon-core --example cpu_probe      # per-core CPU % to console
cargo run -p sysmon-core --example full_probe     # CPU + memory + disk + network to console
cargo run -p sysmon-core --example process_probe  # top processes by CPU to console
```

There is no automated test suite. Validation is done via the `sysmon-core/examples/*` probes above and by visually comparing values against Task Manager. When changing a data-collection module (`cpu.rs`, `memory.rs`, `disk.rs`, `network.rs`, `process.rs`), run its corresponding probe (or `full_probe`/`process_probe`) before touching the UI layer.

**Environment requirements for this repo specifically:**
- Target is `x86_64-pc-windows-msvc`, which needs the MSVC linker (Visual Studio Build Tools, "Desktop development with C++" workload). Without it, `cargo build` fails at the link step, not compile step.
- If `cargo` fails downloading crates with a `CRYPT_E_NO_REVOCATION_CHECK` / schannel error, set `CARGO_HTTP_CHECK_REVOKE=false` in the environment before running cargo — this is a known issue on this network/proxy, not a real security downgrade of the dependency itself.
- Freshly built binaries can be blocked at runtime by Windows Smart App Control (`os error 4551`) if it's set to "On". This isn't fixable from code — if `cargo run` builds successfully but the process fails to launch with that error, tell the user to check Settings → Privacy & security → Windows Security → App & browser control.

## Architecture

Two-crate Cargo workspace. `sysmon-core` does all data collection and has zero UI dependencies; `sysmon-app` is the `egui`/`eframe` GUI and depends on `sysmon-core`.

### `sysmon-core` — data collection

Each metric has its own module, all using native Win32/NT APIs directly (not WMI) for low overhead and Task-Manager-equivalent accuracy:

- `cpu.rs` — `CpuSampler`: per-logical-core % via `NtQuerySystemInformation(SystemProcessorPerformanceInformation)`. Computes deltas between two samples (`busy = (Δkernel + Δuser) - Δidle`, since `KernelTime` already includes idle time).
- `memory.rs` — `query_memory()`: `GlobalMemoryStatusEx` + `GetPerformanceInfo` (psapi).
- `disk.rs` — `DiskSampler`: PDH counters on `\PhysicalDisk(_Total)\Disk Read/Write Bytes/sec`. PDH setup (`PdhOpenQueryW`/`PdhAddEnglishCounterW`) can take several seconds on first use in a session — see how `sampler.rs` builds this on a side thread so it doesn't delay the other metrics at startup.
- `network.rs` — `NetworkSampler`: `GetIfTable2` (IP Helper), summed across active non-loopback adapters, delta'd against wall-clock elapsed time.
- `process.rs` — `ProcessSampler`: **the trickiest module**. Uses `NtQuerySystemInformation(SystemProcessInformation)`, walking a linked list of `SYSTEM_PROCESS_INFORMATION` entries via `NextEntryOffset` in a growable buffer (retries on `STATUS_INFO_LENGTH_MISMATCH`). `CreateTime`/`UserTime`/`KernelTime` are **not** in the public struct definition — `winternl.h` hides them inside `Reserved1: [u8; 48]`. They're read via `i64::from_ne_bytes` at fixed offsets (documented in a comment right above `read_times()`). This layout has been stable since Windows Vista (same one Process Explorer/Process Hacker rely on) — don't "clean up" those offset reads without understanding why they're there. Also exposes `terminate(pid)` (`OpenProcess(PROCESS_TERMINATE)` + `TerminateProcess` + `CloseHandle`) — callers must have already gotten explicit user confirmation; this module does not confirm anything itself.
- `sampler.rs` — `Sampler::start()` spawns one background thread that ticks every 1000ms, calls each collector above, computes/pushes history, and publishes an immutable `SystemSnapshot` via `ArcSwap` (lock-free single-writer/multi-reader). `Sampler::latest()` is the only thing the UI calls.
- `snapshot.rs` — `SystemSnapshot` (Cpu/Memory/Disk/Network/Processes) and `History` (fixed-capacity ring buffer, `HISTORY_LEN = 60`). `processes` is `Arc<[ProcessInfo]>` specifically so cloning the whole snapshot every tick doesn't deep-copy a ~350-entry process list.

### `sysmon-app` — UI

- `app.rs` — `MonitorApp` (the `eframe::App` impl). Note the trait method is `fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)` in this egui/eframe version, **not** the older `update(&mut self, ctx: &egui::Context, ...)` — don't "fix" this back to the classic signature. Holds tab state (`Tab::Resources`/`Tab::Processes`), process table sort state, and `pending_termination: Option<(u32, String)>` which gates the confirmation modal — `sysmon_core::process::terminate()` is only ever called from inside that modal's "Finalizar" button handler.
- `ui/cpu_view.rs`, `memory_view.rs`, `disk_view.rs`, `network_view.rs` — one render function per Resources-tab section.
- `ui/process_view.rs` — the process table (`egui_extras::TableBuilder`), manual click-to-sort on header cells (`ProcessSortColumn`), returns `Some((pid, name))` up to `app.rs` when "Finalizar" is clicked on a row — it never terminates anything itself.
- `ui/plot_utils.rs` — shared `sparkline()` helper (wraps `egui_plot`) used by every history graph; pass a fixed `width` when placing it inside an `egui::Grid` (e.g. the CPU per-core grid), otherwise the last grid column stretches and the sparklines end up different sizes.
- Repaint is throttled to the 1Hz sampling rate (`ctx.request_repaint_after(200ms)`), not full display refresh rate — intentional, keeps the app's own CPU/battery footprint low.

### Windows API version note

`windows` crate is pinned to `0.62` in `crates/sysmon-core/Cargo.toml`. Docs at `microsoft.github.io/windows-docs-rs` always reflect the latest crate version, which may be ahead of what's pinned — when adding new Win32/Wdk bindings, check the signature actually compiles against the pinned version rather than trusting docs verbatim (this project hit exactly this mismatch once with PDH types on an earlier `0.58` pin).
