//! Surfaces of Auri above everything else on a Wayland desktop.
//!
//! KWin, sway and most other compositors let a program put a surface on the
//! overlay layer of a screen (`wlr-layer-shell`): above the windows, managed
//! by nobody. What Auri puts there takes no click and no key. The Visual
//! Highlight (`wayland_highlight.rs`) and the Screen Curtain
//! (`wayland_curtain.rs`) are made of such sheets, each on a connection of
//! its own, with a thread of its own. GNOME has no such layer.

use crate::compositor::{hears_of_screens, Screens};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::os::fd::AsFd;
use wayland_client::protocol::{wl_buffer, wl_compositor, wl_region, wl_registry, wl_shm, wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::gamma_control::v1::client::{zwlr_gamma_control_manager_v1::ZwlrGammaControlManagerV1, zwlr_gamma_control_v1 as gamma};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1 as layer_shell, zwlr_layer_surface_v1 as layer_surface};

/// What the names of Auri's sheets begin with, for who lists the surfaces of a compositor.
pub(crate) const NAMESPACE: &str = "auri-";

/// How often a compositor may take sheets away before Auri gives up.
pub(crate) const MOST_CLOSED: usize = 50;

/// What the compositor of the session lets a program do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Offers {
    /// Put sheets above everything.
    pub sheets: bool,
    /// Set the gamma ramps of a screen.
    pub gamma: bool,
}

/// What the compositor offers. Waits for it.
pub(crate) fn offers() -> Offers {
    Layers::connect().map(|(_, layers)| layers.offers()).unwrap_or_default()
}

/// The gamma ramps of a screen.
pub(crate) enum Gamma {
    /// How many levels they have is not told yet.
    Asked(gamma::ZwlrGammaControlV1),
    Black(gamma::ZwlrGammaControlV1),
    /// Another program has them, or the screen has none.
    Refused,
}

/// A sheet above a whole screen.
pub(crate) struct Sheet {
    pub surface: wl_surface::WlSurface,
    layer: layer_surface::ZwlrLayerSurfaceV1,
    viewport: WpViewport,
    /// The compositor said how large it is: it may be drawn on.
    pub ready: bool,
}

impl Sheet {
    pub fn destroy(self) {
        self.viewport.destroy();
        self.layer.destroy();
        self.surface.destroy();
    }
}

/// A connection to the compositor with the sheets on it.
#[derive(Default)]
pub(crate) struct Layers {
    pub screens: Screens,
    compositor: Option<wl_compositor::WlCompositor>,
    pub subcompositor: Option<wl_subcompositor::WlSubcompositor>,
    shm: Option<wl_shm::WlShm>,
    viewporter: Option<WpViewporter>,
    shell: Option<layer_shell::ZwlrLayerShellV1>,
    gammas: Option<ZwlrGammaControlManagerV1>,
    /// By the number of their screen.
    pub sheets: BTreeMap<u32, Sheet>,
    pub gamma: BTreeMap<u32, Gamma>,
    /// The screens whose sheets the compositor took away, or that are gone.
    pub closed: Vec<u32>,
    /// Something was told that what is drawn depends on.
    pub changed: bool,
}

impl Layers {
    pub fn connect() -> Option<(EventQueue<Layers>, Layers)> {
        let connection = Connection::connect_to_env().map_err(|e| tracing::debug!(error = %e, "there is no Wayland compositor")).ok()?;
        let mut queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        let mut layers = Layers::default();
        // What there is, and then what the screens are.
        for _ in 0..2 {
            queue.roundtrip(&mut layers).ok()?;
        }
        Some((queue, layers))
    }

    pub fn offers(&self) -> Offers {
        let draws = self.compositor.is_some() && self.subcompositor.is_some() && self.shm.is_some() && self.viewporter.is_some();
        Offers { sheets: draws && self.shell.is_some(), gamma: self.gammas.is_some() }
    }

    /// A surface no click lands on.
    pub fn surface(&self, queue: &QueueHandle<Self>) -> Option<wl_surface::WlSurface> {
        let compositor = self.compositor.as_ref()?;
        let (surface, nowhere) = (compositor.create_surface(queue, ()), compositor.create_region(queue, ()));
        surface.set_input_region(Some(&nowhere));
        nowhere.destroy();
        Some(surface)
    }

    /// Put a sheet above the screen `name`; it is ready once the compositor said how large it is.
    pub fn put_sheet(&mut self, name: u32, namespace: &str, queue: &QueueHandle<Self>) -> Option<()> {
        let surface = self.surface(queue)?;
        let viewport = self.viewporter.as_ref()?.get_viewport(&surface, queue, ());
        let output = &self.screens.all.get(&name)?.output;
        let layer = self.shell.as_ref()?.get_layer_surface(
            &surface,
            Some(output),
            layer_shell::Layer::Overlay,
            format!("{NAMESPACE}{namespace}"),
            queue,
            name,
        );
        layer.set_anchor(layer_surface::Anchor::all());
        // Over the bars of the desktop too, and without moving anything.
        layer.set_exclusive_zone(-1);
        surface.commit();
        self.sheets.insert(name, Sheet { surface, layer, viewport, ready: false });
        Some(())
    }

