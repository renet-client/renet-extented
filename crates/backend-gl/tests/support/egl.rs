use std::ffi::{CString, c_char, c_void};
use std::ptr;

const EGL_NONE: i32 = 0x3038;
const EGL_PLATFORM_SURFACELESS_MESA: u32 = 0x31dd;
const EGL_OPENGL_API: u32 = 0x30a2;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_PBUFFER_BIT: i32 = 1;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_OPENGL_BIT: i32 = 8;
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_GREEN_SIZE: i32 = 0x3023;
const EGL_BLUE_SIZE: i32 = 0x3022;
const EGL_ALPHA_SIZE: i32 = 0x3021;
const EGL_WIDTH: i32 = 0x3057;
const EGL_HEIGHT: i32 = 0x3056;
const EGL_CONTEXT_MAJOR_VERSION: i32 = 0x3098;
const EGL_CONTEXT_MINOR_VERSION: i32 = 0x30fb;
const EGL_CONTEXT_OPENGL_PROFILE_MASK: i32 = 0x30fd;
const EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT: i32 = 1;

type Handle = *mut c_void;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetPlatformDisplay(platform: u32, native: Handle, attributes: *const isize) -> Handle;
    fn eglInitialize(display: Handle, major: *mut i32, minor: *mut i32) -> u32;
    fn eglBindAPI(api: u32) -> u32;
    fn eglChooseConfig(
        display: Handle,
        attributes: *const i32,
        configs: *mut Handle,
        size: i32,
        count: *mut i32,
    ) -> u32;
    fn eglCreatePbufferSurface(display: Handle, config: Handle, attributes: *const i32) -> Handle;
    fn eglCreateContext(
        display: Handle,
        config: Handle,
        shared: Handle,
        attributes: *const i32,
    ) -> Handle;
    fn eglMakeCurrent(display: Handle, draw: Handle, read: Handle, context: Handle) -> u32;
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    fn eglGetError() -> u32;
    fn eglDestroyContext(display: Handle, context: Handle) -> u32;
    fn eglDestroySurface(display: Handle, surface: Handle) -> u32;
    fn eglTerminate(display: Handle) -> u32;
}

pub struct EglContext {
    display: Handle,
    surface: Handle,
    context: Handle,
}

impl EglContext {
    pub fn new(width: i32, height: i32) -> Self {
        let display = unsafe {
            eglGetPlatformDisplay(EGL_PLATFORM_SURFACELESS_MESA, ptr::null_mut(), ptr::null())
        };
        assert!(!display.is_null(), "surfaceless EGL display is required");
        let mut result = Self {
            display,
            surface: ptr::null_mut(),
            context: ptr::null_mut(),
        };
        require(
            unsafe { eglInitialize(display, ptr::null_mut(), ptr::null_mut()) },
            "initialize",
        );
        require(unsafe { eglBindAPI(EGL_OPENGL_API) }, "bind desktop OpenGL");
        let config = choose_config(display);
        let surface_attributes = [EGL_WIDTH, width, EGL_HEIGHT, height, EGL_NONE];
        result.surface =
            unsafe { eglCreatePbufferSurface(display, config, surface_attributes.as_ptr()) };
        assert!(!result.surface.is_null(), "RGBA8 EGL pbuffer is required");
        let context_attributes = [
            EGL_CONTEXT_MAJOR_VERSION,
            3,
            EGL_CONTEXT_MINOR_VERSION,
            3,
            EGL_CONTEXT_OPENGL_PROFILE_MASK,
            EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT,
            EGL_NONE,
        ];
        result.context = unsafe {
            eglCreateContext(
                display,
                config,
                ptr::null_mut(),
                context_attributes.as_ptr(),
            )
        };
        assert!(
            !result.context.is_null(),
            "OpenGL 3.3 core EGL context is required"
        );
        require(
            unsafe { eglMakeCurrent(display, result.surface, result.surface, result.context) },
            "make current",
        );
        result
    }

    pub fn load_gl(&self) -> glow::Context {
        unsafe {
            glow::Context::from_loader_function(|name| {
                let name = CString::new(name).expect("GL function name contains NUL");
                eglGetProcAddress(name.as_ptr())
            })
        }
    }
}

fn choose_config(display: Handle) -> Handle {
    let attributes = [
        EGL_SURFACE_TYPE,
        EGL_PBUFFER_BIT,
        EGL_RENDERABLE_TYPE,
        EGL_OPENGL_BIT,
        EGL_RED_SIZE,
        8,
        EGL_GREEN_SIZE,
        8,
        EGL_BLUE_SIZE,
        8,
        EGL_ALPHA_SIZE,
        8,
        EGL_NONE,
    ];
    let mut config = ptr::null_mut();
    let mut count = 0;
    require(
        unsafe { eglChooseConfig(display, attributes.as_ptr(), &mut config, 1, &mut count) },
        "choose config",
    );
    assert_eq!(
        count, 1,
        "RGBA8 desktop OpenGL EGL configuration is required"
    );
    config
}

fn require(result: u32, operation: &str) {
    assert_ne!(result, 0, "EGL {operation} failed: 0x{:x}", unsafe {
        eglGetError()
    });
}

impl Drop for EglContext {
    fn drop(&mut self) {
        unsafe {
            eglMakeCurrent(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            if !self.context.is_null() {
                eglDestroyContext(self.display, self.context);
            }
            if !self.surface.is_null() {
                eglDestroySurface(self.display, self.surface);
            }
            eglTerminate(self.display);
        }
    }
}
