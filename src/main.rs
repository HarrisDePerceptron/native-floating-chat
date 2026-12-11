use gdk4_x11::X11Surface;
use gtk::{gdk, glib, prelude::*};
use nsh_app_float_chat::{App, BUTTON, CHAT_OPEN, HEIGHT, PANEL_BELOW, PANEL_RIGHT, WIDTH};
use nsh_platform_linux::{AppOptions, AppView, Root, gtk4 as gtk, set_ui_sets};
use std::{sync::atomic::Ordering, time::Duration};
use x11rb::{
    connection::Connection,
    protocol::{shape, xproto::*},
    rust_connection::RustConnection,
};

fn main() -> glib::ExitCode {
    env_logger::init();
    set_ui_sets(vec![nsh_base::registry(), nsh_app_float_chat::registry()]);
    let app = gtk::Application::builder()
        .application_id("com.example.floatchat")
        .build();
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        let window = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Float Chat")
            .default_width(WIDTH)
            .default_height(HEIGHT)
            .resizable(false)
            .build();
        let display = WidgetExt::display(&window);
        let x11 = display.is::<gdk4_x11::X11Display>();
        window.set_decorated(!x11);
        if x11 {
            window.set_default_size(BUTTON, BUTTON);
        }
        if x11 {
            window.add_css_class("nsh-transparent");
            let css = gtk::CssProvider::new();
            css.load_from_string(
                "window.nsh-transparent { background: transparent; box-shadow: none; }",
            );
            gtk::style_context_add_provider_for_display(
                &display,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let view = AppView::new(AppOptions::default());
        window.set_child(Some(&view.widget()));
        view.load(Root::of::<App>().into());
        window.connect_destroy(move |_| {
            let _ = &view;
        });
        window.present();
        if let Some(surface) = window.surface().and_downcast::<X11Surface>() {
            if let Err(error) = place_overlay(&surface) {
                eprintln!("Could not position Float Chat: {error}");
                window.set_decorated(true);
                window.set_default_size(WIDTH, HEIGHT);
                window.remove_css_class("nsh-transparent");
                return;
            }
            install_drag(&window);
            let shape_connection = x11rb::connect(None).ok().map(|(connection, _)| connection);
            let weak = surface.downgrade();
            let weak_window = window.downgrade();
            let mut previous = None;
            let mut expanded = false;
            let mut anchor = None;
            let mut pending_move = None;
            glib::timeout_add_local(Duration::from_millis(25), move || {
                let Some(surface) = weak.upgrade().filter(|surface| !surface.is_destroyed()) else {
                    return glib::ControlFlow::Break;
                };
                let open = CHAT_OPEN.load(Ordering::Relaxed);
                if let Some(connection) = &shape_connection {
                    if let Some(window) = weak_window.upgrade() {
                        if expanded != open {
                            pending_move = resize_overlay(&window, &surface, connection, open);
                            expanded = open;
                            anchor = None;
                        } else if !open
                            && surface.width() == BUTTON
                            && let Some(position) = overlay_origin(&surface, connection)
                            && anchor != Some(position)
                        {
                            choose_panel_side(&surface, connection, position);
                            anchor = Some(position);
                        }
                    }
                }
                let state = (surface.width(), surface.height(), open);
                if let Some((root, x, y, width, height)) = pending_move
                    && state.0 == width
                    && state.1 == height
                {
                    if let Some(connection) = &shape_connection {
                        move_overlay(&surface, connection, root, x, y);
                    }
                    pending_move = None;
                }
                if state.0 >= BUTTON && state.1 >= BUTTON && previous != Some(state) {
                    update_region(&surface, open, shape_connection.as_ref());
                    previous = Some(state);
                }
                glib::ControlFlow::Continue
            });
        }
    });
    app.run()
}

