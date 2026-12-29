//! The port's own settings ("Recomp settings" in the game's Options, approved
//! 2026-12-21, as RE4's): what is chosen, where it came from, and the file
//! that keeps it.
//!
//! Who wins: a start option (the command line, RecompLauncher, options.txt;
//! the last one given), then `settings.json` in the save folder (`--home`),
//! then the default. A start option is never written to the file.
//!
//! The file has only the values that aren't the default. Nothing in it can
//! stop the game: a file that isn't JSON is one without values, an unknown
//! value is the default for that setting, and what another version wrote in it
//! stays. It is written to a second file and renamed over the old one.
//!
//! Every value is a number: see `Key`. settings_ui.rs is the page, input.rs
//! puts a change to use. Mouse Speed stays in the game's Settings
//! (mouse_speed.rs, `port-settings.txt`).

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    /// 1 full screen, 0 a window.
    FullScreen,
    /// 0 upscaled, 1 the game's own images.
    Graphics,
    /// 0 from the screen's size, 1 to 8 times the game's 480 x 320.
    Sharpness,
    /// Index into `laser::COLOURS` (0: the game's red).
    Laser,
    /// 0 to 100.
    Volume,
}

use Key::*;

/// In the page's order.
pub const KEYS: [Key; 5] = [FullScreen, Graphics, Sharpness, Laser, Volume];

/// The file, in the save folder beside `Documents`.
const FILE: &str = "settings.json";
/// A change is written this long after it (s), unless something sooner does.
const WRITE_AFTER: f64 = 1.0;

/// `launcher.sh` puts these around the options it read from options.txt.
const FROM_FILE: &str = "--options-txt";
const FROM_FILE_END: &str = "--options-txt-end";

/// `--volume=N`: 0 to 100 (more is 100); None if it isn't a number.
pub fn parse_volume(v: &str) -> Option<u32> {
    v.trim().parse::<i64>().ok().map(|n| n.clamp(0, 100) as u32)
}

impl Key {
    pub fn default(self) -> i32 {
        match self {
            FullScreen => 1,
            Graphics | Sharpness | Laser => 0,
            Volume => 100,
        }
    }

    /// What it can be, in the order the page goes through it.
    pub fn values(self) -> Vec<i32> {
        match self {
            FullScreen => vec![1, 0],
            Graphics => vec![0, 1],
            Sharpness => (0..=8).collect(),
            Laser => (0..crate::laser::COLOURS.len() as i32).collect(),
            Volume => (0..=100).collect(),
        }
    }

    /// Used from the next start on.
    pub fn after_restart(self) -> bool {
        matches!(self, Graphics | Sharpness)
    }

    fn name(self) -> &'static str {
        match self {
            FullScreen => "full_screen",
            Graphics => "graphics",
            Sharpness => "sharpness",
            Laser => "laser_color",
            Volume => "volume",
        }
    }

    fn to_json(self, v: i32) -> Value {
        match self {
            FullScreen => (v != 0).into(),
            Graphics => if v == 1 { "original" } else { "upscaled" }.into(),
            Sharpness if v == 0 => "auto".into(),
            Laser => crate::laser::COLOURS[v as usize].0.into(),
            _ => v.into(),
        }
    }

    /// None: not a value this version knows.
    fn from_json(self, v: &Value) -> Option<i32> {
        self.values().into_iter().find(|&k| self.to_json(k) == *v)
    }

    /// The value a start option gives, if `arg` is one of this setting's.
    fn from_arg(self, arg: &str) -> Option<i32> {
        let number = |p: &str| arg.strip_prefix(p)?.trim().parse::<i32>().ok();
        match self {
            FullScreen => match arg {
                "--fullscreen" => Some(1),
                "--windowed" => Some(0),
                _ => None,
            },
            Graphics => match arg.strip_prefix("--textures=")? {
                "original" => Some(1),
                "upscaled" => Some(0),
                _ => None,
            },
            Sharpness if arg == "--scale=auto" => Some(0),
            Sharpness => number("--scale=").map(|n| n.clamp(1, 8)),
            Laser => crate::laser::by_name(arg.strip_prefix("--laser=")?),
            Volume => parse_volume(arg.strip_prefix("--volume=")?).map(|v| v as i32),
        }
    }
}

