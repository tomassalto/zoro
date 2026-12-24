mod composer;

use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, QuitMode, Render, Role, StatefulInteractiveElement, Styled, TaskExt,
    Toggled, Window, WindowBounds, WindowOptions, actions, div, px, rgb, size,
};
use gpui_platform::application;
use zoro_core::{
    context::{Item, Recipient, Scope},
    offline::{ContextLimits, Decision, Demo},
};

actions!(zoro_preview, [Tab, TabPrev, TogglePacket]);

struct ZoroPreview {
    show_packet: bool,
    focus_handle: FocusHandle,
    toggle_focus: FocusHandle,
    composer: gpui::Entity<composer::Composer>,
    story: Story,
}

struct Story {
    planner_input: String,
    proposal: String,
    reviewer_input: String,
    reviewer_reply: String,
    timeline: String,
}

fn offline_story() -> Result<Story, String> {
    let scope = Scope {
        project: 1,
        task: 1,
    };
    let reviewer = [Recipient::Reviewer];
    let history = [Item {
        scope,
        source: 1,
        revision: 1,
        recipients: &reviewer,
        text: "Synthetic concurrency note: protect the insert with a unique index.",
    }];
    let limits = ContextLimits {
        planner: 512,
        reviewer: 512,
    };
    let mut demo = Demo::start_selected(12, limits, scope, &[], &history)
        .map_err(|error| format!("start: {error:?}"))?;
    while demo
        .advance()
        .map_err(|error| format!("advance: {error:?}"))?
        .is_some()
    {}
    let preview = demo
        .preview_selected(&[1], &history)
        .map_err(|error| format!("preview: {error:?}"))?;
    let reviewer_input = preview.packet().text.clone();
    if reviewer_input.contains("PRIVATE:") {
        return Err("private log entered the reviewer packet".into());
    }
    demo.handoff_selected(&[1], &history, &preview)
        .map_err(|error| format!("handoff: {error:?}"))?;
    let request = demo
        .request_edit_selected(&[1], &history)
        .map_err(|error| format!("request: {error:?}"))?;
    demo.decide(&request, Decision::Deny)
        .map_err(|error| format!("deny: {error:?}"))?;
    let exchange = demo.exchange().ok_or("missing exchange")?;
    Ok(Story {
        planner_input: exchange.planner_input.to_owned(),
        proposal: exchange.proposal.to_owned(),
        reviewer_input,
        reviewer_reply: exchange.review.reply.clone(),
        timeline: demo.timeline(),
    })
}

impl Render for ZoroPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut timeline = div().flex().flex_col().gap_3();
        for (index, (speaker, message)) in [
            ("You", self.story.planner_input.as_str()),
            ("Planner · simulated", self.story.proposal.as_str()),
            ("Reviewer · simulated", self.story.reviewer_reply.as_str()),
            ("You", "Denied the proposed edit. No file was changed."),
        ]
        .into_iter()
        .enumerate()
        {
            timeline = timeline.child(
                div()
                    .id(index)
                    .role(Role::Paragraph)
                    .aria_label(format!("{speaker}: {message}"))
                    .p_3()
                    .bg(rgb(0x252b38))
                    .child(format!("{speaker}\n{message}")),
            );
        }
        let toggle = div()
            .id("reviewer-packet-toggle")
            .key_context("PacketToggle")
            .focusable()
            .tab_stop(true)
            .track_focus(&self.toggle_focus)
            .role(Role::Switch)
            .aria_label(if self.show_packet {
                "Hide reviewer packet"
            } else {
                "Show reviewer packet"
            })
            .aria_toggled(if self.show_packet {
                Toggled::True
            } else {
                Toggled::False
            })
            .p_3()
            .bg(rgb(0x34445e))
            .cursor_pointer()
            .on_click(cx.listener(|view, _, _, cx| {
                view.show_packet = !view.show_packet;
                cx.notify();
            }))
            .on_action(cx.listener(|view, _: &TogglePacket, _, cx| {
                view.show_packet = !view.show_packet;
                cx.notify();
            }))
            .child(if self.show_packet {
                "Hide reviewer packet"
            } else {
                "Show reviewer packet"
            });
        let packet = if self.show_packet {
            self.story.reviewer_input.clone()
        } else {
            "Reviewer packet hidden".to_owned()
        };
        div()
            .id("root")
            .role(Role::Application)
            .aria_label("Zoro offline simulation")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|view, _: &Tab, window, cx| {
                if view.composer.read(cx).focus_handle(cx).is_focused(window) {
                    window.focus(&view.toggle_focus, cx);
                } else {
                    window.focus(&view.composer.read(cx).focus_handle(cx), cx);
                }
            }))
            .on_action(cx.listener(|view, _: &TabPrev, window, cx| {
                if view.toggle_focus.is_focused(window) {
                    window.focus(&view.composer.read(cx).focus_handle(cx), cx);
                } else {
                    window.focus(&view.toggle_focus, cx);
                }
            }))
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(0x151923))
            .text_color(rgb(0xf5f5f7))
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child("Zoro · Offline simulation")
            .child("Draft · local only")
            .child(self.composer.clone())
            .child(timeline)
            .child(toggle)
            .child(
                div()
                    .id("reviewer-packet")
                    .role(Role::Paragraph)
                    .aria_label(packet.clone())
                    .child(packet),
            )
            .child("Decision · Denied")
    }
}

fn main() {
    let story = offline_story().expect("offline story must be valid");
    assert!(story.timeline.contains("Denied"));
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            cx.bind_keys([
                KeyBinding::new("tab", Tab, None),
                KeyBinding::new("shift-tab", TabPrev, None),
                KeyBinding::new("enter", TogglePacket, Some("PacketToggle")),
                KeyBinding::new("space", TogglePacket, Some("PacketToggle")),
                KeyBinding::new("enter", composer::InsertNewline, Some("ZoroComposer")),
                KeyBinding::new("backspace", composer::Backspace, Some("ZoroComposer")),
                KeyBinding::new("ctrl-v", composer::Paste, Some("ZoroComposer")),
                KeyBinding::new("left", composer::Left, Some("ZoroComposer")),
                KeyBinding::new("right", composer::Right, Some("ZoroComposer")),
                KeyBinding::new("shift-left", composer::SelectLeft, Some("ZoroComposer")),
                KeyBinding::new("shift-right", composer::SelectRight, Some("ZoroComposer")),
                KeyBinding::new("ctrl-a", composer::SelectAll, Some("ZoroComposer")),
            ]);
            let bounds = Bounds::centered(None, size(px(800.0), px(600.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |window, cx| {
                    cx.new(|cx| {
                        let focus_handle = cx.focus_handle();
                        window.focus(&focus_handle, cx);
                        ZoroPreview {
                            show_packet: false,
                            focus_handle,
                            toggle_focus: cx.focus_handle(),
                            composer: cx.new(composer::Composer::new),
                            story,
                        }
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    use super::offline_story;

    #[test]
    fn view_receives_a_denied_offline_review_without_private_log() {
        let story = offline_story().unwrap();
        assert!(
            story
                .planner_input
                .contains("Pinned: preserve the public API.")
        );
        assert!(story.reviewer_input.contains(&story.proposal));
        assert!(story.reviewer_input.contains("Synthetic concurrency note"));
        assert!(!story.reviewer_input.contains("PRIVATE:"));
        assert!(story.timeline.contains("PRIVATE:"));
        assert!(story.timeline.ends_with("Denied"));
    }
}
