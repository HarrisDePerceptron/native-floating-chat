use nsh_core::element::{ImageSrc, dynamic, input, svg};
use nsh_core::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub const WIDTH: i32 = 340;
pub const HEIGHT: i32 = 458;
pub const BUTTON: i32 = 56;
pub static PANEL_BELOW: AtomicBool = AtomicBool::new(false);
pub static PANEL_RIGHT: AtomicBool = AtomicBool::new(false);
pub static CHAT_OPEN: AtomicBool = AtomicBool::new(false);

#[native_module("float-chat/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

fn set_open(open: Signal<bool>, visible: bool) {
    open.set(visible);
    CHAT_OPEN.store(visible, Ordering::Relaxed);
}

#[component]
pub fn App() -> impl IntoElement {
    let open = signal(false);
    let draft = signal(String::new());
    let messages = signal(Vec::<String>::new());
    let transcript_scroll = element_ref();
    let send = move || {
        let value = draft.get();
        let message = value.trim();
        if !message.is_empty() {
            messages.update(|messages| messages.push(message.to_owned()));
            draft.set(String::new());
            transcript_scroll.scroll_to_end(false);
        }
    };

    let panel = move || {
        view()
            .w(px(340.0))
            .h(px(390.0))
            .p_4()
            .gap_3()
            .rounded(px(18.0))
            .bg(rgb(0xffffff))
            .text_color(rgb(0x162039))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(text("Float Chat").text_size(px(20.0)))
                    .child(
                        view()
                            .px_3()
                            .py_2()
                            .on_press(move || set_open(open, false))
                            .child(text("Close")),
                    ),
            )
            .child(
                scroll()
                    .flex_1()
                    .element_ref(&transcript_scroll)
                    .child(dynamic(move || {
                        let mut transcript = view()
                            .gap_3()
                            .child(text("Hi! Send a message to try the local demo."));
                        for message in messages.get() {
                            transcript = transcript
                                .child(
                                    view()
                                        .self_end()
                                        .max_w(relative(0.8))
                                        .px_3()
                                        .py_2()
                                        .rounded(px(10.0))
                                        .bg(rgb(0xe8edff))
                                        .child(text(message)),
                                )
                                .child(
                                    view()
                                        .self_start()
                                        .max_w(relative(0.8))
                                        .px_3()
                                        .py_2()
                                        .rounded(px(10.0))
                                        .bg(rgb(0xf0f2f5))
                                        .child(text("Demo reply: I received your message.")),
                                );
                        }
                        transcript
                    })),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        input()
                            .flex_1()
                            .placeholder("Write a message…")
                            .auto_focus(true)
                            .submit_behavior(nsh_core::SubmitBehavior::Submit)
                            .on_key_press(move |key: &str| {
                                if key == "Escape" {
                                    set_open(open, false);
                                }
                            })
                            .value(draft)
                            .on_change(move |value: &str| draft.set(value.to_owned()))
                            .on_submit(move |_: &str| send()),
                    )
                    .child(
                        view()
                            .px_3()
                            .py_2()
                            .rounded(px(10.0))
                            .bg(rgb(0x314fd4))
                            .text_color(rgb(0xffffff))
                            .on_press(move || send())
                            .child(text("Send")),
                    ),
            )
    };
    let launcher = move || {
        view()
                .w(px(56.0))
                .h(px(56.0))
                .items_center()
                .justify_center()
                .rounded(px(28.0))
                .bg(rgb(0x314fd4))
                .text_color(rgb(0xffffff))
                .on_press(move || set_open(open, !open.get()))
                .accessible(true).label("Toggle chat")
                .child(svg(ImageSrc::svg_markup(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M20.5 11.5a8.5 8.5 0 0 1-8.5 8.5 9 9 0 0 1-3.6-.75L4 20.5l1.25-4.4a8.5 8.5 0 1 1 15.25-4.6Z" fill="none" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.5 11.5h7" stroke="white" stroke-width="1.8" stroke-linecap="round"/></svg>"#,
                )).w(px(24.0)).h(px(24.0)))
    };
    view()
        .flex_1()
        .on_key_down(move |event: &nsh_core::keyboard::KeyEvent| {
            if event.key.as_ref() == "Escape" {
                set_open(open, false);
            }
        })
        .child(dynamic(move || {
            if !open.get() {
                return view().child(launcher());
            }
            let layout = view().flex_1().gap(px(12.0));
            let layout = if PANEL_RIGHT.load(Ordering::Relaxed) {
                layout.items_start()
            } else {
                layout.items_end()
            };
            if PANEL_BELOW.load(Ordering::Relaxed) {
                layout.child(launcher()).child(panel())
            } else {
                layout.child(panel()).child(launcher())
            }
        }))
}
