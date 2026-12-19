//! The game's window (SDL2), with the small API the GLES layer expects
//! (the same shape as touchHLE's window, see gles/gles1_on_gl2.rs).

#[allow(dead_code)]
pub enum GLVersion {
    GLES11,
    GL21Compat,
}

pub struct GLContext(sdl2::video::GLContext);

impl GLContext {
    pub fn is_current(&self) -> bool {
        self.0.is_current()
    }
}

/// One input event from the window, keyboard or a game controller.
pub enum Input {
    /// Left mouse button: (phase 0 down / 1 move / 3 up, window x, y).
    Mouse(u32, f32, f32),
    /// Right mouse button down / up.
    RightMouse(bool),
    /// The mouse wheel turned: notches, positive away from the user.
    Wheel(i32),
    /// A key went down or up (key repeats are dropped); shift held.
    Key(sdl2::keyboard::Scancode, bool, bool),
    /// A controller button went down or up.
    Pad(sdl2::controller::Button, bool),
    /// A controller axis moved (-32768..32767; triggers 0..32767).
    Axis(sdl2::controller::Axis, i16),
    /// The mouse moved with no button held (window x, y).
    Hover(f32, f32),
    /// The mouse moved by (x, y) window units (any buttons; also while the
    /// cursor is captured for mouse aim).
    MouseDelta(f32, f32),
    /// A controller was connected (true) or disconnected (false).
    PadPlugged(bool),
    /// The mouse left the window.
    Leave,
    /// The window got (true) or lost (false) the keyboard focus.
    Focus(bool),
}

