use super::{Desktop, Placement, corner, positioned};
use anyhow::{Result, bail};
use gpui::{
    App, Application, Bounds, DisplayId, Pixels, Size, WindowKind, WindowingModes, layer_shell::*,
    point, px, size,
};
use std::{
    env,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    time::Duration,
};
use uuid::Uuid;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};
use x11rb::{
    connection::Connection as _,
    protocol::{randr::ConnectionExt as _, xproto::ConnectionExt as _},
};

struct Probe;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Probe {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

fn supports_layer_shell() -> bool {
    let Ok(connection) = Connection::connect_to_env() else {
        return false;
    };
    registry_queue_init::<Probe>(&connection).is_ok_and(|(globals, _)| {
        globals
            .contents()
            .with_list(|items| items.iter().any(|g| g.interface == "zwlr_layer_shell_v1"))
    })
}

pub fn init() -> Result<(Desktop, Application)> {
    if supports_layer_shell() {
        return Ok((
            Desktop::Wayland,
            gpui_platform::linux(WindowingModes::WAYLAND),
        ));
    }
    if env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()) {
        return Ok((Desktop::XWayland, gpui_platform::linux(WindowingModes::X11)));
    }
    bail!("当前桌面没有可用的 Layer Shell 或 XWayland，请检查桌面会话")
}

fn niri_display(cx: &App) -> Option<DisplayId> {
    let mut socket = UnixStream::connect(env::var_os("NIRI_SOCKET")?).ok()?;
    let wait = Some(Duration::from_millis(80));
    socket.set_read_timeout(wait).ok()?;
    socket.set_write_timeout(wait).ok()?;
    socket.write_all(b"\"FocusedOutput\"\n").ok()?;
    let mut line = String::new();
    BufReader::new(socket).read_line(&mut line).ok()?;
    let response: serde_json::Value = serde_json::from_str(&line).ok()?;
    let name = response["Ok"]["FocusedOutput"]["name"].as_str()?;
    let uuid = Uuid::new_v5(&Uuid::NAMESPACE_DNS, name.as_bytes());
    cx.displays()
        .into_iter()
        .find(|d| d.uuid().ok() == Some(uuid))
        .map(|d| d.id())
}

pub fn wayland(cx: &App, dimensions: Size<Pixels>) -> Placement {
    let options = LayerShellOptions {
        namespace: "mohp".into(),
        layer: Layer::Overlay,
        anchor: Anchor::BOTTOM | Anchor::RIGHT,
        margin: Some((px(0.), px(22.), px(22.), px(0.))),
        exclusive_zone: Some(px(0.)),
        keyboard_interactivity: KeyboardInteractivity::None,
        ..Default::default()
    };
    (
        WindowKind::LayerShell(options),
        niri_display(cx),
        Bounds::new(Default::default(), dimensions),
    )
}

fn current_monitor(cx: &App) -> Option<Bounds<Pixels>> {
    let (xcb, screen) = x11rb::connect(None).ok()?;
    let root = xcb.setup().roots.get(screen)?;
    let focus_center = || {
        let focus = xcb.get_input_focus().ok()?.reply().ok()?.focus;
        if focus <= 1 || focus == root.root {
            return None;
        }
        let geometry = xcb.get_geometry(focus).ok()?.reply().ok()?;
        let pos = xcb
            .translate_coordinates(
                focus,
                root.root,
                (geometry.width / 2) as i16,
                (geometry.height / 2) as i16,
            )
            .ok()?
            .reply()
            .ok()?;
        Some((pos.dst_x, pos.dst_y))
    };
    let (x, y) = focus_center().or_else(|| {
        let cursor = xcb.query_pointer(root.root).ok()?.reply().ok()?;
        Some((cursor.root_x, cursor.root_y))
    })?;
    let monitors = xcb
        .randr_get_monitors(root.root, true)
        .ok()?
        .reply()
        .ok()?
        .monitors;
    let monitor = monitors.iter().find(|m| {
        x >= m.x
            && y >= m.y
            && i32::from(x) < i32::from(m.x) + i32::from(m.width)
            && i32::from(y) < i32::from(m.y) + i32::from(m.height)
    })?;
    let scale =
        cx.primary_display()?.bounds().size.width.as_f32() / f32::from(root.width_in_pixels);
    let logical = |v: f32| px(v * scale);
    Some(Bounds::new(
        point(logical(monitor.x.into()), logical(monitor.y.into())),
        size(
            logical(monitor.width.into()),
            logical(monitor.height.into()),
        ),
    ))
}

pub fn xwayland(cx: &App, dimensions: Size<Pixels>) -> Placement {
    if let Some(monitor) = current_monitor(cx) {
        return (WindowKind::PopUp, None, corner(monitor, dimensions));
    }
    positioned(cx, None, dimensions)
}
