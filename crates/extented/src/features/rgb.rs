//! RGB color cycling modes for tees, weapons, and hooks (`re_rgb_*`).

use renet_graphics::ColorRgba;
use renet_ui::color::{ColorHsla, hsl_to_rgb};

pub const RGB_MODE_RAINBOW: i32 = 0;
pub const RGB_MODE_PULSE: i32 = 1;
pub const RGB_MODE_DARKNESS: i32 = 2;
pub const RGB_MODE_RANDOM: i32 = 3;

/// Frame-rate-independent RGB color animator without global mutable state.
#[derive(Clone, Debug)]
pub struct RgbColorAnimator {
    time: f32,
    last_swap: f32,
    rng_state: u64,
    from: ColorHsla,
    to: ColorHsla,
    current: ColorRgba,
}

impl Default for RgbColorAnimator {
    fn default() -> Self {
        Self {
            time: 0.0,
            last_swap: f32::NEG_INFINITY,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            from: ColorHsla::new(0.0, 1.0, 0.5, 1.0),
            to: ColorHsla::new(0.35, 1.0, 0.5, 1.0),
            current: ColorRgba::new(1.0, 1.0, 1.0, 1.0),
        }
    }
}

impl RgbColorAnimator {
    pub fn current(&self) -> ColorRgba {
        self.current
    }

    pub fn step(&mut self, dt: f32, mode: i32, speed_pct: i32) -> ColorRgba {
        let speed = speed_pct.clamp(0, 1000) as f32 / 100.0;
        self.time += dt.max(0.0) * speed;
        let phase = self.time.rem_euclid(1.0);

        self.current = match mode.clamp(0, 3) {
            RGB_MODE_PULSE => {
                let hue = (self.time.floor() * 0.1).rem_euclid(1.0);
                let light = 0.5 + (phase - 0.5).abs();
                hsl_to_rgb(ColorHsla::new(hue, 1.0, light, 1.0))
            }
            RGB_MODE_DARKNESS => {
                let hue = (self.time.floor() * 0.1).rem_euclid(1.0);
                let light = (0.5 - (phase - 0.5).abs()).max(0.0);
                hsl_to_rgb(ColorHsla::new(hue, 1.0, light, 1.0))
            }
            RGB_MODE_RANDOM => {
                if self.last_swap.is_infinite() || self.time - self.last_swap > 1.0 {
                    self.last_swap = self.time;
                    self.from = self.to;
                    self.to = ColorHsla::new(self.next_unit(), 1.0, self.next_unit(), 1.0);
                }
                let mixed = ColorHsla::new(
                    lerp(self.from.h, self.to.h, phase),
                    lerp(self.from.s, self.to.s, phase),
                    lerp(self.from.l, self.to.l, phase),
                    1.0,
                );
                hsl_to_rgb(mixed)
            }
            _ => hsl_to_rgb(ColorHsla::new(phase, 1.0, 0.5, 1.0)),
        };
        self.current
    }

    fn next_unit(&mut self) -> f32 {
        // splitmix64 step for smooth random target hues/lightness
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 40) as f32) / ((1u32 << 24) as f32)
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_modes_produce_valid_colors() {
        let mut anim = RgbColorAnimator::default();
        let r = anim.step(0.25, RGB_MODE_RAINBOW, 100);
        assert!(r.r >= 0.0 && r.g >= 0.0 && r.b >= 0.0 && r.a == 1.0);

        let dark0 = anim.step(0.0, RGB_MODE_DARKNESS, 100);
        let dark_mid = anim.step(0.25, RGB_MODE_DARKNESS, 100);
        assert_ne!(dark0, dark_mid);

        let rand1 = anim.step(0.1, RGB_MODE_RANDOM, 100);
        let rand2 = anim.step(1.2, RGB_MODE_RANDOM, 100);
        assert_ne!(rand1, rand2);
    }
}
