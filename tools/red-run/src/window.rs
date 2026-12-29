//! The game's window (SDL3), with the small API the GLES layer expects
//! (the same shape as touchHLE's window, see gles/gles1_on_gl2.rs).

#[allow(dead_code)]
pub enum GLVersion {
    GLES11,
    GL21Compat,
}

pub struct GLContext(sdl3::video::GLContext);

impl GLContext {
    pub fn is_current(&self) -> bool {
        self.0.is_current()
    }
}

use crate::bindings::Mouse;

/// One input event from the window, keyboard or a game controller.
pub enum Input {
    /// Left mouse button: (phase 0 down / 1 move / 3 up, window x, y).
    Mouse(u32, f32, f32),
    /// Right mouse button down / up.
    RightMouse(bool),
    /// The middle one and the ones at the side.
    MouseButton(Mouse, bool),
    /// The mouse wheel turned: notches, positive away from the user.
    Wheel(i32),
    /// A key went down or up (key repeats are dropped); shift held.
    Key(Scancode, bool, bool),
    /// A controller button went down or up.
    Pad(Button, bool),
    /// A controller axis moved (-32768..32767; triggers 0..32767).
    Axis(Axis, i16),
    /// The mouse moved with no button held (window x, y).
    Hover(f32, f32),
    /// The mouse moved by (x, y) window units (any buttons; also while the
    /// cursor is captured for mouse aim).
    MouseDelta(f32, f32),
    /// A finger moved on the right trackpad of a Steam Deck, by parts of the
    /// pad (right, down).
    Swipe(f32, f32),
    /// A controller was connected (true) or disconnected (false).
    PadPlugged(bool),
    /// The mouse left the window.
    Leave,
    /// The window got (true) or lost (false) the keyboard focus.
    Focus(bool),
}

