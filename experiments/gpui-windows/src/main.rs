use gpui::{
    App, AppContext, Bounds, Context, IntoElement, ParentElement, QuitMode, Render, Styled,
    TaskExt, Window, WindowBounds, WindowOptions, div, px, rgb, size,
};
use gpui_platform::application;

struct ZoroPreview;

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
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut timeline = div().flex().flex_col().gap_3();
        for (speaker, message) in ROWS {
            timeline = timeline.child(
                div()
                    .p_3()
                    .bg(rgb(0x252b38))
                    .child(format!("{speaker}\n{message}")),
            );
        }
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
            .child("Reviewer received the objective, constraint, proposal and one note.")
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
                |_, cx| cx.new(|_| ZoroPreview),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
