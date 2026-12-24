//! Pictures ready for a 3D camera: with smaller copies of themselves, so that what is far away
//! does not shimmer. The engine makes none for JPEGs on the web.

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    prelude::*,
};

fn sampler(repeat: bool) -> ImageSampler {
    let edge = if repeat { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge };
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: edge,
        address_mode_v: edge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..default()
    })
}

/// Reads a JPEG that ships with the game. `color` is false for relief, which is numbers, not paint.
pub fn read(bytes: &[u8], color: bool) -> Image {
    let kind = ImageType::Extension("jpg");
    let mut image = Image::from_buffer(bytes, kind, CompressedImageFormats::NONE, color, sampler(true), RenderAssetUsages::RENDER_WORLD)
        .expect("a picture is damaged");
    shrink(&mut image);
    image.sampler = sampler(true);
    image
}

/// Adds the smaller copies.
pub fn shrink(image: &mut Image) {
    let size = image.texture_descriptor.size;
    let (mut w, mut h) = (size.width as usize, size.height as usize);
    let Some(data) = image.data.as_mut() else { return };
    if image.texture_descriptor.mip_level_count != 1 || data.len() != w * h * 4 {
        return;
    }
    let (mut from, mut levels) = (0, 1);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let start = data.len();
        data.reserve(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                let (x0, y0) = (x * 2, y * 2);
                let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
                for c in 0..4 {
                    let at = |x: usize, y: usize| u32::from(data[from + (y.min(h - 1) * w + x.min(w - 1)) * 4 + c]);
                    let sum = at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1);
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        (from, w, h, levels) = (start, nw, nh, levels + 1);
    }
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = sampler(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_copies_go_down_to_a_single_dot() {
        let mut i = read(include_bytes!("../art/carpet.jpg"), true);
        let (w, h) = (i.width(), i.height());
        let (mut a, mut b, mut all, mut n) = (w, h, w * h, 1);
        while a > 1 || b > 1 {
            (a, b, n) = ((a / 2).max(1), (b / 2).max(1), n + 1);
            all += a * b;
        }
        assert_eq!(i.texture_descriptor.mip_level_count, n);
        assert_eq!(i.data.as_ref().unwrap().len() as u32, all * 4);
        // Doing it twice changes nothing.
        shrink(&mut i);
        assert_eq!(i.texture_descriptor.mip_level_count, n);
    }
}
