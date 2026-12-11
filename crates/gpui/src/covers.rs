//! Cover pictures for GPUI: the core's `Loader` decodes them, this wraps the finished ones as `RenderImage`s.

use gpui::RenderImage;
use image::Frame;
use mpdgrid_core::covers::{Art, Cover, Loader};
use std::{collections::HashMap, sync::Arc};

/// The pictures loaded so far, by cover and thumbnail size (`None`: it failed to load).
pub struct Covers {
    loader: Loader,
    cache: HashMap<(Cover, u32), Option<Arc<RenderImage>>>,
}

impl Covers {
    /// `wake` is called when a cover has loaded and a frame is due.
    pub fn new(art: Art, wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self { loader: Loader::new(art, wake), cache: HashMap::new() }
    }

    /// The picture if it has loaded, else asks for it (`size`: the longest edge of the thumbnail, in pixels).
    pub fn get(&mut self, cover: &Cover, size: u32) -> Option<Arc<RenderImage>> {
        for (cover, size, image) in self.loader.finished() {
            // GPUI draws BGRA.
            let image = image.map(|mut i| {
                i.pixels_mut().for_each(|p| p.0.swap(0, 2));
                Arc::new(RenderImage::new([Frame::new(i)]))
            });
            self.cache.insert((cover, size), image);
        }
        let key = (cover.clone(), size);
        match self.cache.get(&key) {
            Some(image) => image.clone(),
            None => {
                self.loader.request(cover, size);
                None
            }
        }
    }
}
