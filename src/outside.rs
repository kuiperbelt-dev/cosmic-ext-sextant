//! Tells when the user clicks outside the launcher.
//!
//! While the launcher is up, each screen has a layer surface under it that shows nothing and
//! takes no keyboard: one transparent pixel, stretched by the compositor, so nothing is drawn.
//! A button press on one is a click outside. The surfaces are made on the toolkit's own
//! connection before the launcher's, which is what puts them under it in the same layer.
//!
//! The same connection asks how tall a screen is for the launcher, with surfaces that are
//! never shown.

use std::ffi::c_void;
use std::os::fd::AsFd;
use std::sync::{Arc, Mutex};

use cosmic::iced::futures::{Stream, stream};
use tokio::sync::mpsc;
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::protocol::wl_shm::{self, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, delegate_noop};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::{
    Layer, ZwlrLayerShellV1,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1,
};

/// One surface under the launcher, on one screen.
struct Sheet {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    viewport: WpViewport,
    output: WlOutput,
}

impl Sheet {
    fn destroy(self) {
        self.viewport.destroy();
        self.layer.destroy();
        self.surface.destroy();
        if self.output.version() >= 3 {
            self.output.release();
        }
    }
}

/// A surface asked for only to hear the size the compositor gives it.
struct Probe {
    surface: WlSurface,
    layer: ZwlrLayerSurfaceV1,
    output: WlOutput,
}

impl Probe {
    fn destroy(self) {
        self.layer.destroy();
        self.surface.destroy();
        if self.output.version() >= 3 {
            self.output.release();
        }
    }
}

#[derive(Default)]
struct Shared {
    sheets: Vec<Sheet>,
    probes: Vec<Probe>,
    /// The smallest height the probes of this round have been given.
    shortest: Option<u32>,
}

struct State {
    shared: Arc<Mutex<Shared>>,
    buffer: WlBuffer,
    /// The surface the pointer is on.
    over: Option<WlSurface>,
    pointer: Option<WlPointer>,
    tx: mpsc::UnboundedSender<()>,
}

/// Puts the surfaces up and takes them down.
pub struct Backdrop {
    connection: Connection,
    globals: GlobalList,
    queue: QueueHandle<State>,
    compositor: WlCompositor,
    shell: ZwlrLayerShellV1,
    viewporter: WpViewporter,
    shared: Arc<Mutex<Shared>>,
}

impl Backdrop {
    /// Puts a surface on every screen. Call it before the launcher's surface is asked for.
    pub fn open(&self, namespace: &str) {
        self.close();
        let outputs = self.outputs();
        let mut shared = self.shared.lock().unwrap();
        for output in outputs {
            let surface = self.compositor.create_surface(&self.queue, ());
            let layer = self.shell.get_layer_surface(
                &surface,
                Some(&output),
                Layer::Overlay,
                namespace.to_string(),
                &self.queue,
                (),
            );
            layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
            // Over the panel and dock too: a click there is outside as well.
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            let viewport = self.viewporter.get_viewport(&surface, &self.queue, ());
            surface.commit();
            shared.sheets.push(Sheet {
                surface,
                layer,
                viewport,
                output,
            });
        }
        let _ = self.connection.flush();
    }

    /// Asks how tall each screen is with its panel and dock left out, and tells
    /// [`crate::layout::screen_measured`] the smallest.
    pub fn measure(&self, namespace: &str) {
        let outputs = self.outputs();
        let mut shared = self.shared.lock().unwrap();
        shared.probes.drain(..).for_each(Probe::destroy);
        shared.shortest = None;
        for output in outputs {
            let surface = self.compositor.create_surface(&self.queue, ());
            let layer = self.shell.get_layer_surface(
                &surface,
                Some(&output),
                Layer::Background,
                namespace.to_string(),
                &self.queue,
                (),
            );
            layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            surface.commit();
            shared.probes.push(Probe {
                surface,
                layer,
                output,
            });
        }
        let _ = self.connection.flush();
    }

    fn outputs(&self) -> Vec<WlOutput> {
        let registry = self.globals.registry();
        let found: Vec<(u32, u32)> = self.globals.contents().with_list(|list| {
            list.iter()
                .filter(|g| g.interface == WlOutput::interface().name)
                .map(|g| (g.name, g.version))
                .collect()
        });
        found
            .into_iter()
            .map(|(name, version)| registry.bind(name, version.min(3), &self.queue, ()))
            .collect()
    }

    pub fn close(&self) {
        let sheets = std::mem::take(&mut self.shared.lock().unwrap().sheets);
        if sheets.is_empty() {
            return;
        }
        sheets.into_iter().for_each(Sheet::destroy);
        let _ = self.connection.flush();
    }
}

