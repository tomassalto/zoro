# GPUI Windows spike

This crate is isolated from the Zoro workspace. It has no AI provider, credentials, network calls or project data. Run `cargo run --manifest-path experiments/gpui-windows/Cargo.toml --frozen` from the repository root to open the minimal native window.

## Evidence · 18 December 2026

- GPUI and gpui_platform were pinned to 0.3.0 with a separate lockfile. Cargo resolved 580 packages for Rust 1.100.1.
- `cargo check` completed in 2 minutes 8 seconds on the first local build. `cargo build` completed in 1 minute 31 seconds. These are single first-build observations, not benchmarks.
- The debug executable was 34,273,792 bytes. A launched process stayed alive for three seconds. The shell reported no main window handle, so visible rendering has not been verified.
- Keyboard input, IME, Narrator, text editing, Markdown, 10,000 variable-height rows and release-build performance remain untested.

The next experiment should display the offline transcript and verify a visible window interactively. Record the Windows build, GPU driver, scale and focus behavior before making a framework decision.

The current view also has a clickable control that toggles a fixed synthetic reviewer packet. It compiles locally. Keyboard activation, screen reader semantics and visible behavior have not been observed. The displayed packet is a fixture string and is not yet loaded from `zoro-core`.
