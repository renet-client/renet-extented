#![cfg(target_os = "linux")]

mod support;

use renet_graphics::command::{Command, FxShaderId};
use support::{Harness, quad, state, white};

#[test]
fn fx_base_glow_draws_visible_pixels() {
    let mut harness = Harness::new();
    harness.clear();
    let mut params = [0.0; 16];
    params[..4].copy_from_slice(&[3.5, 1.0, 1.5, 0.0]);
    harness.run(Command::RenderFxQuad {
        state: state(),
        shader_id: FxShaderId::BaseGlow,
        params,
        vertices: quad(white()),
    });
    let pixels = harness.pixels();
    assert!(
        pixels.chunks_exact(4).any(|pixel| pixel[3] > 0),
        "FX quad must draw visible pixels"
    );
}
