// Ria original, no Ardia source.

//! Pictures of a window's Rune layers drawn into an offscreen texture, so they do not depend on what macOS shows:
//! a covered window draws nothing on screen, and a window capture of it is blank (issue #536).

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

use rune::render::Offscreen;
use rune::{Compositor, Frame};

/// One layer's picture: premultiplied RGBA8, `width` by `height` device pixels.
pub(crate) struct Picture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

struct Drawn {
    target: Offscreen,
    device: wgpu::Device,
    bgra: bool,
}

/// Shared between a layer and its compositor: `armed` asks the next frame to also draw into an offscreen target.
#[derive(Default)]
pub(crate) struct Capture {
    armed: Cell<bool>,
    drawn: RefCell<Option<Drawn>>,
}

impl Capture {
    pub fn arm(&self) {
        self.drawn.take();
        self.armed.set(true);
    }

    /// The picture of the frame drawn since `arm`, read back from the GPU after that frame was submitted.
    pub fn take(&self) -> Option<Picture> {
        self.armed.set(false);
        let Drawn {
            target,
            device,
            bgra,
        } = self.drawn.take()?;
        let mut rgba = target.read(&device);
        if bgra {
            rgba.as_chunks_mut::<4>()
                .0
                .iter_mut()
                .for_each(|px| px.swap(0, 2));
        }
        Some(Picture {
            rgba,
            width: target.width,
            height: target.height,
        })
    }
}

/// Draws Rune's default frame into the layer, and once more into an offscreen target while a capture is armed.
pub(crate) struct CaptureCompositor(pub Rc<Capture>);

impl<S: 'static> Compositor<S> for CaptureCompositor {
    fn render(&mut self, f: &mut Frame<'_, S>) {
        f.draw_ui();
        if !self.0.armed.replace(false) {
            return;
        }
        let target = Offscreen::with_format(f.device, f.size.0, f.size.1, f.format);
        f.ui.draw(f.encoder, &target.view, f.rt.clear_color());
        target.copy(f.encoder);
        let bgra = matches!(
            f.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        self.0.drawn.replace(Some(Drawn {
            target,
            device: f.device.clone(),
            bgra,
        }));
    }

    fn draws_own(&self) -> bool {
        false
    }
}

/// Draws premultiplied `top` over `base` in place. Both have the same size.
pub(crate) fn over(base: &mut Picture, top: &Picture) {
    for (b, t) in base
        .rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(top.rgba.as_chunks::<4>().0.iter())
    {
        let keep = 255 - u32::from(t[3]);
        for i in 0..4 {
            b[i] = (u32::from(t[i]) + (u32::from(b[i]) * keep + 127) / 255).min(255) as u8;
        }
    }
}

/// Writes a premultiplied picture as a straight-alpha PNG.
pub(crate) fn write(mut picture: Picture, path: &Path) -> Result<(), String> {
    for px in picture.rgba.as_chunks_mut::<4>().0.iter_mut() {
        let a = u32::from(px[3]);
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    rune::render::write_png(path, picture.width, picture.height, &picture.rgba)
        .map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn over_then_write_unpremultiplies() {
        let mut base = Picture {
            rgba: vec![0, 0, 200, 200, 10, 20, 30, 255],
            width: 2,
            height: 1,
        };
        let top = Picture {
            rgba: vec![100, 0, 0, 100, 0, 0, 0, 0],
            width: 2,
            height: 1,
        };
        over(&mut base, &top);
        assert_eq!(base.rgba, vec![100, 0, 122, 222, 10, 20, 30, 255]);
        let path = std::env::temp_dir().join(format!("ria-shot-test-{}.png", std::process::id()));
        write(base, &path).unwrap();
        let png = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }
}