/// Where a start option came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum From {
    Launcher,
    OptionsTxt,
    Start,
}

impl From {
    /// As a row says it, after "Set" or "Starts in a window: set".
    pub fn text(self) -> &'static str {
        match self {
            From::Launcher => "in RecompLauncher",
            From::OptionsTxt => "in options.txt",
            From::Start => "at start",
        }
    }
}

/// Every setting's start option: its value and where it is from.
pub type Given = [Option<(i32, From)>; KEYS.len()];

/// Takes the settings' start options out of `args`. Of several for the same
/// setting the last one counts. `launcher`: RecompLauncher started the game.
pub fn take_args(args: &mut Vec<String>, launcher: bool) -> Given {
    let mut given = Given::default();
    let mut from_file = false;
    args.retain(|a| {
        if a == FROM_FILE || a == FROM_FILE_END {
            from_file = a == FROM_FILE;
            return false;
        }
        for (i, key) in KEYS.iter().enumerate() {
            if let Some(v) = key.from_arg(a) {
                let from = if from_file { From::OptionsTxt } else if launcher { From::Launcher } else { From::Start };
                given[i] = Some((v, from));
                return false;
            }
        }
        // One with a value it doesn't know is as good as not there.
        let junk = ["--scale=", "--volume=", "--laser=", "--textures="].iter().any(|p| a.starts_with(p));
        if junk {
            println!("{a}: unknown value, ignored");
        }
        !junk
    });
    given
}

#[derive(Default)]
pub struct Settings {
    /// None: nothing is read or written (test runs).
    file: Option<PathBuf>,
    /// The file's contents, what this version doesn't know included.
    saved: Map<String, Value>,
    given: Given,
    /// What each setting was when the game started.
    started: [i32; KEYS.len()],
    /// A change that isn't written: since when.
    unsaved: Option<f64>,
    /// The last write failed.
    failed: bool,
}

pub fn index(key: Key) -> usize {
    KEYS.iter().position(|&k| k == key).unwrap()
}

impl Settings {
    pub fn new(file: Option<PathBuf>, given: Given) -> Settings {
        let saved = file.as_deref().map(read).unwrap_or_default();
        let mut s = Settings { file, saved, given, ..Settings::default() };
        s.started = KEYS.map(|k| s.value(k));
        s
    }

    /// The value in use, or the one chosen for the next start.
    pub fn value(&self, key: Key) -> i32 {
        self.given(key).map_or_else(|| self.own(key), |g| g.0)
    }

    /// The page's value, whatever a start option says.
    fn own(&self, key: Key) -> i32 {
        self.saved.get(key.name()).and_then(|v| key.from_json(v)).unwrap_or(key.default())
    }

    /// The start option that sets it.
    pub fn given(&self, key: Key) -> Option<(i32, From)> {
        self.given[index(key)]
    }

    /// Chosen, but used only after a restart.
    pub fn waits(&self, key: Key) -> bool {
        key.after_restart() && self.value(key) != self.started[index(key)]
    }

    /// Another value is chosen. False: nothing changed (or a start option has it).
    pub fn set(&mut self, key: Key, value: i32, now: f64) -> bool {
        if self.given(key).is_some() || self.own(key) == value || !key.values().contains(&value) {
            return false;
        }
        if value == key.default() {
            self.saved.remove(key.name());
        } else {
            self.saved.insert(key.name().into(), key.to_json(value));
        }
        self.unsaved = Some(now);
        true
    }

    /// A part of the file that isn't a setting of the page's kind: the buttons
    /// ("controls", bindings.rs), or None.
    pub fn other(&self, key: &str) -> Option<&Value> {
        self.saved.get(key)
    }

