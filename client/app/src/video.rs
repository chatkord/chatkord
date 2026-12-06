//! The call's pictures in the window: each shown stream's newest picture drawn, on the window's own device, into a
//! texture of its own size, which Slint then shows as an image fitted to its tile. `picture::Current` owns what the
//! picture is (planes copied up, or a buffer imported where it is); its tile's fit and corners are the window's.

use std::collections::HashMap;

use choices::Mirror;
use picture::{Crop, Current, Framing, Painter, Shape, Slot};
use screens::{Lens, Seen, fit};
use terms::MemberId;
use ui::Painted;

/// The textures a tile is drawn into: two, taken in turn, since Slint repaints an image only once it is another.
struct Targets {
    size: (u32, u32),
    pair: [wgpu::Texture; 2],
    next: usize,
}

/// One stream's picture and the tile it was last placed in.
struct Tile {
    current: Current,
    framing: Framing,
    targets: Option<Targets>,
    /// What the window placed it as in its last placement; none while no tile shows it.
    at: Option<Painted>,
    /// Placed in the placement being made.
    placed: bool,
    /// What the image last given was drawn for.
    drawn: Option<(Painted, (u32, u32))>,
    /// The image last given, which a tile laid out again is given once more.
    image: Option<slint::Image>,
}

impl Tile {
    fn new(painter: &Painter, device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            current: Current::default(),
            framing: painter.framing(device, queue),
            targets: None,
            at: None,
            placed: false,
            drawn: None,
            image: None,
        }
    }

    /// Shows nothing until the next picture.
    fn forget(&mut self) {
        self.current = Current::default();
        self.at = None;
        self.drawn = None;
        self.image = None;
    }

    /// The next texture to draw into, made again when the tile's size changed.
    fn target(&mut self, device: &wgpu::Device, size: (u32, u32)) -> wgpu::Texture {
        let targets = match self.targets.take() {
            Some(targets) if targets.size == size => targets,
            _ => {
                let made = || {
                    device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("a picture's tile"),
                        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: FORMAT,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    })
                };
                Targets { size, pair: [made(), made()], next: 0 }
            }
        };
        let texture = targets.pair[targets.next].clone();
        self.targets = Some(Targets { next: 1 - targets.next, ..targets });
        texture
    }
}

/// What Slint takes a texture as: its values are display-encoded already, so they are not encoded again.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// What a stream says only once in a run.
#[derive(Default)]
struct Told {
    /// A picture too large for this GPU: a stream sends many, and one line says it.
    too_large: bool,
    /// The first picture taken onto the device.
    taken: bool,
}

/// The call's pictures on the window's device: each member's screen and camera, and this account's own.
pub(crate) struct Video {
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: Painter,
    screens: HashMap<MemberId, Tile>,
    cameras: HashMap<MemberId, Tile>,
    own: Tile,
    own_camera: Tile,
    told: Told,
}

impl Video {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let painter = Painter::new(device, FORMAT);
        let own = Tile::new(&painter, device, queue);
        let own_camera = Tile::new(&painter, device, queue);
        Self {
            device: device.clone(),
            queue: queue.clone(),
            painter,
            screens: HashMap::new(),
            cameras: HashMap::new(),
            own,
            own_camera,
            told: Told::default(),
        }
    }

    /// `painted` placed in a tile no larger than `within` pixels, its pictures arriving in `slot`: the newest taken,
    /// and drawn when it or its lens changed. The image the tile is to be given (`again` asks for it even when nothing
    /// changed), an empty one once its picture went, none for a picture that is no stream's.
    pub(crate) fn place(
        &mut self,
        painted: &Painted,
        within: (u32, u32),
        slot: Option<&Slot>,
        again: bool,
    ) -> Option<slint::Image> {
        let limit = self.device.limits().max_texture_dimension_2d;
        let Video { device, queue, painter, screens, cameras, own, own_camera, told } = self;
        let tile = match painted {
            Painted::Screen { user_id, .. } => {
                screens.entry(user_id.clone()).or_insert_with(|| Tile::new(painter, device, queue))
            }
            Painted::Camera { user_id } => {
                cameras.entry(user_id.clone()).or_insert_with(|| Tile::new(painter, device, queue))
            }
            Painted::OwnScreen(_) => own,
            Painted::OwnCamera(..) => own_camera,
            Painted::Still(..) | Painted::Cropping | Painted::Picture { .. } => return None,
        };
        tile.placed = true;
        tile.at = Some(painted.clone());
        let mut gpu = Gpu { device, queue, painter, told, limit };
        refresh(tile, &mut gpu, painted, within, slot, again)
    }

    /// Each tile placed now, no larger than `within` pixels, with its stream's newest picture where one arrived in the
    /// slot `feed` finds for it: the images to give, each with what it is painted for.
    pub(crate) fn pictured(
        &mut self,
        within: (u32, u32),
        feed: impl Fn(&Painted) -> Option<Slot>,
    ) -> Vec<(Painted, slint::Image)> {
        let limit = self.device.limits().max_texture_dimension_2d;
        let Video { device, queue, painter, screens, cameras, own, own_camera, told } = self;
        let mut gpu = Gpu { device, queue, painter, told, limit };
        // Only what the last placement placed, and without marking it placed again: a tile no view shows any more is
        // let go by the next trim, not kept drawing.
        [own, own_camera]
            .into_iter()
            .chain(screens.values_mut())
            .chain(cameras.values_mut())
            .filter_map(|tile| {
                let painted = tile.at.clone()?;
                let slot = feed(&painted);
                let image = refresh(tile, &mut gpu, &painted, within, slot.as_ref(), false)?;
                Some((painted, image))
            })
            .collect()
    }

    /// Once a placement is made: a member's stream no tile shows keeps its last picture, so a tile shown again has it
    /// at once (its stream may be held meanwhile), and goes, with its textures, once its watch ended; this account's
    /// own show nothing until shown again.
    pub(crate) fn trim(&mut self, feed: impl Fn(&Painted) -> Option<Slot>) {
        for tiles in [&mut self.screens, &mut self.cameras] {
            tiles.retain(|_, tile| {
                if std::mem::take(&mut tile.placed) {
                    return true;
                }
                if let Some(painted) = tile.at.take()
                    && let Some(slot) = feed(&painted)
                {
                    tile.current.follow(&slot);
                }
                tile.current.size().is_some()
            });
        }
        for own in [&mut self.own, &mut self.own_camera] {
            if !std::mem::take(&mut own.placed) {
                own.forget();
            }
        }
    }
}

