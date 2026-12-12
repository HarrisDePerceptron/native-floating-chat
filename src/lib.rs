use nsh_core::element::{ImageSrc, dynamic, input, svg};
use nsh_core::prelude::*;
use nsh_core::{
    PointerEvents,
    desktop::{
        SizeToContent, WindowAttributes, WindowFrame, WindowFrameStyle, WindowLevel,
        WindowPointerEvents, WindowPosition,
    },
    element::desktop::{current_window, displays, window},
};

const BUTTON_SIZE: f32 = 56.0;
const PANEL_WIDTH: f32 = 340.0;
const PANEL_HEIGHT: f32 = 390.0;
const PANEL_GAP: f32 = 12.0;

#[native_module("float-chat/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

fn set_open(open: Signal<bool>, visible: bool) {
    if open.get() == visible {
        return;
    }
    open.set(visible);
    let (width, height) = if visible {
        (PANEL_WIDTH, BUTTON_SIZE + PANEL_GAP + PANEL_HEIGHT)
    } else {
        (BUTTON_SIZE, BUTTON_SIZE)
    };
    let window = current_window();
    let mut frame = WindowFrame {
        width: Some(px(width)),
        height: Some(px(height)),
        ..Default::default()
    };
    if visible
        && let Some(state) = window.state()
        && let Some(display) = displays()
            .into_iter()
            .find(|display| Some(display.id) == state.display)
    {
        let work = display.visible_bounds;
        frame.x = Some(
            state
                .bounds
                .origin
                .x
                .min(work.origin.x + (work.size.width - px(width)).max(px(0.0))),
        );
        frame.y = Some(
            state
                .bounds
                .origin
                .y
                .min(work.origin.y + (work.size.height - px(height)).max(px(0.0))),
        );
    }
    window.set_bounds(frame);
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
            .w(px(PANEL_WIDTH))
            .h(px(PANEL_HEIGHT))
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
                .w(px(BUTTON_SIZE))
                .h(px(BUTTON_SIZE))
                .items_center()
                .justify_center()
                .rounded(px(28.0))
                .bg(rgb(0x314fd4))
                .text_color(rgb(0xffffff))
                .on_press(move || set_open(open, !open.get()))
                .accessible(true).label("Toggle chat")
                .child(view().window_drag(true).w(px(BUTTON_SIZE)).h(px(BUTTON_SIZE)).items_center().justify_center().child(svg(ImageSrc::svg_markup(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M20.5 11.5a8.5 8.5 0 0 1-8.5 8.5 9 9 0 0 1-3.6-.75L4 20.5l1.25-4.4a8.5 8.5 0 1 1 15.25-4.6Z" fill="none" stroke="white" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/><path d="M8.5 11.5h7" stroke="white" stroke-width="1.8" stroke-linecap="round"/></svg>"#,
                )).w(px(24.0)).h(px(24.0)).pointer_events(PointerEvents::None)))
    };
    let mut attributes = WindowAttributes::default();
    attributes.frame = Some(WindowFrameStyle::None);
    attributes.resizable = Some(false);
    attributes.size_to_content = Some(SizeToContent::Both);
    attributes.transparent = Some(true);
    attributes.shadow = Some(false);
    attributes.level = Some(WindowLevel::Floating);
    attributes.pointer_events = Some(WindowPointerEvents::BoxNone);
    let launcher_window = window()
        .id("main")
        .title("Float Chat")
        .default_size(Size::new(px(BUTTON_SIZE), px(BUTTON_SIZE)))
        .attributes(attributes);
    let launcher_window =
        if let Some(display) = displays().into_iter().find(|display| display.primary) {
            let work = display.visible_bounds;
            launcher_window.default_position(WindowPosition::At(Point::new(
                work.origin.x + work.size.width - px(BUTTON_SIZE + 16.0),
                work.origin.y + px(16.0),
            )))
        } else {
            launcher_window
        };
    launcher_window.content(move || {
        view()
            .items_start()
            .gap(px(PANEL_GAP))
            .pointer_events(PointerEvents::BoxNone)
            .on_key_down(move |event: &nsh_core::keyboard::KeyEvent| {
                if event.key.as_ref() == "Escape" {
                    set_open(open, false);
                }
            })
            .child(launcher())
            .child(dynamic(move || open.get().then(panel)))
    })
}
