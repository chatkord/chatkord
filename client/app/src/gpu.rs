//! The GPU the window paints with: chosen and made here, on the adapter that also decodes where one does, and handed
//! to Slint whole, so the decoders, the video tiles and the window share one device.

use std::sync::Arc;

use picture::{EndsAlone, IMPORT_FEATURES};

use crate::unhosted::Unhosted;

/// The graphics API as a fact: a word the source wrote.
fn backend(backend: wgpu::Backend) -> report::Fact {
    use wgpu::Backend;
    report::Fact::Word(match backend {
        Backend::Noop => report::word!("noop"),
        Backend::Vulkan => report::word!("Vulkan"),
        Backend::Metal => report::word!("Metal"),
        Backend::Dx12 => report::word!("Direct3D 12"),
        Backend::Gl => report::word!("OpenGL"),
        Backend::BrowserWebGpu => report::word!("WebGPU"),
    })
}

/// The adapter's name, driver and backend as the debug report's "Graphics" section: a name passes only as a product
/// name, so a path a driver puts in one is withheld.
pub fn graphics(info: &wgpu::AdapterInfo, decodes_here: bool) -> report::Section {
    use wgpu::DeviceType;
    let device = report::Fact::Word(match info.device_type {
        DeviceType::Other => report::word!("other"),
        DeviceType::IntegratedGpu => report::word!("integrated"),
        DeviceType::DiscreteGpu => report::word!("discrete"),
        DeviceType::VirtualGpu => report::word!("virtual"),
        DeviceType::Cpu => report::word!("processor"),
    });
    let rows = (|| {
        let mut rows = report::Section::new("Graphics");
        rows.push("adapter", &report::Product::fact_of(&info.name))?;
        rows.push("driver", &report::Product::fact_of(&info.driver))?;
        rows.push("driver info", &report::Product::fact_of(&info.driver_info))?;
        rows.push("backend", &backend(info.backend))?;
        rows.push("kind", &device)?;
        rows.push("decodes on this adapter", &decodes_here)?;
        Ok::<_, report::Full>(rows)
    })();
    rows.unwrap_or_else(|_| report::Section::absent("Graphics"))
}

/// The GPU the window paints with: one device, which the decoders decode onto too. Its handles end under the loader's
/// lock, so the run keeps them past the window; the fields end in order, the device first and the instance last.
pub(crate) struct Gpu {
    pub(crate) device: EndsAlone<wgpu::Device>,
    pub(crate) queue: EndsAlone<wgpu::Queue>,
    adapter: EndsAlone<wgpu::Adapter>,
    instance: EndsAlone<wgpu::Instance>,
    /// Where a decoder decodes so its pictures are on this device.
    pub(crate) painting: picture::Painting,
    /// The adapter, as a debug report states it.
    pub(crate) graphics: report::Section,
}

impl Gpu {
    /// The adapter that paints, with a device on it; `lost` is called when that device is lost, which nothing
    /// mends: Slint is handed this one device and takes no other.
    pub(crate) fn made(lost: impl Fn() + Send + Sync + 'static) -> Result<Gpu, Unhosted> {
        let asleep = picture::Asleep::now();
        // No display yet: Slint opens it once it is handed the device, and Vulkan presents without one.
        let instance = picture::instance(None);
        let adapters = picture::adapters(&instance);
        let (adapter, node) = picture::painting(&adapters, &asleep).ok_or(Unhosted::NoGpu)?;
        drop(adapters);
        let info = adapter.get_info();
        let graphics = graphics(&info, node.is_some());
        report::note!(
            info,
            "adapter",
            gpu = report::Product::fact_of(&info.name),
            backend = backend(info.backend),
            decodes_here = node.is_some()
        );
        let (device, queue) = picture::device(
            &adapter,
            &wgpu::DeviceDescriptor {
                label: Some("window"),
                required_features: adapter.features() & IMPORT_FEATURES,
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                trace: wgpu::Trace::Off,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
            },
        )
        .map_err(|_| Unhosted::NoDevice)?;
        // wgpu's default answer to a validation error is a panic, which would end the window over one bad picture.
        device.on_uncaptured_error(Arc::new(|_| {
            // The error is wgpu's own text, which can name an adapter or a path: only that it came is kept.
            report::note!(error, "the graphics device reported an error");
        }));
        device.set_device_lost_callback(move |reason, _| {
            // A device ended on purpose, as the run ends, is not lost.
            if reason == wgpu::DeviceLostReason::Destroyed {
                return;
            }
            // The reason's text is the driver's own, which can name an adapter: only that it came is kept.
            report::note!(error, "the graphics device was lost");
            lost();
        });
        report::note!(
            info,
            "import features on the device we made",
            imports = device.features().contains(IMPORT_FEATURES)
        );
        let painting = picture::Painting::of(&device, node);
        Ok(Gpu { device, queue, adapter: EndsAlone::new(adapter), instance, painting, graphics })
    }

    /// Makes Slint paint with this device: Skia on wgpu, through `backend` (the host's, "winit" on the desktop), as
    /// `host` adds to the selection.
    pub(crate) fn select(
        &self,
        backend: &str,
        host: impl FnOnce(slint::BackendSelector) -> slint::BackendSelector,
    ) -> Result<(), Unhosted> {
        let given = slint::wgpu_30::WGPUConfiguration::Manual {
            instance: (*self.instance).clone(),
            adapter: (*self.adapter).clone(),
            device: (*self.device).clone(),
            queue: (*self.queue).clone(),
        };
        let selector = slint::BackendSelector::new()
            .backend_name(backend.into())
            .renderer_name("skia".into())
            .require_wgpu_30(given);
        // Slint's error is its own text, which can name the system's libraries: only that it refused is kept.
        host(selector).select().map_err(|_| Unhosted::NoBackend)
    }
}