fn install_drag(window: &gtk::ApplicationWindow) {
    let drag = gtk::GestureDrag::builder()
        .button(1)
        .propagation_phase(gtk::PropagationPhase::Capture)
        .build();
    let weak = window.downgrade();
    drag.connect_drag_update(move |gesture, dx, dy| {
        let Some(window) = weak.upgrade() else { return };
        let Some((x, y)) = gesture.start_point() else {
            return;
        };
        let radius = f64::from(BUTTON) / 2.0;
        let (offset_x, offset_y) = button_offset(window.width(), window.height());
        let center_x = f64::from(offset_x) + radius;
        let center_y = f64::from(offset_y) + radius;
        if (x - center_x).hypot(y - center_y) > radius
            || !window.drag_check_threshold(x as i32, y as i32, (x + dx) as i32, (y + dy) as i32)
        {
            return;
        }
        if let (Some(surface), Some(device)) = (
            window.surface().and_downcast::<gdk::Toplevel>(),
            gesture.current_event_device(),
        ) {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            surface.begin_move(&device, 1, x, y, gesture.current_event_time());
        }
    });
    window.add_controller(drag);
}

fn button_offset(width: i32, height: i32) -> (i32, i32) {
    (
        if PANEL_RIGHT.load(Ordering::Relaxed) {
            0
        } else {
            width - BUTTON
        },
        if PANEL_BELOW.load(Ordering::Relaxed) {
            0
        } else {
            height - BUTTON
        },
    )
}

fn overlay_origin(surface: &X11Surface, connection: &RustConnection) -> Option<(Window, i32, i32)> {
    let window = surface.xid() as u32;
    let root = connection.get_geometry(window).ok()?.reply().ok()?.root;
    let position = connection
        .translate_coordinates(window, root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    Some((root, i32::from(position.dst_x), i32::from(position.dst_y)))
}

fn choose_panel_side(
    surface: &X11Surface,
    connection: &RustConnection,
    (root, x, y): (Window, i32, i32),
) {
    let (left, top) = x11rb::protocol::randr::get_monitors(connection, root, true)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| {
            reply.monitors.into_iter().find(|monitor| {
                let left = i32::from(monitor.x);
                let top = i32::from(monitor.y);
                x >= left
                    && x < left + i32::from(monitor.width)
                    && y >= top
                    && y < top + i32::from(monitor.height)
            })
        })
        .map(|monitor| (i32::from(monitor.x), i32::from(monitor.y)))
        .unwrap_or((0, 0));
    let scale = surface.scale_factor();
    PANEL_RIGHT.store(x - left < (WIDTH - BUTTON) * scale, Ordering::Relaxed);
    PANEL_BELOW.store(y - top < (HEIGHT - BUTTON + 32) * scale, Ordering::Relaxed);
}

fn resize_overlay(
    window: &gtk::ApplicationWindow,
    surface: &X11Surface,
    connection: &RustConnection,
    open: bool,
) -> Option<(Window, i32, i32, i32, i32)> {
    let (root, x, y) = overlay_origin(surface, connection)?;
    let (width, height) = if open {
        (WIDTH, HEIGHT)
    } else {
        (BUTTON, BUTTON)
    };
    let (from_x, from_y) = if open {
        (0, 0)
    } else {
        button_offset(WIDTH, HEIGHT)
    };
    let (to_x, to_y) = button_offset(width, height);
    let scale = surface.scale_factor();
    window.set_default_size(width, height);
    Some((
        root,
        x + (from_x - to_x) * scale,
        y + (from_y - to_y) * scale,
        width,
        height,
    ))
}

fn move_overlay(surface: &X11Surface, connection: &RustConnection, root: Window, x: i32, y: i32) {
    let Ok(cookie) = connection.intern_atom(false, b"_NET_MOVERESIZE_WINDOW") else {
        return;
    };
    let Ok(atom) = cookie.reply() else { return };
    let data = [
        u32::from(Gravity::NORTH_WEST) | (1 << 8) | (1 << 9) | (1 << 12),
        x as u32,
        y as u32,
        0,
        0,
    ];
    let _ = connection
        .send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ClientMessageEvent::new(32, surface.xid() as u32, atom.atom, data),
        )
        .and_then(|_| connection.flush());
}

