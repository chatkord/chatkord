//! FFmpeg's Vulkan device under MangoHud's layer, which many sessions turn on for every program: before 0.8.5 it
//! fetches a device's queues by `vkGetDeviceQueue`, which finds none created with a flag, and then crashes inside
//! `vkCreateDevice`. The device is opened in a child of the test binary, so a crash is the child's exit, read here.

use crate::common::skipped;
use media::Backend;
use media::av::HwDevice;
use std::io::Write;
use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};

/// Set in the child's environment alone: it opens the device and says what it found.
const CHILD: &str = "CHATKORD_OVERLAY_CHILD";
/// The start of the layer's name, whichever architecture's manifest the loader read.
const LAYER: &str = "VK_LAYER_MANGOHUD_overlay";
/// What the child says: the layer is not installed, no Vulkan device opens, the device opened.
const NO_LAYER: &str = "no-layer";
const NO_DEVICE: &str = "no-device";
const OPENED: &str = "opened";
/// The extension whose queue flag the layer's old queue fetch cannot see.
const FLAGGED_QUEUES: &std::ffi::CStr = c"VK_KHR_internally_synchronized_queues";

/// Whether the Vulkan loader, in this process's environment, lists the layer.
fn layer_listed() -> bool {
    // SAFETY: loading the system's Vulkan loader runs its initialisers, which is what asking for Vulkan means.
    let Ok(entry) = (unsafe { ash::Entry::load() }) else {
        return false;
    };
    // SAFETY: the entry is live for the call.
    let layers = unsafe { entry.enumerate_instance_layer_properties() }.unwrap_or_default();
    layers.iter().any(|layer| layer.layer_name_as_c_str().is_ok_and(|name| name.to_string_lossy().starts_with(LAYER)))
}

/// The child: one line saying what it found, then its exit; a crash in the layer ends it by a signal first.
fn child() {
    let said = if !layer_listed() {
        NO_LAYER.to_owned()
    } else {
        match HwDevice::open(Backend::Vulkan, None, media::Validation::Off) {
            None => NO_DEVICE.to_owned(),
            Some(device) => format!("{OPENED} flagged={}", device.vulkan_enabled(FLAGGED_QUEUES)),
        }
    };
    let _ = writeln!(std::io::stdout(), "{said}");
}

mod lab {
    use super::*;

    #[test]
    fn a_vulkan_device_opens_under_mangohud_with_queues_it_can_fetch() {
        tier::lab();
        if std::env::var_os(CHILD).is_some() {
            return child();
        }
        let output = Command::new(std::env::current_exe().expect("the test binary's path"))
            .args([
                "--exact",
                "overlay::lab::a_vulkan_device_opens_under_mangohud_with_queues_it_can_fetch",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .env("MANGOHUD", "1")
            .env_remove("DISABLE_MANGOHUD")
            .stdin(Stdio::null())
            .output()
            .expect("a child of the test binary runs");
        let status = output.status;
        let said = String::from_utf8_lossy(&output.stdout);
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(
            status.signal().is_none() && status.success(),
            "opening a Vulkan device under MangoHud ended the process ({status}): {errors}"
        );
        if said.lines().any(|line| line == NO_LAYER) {
            return skipped("MangoHud's Vulkan layer is not installed, so its queue fetch is not met");
        }
        if said.lines().any(|line| line == NO_DEVICE) {
            return skipped("no Vulkan device opens here, so there are no queues to fetch");
        }
        assert!(
            said.lines().any(|line| line == format!("{OPENED} flagged=false")),
            "the device opened under MangoHud with queues the layer cannot fetch: {said}"
        );
    }
}
