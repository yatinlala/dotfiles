//! The window: input, scaling and frames.
use crate::info::{Info, Update};
use anyhow::Result;
use smithay_client_toolkit::reexports::{
    calloop::{
        EventLoop, Interest, LoopHandle, Mode, PostAction, channel,
        generic::Generic,
    },
    calloop_wayland_source::WaylandSource,
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::client::{
        Connection, QueueHandle,
        globals::registry_queue_init,
        protocol::{
            wl_keyboard::WlKeyboard,
            wl_output::{Transform, WlOutput},
            wl_pointer::WlPointer,
            wl_seat::WlSeat,
            wl_shm,
            wl_surface::WlSurface,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{
            CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
        },
    },
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::time::Instant;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io::ErrorKind,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixDatagram},
    },
};
type Q = QueueHandle<App>;
struct App {
    registry: RegistryState,
    outputs: OutputState,
    seats: SeatState,
    keyboard: Option<WlKeyboard>,
    window: Window,
    shm: Shm,
    pool: SlotPool,
    ui: Info,
    closed: bool,
    compositor: CompositorState,
    pointer: Option<ThemedPointer>,
    mods: Modifiers,
    handle: LoopHandle<'static, App>,
    start: Instant,
    scale: i32,
    size: (i32, i32),
    configured: bool,
    dirty: bool,
    q: Q,
    /// A frame callback is on its way: the next busy frame waits for it.
    frame: bool,
}
/// Show the window until it closes.
pub fn run(url: &str) -> Result<()> {
    // Opening the same video again closes its window. Abstract sockets disappear on exit.
    let mut hash = DefaultHasher::new();
    url.hash(&mut hash);
    let name = format!(
        "yt-info:{}:{}:{:x}",
        std::env::var("XDG_RUNTIME_DIR")?,
        std::env::var("WAYLAND_DISPLAY")?,
        hash.finish()
    );
    let addr = SocketAddr::from_abstract_name(name)?;
    let toggle = match UnixDatagram::bind_addr(&addr) {
        Err(e) if e.kind() == ErrorKind::AddrInUse => {
            UnixDatagram::unbound()?.send_to_addr(b"close", &addr)?;
            return Ok(());
        }
        result => result?,
    };
    let conn = Connection::connect_to_env()?;
    let (globals, events) = registry_queue_init(&conn)?;
    let q = &events.handle();
    let mut event_loop = EventLoop::<App>::try_new()?;
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), events)
        .insert(handle.clone())
        .map_err(|e| e.error)?;
    handle
        .insert_source(
            Generic::new(toggle, Interest::READ, Mode::Level),
            |_, _, app| {
                app.closed = true;
                Ok(PostAction::Remove)
            },
        )
        .map_err(|e| e.error)?;
    let (send, recv) = channel::channel::<Update>();
    let ui = Info::new(url, send)?;
    handle
        .insert_source(recv, |event, _, app| {
            if let channel::Event::Msg(update) = event {
                app.ui.update(update);
                app.dirty = true;
            }
        })
        .map_err(|e| e.error)?;
    let compositor = CompositorState::bind(&globals, q)?;
    let shell = XdgShell::bind(&globals, q)?;
    let shm = Shm::bind(&globals, q)?;
    let seats = SeatState::new(&globals, q);
    let outputs = OutputState::new(&globals, q);
    let window = shell.create_window(compositor.create_surface(q), WindowDecorations::RequestServer, q);
    window.set_app_id("yt-info");
    window.set_title("YouTube info");
    window.set_min_size(Some((360, 240)));
    window.commit();
    let pool = SlotPool::new(1 << 21, &shm)?;
    let mut app = App {
        registry: RegistryState::new(&globals),
        seats,
        outputs,
        keyboard: None,
        window,
        shm,
        pool,
        ui,
        closed: false,
        compositor,
        pointer: None,
        mods: Modifiers::default(),
        handle,
        start: Instant::now(),
        scale: 1,
        size: (1140, 900),
        configured: false,
        dirty: true,
        q: q.clone(),
        frame: false,
    };
    while !app.closed && !app.ui.closed {
        event_loop.dispatch(None, &mut app)?;
        if app.configured && app.dirty {
            app.draw()?;
            app.dirty = false;
            conn.flush()?;
        }
    }
    Ok(())
}
impl App {
    fn draw(&mut self) -> Result<()> {
        let size = self.size;
        self.ui.resize(size);
        if let Some(title) = self.ui.title() {
            self.window.set_title(title);
        }
        let (w, h) = (size.0 * self.scale, size.1 * self.scale);
        let (buffer, canvas) = self
            .pool
            .create_buffer(w, h, w * 4, wl_shm::Format::Argb8888)?;
        let seconds = self.start.elapsed().as_secs_f64();
        let mut image = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h)?;
        image.set_device_scale(self.scale as f64, self.scale as f64);
        self.ui.paint(&cairo::Context::new(&image)?, size, seconds)?;
        // The pool rounds allocations up. Leave trailing padding alone.
        let pixels = image.data()?;
        canvas[..pixels.len()].copy_from_slice(&pixels);
        let surface = self.window.wl_surface();
        if self.ui.animating() && !self.frame {
            surface.frame(&self.q, FrameCallbackData(surface.clone()));
            self.frame = true;
        }
        surface.set_buffer_scale(self.scale);
        surface.damage_buffer(0, 0, w, h);
        buffer.attach_to(surface)?;
        self.window.commit();
        Ok(())
    }
    fn key(&mut self, e: KeyEvent) {
        self.ui.key(e.keysym, self.mods);
        self.dirty = true;
    }
    fn repeat(&mut self, e: KeyEvent) {
        if self.ui.repeats(e.keysym, self.mods) {
            self.key(e);
        }
    }
}
impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &Q, _: &Window) {
        self.closed = true;
    }
    fn configure(&mut self, _: &Connection, _: &Q, _: &Window, config: WindowConfigure, _: u32) {
        // Without a size, the choice is ours: keep the current one.
        let (w, h) = config.new_size;
        self.size = (w.map_or(self.size.0, |w| w.get() as i32), h.map_or(self.size.1, |h| h.get() as i32));
        self.configured = true;
        self.dirty = true;
    }
}
impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &Q, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, q: &Q, s: WlSeat, c: Capability) {
        if c == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = Some(
                self.seats
                    .get_keyboard_with_repeat(
                        q,
                        &s,
                        None,
                        self.handle.clone(),
                        Box::new(|app, _, e| app.repeat(e)),
                    )
                    .unwrap(),
            );
        }
        if c == Capability::Pointer && self.pointer.is_none() {
            let surface = self.compositor.create_surface(q);
            self.pointer = Some(
                self.seats
                    .get_pointer_with_theme::<_, ()>(
                        q,
                        &s,
                        self.shm.wl_shm(),
                        surface,
                        ThemeSpec::default(),
                    )
                    .unwrap(),
            );
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &Q, _: WlSeat, c: Capability) {
        if c == Capability::Keyboard {
            self.keyboard.take();
        }
        if c == Capability::Pointer {
            self.pointer.take();
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &Q, _: WlSeat) {}
}
impl KeyboardHandler for App {
    fn press_key(&mut self, _: &Connection, _: &Q, _: &WlKeyboard, _: u32, e: KeyEvent) {
        self.key(e);
    }
    fn enter(
        &mut self,
        _: &Connection,
        _: &Q,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(&mut self, _: &Connection, _: &Q, _: &WlKeyboard, _: &WlSurface, _: u32) {}
    fn repeat_key(&mut self, _: &Connection, _: &Q, _: &WlKeyboard, _: u32, e: KeyEvent) {
        self.repeat(e);
    }
    fn release_key(&mut self, _: &Connection, _: &Q, _: &WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &Q,
        _: &WlKeyboard,
        _: u32,
        mods: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.mods = mods;
    }
}
impl PointerHandler for App {
    fn pointer_frame(&mut self, conn: &Connection, _: &Q, _: &WlPointer, events: &[PointerEvent]) {
        use PointerEventKind::*;
        for event in events {
            let (x, y) = (event.position.0 as i32, event.position.1 as i32);
            match event.kind {
                Enter { .. } => {
                    self.pointer
                        .as_ref()
                        .unwrap()
                        .set_cursor(conn, CursorIcon::Default)
                        .unwrap();
                }
                Axis { vertical, .. } => {
                    self.ui.scroll((vertical.absolute * 3.).round() as i32);
                    self.dirty = true;
                }
                Press { button: 0x110, .. } => {
                    self.ui.click(x, y);
                    self.dirty = true;
                }
                _ => (),
            }
        }
    }
}
impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &Q, s: &WlSurface, scale: i32) {
        if s == self.window.wl_surface() {
            self.scale = scale;
            self.dirty = true;
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: Transform) {}
    fn frame(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: u32) {
        self.frame = false;
        self.dirty |= self.ui.animating();
    }
    fn surface_enter(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: &WlOutput) {}
}
impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &Q, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &Q, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &Q, _: WlOutput) {}
}
impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
delegate_registry!(App);
delegate_dispatch2!(App);