    /// Ask for the gamma ramps of the screen `name`, to make them black.
    pub fn take_gamma(&mut self, name: u32, queue: &QueueHandle<Self>) -> Option<()> {
        let control = self.gammas.as_ref()?.get_gamma_control(&self.screens.all.get(&name)?.output, queue, name);
        self.gamma.insert(name, Gamma::Asked(control));
        Some(())
    }

    /// A picture of `width` times `height` pixels, each as `color` says
    /// (alpha, red, green, blue). It is let go of when the compositor has done with it.
    pub fn picture(&self, (width, height): (i32, i32), color: impl Fn(i32, i32) -> u32, queue: &QueueHandle<Self>) -> Option<wl_buffer::WlBuffer> {
        let bytes: Vec<u8> = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).flat_map(|(x, y)| color(x, y).to_ne_bytes()).collect();
        let size = i32::try_from(bytes.len()).ok()?;
        let file = memory(&bytes).ok()?;
        let pool = self.shm.as_ref()?.create_pool(file.as_fd(), size, queue, ());
        let buffer = pool.create_buffer(0, width, height, 4 * width, wl_shm::Format::Argb8888, queue, ());
        pool.destroy();
        Some(buffer)
    }
}

/// A file in memory, to hand over.
fn memory(bytes: &[u8]) -> std::io::Result<File> {
    let mut file = File::from(rustix::fs::memfd_create("auri", rustix::fs::MemfdFlags::CLOEXEC)?);
    file.write_all(bytes)?;
    // The compositor reads on from where the file stands.
    std::io::Seek::rewind(&mut file)?;
    Ok(file)
}

impl Dispatch<wl_registry::WlRegistry, ()> for Layers {
    fn event(state: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, (): &(), _: &Connection, queue: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } => {
                state.changed |= state.screens.global(registry, (name, &interface, version), queue);
                match interface.as_str() {
                    "wl_compositor" => state.compositor = Some(registry.bind(name, version.min(4), queue, ())),
                    "wl_subcompositor" => state.subcompositor = Some(registry.bind(name, 1, queue, ())),
                    "wl_shm" => state.shm = Some(registry.bind(name, 1, queue, ())),
                    "wp_viewporter" => state.viewporter = Some(registry.bind(name, 1, queue, ())),
                    "zwlr_layer_shell_v1" => state.shell = Some(registry.bind(name, version.min(4), queue, ())),
                    "zwlr_gamma_control_manager_v1" => state.gammas = Some(registry.bind(name, 1, queue, ())),
                    _ => {}
                }
            }
            wl_registry::Event::GlobalRemove { name } if state.screens.gone(name).is_some() => {
                state.closed.push(name);
                state.changed = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<layer_surface::ZwlrLayerSurfaceV1, u32> for Layers {
    fn event(
        state: &mut Self,
        layer: &layer_surface::ZwlrLayerSurfaceV1,
        event: layer_surface::Event,
        name: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // What is told of a sheet that was replaced since is nothing.
        let Some(sheet) = state.sheets.get_mut(name).filter(|sheet| sheet.layer == *layer) else { return };
        match event {
            layer_surface::Event::Configure { serial, width, height } => {
                layer.ack_configure(serial);
                if let (Ok(width @ 1..), Ok(height @ 1..)) = (i32::try_from(width), i32::try_from(height)) {
                    sheet.viewport.set_destination(width, height);
                    sheet.ready = true;
                }
            }
            layer_surface::Event::Closed => state.closed.push(*name),
            _ => return,
        }
        state.changed = true;
    }
}

impl Dispatch<gamma::ZwlrGammaControlV1, u32> for Layers {
    fn event(state: &mut Self, control: &gamma::ZwlrGammaControlV1, event: gamma::Event, name: &u32, _: &Connection, _: &QueueHandle<Self>) {
        let Some(kept) = state.gamma.get_mut(name) else { return };
        *kept = match event {
            // Red, green and blue, of two bytes each.
            gamma::Event::GammaSize { size } => match memory(&vec![0; 6 * size as usize]) {
                Ok(black) if size > 0 => {
                    control.set_gamma(black.as_fd());
                    Gamma::Black(control.clone())
                }
                _ => {
                    control.destroy();
                    Gamma::Refused
                }
            },
            gamma::Event::Failed => {
                control.destroy();
                Gamma::Refused
            }
            _ => return,
        };
        state.changed = true;
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Layers {
    fn event(_: &mut Self, buffer: &wl_buffer::WlBuffer, event: wl_buffer::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

hears_of_screens!(Layers);
delegate_noop!(Layers: wl_compositor::WlCompositor);
delegate_noop!(Layers: wl_subcompositor::WlSubcompositor);
delegate_noop!(Layers: wl_subsurface::WlSubsurface);
delegate_noop!(Layers: wl_region::WlRegion);
delegate_noop!(Layers: ignore wl_surface::WlSurface);
delegate_noop!(Layers: ignore wl_shm::WlShm);
delegate_noop!(Layers: wl_shm_pool::WlShmPool);
delegate_noop!(Layers: WpViewporter);
delegate_noop!(Layers: WpViewport);
delegate_noop!(Layers: layer_shell::ZwlrLayerShellV1);
delegate_noop!(Layers: ZwlrGammaControlManagerV1);
