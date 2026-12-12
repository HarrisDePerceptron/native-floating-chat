use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use gdk4_x11::{X11Display, X11Monitor, X11Surface, prelude::*};
use nsh_platform_linux::gtk4::{self as gtk, glib, prelude::*};
use x11rb::{
    protocol::{
        shape::{self, SK, SO},
        xproto::{
            AtomEnum, ClientMessageEvent, ClipOrdering, ConfigureWindowAux, ConnectionExt,
            EventMask, Gravity, Rectangle,
        },
    },
    rust_connection::RustConnection,
};

use crate::{BUTTON_SIZE, PANEL_RADIUS, Placement, WINDOW_TITLE};
use nsh_core::prelude::*;

struct Overlay {
    surface: glib::WeakRef<X11Surface>,
    connection: RustConnection,
    layout: Cell<Placement>,
    pending: Cell<bool>,
}

thread_local! {
    static OVERLAY: RefCell<Weak<Overlay>> = RefCell::new(Weak::new());
}

pub(super) fn prepare(
    calculate: impl FnOnce(f32, f32, Option<Bounds<Points>>) -> Placement,
) -> Option<Placement> {
    let overlay = OVERLAY.with(|current| current.borrow().upgrade())?;
    let surface = overlay.surface.upgrade()?;
    let xid = surface.xid() as u32;
    let root = overlay
        .connection
        .get_geometry(xid)
        .ok()?
        .reply()
        .ok()?
        .root;
    let origin = overlay
        .connection
        .translate_coordinates(xid, root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    let scale = surface.scale_factor() as f32;
    let work = surface
        .display()
        .monitor_at_surface(&surface)
        .and_downcast::<X11Monitor>()
        .map(|monitor| {
            let area = monitor.workarea();
            Bounds::new(
                Point::new(px(area.x() as f32), px(area.y() as f32)),
                Size::new(px(area.width() as f32), px(area.height() as f32)),
            )
        });
    let layout = calculate(
        f32::from(origin.dst_x) / scale,
        f32::from(origin.dst_y) / scale,
        work,
    );
    overlay.layout.set(layout);
    overlay.pending.set(true);
    Some(layout)
}

pub(super) fn install() {
    // NSH mounts the GTK toplevel in the same batch as its content.
    glib::idle_add_once(|| {
        let Some(window) = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk::Window>().ok())
            .find(|window| {
                window.title().as_deref() == Some(WINDOW_TITLE)
                    && window.has_css_class("nsh-transparent")
                    && WidgetExt::display(window).is::<X11Display>()
            })
        else {
            return;
        };

        if window.is_realized() {
            attach(&window);
        } else {
            window.connect_realize(attach);
        }
    });
}

fn attach(window: &gtk::Window) {
    let Some(surface) = window.surface().and_downcast::<X11Surface>() else {
        return;
    };
    let display = surface.display().name();
    let Ok((connection, _)) = x11rb::connect(Some(display.as_str())) else {
        return;
    };

    let overlay = Rc::new(Overlay {
        surface: surface.downgrade(),
        connection,
        layout: Cell::new(Placement::collapsed(0.0, 0.0)),
        pending: Cell::new(false),
    });
    OVERLAY.with(|current| current.replace(Rc::downgrade(&overlay)));
    apply(&overlay, &surface, surface.width(), surface.height());
    surface.connect_layout(move |surface, width, height| {
        apply(&overlay, surface, width, height);
    });
}

fn apply(overlay: &Overlay, surface: &X11Surface, width: i32, height: i32) {
    let layout = overlay.layout.get();
    if width != layout.width.round() as i32 || height != layout.height.round() as i32 {
        return;
    }
    let scale = surface.scale_factor() as f32;
    let pixel = |value: f32| (value * scale).round() as i32;
    let mut rows = Vec::new();
    let button = pixel(BUTTON_SIZE);
    rounded_rows(
        &mut rows,
        pixel(layout.button_x),
        pixel(layout.button_y),
        button,
        button,
        button / 2,
    );
    if layout.panel_height > 0.0 {
        rounded_rows(
            &mut rows,
            pixel(layout.panel_x),
            pixel(layout.panel_y),
            pixel(layout.panel_width),
            pixel(layout.panel_height),
            pixel(PANEL_RADIUS),
        );
    }
    let connection = &overlay.connection;
    if overlay.pending.replace(false)
        && let Err(error) = move_window(
            connection,
            surface.xid() as u32,
            pixel(layout.x),
            pixel(layout.y),
        )
    {
        eprintln!("Could not move Float Chat window: {error}");
    }

    // A bounding shape clips the actual X11 window, including its opaque backing.
    if let Err(error) = shape::rectangles(
        connection,
        SO::SET,
        SK::BOUNDING,
        ClipOrdering::UNSORTED,
        surface.xid() as u32,
        0,
        0,
        &rows,
    )
    .map_err(x11rb::errors::ReplyError::from)
    .and_then(|cookie| cookie.check())
    {
        eprintln!("Could not clip Float Chat window: {error}");
    }
}

fn rounded_rows(rows: &mut Vec<Rectangle>, x: i32, y: i32, width: i32, height: i32, radius: i32) {
    let radius = radius.min(width / 2).min(height / 2);
    for row in 0..height {
        let edge = row.min(height - 1 - row);
        let offset = (f64::from(radius - edge) - 0.5).max(0.0);
        let inset = (f64::from(radius) - (f64::from(radius * radius) - offset * offset).sqrt())
            .round() as i32;
        rows.push(Rectangle {
            x: (x + inset) as i16,
            y: (y + row) as i16,
            width: (width - 2 * inset) as u16,
            height: 1,
        });
    }
}

fn move_window(
    connection: &RustConnection,
    xid: u32,
    x: i32,
    y: i32,
) -> Result<(), x11rb::errors::ReplyError> {
    let root = connection.get_geometry(xid)?.reply()?.root;
    let wm_check = connection
        .intern_atom(false, b"_NET_SUPPORTING_WM_CHECK")?
        .reply()?
        .atom;
    let wm = connection
        .get_property(false, root, wm_check, AtomEnum::WINDOW, 0, 1)?
        .reply()?;
    if wm.value_len == 0 {
        return connection
            .configure_window(xid, &ConfigureWindowAux::new().x(x).y(y))?
            .check();
    }
    let atom = connection
        .intern_atom(false, b"_NET_MOVERESIZE_WINDOW")?
        .reply()?
        .atom;
    let data = [
        u32::from(Gravity::NORTH_WEST) | (1 << 8) | (1 << 9) | (1 << 12),
        x as u32,
        y as u32,
        0,
        0,
    ];
    connection
        .send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ClientMessageEvent::new(32, xid, atom, data),
        )?
        .check()
}