/// The surfaces' handle, and one item for each click outside. None on a compositor that lacks
/// what they need.
///
/// # Safety
///
/// `display` is a `wl_display` that stays connected for as long as the process runs.
pub unsafe fn start(
    display: *mut c_void,
) -> Option<(Backdrop, impl Stream<Item = ()> + Send + 'static)> {
    // SAFETY: the caller's promise; the toolkit reads this display from several threads already.
    let backend = unsafe { wayland_backend::client::Backend::from_foreign_display(display.cast()) };
    match listen(Connection::from_backend(backend)) {
        Ok((backdrop, rx)) => {
            let clicks =
                stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|e| (e, rx)) });
            Some((backdrop, clicks))
        }
        Err(_) => {
            cosmic_ext_log::warning!(
                "click-outside-failed",
                "Clicks outside the launcher are not noticed"
            );
            None
        }
    }
}

fn listen(
    connection: Connection,
) -> Result<(Backdrop, mpsc::UnboundedReceiver<()>), Box<dyn std::error::Error>> {
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let compositor: WlCompositor = globals.bind(&handle, 1..=4, ())?;
    let shell: ZwlrLayerShellV1 = globals.bind(&handle, 1..=3, ())?;
    let viewporter: WpViewporter = globals.bind(&handle, 1..=1, ())?;
    let shm: WlShm = globals.bind(&handle, 1..=1, ())?;
    // Its pointer is asked for once it says it has one: asking before is a protocol error.
    let _seat: WlSeat = globals.bind(&handle, 1..=1, ())?;
    // One transparent pixel: a new file reads as zeros.
    // SAFETY: a plain syscall with a static name; the descriptor is owned from here.
    let pixel = unsafe {
        let fd = libc::memfd_create(c"sextant-pixel".as_ptr(), libc::MFD_CLOEXEC);
        if fd < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        <std::os::fd::OwnedFd as std::os::fd::FromRawFd>::from_raw_fd(fd)
    };
    let file = std::fs::File::from(pixel);
    file.set_len(4)?;
    let pool = shm.create_pool(file.as_fd(), 4, &handle, ());
    let buffer = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Argb8888, &handle, ());
    pool.destroy();
    let shared = Arc::new(Mutex::new(Shared::default()));
    let (tx, rx) = mpsc::unbounded_channel();
    let mut state = State {
        shared: shared.clone(),
        buffer,
        over: None,
        pointer: None,
        tx,
    };
    std::thread::Builder::new()
        .name("outside".into())
        .spawn(move || {
            loop {
                if queue.blocking_dispatch(&mut state).is_err() {
                    cosmic_ext_log::warning!(
                        "click-outside-failed",
                        "Clicks outside the launcher are no longer noticed"
                    );
                    return;
                }
            }
        })?;
    let backdrop = Backdrop {
        connection,
        globals,
        queue: handle,
        compositor,
        shell,
        viewporter,
        shared,
    };
    Ok((backdrop, rx))
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for State {
    fn event(
        state: &mut Self,
        layer: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let zwlr_layer_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        else {
            return;
        };
        // Held while the requests go out, so the sheet cannot be destroyed under them.
        let mut shared = state.shared.lock().unwrap();
        if let Some(at) = shared.probes.iter().position(|p| p.layer == *layer) {
            shared.probes.swap_remove(at).destroy();
            if height > 0 {
                shared.shortest = Some(shared.shortest.map_or(height, |h| h.min(height)));
            }
            if shared.probes.is_empty()
                && let Some(shortest) = shared.shortest
            {
                crate::layout::screen_measured(shortest);
            }
            return;
        }
        let Some(sheet) = shared.sheets.iter().find(|s| s.layer == *layer) else {
            return;
        };
        layer.ack_configure(serial);
        if width > 0 && height > 0 {
            sheet.viewport.set_destination(width as i32, height as i32);
            sheet.surface.attach(Some(&state.buffer), 0, 0);
            sheet.surface.damage(0, 0, i32::MAX, i32::MAX);
        }
        sheet.surface.commit();
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: wayland_client::WEnum::Value(has),
        } = event
            && has.contains(wl_seat::Capability::Pointer)
            && state.pointer.is_none()
        {
            state.pointer = Some(seat.get_pointer(queue, ()));
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            // Every pointer of the client hears of every surface, the toolkit's too.
            wl_pointer::Event::Enter { surface, .. } => state.over = Some(surface),
            wl_pointer::Event::Leave { .. } => state.over = None,
            wl_pointer::Event::Button {
                state: wayland_client::WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                let ours = state.over.as_ref().is_some_and(|over| {
                    let shared = state.shared.lock().unwrap();
                    shared.sheets.iter().any(|s| s.surface == *over)
                });
                if ours {
                    // Nobody to tell only when the service is ending.
                    let _ = state.tx.send(());
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlBuffer);
delegate_noop!(State: ignore WlOutput);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: WlCompositor);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: ZwlrLayerShellV1);