    /// Puts it in the file; None takes it out.
    pub fn set_other(&mut self, key: &str, value: Option<Value>, now: f64) {
        if self.saved.get(key) == value.as_ref() {
            return;
        }
        match value {
            Some(v) => self.saved.insert(key.into(), v),
            None => self.saved.remove(key),
        };
        self.unsaved = Some(now);
    }

    /// Writes a change that has waited long enough (`now`), or any (None).
    pub fn write(&mut self, now: Option<f64>) {
        if !self.unsaved.is_some_and(|t| now.is_none_or(|now| now - t >= WRITE_AFTER)) {
            return;
        }
        self.unsaved = None;
        let Some(file) = &self.file else { return };
        let done = store(file, &self.saved);
        self.failed = done.is_err();
        match done {
            Ok(()) => println!("settings: {} written: {}", file.display(), Value::Object(self.saved.clone())),
            Err(e) => println!("settings: couldn't write {}: {e}", file.display()),
        }
    }
}

/// The file's values; none when it can't be read as settings.
fn read(file: &Path) -> Map<String, Value> {
    let text = match std::fs::read(file) {
        Ok(t) => t,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                println!("settings: couldn't read {}: {e}", file.display());
            }
            return Map::new();
        }
    };
    // (An editor may have put a byte order mark in front.)
    match serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text)) {
        Ok(Value::Object(m)) => {
            println!("settings: {} from {}", Value::Object(m.clone()), file.display());
            m
        }
        _ => {
            println!("settings: {} can't be read as settings: the defaults are used", file.display());
            Map::new()
        }
    }
}

/// Writes a second file beside it, then renames that over it.
fn store(file: &Path, values: &Map<String, Value>) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all((serde_json::to_string_pretty(values).unwrap_or_default() + "\n").as_bytes())?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, file)
}

// ---- The game's settings.

static NOW: Mutex<Option<Settings>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Settings) -> T) -> T {
    f(NOW.lock().unwrap().get_or_insert_with(Settings::default))
}

/// At start. `home`: the save folder, None in a test run.
pub fn start(home: Option<&Path>, given: Given) {
    *NOW.lock().unwrap() = Some(Settings::new(home.map(|h| h.join(FILE)), given));
}

pub fn value(key: Key) -> i32 {
    with(|s| s.value(key))
}

pub fn given(key: Key) -> Option<(i32, From)> {
    with(|s| s.given(key))
}

pub fn waits(key: Key) -> bool {
    with(|s| s.waits(key))
}

pub fn set(key: Key, value: i32, now: f64) -> bool {
    with(|s| s.set(key, value, now))
}

pub fn other(key: &str) -> Option<Value> {
    with(|s| s.other(key).cloned())
}

pub fn set_other(key: &str, value: Option<Value>, now: f64) {
    with(|s| s.set_other(key, value, now));
}

/// The last change couldn't be written.
pub fn failed() -> bool {
    with(|s| s.failed)
}

/// Once a pass.
pub fn tick(now: f64) {
    with(|s| s.write(Some(now)));
}