/// The only controller (index in connection order) that drives the game.
pub static ONLY_PAD: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
/// No controller is opened: hidden test runs, so that the user's own pad
/// doesn't play them (2026-12-14), unless `--controller=N` asks for one.
pub static NO_PADS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
/// Start in a window instead of full screen (`--windowed`, test runs).
/// Alt+Enter switches between the two at any time.
pub static WINDOWED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The window is never shown (`--hidden` / `RED_HIDDEN=1`, test runs in the
/// background): the game still runs and draws, screenshots included; the
/// mouse is never captured or moved (it would trap or move the user's own).
pub static HIDDEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The window is hidden (test run).
pub fn hidden() -> bool {
    HIDDEN.get().copied().unwrap_or(false)
}

/// SDL's id for the mouse it makes from touchscreen fingers
/// (`SDL_TOUCH_MOUSEID`).
const TOUCH_MOUSE: u32 = u32::MAX;

/// A desktop's size in real pixels (`density` of them per unit: 2 on a Retina
/// Mac; 0: not given), the longer side as the width: the game is always landscape, and a
/// Steam Deck's panel can report itself as portrait.
fn real_pixels(w: i32, h: i32, density: f32) -> (u32, u32) {
    let d = if density > 0.0 { density } else { 1.0 };
    let px = |v: i32| (v.max(1) as f32 * d).round() as u32;
    (px(w.max(h)), px(w.min(h)))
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
    _sdl: sdl3::Sdl,
    video_ctx: sdl3::VideoSubsystem,
    window: sdl3::video::Window,
    events: sdl3::EventPump,
    /// None if SDL's gamepad subsystem didn't start.
    controllers: Option<sdl3::GamepadSubsystem>,
    /// Open controllers (kept open so their events arrive), with their ids.
    pads: Vec<(u32, sdl3::gamepad::Gamepad)>,
    pub quit: bool,
    /// The Return key of an Alt+Enter: its key-up is not passed on either.
    alt_enter: Option<Scancode>,
    /// The mouse is captured for gameplay (`set_relative`).
    relative: bool,
    /// The system cursor is shown (`set_cursor`).
    cursor: bool,
    /// Full screen now (macOS, Linux: asked for; the system may still be
    /// turning).
    full: bool,
    /// Full screen: the window's place and size before it (x, y, w, h).
    windowed_rect: Option<(i32, i32, u32, u32)>,
    /// Keys and clicks Steam makes from a controller that is open here too
    /// (a Steam Deck's desktop): dropped (steam_kbm.rs).
    steam_kbm: crate::steam_kbm::SteamKbm,
    /// A Steam Deck's trackpads (trackpad.rs).
    trackpad: crate::trackpad::Trackpad,
    /// When the window opened (steam_kbm's clock).
    opened: std::time::Instant,
}

impl Window {
    /// A window of `w` x `h` pixels.
    /// A push-style 16-bit audio output (the run loop feeds it).
    pub fn open_audio(&self, rate: i32, channels: u8) -> Result<AudioOut, String> {
        AudioOut::open(&self._sdl, rate, channels)
    }

    pub fn new(title: &str, w: u32, h: u32) -> Result<Window, String> {
        // Controllers keep working while the window is in the background.
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        let sdl = sdl3::init().map_err(|e| e.to_string())?;
        let video_ctx = sdl.video().map_err(|e| e.to_string())?;
        println!("SDL {} ({})", sdl3::version::version(), video_ctx.current_video_driver());
        let mut builder = video_ctx.window(title, w, h);
        builder.position_centered().opengl().high_pixel_density();
        if hidden() {
            builder.hidden();
        } else {
            builder.resizable();
        }
        let window = builder.build().map_err(|e| e.to_string())?;
        let events = sdl.event_pump().map_err(|e| e.to_string())?;
        let controllers = if NO_PADS.get().copied().unwrap_or(false) { None } else { sdl.gamepad().ok() };
        let mut window = window;
        // The window's and the taskbar's icon: the .ipa's own (icon.rs).
        if let Some((iw, ih, mut rgb)) = crate::icon::picture() {
            if let Ok(sf) = sdl3::surface::Surface::from_data(&mut rgb, iw, ih, iw * 3, sdl3::pixels::PixelFormat::RGB24) {
                window.set_icon(sf);
            }
        }
        let mut w = Window { _sdl: sdl, video_ctx, window, events, controllers, pads: Vec::new(), quit: false, alt_enter: None, relative: false, cursor: true, full: false, windowed_rect: None, steam_kbm: crate::steam_kbm::SteamKbm::new(), trackpad: Default::default(), opened: std::time::Instant::now() };
        // RED_HIDDEN_FULL: a hidden window at full screen's size, to check
        // the picture and the mouse without showing it (with RED_SETTINGS
        // unless the settings start in a window).
        let windowed = WINDOWED.get().copied().unwrap_or(false);
        let env = |n: &str| std::env::var_os(n).is_some();
        let full = if hidden() { env("RED_HIDDEN_FULL") && !(windowed && env("RED_SETTINGS")) } else { !windowed };
        if full {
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
                attr.set_context_profile(sdl3::video::GLProfile::GLES);
            }
            GLVersion::GL21Compat => {
                attr.set_context_version(2, 1);
                attr.set_context_profile(sdl3::video::GLProfile::Compatibility);
            }
        }
        self.window.gl_create_context().map(GLContext).map_err(|e| e.to_string())
    }

    pub fn gl_get_proc_address(&self, procname: &str) -> *const std::ffi::c_void {
        self.video_ctx.gl_get_proc_address(procname).map_or(std::ptr::null(), |f| f as *const _)
    }

    /// # Safety
    /// The context must belong to this window.
    pub unsafe fn make_gl_context_current(&self, gl_ctx: &GLContext) {
        self.window.gl_make_current(&gl_ctx.0).unwrap();
    }

    /// Full screen, or on the way there.
    pub fn fullscreen(&self) -> bool {
        self.full
    }

    pub fn set_fullscreen(&mut self, on: bool) {
        if on != self.full {
            self.toggle_fullscreen();
        }
    }

    pub fn swap_window(&self) {
        self.window.gl_swap_window();
    }

    /// Size of the drawable area in pixels.
    pub fn drawable_size(&self) -> (u32, u32) {
        self.window.size_in_pixels()
    }

    /// Handles window events: returns mouse, keyboard and controller input.
    /// Controllers are opened as they are found (also when plugged in later).
    pub fn poll_events(&mut self) -> Vec<Input> {
        use sdl3::event::{Event, WindowEvent};
        use sdl3::keyboard::Mod;
        use sdl3::mouse::MouseButton;
        let mut out = Vec::new();
        let mut added = Vec::new();
        let mut toggle = false;
        test_pad::plug(self.opened);
        let pad_ids: Vec<u32> = self.pads.iter().map(|p| p.0).collect();
        let extras: Vec<u8> = self.pads.iter().map(|p| pad_extras(&p.1)).collect();
        let wanted = |which: u32| match ONLY_PAD.get().copied().flatten() {
            None => true,
            Some(n) => pad_ids.iter().position(|&i| i == which) == Some(n),
        };
        // The controllers whose trackpads SDL reads (a Steam Deck's own; not
        // the one Steam puts in its place).
        let valve: Vec<u32> = self.pads.iter().filter(|p| p.1.connected() && p.1.vendor_id() == Some(crate::steam_kbm::VALVE)).map(|p| p.0).collect();
        let trackpads: Vec<u32> = self.pads.iter().filter(|p| valve.contains(&p.0) && p.1.touchpads_count() > 0).map(|p| p.0).collect();
        let pad = |which: u32, e: Input, out: &mut Vec<Input>| {
            crate::trackpad::set_direct(trackpads.contains(&which));
            if let Some(i) = pad_ids.iter().position(|&i| i == which) {
                crate::actions::set_extras(extras[i]);
            }
            out.push(e);
        };
        // All of this pass's events first, then what the Valve controller's
        // keyboard / mouse devices sent up to now (it reached them before
        // the window got it), so a key from the controller can be matched.
        let events: Vec<Event> = self.events.poll_iter().collect();
        let now = self.opened.elapsed().as_secs_f64();
        let steam = &mut self.steam_kbm;
        steam.update(!valve.is_empty(), now);
        let trackpad = &mut self.trackpad;
        if trackpads.is_empty() {
            *trackpad = Default::default();
        }
        // The finger's moves of this pass.
        let mut swipe = (0.0, 0.0);
        // The Valve controller's presses first (a key Steam made from one may
        // come before it in this pass).
        for e in &events {
            match e {
                Event::GamepadButtonDown { which, button, .. } if valve.contains(&which.raw()) => {
                    crate::steam_kbm::trace(|| format!("{now:.3} controller {}: {button:?}", which.raw()));
                    steam.pad_button(*button as i32, true, now);
                }
                Event::GamepadButtonUp { which, button, .. } if valve.contains(&which.raw()) => steam.pad_button(*button as i32, false, now),
                Event::GamepadTouchpadDown { which, touchpad, finger, .. } if valve.contains(&which.raw()) => steam.pad_touch(*touchpad, *finger, Some(true), now),
                Event::GamepadTouchpadMotion { which, touchpad, finger, .. } if valve.contains(&which.raw()) => steam.pad_touch(*touchpad, *finger, None, now),
                Event::GamepadTouchpadUp { which, touchpad, finger, .. } if valve.contains(&which.raw()) => steam.pad_touch(*touchpad, *finger, Some(false), now),
                Event::GamepadAxisMotion { which, axis, value, .. } if valve.contains(&which.raw()) => steam.pad_axis(Axis::from(*axis) as usize, *value, now),
                _ => {}
            }
            // The trackpads again, for the aim.
            match e {
                Event::GamepadTouchpadDown { which, touchpad, x, y, .. } | Event::GamepadTouchpadMotion { which, touchpad, x, y, .. }
                    if trackpads.contains(&which.raw()) && wanted(which.raw()) =>
                {
                    crate::trackpad::set_direct(true);
                    let d = trackpad.moved(*touchpad, (*x, *y), now);
                    swipe = (swipe.0 + d.0, swipe.1 + d.1);
                }
                Event::GamepadTouchpadUp { which, touchpad, .. } if trackpads.contains(&which.raw()) => trackpad.lifted(*touchpad, now),
                Event::Window { win_event: WindowEvent::FocusLost, .. } => trackpad.focus_lost(),
                _ => {}
            }
            crate::steam_kbm::trace_event(e, now);
            pad_trace(e, now);
        }
        if swipe != (0.0, 0.0) {
            crate::steam_kbm::trace(|| format!("{now:.3} right trackpad moved {:.4},{:.4}", swipe.0, swipe.1));
            out.push(Input::Swipe(swipe.0, swipe.1));
        }
        for e in events {
            match e {
                Event::Quit { .. } => self.quit = true,
                // Clicks, wheel and keys Steam made from the controller (not
                // the touchscreen's taps, which SDL sends as a mouse of their own).
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, which, .. } if which != TOUCH_MOUSE && steam.button(0, true) => {}
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, which, .. } if which != TOUCH_MOUSE && steam.button(0, false) => {}
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, which, .. } if which != TOUCH_MOUSE && steam.button(1, true) => {}
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, which, .. } if which != TOUCH_MOUSE && steam.button(1, false) => {}
                Event::MouseButtonDown { mouse_btn, which, .. } if more_button(mouse_btn).is_some_and(|b| which != TOUCH_MOUSE && steam.button(b.1, true)) => {}
                Event::MouseButtonUp { mouse_btn, which, .. } if more_button(mouse_btn).is_some_and(|b| which != TOUCH_MOUSE && steam.button(b.1, false)) => {}
                Event::MouseWheel { y, .. } if y != 0.0 && steam.wheel() => {}
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(0, x, y)),
                Event::MouseMotion { which, mousestate, x, y, xrel, yrel, .. } => {
                    // Steam moves the mouse with the trackpad too, whose
                    // finger turns the aim already; nor do touches on the
                    // Deck's screen aim.
                    if which != TOUCH_MOUSE && !trackpad.takes_mouse(now) {
                        out.push(Input::MouseDelta(xrel, yrel));
                    }
                    if !self.relative {
                        // A left button the controller holds (its press was
                        // dropped) doesn't make the moves drags.
                        out.push(if mousestate.left() && !steam.left_held() { Input::Mouse(1, x, y) } else { Input::Hover(x, y) });
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } => out.push(Input::Mouse(3, x, y)),
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(true)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } => out.push(Input::RightMouse(false)),
                Event::MouseButtonDown { mouse_btn, .. } if more_button(mouse_btn).is_some() => out.extend(more_button(mouse_btn).map(|b| Input::MouseButton(b.0, true))),
                Event::MouseButtonUp { mouse_btn, .. } if more_button(mouse_btn).is_some() => out.extend(more_button(mouse_btn).map(|b| Input::MouseButton(b.0, false))),
                Event::MouseWheel { integer_y: y, direction, .. } if y != 0 => {
                    let flipped = direction == sdl3::mouse::MouseWheelDirection::Flipped;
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
                Event::KeyDown { scancode: Some(k), repeat: false, .. } if steam.key(k, true) => {}
                Event::KeyUp { scancode: Some(k), .. } if steam.key(k, false) => {}
                Event::KeyDown { scancode: Some(k), repeat: false, keymod, .. } => {
                    out.push(Input::Key(k, true, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::KeyUp { scancode: Some(k), keymod, .. } => {
                    out.push(Input::Key(k, false, keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)))
                }
                Event::Window { win_event: WindowEvent::MouseLeave, .. } => out.push(Input::Leave),
                // The Mac's green button, a window manager's key: the same
                // state as Alt+Enter's.
                Event::Window { win_event: e @ (WindowEvent::EnterFullscreen | WindowEvent::LeaveFullscreen), .. } if !cfg!(windows) => {
                    self.full = matches!(e, WindowEvent::EnterFullscreen);
                }
                Event::Window { win_event: WindowEvent::FocusGained, .. } => out.push(Input::Focus(true)),
                Event::Window { win_event: WindowEvent::FocusLost, .. } => out.push(Input::Focus(false)),
                Event::GamepadAdded { which, .. } => added.push(which),
                Event::GamepadRemoved { which, .. } if pad_ids.contains(&which.raw()) => {
                    if let Some(i) = self.pads.iter().position(|p| p.0 == which.raw()) {
                        println!("controller disconnected: {}", self.pads[i].1.name().unwrap_or_default());
                        self.pads.remove(i);
                    }
                    out.push(Input::PadPlugged(false));
                }
                // Buttons past the last one the port knows (a Deck's right
                // trackpad pressed, which Steam makes a click of): not used.
                Event::GamepadButtonDown { button, .. } | Event::GamepadButtonUp { button, .. } if button as i32 > sdl3::gamepad::Button::Touchpad as i32 => {}
                Event::GamepadButtonDown { button, which, .. } if wanted(which.raw()) => {
                    // The kind of the controller pressed: its glyphs and picture.
                    if let Some(p) = self.pads.iter().find(|p| p.0 == which.raw()) {
                        crate::actions::set_device(pad_device(&p.1));
                    }
                    pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), true), &mut out)
                }
                Event::GamepadButtonUp { button, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Pad(label(&self.pads, which.raw(), button), false), &mut out),
                Event::GamepadAxisMotion { axis, value, which, .. } if wanted(which.raw()) => pad(which.raw(), Input::Axis(Axis::from(axis), value), &mut out),
                _ => {}
            }
        }
        if toggle {
            self.toggle_fullscreen();
        }
        if let Some(gc) = &self.controllers {
            for which in added {
                // One already open isn't opened again; with the test pad, only
                // that one (not the user's own).
                if self.pads.iter().any(|p| p.0 == which.raw()) || !test_pad::mine(which.raw()) {
                    continue;
                }
                if let Ok(pad) = gc.open(which) {
                    use sdl3::gamepad::Button as P;
                    let faces: Vec<String> = [P::South, P::East, P::West, P::North].iter().map(|&b| format!("{:?}", Button::of(&pad, b))).collect();
                    let kind = pad_device(&pad);
                    println!(
                        "controller connected: {} ({:04x}:{:04x}, {kind:?}; south, east, west, north: {})",
                        pad.name().unwrap_or_default(),
                        pad.vendor_id().unwrap_or(0),
                        pad.product_id().unwrap_or(0),
                        faces.join(" ")
                    );
                    crate::steam_kbm::trace(|| format!("controller {} has {} trackpads", which.raw(), pad.touchpads_count()));
                    crate::actions::set_device(kind);
                    crate::actions::set_extras(pad_extras(&pad));
                    self.pads.push((which.raw(), pad));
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
            self._sdl.mouse().set_relative_mouse_mode(&self.window, on);
            // Let go: the cursor comes back at the centre (else wherever it
            // was when captured, maybe off the picture). Not once another
            // window has the focus: the pointer is the player's again.
            if !on && self.window.has_input_focus() {
                let (w, h) = self.window.size();
                self._sdl.mouse().warp_mouse_in_window(&self.window, w as f32 / 2.0, h as f32 / 2.0);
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
            (m.x(), m.y())
        })
    }

    /// Moves the system cursor to window point (x, y) (the right stick moves
    /// the pointer). Not in a hidden test window (it would move the user's).
    pub fn warp(&mut self, x: f32, y: f32) {
        if !hidden() {
            self._sdl.mouse().warp_mouse_in_window(&self.window, x, y);
        }
    }

    /// Controllers connected now.
    pub fn pad_count(&self) -> usize {
        self.pads.iter().filter(|p| p.1.connected()).count()
    }

    /// The window's size in the units mouse events use.
    pub fn size(&self) -> (u32, u32) {
        self.window.size()
    }

    /// Size of the desktop the window is on, in real pixels.
    pub fn desktop_size(&self) -> (u32, u32) {
        self.window.get_display().and_then(|d| d.get_mode()).map_or((960, 640), |m| real_pixels(m.w, m.h, m.pixel_density))
    }

    /// Where the picture is, in the units mouse events use (see `fit`).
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
    ///
    /// Elsewhere SDL's own (`SDL_SetWindowFullscreen`). Linux: the desktop
    /// (KDE) doesn't take the borderless window for a full screen one and
    /// draws its panel over it. macOS: the system's own full screen (a Space
    /// of its own, no menu bar), the same as the green button's: either one
    /// undoes the other.
    /// (A hidden test window is always the borderless one: SDL's would show it.)
    pub fn toggle_fullscreen(&mut self) {
        #[cfg(not(windows))]
        if !hidden() {
            // (Asked again while a Mac is still turning, SDL does it after that.)
            match self.window.set_fullscreen(!self.full) {
                Ok(_) => self.full = !self.full,
                Err(e) => println!("window: full screen switch failed: {e}"),
            }
            return;
        }
        use sdl3::video::WindowPos::Positioned;
        if let Some((x, y, w, h)) = self.windowed_rect.take() {
            self.full = false;
            self.window.set_bordered(true);
            let _ = self.window.set_size(w, h);
            self.window.set_position(Positioned(x), Positioned(y));
            return;
        }
        let Ok(r) = self.window.get_display().and_then(|d| d.get_bounds()) else {
            println!("window: no display bounds, full screen switch skipped");
            return;
        };
        let (x, y) = self.window.position();
        let (w, h) = self.window.size();
        self.windowed_rect = Some((x, y, w, h));
        self.full = true;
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
fn pad_device(p: &sdl3::gamepad::Gamepad) -> crate::actions::Device {
    crate::actions::Device::of(&p.name().unwrap_or_default(), p.vendor_id(), p.product_id())
}

/// Button `b` of controller `which`, by its printed label (SDL3 names face
/// buttons by place, the game's code by label).
fn label(pads: &[(u32, sdl3::gamepad::Gamepad)], which: u32, b: sdl3::gamepad::Button) -> Button {
    pads.iter().find(|p| p.0 == which).map_or(Button::from_place(b), |p| Button::of(&p.1, b))
}

/// RED_PAD_TRACE=1: prints every controller button press / release and each
/// stick or trigger crossing half way, as SDL reports them (checks a real
/// controller reaches the game, e.g. one SDL drives through libusb);
/// RED_PAD_TRACE=2: every stick / trigger move too.
fn pad_trace(e: &sdl3::event::Event, now: f64) {
    use sdl3::event::Event;
    static LEVEL: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    let level = *LEVEL.get_or_init(|| std::env::var("RED_PAD_TRACE").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
    if level == 0 {
        return;
    }
    thread_local! {
        static ZONE: std::cell::RefCell<std::collections::HashMap<(u32, i32), i8>> = Default::default();
    }
    match e {
        Event::GamepadButtonDown { which, button, .. } => println!("pad: {now:.3} controller {} {button:?} down", which.raw()),
        Event::GamepadButtonUp { which, button, .. } => println!("pad: {now:.3} controller {} {button:?} up", which.raw()),
        Event::GamepadAxisMotion { which, axis, value, .. } => {
            let zone = if *value > 16384 { 1 } else if *value < -16384 { -1 } else { 0 };
            let changed = ZONE.with(|z| z.borrow_mut().insert((which.raw(), *axis as i32), zone) != Some(zone));
            if changed || level >= 2 {
                println!("pad: {now:.3} controller {} {axis:?} {value}", which.raw());
            }
        }
        _ => {}
    }
}

/// The mouse's buttons beside the left and the right one, with steam_kbm.rs's
/// number.
fn more_button(b: sdl3::mouse::MouseButton) -> Option<(Mouse, u8)> {
    use sdl3::mouse::MouseButton as M;
    match b {
        M::Middle => Some((Mouse::Middle, 2)),
        M::X1 => Some((Mouse::Side1, 3)),
        M::X2 => Some((Mouse::Side2, 4)),
        M::Left | M::Right | M::Unknown => None,
    }
}

/// The buttons this controller has that not every one has.
fn pad_extras(p: &sdl3::gamepad::Gamepad) -> u8 {
    use sdl3::gamepad::Button as P;
    crate::actions::extras(|b| {
        let place = match b {
            Button::Paddle1 => P::RightPaddle1,
            Button::Paddle2 => P::LeftPaddle1,
            Button::Paddle3 => P::RightPaddle2,
            Button::Paddle4 => P::LeftPaddle2,
            _ => P::Touchpad,
        };
        p.has_button(place)
    })
}

/// RED_PLUG_PAD=xbox / elite (with four paddles) / ps5 / switch / deck: a virtual controller is plugged in
/// when the window opens, and no real one is used (test runs without hands on
/// one). `--key=F1-F2:VPad:N` holds its button N (SDL's gamepad numbers: 0
/// south, 1 east, 2 west, 3 north, ...), `VAxis:N=v` its axis N: they come in
/// through SDL as a real controller's do.
pub mod test_pad {
    use sdl3::sys::joystick as j;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    /// Its joystick id (0: none).
    static ID: AtomicU32 = AtomicU32::new(0);

    fn kind() -> Option<&'static str> {
        static KIND: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        KIND.get_or_init(|| std::env::var("RED_PLUG_PAD").ok()).as_deref()
    }

    /// A virtual controller is asked for.
    pub fn wanted() -> bool {
        kind().is_some()
    }

    /// Controller `id` may be opened.
    pub fn mine(id: u32) -> bool {
        !wanted() || id == ID.load(Relaxed)
    }

    /// Plugs it in, two seconds after the window opened (as one plugged in
    /// later).
    pub fn plug(opened: std::time::Instant) {
        let Some(kind) = kind() else { return };
        if ID.load(Relaxed) != 0 || opened.elapsed().as_secs() < 2 {
            return;
        }
        let mut d = j::SDL_VirtualJoystickDesc::new();
        d.r#type = j::SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16;
        let (name, ids) = match kind {
            "switch" => (c"Nintendo Switch Pro Controller", (0x057e, 0x2009)),
            "ps5" => (c"DualSense Wireless Controller", (0x054c, 0x0ce6)),
            "deck" => (c"Steam Deck Controller", (crate::steam_kbm::VALVE, 0x1205)),
            _ => (c"Xbox Series X Controller", (0x045e, 0x0b12)),
        };
        d.name = name.as_ptr();
        (d.vendor_id, d.product_id) = ids;
        (d.naxes, d.axis_mask) = (6, (1 << 6) - 1);
        // (A Deck's trackpads' presses are buttons 20, left, and 21.)
        // (SDL numbers what is there without gaps: 15 to 18 are an Elite's paddles, 15 a PS5's touchpad.)
        let (buttons, not) = match kind {
            "deck" => (22, 0),
            "elite" => (20, 1 << 15),
            "ps5" => (21, 0x1f << 15),
            _ => (15, 0),
        };
        (d.nbuttons, d.button_mask) = (buttons, ((1 << buttons) - 1) & !not);
        let mut pads = [j::SDL_VirtualJoystickTouchpadDesc::default(); 2];
        pads.iter_mut().for_each(|p| p.nfingers = 1);
        if kind == "deck" {
            (d.ntouchpads, d.touchpads) = (2, pads.as_ptr());
        }
        let id = unsafe { j::SDL_AttachVirtualJoystick(&d) };
        println!("test: virtual {kind} controller plugged in (joystick {})", id.0);
        ID.store(id.0.max(1), Relaxed);
    }

    fn joystick() -> *mut j::SDL_Joystick {
        unsafe { j::SDL_GetJoystickFromID(j::SDL_JoystickID(ID.load(Relaxed))) }
    }

    pub fn button(n: i32, down: bool) {
        if !unsafe { j::SDL_SetJoystickVirtualButton(joystick(), n, down) } {
            println!("test: no virtual controller button {n} (RED_PLUG_PAD)");
        }
    }

    pub fn axis(n: i32, v: i16) {
        if !unsafe { j::SDL_SetJoystickVirtualAxis(joystick(), n, v) } {
            println!("test: no virtual controller axis {n} (RED_PLUG_PAD)");
        }
    }
}

pub use sdl3::keyboard::Scancode;

/// What the player's keyboard writes with a key alone. None: nothing.
pub fn printed_on(k: Scancode) -> Option<char> {
    let code = unsafe { sdl3::sys::keyboard::SDL_GetKeyFromScancode(sdl3::sys::scancode::SDL_Scancode(k as i32), sdl3::sys::keycode::SDL_KMOD_NONE, true) };
    char::from_u32(code.0)
}

/// A controller button, named by the label printed on it (as SDL2 did with
/// SDL_GAMECONTROLLER_USE_BUTTON_LABELS): A confirms on every controller,
/// whichever side of the pad it is on (Nintendo's A is the right one).
/// SDL3 names the face buttons by place, so `of` turns them into labels.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Button {
    A,
    B,
    X,
    Y,
    Back,
    Guide,
    Start,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    Misc1,
    Paddle1,
    Paddle2,
    Paddle3,
    Paddle4,
    Touchpad,
}

impl Button {
    /// The button `b` of pad `p`, by its printed label.
    pub(crate) fn of(p: &sdl3::gamepad::Gamepad, b: sdl3::gamepad::Button) -> Button {
        use sdl3::gamepad::{Button as P, ButtonLabel as L};
        if !matches!(b, P::South | P::East | P::West | P::North) {
            return Button::from_place(b);
        }
        match p.button_label_for_gamepad_type(b) {
            L::A | L::Cross => Button::A,
            L::B | L::Circle => Button::B,
            L::X | L::Square => Button::X,
            L::Y | L::Triangle => Button::Y,
            L::Unknown => Button::from_place(b),
        }
    }

    /// By place, Xbox style (South = A).
    fn from_place(b: sdl3::gamepad::Button) -> Button {
        use sdl3::gamepad::Button as P;
        match b {
            P::South => Button::A,
            P::East => Button::B,
            P::West => Button::X,
            P::North => Button::Y,
            P::Back => Button::Back,
            P::Guide => Button::Guide,
            P::Start => Button::Start,
            P::LeftStick => Button::LeftStick,
            P::RightStick => Button::RightStick,
            P::LeftShoulder => Button::LeftShoulder,
            P::RightShoulder => Button::RightShoulder,
            P::DPadUp => Button::DPadUp,
            P::DPadDown => Button::DPadDown,
            P::DPadLeft => Button::DPadLeft,
            P::DPadRight => Button::DPadRight,
            P::RightPaddle1 => Button::Paddle1,
            P::LeftPaddle1 => Button::Paddle2,
            P::RightPaddle2 => Button::Paddle3,
            P::LeftPaddle2 => Button::Paddle4,
            P::Touchpad => Button::Touchpad,
            _ => Button::Misc1,
        }
    }

    /// From the names of SDL's mapping strings (`--key=..:Pad:a`).
    pub fn from_string(s: &str) -> Option<Button> {
        Some(match s {
            "a" => Button::A,
            "b" => Button::B,
            "x" => Button::X,
            "y" => Button::Y,
            "back" => Button::Back,
            "guide" => Button::Guide,
            "start" => Button::Start,
            "leftstick" => Button::LeftStick,
            "rightstick" => Button::RightStick,
            "leftshoulder" => Button::LeftShoulder,
            "rightshoulder" => Button::RightShoulder,
            "dpup" => Button::DPadUp,
            "dpdown" => Button::DPadDown,
            "dpleft" => Button::DPadLeft,
            "dpright" => Button::DPadRight,
            "misc1" => Button::Misc1,
            "paddle1" => Button::Paddle1,
            "paddle2" => Button::Paddle2,
            "paddle3" => Button::Paddle3,
            "paddle4" => Button::Paddle4,
            "touchpad" => Button::Touchpad,
            _ => return None,
        })
    }
}

/// A controller axis (-32768..32767; triggers 0..32767).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    TriggerLeft,
    TriggerRight,
}

