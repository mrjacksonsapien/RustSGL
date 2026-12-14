//! Window, main loop and input. SGL leaves this to the web page; here the
//! library does it, then calls your [`SGLApp`].

use std::{num::NonZeroU32, rc::Rc, time::Instant};

use softbuffer::{Context, Surface};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{CursorGrabMode, Window, WindowId},
};

pub use winit::keyboard::KeyCode;

use crate::{render::Renderer, scene::Scene};

pub trait SGLApp {
    /// Called once per frame with the previous frame's duration in seconds.
    /// Return a scene to replace the current one.
    fn update(&mut self, scene: &mut Scene, delta_time: f32) -> Option<Scene>;
    fn on_input(&mut self, event: InputEvent, scene: &mut Scene);

    /// Called after the scene is drawn, to paint on top of it (a crosshair,
    /// a menu). `buffer` holds `0x00RRGGBB` pixels, row by row.
    fn overlay(&mut self, _buffer: &mut [u32], _width: usize, _height: usize) {}
}

#[derive(Debug, Clone, Copy)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy)]
pub enum InputEvent {
    Keyboard {
        key: KeyCode,
        pressed: bool,
    },
    /// Raw mouse movement since the last event, in device units.
    MouseMotion {
        dx: f64,
        dy: f64,
    },
    MouseButton {
        button: MouseButton,
        pressed: bool,
    },
    /// Not sent yet: `winit` has no gamepad support.
    ControllerButton {
        id: u32,
        button_index: u8,
        pressed: bool,
    },
    /// Not sent yet.
    ControllerAxis {
        id: u32,
        axis_index: u8,
        value: f32,
    },
}

struct Screen {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
}

struct AppState<A: SGLApp> {
    screen: Option<Screen>,
    renderer: Renderer,
    scene: Scene,
    user_app: A,
    title: String,
    pointer_lock: bool,
    locked: bool,
    last_frame: Instant,
}

impl<A: SGLApp> AppState<A> {
    fn send(&mut self, event: InputEvent) {
        self.user_app.on_input(event, &mut self.scene);
    }

    /// Hides and holds the cursor (or releases it), for mouse look.
    fn set_locked(&mut self, locked: bool) {
        let Some(screen) = &self.screen else { return };
        let window = &screen.window;
        if locked {
            // Windows supports `Confined`, macOS `Locked`.
            let grabbed = window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
            self.locked = grabbed.is_ok();
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            self.locked = false;
        }
        window.set_cursor_visible(!self.locked);
    }

    fn redraw(&mut self) {
        let Some(screen) = &mut self.screen else {
            return;
        };
        let size = screen.window.inner_size();
        // A minimized window has size 0: there is nothing to draw.
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return;
        };
        screen
            .surface
            .resize(width, height)
            .expect("resize surface");
        let mut buffer = screen.surface.buffer_mut().expect("get pixel buffer");
        self.renderer.render(
            &self.scene,
            &mut buffer,
            size.width as usize,
            size.height as usize,
        );
        self.user_app
            .overlay(&mut buffer, size.width as usize, size.height as usize);
        screen.window.pre_present_notify();
        buffer.present().expect("present frame");
    }
}

impl<A: SGLApp> ApplicationHandler for AppState<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(640, 480));
        let window = Rc::new(event_loop.create_window(attributes).expect("create window"));
        let context = Context::new(window.clone()).expect("create drawing context");
        let surface = Surface::new(&context, window.clone()).expect("create surface");
        self.screen = Some(Screen { window, surface });
        self.last_frame = Instant::now();
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let delta_time = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        if let Some(new_scene) = self.user_app.update(&mut self.scene, delta_time) {
            self.scene = new_scene;
        }
        self.scene.act(delta_time);

        if let Some(screen) = &self.screen {
            screen.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Focused(false) => self.set_locked(false),
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(key) = event.physical_key else {
                    return;
                };
                let pressed = event.state == ElementState::Pressed;
                if key == KeyCode::Escape && pressed && self.locked {
                    self.set_locked(false);
                }
                if !event.repeat {
                    self.send(InputEvent::Keyboard { key, pressed });
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                let button = match button {
                    winit::event::MouseButton::Left => MouseButton::Left,
                    winit::event::MouseButton::Right => MouseButton::Right,
                    winit::event::MouseButton::Middle => MouseButton::Middle,
                    _ => return,
                };
                if self.pointer_lock
                    && pressed
                    && !self.locked
                    && matches!(button, MouseButton::Left)
                {
                    // This click only captures the mouse; the program never sees it.
                    self.set_locked(true);
                    return;
                }
                self.send(InputEvent::MouseButton { button, pressed });
            }
            _ => (),
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            // With pointer lock on, movement only counts while locked.
            if !self.pointer_lock || self.locked {
                self.send(InputEvent::MouseMotion { dx, dy });
            }
        }
    }
}

pub struct SGLContext<A: SGLApp> {
    event_loop: EventLoop<()>,
    state: AppState<A>,
}

impl<A: SGLApp> SGLContext<A> {
    pub fn new(scene: Scene, user_app: A, title: impl Into<String>) -> Self {
        let event_loop = EventLoop::new().expect("create event loop");
        event_loop.set_control_flow(ControlFlow::Poll);

        let state = AppState {
            screen: None,
            renderer: Renderer::new(),
            scene,
            user_app,
            title: title.into(),
            pointer_lock: false,
            locked: false,
            last_frame: Instant::now(),
        };
        Self { event_loop, state }
    }

    /// Click to capture the mouse, press Escape to release it.
    pub fn with_pointer_lock(mut self) -> Self {
        self.state.pointer_lock = true;
        self
    }

    pub fn run(self) {
        let mut state = self.state;
        self.event_loop.run_app(&mut state).expect("run event loop");
    }
}
