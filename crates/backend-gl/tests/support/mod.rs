mod egl;

use std::fs::File;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use glow::HasContext;
use renet_backend_gl::{BackendType, Capabilities, Gl3Processor, InitParams, RunCommandResult};
use renet_graphics::command::{BlendMode, Color8, ColorF, Command, State, WrapMode};
use renet_graphics::{Storage, Vec2, Vertex};

use egl::EglContext;

pub const WIDTH: i32 = 96;
pub const HEIGHT: i32 = 96;
static CONTEXT_LOCK: Mutex<()> = Mutex::new(());

struct RuntimeStorage(PathBuf);

impl Storage for RuntimeStorage {
    fn open_read(&self, filename: &str, storage_type: i32) -> Option<Box<dyn Read>> {
        let _ = storage_type;
        let path = self.0.join(filename);
        Some(Box::new(File::open(&path).unwrap_or_else(|error| {
            panic!(
                "cannot open staged runtime shader {}: {error}; run scripts/dev.py first",
                path.display()
            )
        })))
    }

    fn open_write(
        &self,
        filename: &str,
        storage_type: i32,
    ) -> (Option<Box<dyn Write + Send>>, String) {
        panic!("FX test must not write runtime storage: {filename}, {storage_type}");
    }
}

pub struct Harness {
    pub processor: Gl3Processor,
    context: EglContext,
    guard: MutexGuard<'static, ()>,
}

impl Harness {
    pub fn new() -> Self {
        let guard = CONTEXT_LOCK
            .lock()
            .expect("another EGL rendering test panicked");
        let context = EglContext::new(WIDTH, HEIGHT);
        let mut processor = unsafe { Gl3Processor::new(context.load_gl()) };
        let executable = std::env::current_exe().expect("test executable path is required");
        let profile = executable
            .parent()
            .and_then(|path| path.parent())
            .expect("Cargo profile directory is required");
        let storage = RuntimeStorage(profile.join("data"));
        let params = InitParams {
            storage: &storage,
            requested_backend: BackendType::OpenGl,
            requested_version: (3, 3, 0),
            glew_version: (3, 3, 0),
            texture_lod_bias: -500,
            dbg_gfx: 0,
        };
        let outcome = processor.init(&params, &mut Capabilities::default(), &mut 0);
        assert_eq!(
            outcome.init_error, 0,
            "GL initialization failed: {outcome:?}"
        );
        let mut result = Self {
            processor,
            context,
            guard,
        };
        result.viewport(0, 0, WIDTH, HEIGHT);
        result.assert_no_error();
        result
    }

    pub fn run(&mut self, command: Command) {
        assert_eq!(
            self.processor.run_command(&command),
            RunCommandResult::Handled
        );
    }

    pub fn viewport(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.run(Command::UpdateViewport {
            x,
            y,
            width,
            height,
            drawable_width: WIDTH,
            drawable_height: HEIGHT,
            by_resize: false,
        });
    }

    pub fn clear(&mut self) {
        self.run(Command::Clear {
            color: ColorF {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            },
            force_clear: true,
        });
    }

    pub fn pixels(&self) -> Vec<u8> {
        let mut pixels = vec![0; (WIDTH * HEIGHT * 4) as usize];
        unsafe {
            self.processor.gl().read_pixels(
                0,
                0,
                WIDTH,
                HEIGHT,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            )
        };
        self.assert_no_error();
        pixels
    }

    pub fn assert_no_error(&self) {
        assert_eq!(unsafe { self.processor.gl().get_error() }, glow::NO_ERROR);
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = (&self.context, &self.guard);
        self.processor.shutdown();
    }
}

pub fn state() -> State {
    State {
        blend_mode: BlendMode::Alpha,
        wrap_mode: WrapMode::Clamp,
        texture: -1,
        screen_tl: Vec2 { x: 0.0, y: 0.0 },
        screen_br: Vec2 {
            x: WIDTH as f32,
            y: HEIGHT as f32,
        },
        clip_enable: false,
        clip_x: 0,
        clip_y: 0,
        clip_w: 0,
        clip_h: 0,
    }
}

pub fn quad(color: Color8) -> [Vertex; 4] {
    [
        (0.0, 0.0, 0.0, 0.0),
        (WIDTH as f32, 0.0, 1.0, 0.0),
        (WIDTH as f32, HEIGHT as f32, 1.0, 1.0),
        (0.0, HEIGHT as f32, 0.0, 1.0),
    ]
    .map(|(x, y, u, v)| Vertex {
        pos: Vec2 { x, y },
        tex: Vec2 { x: u, y: v },
        color,
    })
}

pub fn white() -> Color8 {
    Color8 {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    }
}
