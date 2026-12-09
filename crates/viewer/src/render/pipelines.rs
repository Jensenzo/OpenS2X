//! How many of the render world's pipelines are still being made. A game's
//! view is not on screen whole until every pipeline its first frames ask
//! for is ready: Bevy makes them in the background and leaves out what
//! would draw with one still being made. The loading picture
//! (`menus::menu::loading_step`) stays until none is left.
//!
//! The render world's existing pipeline step (`stored`) counts them once a
//! frame into a number of the program's own, not a resource: one more
//! system or resource in the render world changed the order of its other
//! systems and left the water out of a game's first frames.

use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::render::render_resource::PipelineCache;

/// The pipelines waiting to be made, as the last counted frame left them;
/// 0 until a render world counts.
static WAITING: AtomicUsize = AtomicUsize::new(0);

/// The pipelines still being made.
pub fn waiting() -> usize {
    WAITING.load(Ordering::Relaxed)
}

/// The count of `cache`, from the render world.
pub(crate) fn count(cache: &PipelineCache) {
    WAITING.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}
