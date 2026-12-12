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

#[cfg(target_os = "linux")]
mod x11_shape;

const WINDOW_TITLE: &str = "Float Chat";
const PANEL_RADIUS: f32 = 18.0;
const BUTTON_SIZE: f32 = 56.0;
const PANEL_WIDTH: f32 = 340.0;
const PANEL_HEIGHT: f32 = 390.0;
const PANEL_GAP: f32 = 12.0;
const MIN_PANEL_HEIGHT: f32 = 100.0;

#[native_module("float-chat/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    button_x: f32,
    button_y: f32,
    panel_x: f32,
    panel_y: f32,
    panel_width: f32,
    panel_height: f32,
}

impl Placement {
    fn collapsed(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            width: BUTTON_SIZE,
            height: BUTTON_SIZE,
            button_x: 0.0,
            button_y: 0.0,
            panel_x: 0.0,
            panel_y: 0.0,
            panel_width: 0.0,
            panel_height: 0.0,
        }
    }

    fn expanded(x: f32, y: f32, work: Option<Bounds<Points>>) -> Self {
        let (panel_x, panel_y, panel_width, panel_height) = if let Some(work) = work {
            let left = work.origin.x.0;
            let top = work.origin.y.0;
            let right = left + work.size.width.0;
            let bottom = top + work.size.height.0;
            let width = PANEL_WIDTH.min(work.size.width.0.max(1.0));
            let above = y - top - PANEL_GAP;
            let below = bottom - y - BUTTON_SIZE - PANEL_GAP;
            let opens_above = above >= PANEL_HEIGHT || (below < PANEL_HEIGHT && above >= below);
            let height =
                PANEL_HEIGHT.min(if opens_above { above } else { below }.max(MIN_PANEL_HEIGHT));
            let aligned_x = if x + width <= right {
                x
            } else {
                x + BUTTON_SIZE - width
            };
            (
                aligned_x.clamp(left, (right - width).max(left)),
                if opens_above {
                    y - PANEL_GAP - height
                } else {
                    y + BUTTON_SIZE + PANEL_GAP
                },
                width,
                height,
            )
        } else {
            (x, y + BUTTON_SIZE + PANEL_GAP, PANEL_WIDTH, PANEL_HEIGHT)
        };
        let left = x.min(panel_x);
        let top = y.min(panel_y);
        Self {
            x: left,
            y: top,
            width: (x + BUTTON_SIZE).max(panel_x + panel_width) - left,
            height: (y + BUTTON_SIZE).max(panel_y + panel_height) - top,
            button_x: x - left,
            button_y: y - top,
            panel_x: panel_x - left,
            panel_y: panel_y - top,
            panel_width,
            panel_height,
        }
    }
}

fn set_open(placement: Signal<Placement>, busy: Signal<bool>, visible: bool) {
    let previous = placement.get();
    if busy.get() || (previous.panel_height > 0.0) == visible {
        return;
    }
    let window = current_window();
    let state = window.state();
    let work = state
        .as_ref()
        .and_then(|state| {
            displays()
                .into_iter()
                .find(|display| Some(display.id) == state.display)
        })
        .map(|display| display.visible_bounds);
    let origin = state.as_ref().map(|state| state.bounds.origin);
    busy.set(true);
    spawn(async move {
        let calculate = move |x, y, work| {
            let x = x + previous.button_x;
            let y = y + previous.button_y;
            if visible {
                Placement::expanded(x, y, work)
            } else {
                Placement::collapsed(x, y)
            }
        };
        #[cfg(target_os = "linux")]
        let native = run_on_main_thread(move || x11_shape::prepare(calculate))
            .await
            .ok()
            .flatten();
        #[cfg(not(target_os = "linux"))]
        let native: Option<Placement> = None;
        let next = native.unwrap_or_else(|| {
            let origin = origin.unwrap_or_else(|| Point::new(px(0.0), px(0.0)));
            let work = if cfg!(target_os = "linux") {
                None
            } else {
                work
            };
            calculate(origin.x.0, origin.y.0, work)
        });
        placement.set(next);
        window.set_bounds(WindowFrame {
            x: Some(px(next.x)),
            y: Some(px(next.y)),
            width: Some(px(next.width)),
            height: Some(px(next.height)),
            ..Default::default()
        });
        busy.set(false);
    });
}

#[component]
pub fn App() -> impl IntoElement {
    let placement = signal(Placement::collapsed(0.0, 0.0));
    let busy = signal(false);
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

    let panel = move |layout: Placement| {
        view()
            .w(px(layout.panel_width))
            .h(px(layout.panel_height))
            .p_4()
            .gap_3()
            .rounded(px(PANEL_RADIUS))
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
                            .on_press(move || set_open(placement, busy, false))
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
                                    set_open(placement, busy, false);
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
                .rounded(px(BUTTON_SIZE / 2.0))
                .bg(rgb(0x314fd4))
                .text_color(rgb(0xffffff))
                .on_press(move || set_open(placement, busy, placement.get().panel_height == 0.0))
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
        .title(WINDOW_TITLE)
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
        #[cfg(target_os = "linux")]
        x11_shape::install();

        view()
            .items_start()
            .gap(px(PANEL_GAP))
            .pointer_events(PointerEvents::BoxNone)
            .on_key_down(move |event: &nsh_core::keyboard::KeyEvent| {
                if event.key.as_ref() == "Escape" {
                    set_open(placement, busy, false);
                }
            })
            .child(dynamic(move || {
                let layout = placement.get();
                let button_row = view()
                    .flex_row()
                    .pointer_events(PointerEvents::BoxNone)
                    .child(
                        view()
                            .w(px(layout.button_x))
                            .pointer_events(PointerEvents::None),
                    )
                    .child(launcher());
                let panel_row = || {
                    view()
                        .flex_row()
                        .pointer_events(PointerEvents::BoxNone)
                        .child(
                            view()
                                .w(px(layout.panel_x))
                                .pointer_events(PointerEvents::None),
                        )
                        .child(panel(layout))
                };
                let content = view()
                    .items_start()
                    .gap(px(PANEL_GAP))
                    .pointer_events(PointerEvents::BoxNone);
                if layout.panel_height == 0.0 {
                    content.child(button_row)
                } else if layout.button_y > 0.0 {
                    content.child(panel_row()).child(button_row)
                } else {
                    content.child(button_row).child(panel_row())
                }
            }))
    })
}