/// Local Match player number of this window (`--player=N`, default 1).
pub static PLAYER: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
/// The only controller (index in connection order) that drives this window.
pub static ONLY_PAD: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
/// No controller is opened: hidden test runs, so that the user's own pad
/// doesn't play them (2026-12-14), unless `--controller=N` asks for one.
pub static NO_PADS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
/// Start in a window instead of full screen (`--windowed`, test runs, Local
/// Match). Alt+Enter switches between the two at any time.
pub static WINDOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The window is never shown (`--hidden` / `RED_HIDDEN=1`, test runs in the
/// background): the game still runs and draws, screenshots included; the
/// mouse is never captured or moved (it would trap or move the user's own).
pub static HIDDEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The window is hidden (test run).
pub fn hidden() -> bool {
    HIDDEN.get().copied().unwrap_or(false)
}

/// The picture's aspect ratio (landscape 480 x 320).
const ASPECT: f32 = 480.0 / 320.0;

/// The largest 3:2 rectangle centred in a `w` x `h` area (x, y, width,
/// height): the rest is black bars.
pub fn fit(w: u32, h: u32) -> (f32, f32, f32, f32) {
    let (w, h) = (w as f32, h as f32);
    let (vw, vh) = if w / h > ASPECT { (h * ASPECT, h) } else { (w, w / ASPECT) };
    ((w - vw) / 2.0, (h - vh) / 2.0, vw, vh)
}

pub struct Window {
    _sdl: sdl2::Sdl,
    video_ctx: sdl2::VideoSubsystem,
    window: sdl2::video::Window,
    events: sdl2::EventPump,
    /// None if SDL's game-controller subsystem didn't start.
    controllers: Option<sdl2::GameControllerSubsystem>,
    /// Open controllers (kept open so their events arrive).
    pads: Vec<sdl2::controller::GameController>,
    pub quit: bool,
    /// The Return key of an Alt+Enter: its key-up is not passed on either.
    alt_enter: Option<sdl2::keyboard::Scancode>,
    /// The mouse is captured for gameplay (`set_relative`).
    relative: bool,
    /// The system cursor is shown (`set_cursor`).
    cursor: bool,
    /// Full screen: the window's place and size before it (x, y, w, h).
    windowed_rect: Option<(i32, i32, u32, u32)>,
}

impl Window {
    /// A window of `w` x `h` pixels.
    /// A push-style 16-bit audio output (the run loop feeds it).
    pub fn open_audio(&self, rate: i32, channels: u8) -> Result<sdl2::audio::AudioQueue<i16>, String> {
        let audio = self._sdl.audio()?;
        let spec = sdl2::audio::AudioSpecDesired { freq: Some(rate), channels: Some(channels), samples: Some(1024) };
        let q = audio.open_queue::<i16, _>(None, &spec)?;
        q.resume();
        Ok(q)
    }

    pub fn new(title: &str, w: u32, h: u32) -> Result<Window, String> {
        // Controllers keep working while the window is in the background: with
        // two windows on one computer (Local Match), each player's pad drives
        // its own window whichever one has focus.
        sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        let sdl = sdl2::init()?;
        let video_ctx = sdl.video()?;
        let player = PLAYER.get().copied().unwrap_or(1);
        let title = if player > 1 { format!("{title} - PLAYER {player}") } else { title.to_string() };
        // A split-screen child (split.rs) draws off screen for player 1's
        // window: its own window stays hidden and small, and it opens no
        // controllers (player 1 sends it its controller's events).
        let child = false;
        let mut builder = video_ctx.window(&title, if child { 64 } else { w }, if child { 64 } else { h });
        builder.position_centered().opengl().allow_highdpi();
        if child || hidden() {
            builder.hidden();
        } else {
            builder.resizable();
        }
        let window = builder.build().map_err(|e| e.to_string())?;
        let events = sdl.event_pump()?;
        let controllers = if child || NO_PADS.get().copied().unwrap_or(false) { None } else { sdl.game_controller().ok() };
        let mut w = Window { _sdl: sdl, video_ctx, window, events, controllers, pads: Vec::new(), quit: false, alt_enter: None, relative: false, cursor: true, windowed_rect: None };
        // RED_HIDDEN_FULL: a hidden window at full screen's size, to check
        // the picture and the mouse without showing it.
        let full = if hidden() { std::env::var_os("RED_HIDDEN_FULL").is_some() } else { !WINDOWED.get().copied().unwrap_or(false) };
        if !child && full {
            // Borderless, at the desktop's own resolution (no mode change).
            w.toggle_fullscreen();
        }
        Ok(w)
    }

    pub fn create_gl_context(&self, version: GLVersion) -> Result<GLContext, String> {
        let attr = self.video_ctx.gl_attr();
        match version {
            GLVersion::GLES11 => {
                attr.set_context_version(1, 1);
                attr.set_context_profile(sdl2::video::GLProfile::GLES);
            }
            GLVersion::GL21Compat => {
                attr.set_context_version(2, 1);
                attr.set_context_profile(sdl2::video::GLProfile::Compatibility);
            }
        }
        self.window.gl_create_context().map(GLContext)
    }

    pub fn gl_get_proc_address(&self, procname: &str) -> *const std::ffi::c_void {
        self.video_ctx.gl_get_proc_address(procname) as *const _
    }

    /// # Safety
    /// The context must belong to this window.
    pub unsafe fn make_gl_context_current(&self, gl_ctx: &GLContext) {
        self.window.gl_make_current(&gl_ctx.0).unwrap();
    }

    pub fn swap_window(&self) {
        self.window.gl_swap_window();
    }

    /// Size of the drawable area in pixels.
    pub fn drawable_size(&self) -> (u32, u32) {
        self.window.drawable_size()
    }

    /// Handles window events: returns mouse, keyboard and controller input.
    /// Controllers are opened as they are found (also when plugged in later).
    pub fn poll_events(&mut self) -> Vec<Input> {
        use sdl2::event::Event;
        use sdl2::keyboard::{Mod, Scancode};
        use sdl2::mouse::MouseButton;
        let mut out = Vec::new();
        let mut added = Vec::new();
        let mut toggle = false;
        let pad_ids: Vec<u32> = self.pads.iter().map(|p| p.instance_id()).collect();
        let wanted = |which: u32| match ONLY_PAD.get().copied().flatten() {
            None => true,
            Some(n) => pad_ids.iter().position(|&i| i == which) == Some(n),
        };
        // Split-screen: each controller's events go to the player it belongs
        // to (split.rs); the others' are sent to their copy of the game.
        // The join screen takes the presses (releases still reach the game,
        // so nothing held when it opened stays held).
        let attached: Vec<u32> = self.pads.iter().filter(|p| p.attached()).map(|p| p.instance_id()).collect();
        let pad = |which: u32, e: Input, out: &mut Vec<Input>| {
            let _ = (which, &attached);
            out.push(e);
        };
        for e in self.events.poll_iter() {
            match e {
                Event::Quit { .. } => self.quit = true,
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(0, x as f32, y as f32)),
                Event::MouseMotion { mousestate, x, y, xrel, yrel, .. } => {
                    out.push(Input::MouseDelta(xrel as f32, yrel as f32));
                    if !self.relative {
                        out.push(if mousestate.left() { Input::Mouse(1, x as f32, y as f32) } else { Input::Hover(x as f32, y as f32) });
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(3, x as f32, y as f32)),
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(true)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(false)),
                Event::MouseWheel { y, direction, .. } if y != 0 => {
                    let flipped = direction == sdl2::mouse::MouseWheelDirection::Flipped;
                    out.push(Input::Wheel(if flipped { -y } else { y }));
                }
                // Alt+Enter: full screen <-> window (not passed to the game).
                Event::KeyDown { scancode: Some(k @ (Scancode::Return | Scancode::KpEnter)), keymod, .. }
                    if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) =>
                {
                    if self.alt_enter.is_none() {
                        self.alt_enter = Some(k);
                        toggle = true;
                    }
                }
                Event::KeyUp { scancode: Some(k), .. } if self.alt_enter == Some(k) => self.alt_enter = None,
                Event::KeyDown { scancode: Some(k), repeat: false, keymod, .. } => {
                    out.push(Input::Key(k, true, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::KeyUp { scancode: Some(k), keymod, .. } => {
                    out.push(Input::Key(k, false, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::Window { win_event: sdl2::event::WindowEvent::Leave, .. } => out.push(Input::Leave),
                Event::Window { win_event: sdl2::event::WindowEvent::FocusGained, .. } => out.push(Input::Focus(true)),
                Event::Window { win_event: sdl2::event::WindowEvent::FocusLost, .. } => out.push(Input::Focus(false)),
                Event::ControllerDeviceAdded { which, .. } => added.push(which),
                Event::ControllerDeviceRemoved { which, .. } if pad_ids.contains(&which) => {
                    if let Some(i) = self.pads.iter().position(|p| p.instance_id() == which) {
                        println!("controller disconnected: {}", self.pads[i].name());
                        self.pads.remove(i);
                    }
                    out.push(Input::PadPlugged(false));
                }
                Event::ControllerButtonDown { button, which, .. } if wanted(which) => {
                    // The kind of the controller pressed: its glyphs and picture.
                    if let Some(p) = self.pads.iter().find(|p| p.instance_id() == which) {
                        crate::actions::set_device(pad_device(p));
                    }
                    pad(which, Input::Pad(button, true), &mut out)
                }
                Event::ControllerButtonUp { button, which, .. } if wanted(which) => pad(which, Input::Pad(button, false), &mut out),
                Event::ControllerAxisMotion { axis, value, which, .. } if wanted(which) => pad(which, Input::Axis(axis, value), &mut out),
                _ => {}
            }
        }
        if toggle {
            self.toggle_fullscreen();
        }
        if let Some(gc) = &self.controllers {
            for which in added {
                if let Ok(pad) = gc.open(which) {
                    println!("controller connected: {} ({:?})", pad.name(), pad_device(&pad));
                    crate::actions::set_device(pad_device(&pad));
                    self.pads.push(pad);
                    out.push(Input::PadPlugged(true));
                }
            }
        }
        out
    }

    /// Captures the mouse (hidden, kept in the window, only its moves
    /// reported) for gameplay, or lets it go. A hidden test window never
    /// captures it (it would trap the user's own pointer): it only logs.
    pub fn set_relative(&mut self, on: bool) {
        if self.relative != on {
            self.relative = on;
            if hidden() {
                if std::env::var_os("RED_INPUTLOG").is_some() {
                    println!("input: mouse would be {}", if on { "captured" } else { "let go" });
                }
                return;
            }
            self._sdl.mouse().set_relative_mouse_mode(on);
            // Let go: the cursor comes back at the centre (else wherever it
            // was when captured, maybe off the picture).
            if !on {
                let (w, h) = self.window.size();
                self._sdl.mouse().warp_mouse_in_window(&self.window, w as i32 / 2, h as i32 / 2);
            }
        }
    }

    /// The mouse is captured (`set_relative`).
    pub fn relative(&self) -> bool {
        self.relative
    }

    /// Shows or hides the system cursor over the window: shown only while
    /// the window doesn't have the focus (the port draws its own pointer).
    pub fn set_cursor(&mut self, on: bool) {
        if self.cursor != on {
            self.cursor = on;
            if !hidden() {
                self._sdl.mouse().show_cursor(on);
            }
        }
    }

    /// Where the mouse is now (window units). None in a hidden test window
    /// (its mouse is scripted).
    pub fn mouse(&self) -> Option<(f32, f32)> {
        (!hidden()).then(|| {
            let m = self.events.mouse_state();
            (m.x() as f32, m.y() as f32)
        })
    }

    /// Moves the system cursor to window point (x, y) (the right stick moves
    /// the pointer). Not in a hidden test window (it would move the user's).
    pub fn warp(&mut self, x: f32, y: f32) {
        if !hidden() {
            self._sdl.mouse().warp_mouse_in_window(&self.window, x.round() as i32, y.round() as i32);
        }
    }

    /// Controllers connected now.
    pub fn pad_count(&self) -> usize {
        self.pads.iter().filter(|p| p.attached()).count()
    }

    /// The window's size in the units mouse events use.
    pub fn size(&self) -> (u32, u32) {
        self.window.size()
    }

    /// Size of the desktop the window is on (in pixels).
    pub fn desktop_size(&self) -> (u32, u32) {
        let i = self.window.display_index().unwrap_or(0);
        self.video_ctx.desktop_display_mode(i).map_or((960, 640), |m| (m.w as u32, m.h as u32))
    }

    /// Where the picture is, in the units mouse events use (see `fit`).
    /// Split-screen: player 1's own part of the window.
    pub fn picture(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.window.size();
        fit(w, h)
    }

    /// Full screen (borderless, desktop resolution) <-> a window.
    ///
    /// Full screen is a borderless window one pixel taller than the screen,
    /// not SDL's "desktop" full screen: a GL window that covers the screen
    /// exactly is shown by the driver directly, past Windows' compositor, and
    /// screen recorders (Game Bar, Snipping Tool, OBS's display capture) get
    /// about one frame a second. RE4's fix (checked there with screen grabs);
    /// ported 2026-12-14.
    pub fn toggle_fullscreen(&mut self) {
        use sdl2::video::WindowPos::Positioned;
        if let Some((x, y, w, h)) = self.windowed_rect.take() {
            self.window.set_bordered(true);
            let _ = self.window.set_size(w, h);
            self.window.set_position(Positioned(x), Positioned(y));
            return;
        }
        let Ok(r) = self.window.display_index().and_then(|i| self.video_ctx.display_bounds(i)) else {
            println!("window: no display bounds, full screen switch skipped");
            return;
        };
        let (x, y) = self.window.position();
        let (w, h) = self.window.size();
        self.windowed_rect = Some((x, y, w, h));
        let (fx, fy, fw, fh) = full_rect(r.x(), r.y(), r.width(), r.height());
        self.window.set_bordered(false);
        let _ = self.window.set_size(fw, fh);
        self.window.set_position(Positioned(fx), Positioned(fy));
    }
}

/// Full screen's window (x, y, w, h) on a display: one pixel taller.
fn full_rect(x: i32, y: i32, w: u32, h: u32) -> (i32, i32, u32, u32) {
    (x, y, w, h + 1)
}

/// The kind of a controller (Xbox, PS5, Switch, Steam Deck) from its name and
/// USB ids.
fn pad_device(p: &sdl2::controller::GameController) -> crate::actions::Device {
    let joy = p.name();
    crate::actions::Device::of(&joy, p.vendor_id(), p.product_id())
}

#[cfg(test)]
mod tests {
    #[test]
    fn picture_keeps_3_2() {
        assert_eq!(super::fit(960, 640), (0.0, 0.0, 960.0, 640.0));
        // 16:9 screen: bars left and right.
        assert_eq!(super::fit(1920, 1080), (150.0, 0.0, 1620.0, 1080.0));
        // 4:3 screen: bars top and bottom.
        let (x, y, w, h) = super::fit(1600, 1200);
        assert_eq!((x, w), (0.0, 1600.0));
        assert!((y - 66.667).abs() < 0.01 && (h - 1066.667).abs() < 0.01);
    }

    /// Full screen's extra pixel row (toggle_fullscreen) moves the picture by
    /// less than a pixel; the mouse goes through the same `fit`.
    #[test]
    fn full_screen_picture_stays() {
        for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160), (3440, 1440), (1600, 1200)] {
            let (_, _, fw, fh) = super::full_rect(0, 0, w, h);
            assert_eq!((fw, fh), (w, h + 1));
            let (a, b) = (super::fit(w, h), super::fit(fw, fh));
            assert!((a.0 - b.0).abs() <= 0.76 && (a.1 - b.1).abs() <= 0.5, "{w}x{h}");
            assert!((a.2 - b.2).abs() <= 1.51 && (a.3 - b.3).abs() <= 1.0, "{w}x{h}");
        }
    }

    #[test]
    fn scale_from_desktop() {
        use crate::gfx::auto_scale;
        assert_eq!(auto_scale(1920, 1080), 4);
        assert_eq!(auto_scale(2560, 1440), 5);
        assert_eq!(auto_scale(3840, 2160), 7);
        assert_eq!(auto_scale(1280, 720), 3);
    }
}
