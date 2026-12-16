# Desktop research · 16 December 2026

The findings below come from documentation. No local builds or performance comparisons have been run.

| Candidate | Evidence | Main uncertainty |
| --- | --- | --- |
| Rust + GPUI | [GPUI](https://github.com/zed-industries/gpui) is Apache-2.0 and documents native Windows support. [Windows setup](https://gpui.rs/docs/platforms/windows/) describes MSVC and Windows SDK requirements. [GPUI](https://gpui.rs/) exposes AccessKit semantics. | API evolution, compiler compatibility and actual Narrator behavior with custom controls. |
| GPUI Kit | [Longbridge](https://github.com/longbridge/gpui-kit) documents variable-height virtual lists, editing, Markdown, highlighting and accessibility. Its software uses Apache-2.0. | Verify compatible versions, text selection during streaming and incremental layout cost. |
| Rust + Iced | [Iced](https://github.com/iced-rs/iced) uses MIT and describes itself as experimental. Its [widgets](https://docs.rs/iced/latest/iced/widget/index.html) include Markdown and text editing. | Check large variable-height histories and [accessibility work](https://github.com/iced-rs/iced/issues/552) against the same fixture. |
| Tauri + Rust + React | [Tauri on Windows](https://v2.tauri.app/reference/webview-versions/) uses WebView2. | Additional process accounting and frontend tooling. Requires a documented native blocker and owner approval. |

[Zed for Windows](https://zed.dev/windows) is a rendering reference and optional editor. [Discord Phoenix](https://discord.com/blog/discord-patch-notes-december-14-2026) motivates measuring idle usage. Neither product supplies Agent Studio benchmark results.

## Prototype checklist

Use accented Spanish, emoji, IME composition, undo, paste and keyboard-only approval. Test at 100%, 125%, 150% and 200% scaling. Stream incomplete Markdown fences while reading an older message. Verify scroll anchoring, copy accuracy, focus restoration and Narrator announcements. Record failures with the exact framework, compiler, Windows build and GPU driver. Recheck dependency compatibility before selecting versions.
