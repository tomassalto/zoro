use gpui::{
    App, AppContext, Bounds, Context, InteractiveElement, IntoElement, ParentElement, QuitMode,
    Render, StatefulInteractiveElement, Styled, TaskExt, Window, WindowBounds, WindowOptions, div,
    px, rgb, size,
};
use gpui_platform::application;

struct ZoroPreview {
    show_packet: bool,
}

const REVIEWER_PACKET: &str = "Goal: prevent duplicate records.\nPinned: preserve the public API.\nProposal: check for an existing record before inserting.\nEvidence: log #1 (local only).\nReview: check concurrent writes.";

const ROWS: [(&str, &str); 4] = [
    ("You", "Prevent duplicate records. Preserve the public API."),
    (
        "Planner · simulated",
        "Check for an existing record before inserting.",
    ),
    (
        "Reviewer · simulated",
        "A unique index also protects concurrent writes.",
    ),
    ("You", "Denied the proposed edit. No file was changed."),
];

impl Render for ZoroPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut timeline = div().flex().flex_col().gap_3();
        for (speaker, message) in ROWS {
            timeline = timeline.child(
                div()
                    .p_3()
                    .bg(rgb(0x252b38))
                    .child(format!("{speaker}\n{message}")),
            );
        }
        let toggle = div()
            .id("reviewer-packet-toggle")
            .p_3()
            .bg(rgb(0x34445e))
            .cursor_pointer()
            .on_click(cx.listener(|view, _, _, cx| {
                view.show_packet = !view.show_packet;
                cx.notify();
            }))
            .child(if self.show_packet {
                "Hide reviewer packet"
            } else {
                "Show reviewer packet"
            });
        let packet = if self.show_packet {
            REVIEWER_PACKET
        } else {
            "Reviewer packet hidden"
        };
        div()
            .size_full()
            .bg(rgb(0x151923))
            .text_color(rgb(0xf5f5f7))
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child("Zoro · Offline simulation")
            .child(timeline)
            .child(toggle)
            .child(packet)
            .child("Decision · Denied")
    }
}

fn main() {
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(800.0), px(600.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(|_| ZoroPreview { show_packet: false }),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
