//! Procedural leaf sprite mask used by Whirlwind hook foliage.

use renet_graphics::{Graphics, TextureHandle};
use renet_image::{ImageFormat, ImageInfo};

#[derive(Clone, Copy, Default)]
pub struct HookMaskTextures {
    pub leaf: TextureHandle,
}

fn make_leaf_texture(gfx: &mut Graphics) -> TextureHandle {
    let size = 64usize;
    let mut data = vec![0u8; size * size * 4];
    for y in 0..size {
        let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
        for x in 0..size {
            let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let half_w = 0.5 * (1.0 - u * u).max(0.0).powf(0.8) * (1.0 - 0.25 * u);
            let inside = half_w - v.abs();
            let stem = u < -0.8 && v.abs() < 0.05;
            let mut alpha = (inside / 0.05).clamp(0.0, 1.0);
            let mut shade = 0.8 + 0.2 * ((v + 1.0) * 0.5);
            if inside < 0.07 {
                shade = 0.45;
            } else if v.abs() < 0.03 && u.abs() < 0.8 {
                shade *= 0.7;
            }
            if stem {
                alpha = 1.0;
                shade = 0.45;
            }
            let s_byte = (shade.clamp(0.0, 1.0) * 255.0).round() as u8;
            let a_byte = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
            let idx = (y * size + x) * 4;
            data[idx] = s_byte;
            data[idx + 1] = s_byte;
            data[idx + 2] = s_byte;
            data[idx + 3] = a_byte;
        }
    }
    let info = ImageInfo {
        width: size,
        height: size,
        format: ImageFormat::Rgba,
        data,
    };
    gfx.load_texture_raw_move(info, 0, Some("re_hook_leaf"))
}

impl HookMaskTextures {
    pub fn ensure(&mut self, gfx: &mut Graphics) {
        if !self.leaf.is_valid() {
            self.leaf = make_leaf_texture(gfx);
        }
    }

    pub fn unload(&mut self, gfx: &mut Graphics) {
        if self.leaf.is_valid() {
            gfx.unload_texture(&mut self.leaf);
            self.leaf = TextureHandle::default();
        }
    }
}