fn update_region(surface: &X11Surface, open: bool, connection: Option<&RustConnection>) {
    use gtk::cairo::{RectangleInt, Region};
    let width = surface.width();
    let height = surface.height();
    let region = Region::create();
    let (button_x, button_y) = button_offset(width, height);
    if open && width >= WIDTH && height >= HEIGHT {
        let panel_height = HEIGHT - BUTTON - 12;
        let radius = 18;
        for row in 0..panel_height {
            let edge = row.min(panel_height - 1 - row);
            let inset = if edge < radius {
                let offset = f64::from(radius - edge) - 0.5;
                radius - (f64::from(radius * radius) - offset * offset).sqrt() as i32
            } else {
                0
            };
            region
                .union_rectangle(&RectangleInt::new(
                    inset,
                    if button_y == 0 {
                        BUTTON + 12 + row
                    } else {
                        row
                    },
                    width - 2 * inset,
                    1,
                ))
                .expect("valid panel region");
        }
    }
    let radius = f64::from(BUTTON) / 2.0;
    for row in 0..BUTTON {
        let offset = f64::from(row) + 0.5 - radius;
        let half = (radius * radius - offset * offset).sqrt().floor() as i32;
        if half > 0 {
            region
                .union_rectangle(&RectangleInt::new(
                    button_x + BUTTON / 2 - half,
                    button_y + row,
                    2 * half,
                    1,
                ))
                .expect("valid button region");
        }
    }
    surface.set_input_region(Some(&region));
    // NSH's GTK root can paint an opaque backing. Clip it to the same
    // shape so the desktop remains visible outside the widget.
    if let Some(connection) = connection {
        let scale = surface.scale_factor();
        let rectangles: Vec<_> = (0..region.num_rectangles())
            .map(|index| {
                let rect = region.rectangle(index);
                Rectangle {
                    x: (rect.x() * scale) as i16,
                    y: (rect.y() * scale) as i16,
                    width: (rect.width() * scale) as u16,
                    height: (rect.height() * scale) as u16,
                }
            })
            .collect();
        if let Ok(cookie) = shape::rectangles(
            connection,
            shape::SO::SET,
            shape::SK::BOUNDING,
            ClipOrdering::UNSORTED,
            surface.xid() as u32,
            0,
            0,
            &rectangles,
        ) {
            if let Err(error) = cookie.check() {
                eprintln!("Could not clip Float Chat window: {error}");
            }
        }
    }
}

fn place_overlay(surface: &X11Surface) -> Result<(), Box<dyn std::error::Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    let screen = &connection.setup().roots[screen];
    let root = screen.root;
    let window = u32::try_from(surface.xid())?;
    let atom = |name: &[u8]| -> Result<Atom, Box<dyn std::error::Error>> {
        Ok(connection.intern_atom(false, name)?.reply()?.atom)
    };
    let property = |name: &[u8]| -> Result<Vec<u32>, Box<dyn std::error::Error>> {
        let reply = connection
            .get_property(false, root, atom(name)?, AtomEnum::CARDINAL, 0, 1024)?
            .reply()?;
        Ok(reply.value32().into_iter().flatten().collect())
    };
    let current = property(b"_NET_CURRENT_DESKTOP")?
        .first()
        .copied()
        .unwrap_or(0);
    let workareas = property(b"_NET_WORKAREA")?;
    let (mut right, mut bottom) = workareas
        .chunks_exact(4)
        .nth(current as usize)
        .map(|area| {
            (
                area[0] as i32 + area[2] as i32,
                area[1] as i32 + area[3] as i32,
            )
        })
        .unwrap_or((
            i32::from(screen.width_in_pixels),
            i32::from(screen.height_in_pixels),
        ));
    if let Some(primary) = x11rb::protocol::randr::get_monitors(&connection, root, true)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.monitors.into_iter().find(|monitor| monitor.primary))
    {
        right = right.min(i32::from(primary.x) + i32::from(primary.width));
        bottom = bottom.min(i32::from(primary.y) + i32::from(primary.height));
    }
    let scale = surface.scale_factor();
    for (message, data) in [
        (
            b"_NET_WM_STATE".as_slice(),
            [1, atom(b"_NET_WM_STATE_ABOVE")?, 0, 1, 0],
        ),
        (
            b"_NET_MOVERESIZE_WINDOW".as_slice(),
            [
                u32::from(Gravity::NORTH_WEST) | (1 << 8) | (1 << 9) | (1 << 12),
                (right - (BUTTON + 16) * scale) as u32,
                (bottom - (BUTTON + 16) * scale) as u32,
                0,
                0,
            ],
        ),
    ] {
        connection
            .send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ClientMessageEvent::new(32, window, atom(message)?, data),
            )?
            .check()?;
    }
    Ok(())
}