impl From<sdl3::gamepad::Axis> for Axis {
    fn from(a: sdl3::gamepad::Axis) -> Axis {
        use sdl3::gamepad::Axis as P;
        match a {
            P::LeftX => Axis::LeftX,
            P::LeftY => Axis::LeftY,
            P::RightX => Axis::RightX,
            P::RightY => Axis::RightY,
            P::TriggerLeft => Axis::TriggerLeft,
            P::TriggerRight => Axis::TriggerRight,
        }
    }
}

impl Axis {
    /// From the names of SDL's mapping strings (`--key=..:Axis:lefty=-1`).
    pub fn from_string(s: &str) -> Option<Axis> {
        Some(match s {
            "leftx" => Axis::LeftX,
            "lefty" => Axis::LeftY,
            "rightx" => Axis::RightX,
            "righty" => Axis::RightY,
            "lefttrigger" => Axis::TriggerLeft,
            "righttrigger" => Axis::TriggerRight,
            _ => return None,
        })
    }
}

/// A push-style 16-bit audio output: an SDL3 audio stream on the default
/// device (what SDL2's audio queue was).
pub struct AudioOut {
    stream: *mut sdl3::sys::audio::SDL_AudioStream,
    _audio: sdl3::AudioSubsystem,
}

impl AudioOut {
    fn open(sdl: &sdl3::Sdl, rate: i32, channels: u8) -> Result<AudioOut, String> {
        use sdl3::sys::audio as a;
        let audio = sdl.audio().map_err(|e| e.to_string())?;
        let spec = a::SDL_AudioSpec { format: a::SDL_AUDIO_S16, channels: channels as i32, freq: rate };
        let stream = unsafe { a::SDL_OpenAudioDeviceStream(a::SDL_AUDIO_DEVICE_DEFAULT_PLAYBACK, &spec, None, std::ptr::null_mut()) };
        if stream.is_null() {
            return Err(sdl3::get_error().to_string());
        }
        unsafe { a::SDL_ResumeAudioStreamDevice(stream) };
        Ok(AudioOut { stream, _audio: audio })
    }

    /// Bytes queued and not played yet.
    pub fn size(&self) -> u32 {
        unsafe { sdl3::sys::audio::SDL_GetAudioStreamQueued(self.stream) }.max(0) as u32
    }

    /// Adds samples (interleaved) to the end of the queue.
    pub fn queue_audio(&self, data: &[i16]) -> bool {
        unsafe { sdl3::sys::audio::SDL_PutAudioStreamData(self.stream, data.as_ptr().cast(), std::mem::size_of_val(data) as i32) }
    }
}

impl Drop for AudioOut {
    fn drop(&mut self) {
        unsafe { sdl3::sys::audio::SDL_DestroyAudioStream(self.stream) };
    }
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
    fn desktop_in_real_pixels() {
        assert_eq!(super::real_pixels(1920, 1080, 1.0), (1920, 1080));
        // A Retina MacBook's, in points; the Steam Deck's panel as it is built.
        assert_eq!(super::real_pixels(1440, 900, 2.0), (2880, 1800));
        assert_eq!(super::real_pixels(800, 1280, 1.0), (1280, 800));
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
