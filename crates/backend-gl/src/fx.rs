use renet_graphics::command::FxShaderId;

use crate::glsl::GlslCompiler;
use crate::program::{GlslProgram, Location, Shader, TwProgram};

const FRAGMENT_SOURCES: [(&str, &[u8]); 17] = [
    (
        "fx_base_glow.frag",
        include_bytes!("../../graphics/shaders/fx/fx_base_glow.frag"),
    ),
    (
        "fx_hook_magic_tip.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_magic_tip.frag"),
    ),
    (
        "fx_hook_magic_rope.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_magic_rope.frag"),
    ),
    (
        "fx_hook_wind.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_wind.frag"),
    ),
    (
        "fx_hook_rainbow.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_rainbow.frag"),
    ),
    (
        "fx_hook_lightning.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_lightning.frag"),
    ),
    (
        "fx_hook_tether.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_tether.frag"),
    ),
    (
        "fx_hook_burst.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_burst.frag"),
    ),
    (
        "fx_hook_glow.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hook_glow.frag"),
    ),
    (
        "fx_spawn_fx.frag",
        include_bytes!("../../graphics/shaders/fx/fx_spawn_fx.frag"),
    ),
    (
        "fx_hammer_hit.frag",
        include_bytes!("../../graphics/shaders/fx/fx_hammer_hit.frag"),
    ),
    (
        "fx_tee_tail.frag",
        include_bytes!("../../graphics/shaders/fx/fx_tee_tail.frag"),
    ),
    (
        "fx_weapon_laser.frag",
        include_bytes!("../../graphics/shaders/fx/fx_weapon_laser.frag"),
    ),
    (
        "fx_cursor_trail.frag",
        include_bytes!("../../graphics/shaders/fx/fx_cursor_trail.frag"),
    ),
    (
        "fx_cursor_click.frag",
        include_bytes!("../../graphics/shaders/fx/fx_cursor_click.frag"),
    ),
    (
        "fx_frost_overlay.frag",
        include_bytes!("../../graphics/shaders/fx/fx_frost_overlay.frag"),
    ),
    (
        "fx_ice_block.frag",
        include_bytes!("../../graphics/shaders/fx/fx_ice_block.frag"),
    ),
];

pub(crate) struct FxProgram {
    pub(crate) tw: TwProgram,
    pub(crate) loc_params: Location,
}

#[derive(Default)]
pub(crate) struct FxPrograms {
    programs: Vec<FxProgram>,
}

impl FxPrograms {
    pub(crate) fn init(
        gl: &glow::Context,
        compiler: &GlslCompiler,
        prim_vert: &[u8],
    ) -> Result<Self, &'static str> {
        let mut compiler = compiler.clone();
        compiler.clear_defines();
        compiler.add_define("RENET_OPENGL", "");
        let vertex = Shader::from_bytes(
            gl,
            &compiler,
            "shader/prim.vert",
            prim_vert,
            glow::VERTEX_SHADER,
        );
        let mut result = Self::default();
        for i in 0..FRAGMENT_SOURCES.len() {
            let (name, source) = FRAGMENT_SOURCES[i];
            match build_program(gl, &compiler, &vertex, name, source) {
                Ok(program) => result.programs.push(program),
                Err(()) => {
                    result.delete_all(gl);
                    return Err(name);
                }
            }
        }
        Ok(result)
    }

    pub(crate) fn is_initialized(&self) -> bool {
        self.programs.len() == FRAGMENT_SOURCES.len()
    }

    pub(crate) fn program(&mut self, shader_id: FxShaderId) -> &mut FxProgram {
        &mut self.programs[shader_id.as_u32() as usize]
    }

    pub(crate) fn delete_all(&mut self, gl: &glow::Context) {
        for i in &mut self.programs {
            i.tw.program.delete(gl);
        }
        self.programs.clear();
    }
}

fn build_program(
    gl: &glow::Context,
    compiler: &GlslCompiler,
    vertex: &Shader<'_>,
    name: &str,
    source: &[u8],
) -> Result<FxProgram, ()> {
    let fragment = Shader::from_bytes(gl, compiler, name, source, glow::FRAGMENT_SHADER);
    let mut program = GlslProgram::default();
    program.create(gl);
    let attached = program.add_shader(gl, vertex) && program.add_shader(gl, &fragment);
    if !attached || !program.link(gl) {
        program.delete_unlinked(gl);
        return Err(());
    }
    let loc_pos = program.uniform_loc(gl, "gPos");
    let loc_params = program.uniform_loc(gl, "gFx.gParams[0]");
    if loc_pos.is_none() || loc_params.is_none() {
        log::error!(target: "gfx/opengl/shader", "Required effect uniforms are missing in '{name}'.");
        program.delete(gl);
        return Err(());
    }
    Ok(FxProgram {
        tw: TwProgram {
            program,
            loc_pos,
            ..TwProgram::default()
        },
        loc_params,
    })
}