/// The page closes, the game ends.
pub fn write_now() {
    with(|s| s.write(None));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("red-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn all(s: &Settings) -> [i32; 5] {
        KEYS.map(|k| s.value(k))
    }

    const DEFAULTS: [i32; 5] = [1, 0, 0, 0, 100];

    #[test]
    fn saved_and_read_again() {
        let f = folder("again").join(FILE);
        let mut s = Settings::new(Some(f.clone()), Given::default());
        assert_eq!(all(&s), DEFAULTS);
        for (k, v) in [(FullScreen, 0), (Graphics, 1), (Sharpness, 5), (Laser, 2), (Volume, 35)] {
            assert!(s.set(k, v, 1.0) && !s.set(k, v, 1.0), "{k:?}");
        }
        // About a second after the last change, not before.
        s.write(Some(1.5));
        assert!(!f.exists());
        s.write(Some(2.0));
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.contains("\"graphics\": \"original\"") && text.contains("\"laser_color\": \"green\""), "{text}");
        assert!(text.contains("\"full_screen\": false") && text.contains("\"sharpness\": 5") && text.contains("\"volume\": 35"), "{text}");
        assert!(!f.with_extension("json.tmp").exists());
        assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), [0, 1, 5, 2, 35]);
        // Defaults aren't in the file.
        for k in KEYS {
            assert!(s.set(k, k.default(), 3.0));
        }
        s.write(None);
        assert_eq!(std::fs::read_to_string(&f).unwrap().trim(), "{}");
    }

    #[test]
    fn nothing_changed_writes_nothing() {
        let f = folder("nothing").join(FILE);
        let mut s = Settings::new(Some(f.clone()), Given::default());
        s.write(None);
        assert!(!s.set(Volume, 100, 0.0) && !s.set(Volume, 101, 0.0) && !s.set(Sharpness, 9, 0.0));
        s.write(None);
        assert!(!f.exists());
        // A test run: changes work, no file.
        let mut s = Settings::new(None, Given::default());
        assert!(s.set(Volume, 10, 0.0));
        s.write(None);
        assert!(s.value(Volume) == 10 && !s.failed);
    }

    #[test]
    fn damaged_and_newer_files() {
        let f = folder("damaged").join(FILE);
        for bad in ["", "{", "[1, 2]", "null", "\u{0}\u{0}\u{0}", "{\"volume\": 40"] {
            std::fs::write(&f, bad).unwrap();
            assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), DEFAULTS, "{bad:?}");
        }
        std::fs::write(&f, [0xff, 0xfe, 0x7b]).unwrap();
        assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), DEFAULTS);
        // A bad value is the default for its row only.
        std::fs::write(&f, r#"{"full_screen": "no", "graphics": 7, "sharpness": 9, "laser_color": "pink", "volume": 40}"#).unwrap();
        assert_eq!(all(&Settings::new(Some(f.clone()), Given::default())), [1, 0, 0, 0, 40]);
        // What a newer version wrote stays, a value this one doesn't know too.
        std::fs::write(&f, "\u{feff}{\"frame_rate\": 120, \"hud\": {\"size\": 2}, \"volume\": 40}").unwrap();
        let mut s = Settings::new(Some(f.clone()), Given::default());
        assert!(s.value(Volume) == 40 && s.set(Laser, 1, 0.0));
        s.write(None);
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v, serde_json::json!({ "frame_rate": 120, "hud": { "size": 2 }, "volume": 40, "laser_color": "blue" }));
    }

    #[test]
    fn other_parts_of_the_file() {
        let f = folder("other").join(FILE);
        std::fs::write(&f, r#"{"controls": {"keyboard": {"reload": ["G"]}}, "volume": 40}"#).unwrap();
        let mut s = Settings::new(Some(f.clone()), Given::default());
        // A setting changes: the buttons stay.
        assert!(s.set(Volume, 30, 0.0));
        s.write(None);
        let mut s = Settings::new(Some(f.clone()), Given::default());
        assert_eq!(s.other("controls"), Some(&serde_json::json!({ "keyboard": { "reload": ["G"] } })));
        s.set_other("controls", Some(serde_json::json!({ "controller": {} })), 1.0);
        s.write(None);
        assert_eq!(Settings::new(Some(f.clone()), Given::default()).other("controls"), Some(&serde_json::json!({ "controller": {} })));
        // The same again isn't a change; None takes it out.
        s.set_other("controls", Some(serde_json::json!({ "controller": {} })), 2.0);
        assert!(s.unsaved.is_none());
        s.set_other("controls", None, 3.0);
        s.write(None);
        assert_eq!(std::fs::read_to_string(&f).unwrap().split_whitespace().collect::<String>(), "{\"volume\":30}");
    }

    #[test]
    fn failing_to_save() {
        let d = folder("fails");
        // The file's place is taken by a folder.
        std::fs::create_dir_all(d.join(FILE).join("x")).unwrap();
        let mut s = Settings::new(Some(d.join(FILE)), Given::default());
        assert!(s.set(Volume, 50, 0.0));
        s.write(None);
        assert!(s.failed && s.value(Volume) == 50);
        // The next change tries again.
        std::fs::remove_dir_all(d.join(FILE)).unwrap();
        assert!(s.set(Volume, 55, 0.0));
        s.write(None);
        assert!(!s.failed && d.join(FILE).exists());
    }

    #[test]
    fn start_options_win() {
        let f = folder("wins").join(FILE);
        std::fs::write(&f, r#"{"laser_color": "blue", "volume": 40}"#).unwrap();
        let mut a = args(&["red-run", "build", "--laser=green", "--home=x"]);
        let given = take_args(&mut a, true);
        assert_eq!(a, args(&["red-run", "build", "--home=x"]));
        let mut s = Settings::new(Some(f.clone()), given);
        assert_eq!((s.value(Laser), s.value(Volume)), (2, 40));
        assert_eq!((s.given(Laser), s.given(Volume)), (Some((2, From::Launcher)), None));
        // Not changed from the page, and the saved one is untouched.
        assert!(!s.set(Laser, 3, 0.0) && s.set(Volume, 45, 0.0));
        s.write(None);
        assert_eq!(all(&Settings::new(Some(f), Given::default())), [1, 0, 0, 1, 45]);
    }

    #[test]
    fn the_last_option_counts_and_says_where_from() {
        let mut a = args(&["x", "--options-txt", "--volume=40", "--windowed", "--scale=3", "--options-txt-end", "--scale=auto", "--fullscreen"]);
        let g = take_args(&mut a, true);
        assert_eq!(a, args(&["x"]));
        assert_eq!(g[index(Volume)], Some((40, From::OptionsTxt)));
        assert_eq!(g[index(Sharpness)], Some((0, From::Launcher)));
        assert_eq!(g[index(FullScreen)], Some((1, From::Launcher)));
        assert_eq!(g[index(Laser)], None);
        let g = take_args(&mut args(&["x", "--textures=original"]), false);
        assert_eq!(g[index(Graphics)], Some((1, From::Start)));
    }

    /// What the options have always meant.
    #[test]
    fn old_options() {
        let one = |arg: &str, key: Key| take_args(&mut args(&["x", arg]), false)[index(key)].map(|g| g.0);
        for (arg, key, v) in [
            ("--windowed", FullScreen, Some(0)),
            ("--fullscreen", FullScreen, Some(1)),
            ("--textures=original", Graphics, Some(1)),
            ("--textures=upscaled", Graphics, Some(0)),
            ("--textures=junk", Graphics, None),
            ("--scale=0", Sharpness, Some(1)),
            ("--scale=4", Sharpness, Some(4)),
            ("--scale=12", Sharpness, Some(8)),
            ("--scale=x", Sharpness, None),
            ("--laser=Yellow", Laser, Some(3)),
            ("--laser=red", Laser, Some(0)),
            ("--laser=pink", Laser, None),
            ("--volume=150", Volume, Some(100)),
            ("--volume=0", Volume, Some(0)),
            ("--volume=loud", Volume, None),
        ] {
            assert_eq!(one(arg, key), v, "{arg}");
        }
        // Junk for one of them is dropped, anything else stays (--upscale=off
        // and --mute aren't settings).
        let mut a = args(&["x", "--scale=x", "--mute", "--upscale=off", "build"]);
        take_args(&mut a, false);
        assert_eq!(a, args(&["x", "--mute", "--upscale=off", "build"]));
    }

    #[test]
    fn waits_for_a_restart() {
        let mut s = Settings::new(None, Given::default());
        assert!(s.set(Graphics, 1, 0.0) && s.set(Laser, 1, 0.0));
        assert!(s.waits(Graphics) && !s.waits(Laser) && !s.waits(Sharpness));
        assert!(s.set(Graphics, 0, 0.0) && !s.waits(Graphics));
    }
}