/// The window's device and what draws on it, for one tile at a time.
struct Gpu<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    painter: &'a Painter,
    told: &'a mut Told,
    /// The largest side of a texture this device makes.
    limit: u32,
}

/// `tile`'s newest picture from `slot` taken and drawn when it or what it is painted as changed: the image to give
/// (`again` asks for it even when nothing changed), an empty one once its picture went.
fn refresh(
    tile: &mut Tile,
    gpu: &mut Gpu<'_>,
    painted: &Painted,
    within: (u32, u32),
    slot: Option<&Slot>,
    again: bool,
) -> Option<slint::Image> {
    let took = slot.is_some_and(|slot| take(tile, slot, within, gpu.device, gpu.queue, gpu.painter, gpu.told));
    let Some((width, height)) = tile.current.size() else {
        // Its watch ended: the tile shows nothing more of it.
        tile.drawn = None;
        return tile.image.take().map(|_| slint::Image::default());
    };
    let size = (width.min(gpu.limit), height.min(gpu.limit));
    let wanted = (painted.clone(), size);
    if !took && tile.drawn.as_ref() == Some(&wanted) {
        return tile.image.clone().filter(|_| again);
    }
    let image = draw(tile, gpu.device, gpu.queue, gpu.painter, painted, size)?;
    tile.drawn = Some(wanted);
    tile.image = Some(image.clone());
    Some(image)
}

/// Takes the slot's newest picture onto the device, if one waits, after telling the slot the most it is drawn at;
/// whether one was taken.
fn take(
    tile: &mut Tile,
    slot: &Slot,
    within: (u32, u32),
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    painter: &Painter,
    told: &mut Told,
) -> bool {
    slot.want(within);
    tile.current.follow(slot);
    let Some(frame) = slot.take() else { return false };
    let first = tile.current.size().is_none();
    if tile.current.show(device, queue, painter, slot, frame).is_err() && !std::mem::replace(&mut told.too_large, true)
    {
        report::note!(warn, "a shared picture is larger than this GPU can show, so it is not drawn");
    }
    if let Some((width, height)) = tile.current.size().filter(|_| first) {
        report::note!(info, "watched screen: first picture painted", width = width, height = height);
    }
    if !std::mem::replace(&mut told.taken, true) {
        // The one fact this window is here to show: a decoded picture becomes a picture on its own device,
        // whatever shape it arrives in. A surface this device cannot import leaves it saying `none`.
        let size = tile.current.size();
        report::note!(
            info,
            "picture on the window's device",
            width = size.map(|(width, _)| width),
            height = size.map(|(_, height)| height)
        );
    }
    true
}

/// Which part of the picture, drawn `size` pixels, is drawn there: a screen through its lens, a camera whole, one's
/// own camera mirrored as chosen. The window fits the texture to its tile: a screen within it, a camera covering it.
fn seen(painted: &Painted, size: (u32, u32)) -> Option<Seen> {
    let whole = fit(size, size)?;
    match painted {
        Painted::Screen { lens, .. } => lens.seen(whole, size),
        Painted::OwnScreen(_) | Painted::Camera { .. } | Painted::OwnCamera(Mirror::Off, _) => {
            Lens::WHOLE.seen(whole, size)
        }
        Painted::OwnCamera(Mirror::On, _) => Lens::WHOLE.seen(whole, size).map(Seen::mirrored),
        Painted::Still(..) | Painted::Cropping | Painted::Picture { .. } => None,
    }
}

/// The tile's picture drawn into its next texture, `size` pixels, a zoomed screen's edges clear, as the image Slint
/// shows; none while there is nothing to draw or the texture is refused.
fn draw(
    tile: &mut Tile,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    painter: &Painter,
    painted: &Painted,
    size: (u32, u32),
) -> Option<slint::Image> {
    let Seen { viewport: [left, top, width, height], window } = seen(painted, size)?;
    let texture = tile.target(device, size);
    tile.framing.shape(queue, Shape { left: 0.0, top: 0.0, width: size.0 as f32, height: size.1 as f32, radius: 0.0 });
    let [crop_left, crop_top, crop_width, crop_height] = window;
    tile.framing.set(queue, Crop { left: crop_left, top: crop_top, width: crop_width, height: crop_height });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("a picture's tile"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_viewport(left, top, width, height, 0.0, 1.0);
        tile.current.draw(painter, &mut pass, &tile.framing);
    }
    queue.submit([encoder.finish()]);
    slint::Image::try_from(texture).ok()
}
