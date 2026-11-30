//! The GPU the window paints with, chosen before the window has a surface: its toolkit makes the surface on the
//! adapter chosen. A machine with no graphics adapter says so and skips.

use crate::common::skipped;

mod lab {
    use super::*;

    #[test]
    fn a_gpu_that_paints_is_chosen_before_any_window_is_made() {
        tier::lab();
        let asleep = picture::Asleep::now();
        let instance = picture::instance(None);
        let adapters = picture::adapters(&instance);
        if adapters.is_empty() {
            skipped("no graphics adapter opens on this machine");
            return;
        }
        let (adapter, _) =
            picture::painting(&adapters, &asleep).expect("an adapter that paints, with no surface to ask");
        let info = adapter.get_info();
        assert!(adapters.iter().any(|listed| listed.get_info() == info), "one of those listed: {info:?}");
    }
}
