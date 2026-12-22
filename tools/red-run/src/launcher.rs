//! Achievements reported to RecompLauncher (its "Recomp Achievements").
//!
//! Our own client of the channel described in the public documentation of
//! github.com/elripalda/RecompAchievements (docs/SPEC.md, channel version 1);
//! none of that project's code is used. The launcher starts the game with
//! `RL_SESSION` set to a named pipe (Windows) or a socket path (Linux,
//! macOS); both sides send one JSON object per line. Without `RL_SESSION`
//! nothing here runs.
//!
//! The game only puts lines in a queue: a thread of its own does the rest, so
//! a slow, stuck or closed launcher never holds the game up. When the
//! connection drops, the thread looks for the launcher again every 2 seconds
//! and starts with `hello`; lines not sent yet wait, oldest first, and one
//! cut off mid-way goes again whole.
//!
//! What is sent:
//! - `hello`, then `save_loaded` when the home has a save (the game reads it
//!   as it starts), and again for each save slot the player loads;
//! - `event` with `earlier` for each achievement the save already had, `event`
//!   alone for one unlocked just now. The names are those of achievements.rs
//!   `LIST`;
//! - `casual` when a test switch plays for the player.
//!
//! The launcher's `quiet` (it shows its own notice): while the connection it
//! came on lasts, `quiet()` is true and achievements_ui.rs shows no popup.
//!
//! Test mode, without the launcher: `RL_ACH_TEST=1`, or the list file
//! (tools/release/achievements-list.json) to check the names against it. Every
//! message goes to the console and to `rl_achievements_test.log` (or
//! `RL_ACH_TEST_LOG`).

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The game's id on RecompLauncher (its page: recomplauncher.com, game=...).
const GAME: &str = "rust-recomp-red";
/// Between two looks for a launcher that isn't there.
const RETRY: Duration = Duration::from_secs(2);
/// Between two looks for something to read.
const POLL: Duration = Duration::from_millis(100);
/// How long the end of the run waits for the last lines to go out.
const LAST_LINES: Duration = Duration::from_millis(300);
/// A line from the launcher longer than this isn't one (a list is far smaller).
const MAX_LINE: usize = 4 << 20;

#[derive(Default)]
struct Queue {
    lines: VecDeque<String>,
    /// The run is ending: send what can be sent, then stop.
    closing: bool,
    /// The thread has stopped.
    stopped: bool,
}

#[derive(Clone, Default)]
struct Shared(Arc<(Mutex<Queue>, Condvar)>);

impl Shared {
    fn push(&self, v: Value) {
        self.0 .0.lock().unwrap().lines.push_back(v.to_string() + "\n");
        self.0 .1.notify_all();
    }

    /// Waits for something to do; true when the run is ending.
    fn wait(&self, t: Duration, unless: impl Fn(&Queue) -> bool) -> bool {
        let q = self.0 .0.lock().unwrap();
        let (q, _) = self.0 .1.wait_timeout_while(q, t, |q| !q.closing && !unless(q)).unwrap();
        q.closing
    }

    fn close(&self, wait: Duration) {
        let mut q = self.0 .0.lock().unwrap();
        q.closing = true;
        self.0 .1.notify_all();
        let _ = self.0 .1.wait_timeout_while(q, wait, |q| !q.stopped);
    }
}

enum Out {
    Launcher(Shared),
    Test(Mutex<Test>),
}

static OUT: OnceLock<Option<Out>> = OnceLock::new();
/// The launcher said `quiet` on the connection there is now.
static QUIET: AtomicBool = AtomicBool::new(false);

/// The launcher shows the notices: the game's own popup stays away.
pub fn quiet() -> bool {
    QUIET.load(Relaxed)
}

fn send(v: Value) {
    match OUT.get() {
        Some(Some(Out::Launcher(s))) => s.push(v),
        Some(Some(Out::Test(t))) => t.lock().unwrap().message(&v),
        _ => {}
    }
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// At start, once. `scripted`: the arguments play the game (--key, --tap, --control).
pub fn start(scripted: bool) {
    OUT.get_or_init(|| {
        if let Some(session) = set("RL_SESSION") {
            let s = Shared::default();
            let t = s.clone();
            // No thread: no achievements in the launcher, the game goes on.
            std::thread::Builder::new().name("launcher".into()).spawn(move || run(&session, &t, RETRY)).ok()?;
            return Some(Out::Launcher(s));
        }
        let list = set("RL_ACH_TEST")?;
        Some(Out::Test(Mutex::new(Test::new(&list, set("RL_ACH_TEST_LOG").as_deref().unwrap_or("rl_achievements_test.log")))))
    });
    if scripted {
        send(json!({ "t": "casual", "reason": "debug" }));
    }
}

/// The game's save was read, or one of its slots loaded.
pub fn save_loaded(frame: u64) {
    send(json!({ "t": "save_loaded", "frame": frame }));
}

/// An achievement the player has. `earlier`: not from just now.
pub fn event(id: &str, frame: u64, earlier: bool) {
    let mut v = json!({ "t": "event", "name": id, "frame": frame });
    if earlier {
        v["earlier"] = true.into();
    }
    send(v);
}

/// At the end of the run.
pub fn finish() {
    if let Some(Some(Out::Launcher(s))) = OUT.get() {
        s.close(LAST_LINES);
    }
}

fn hello() -> String {
    json!({
        "t": "hello",
        "sdk": concat!("red-run/", env!("CARGO_PKG_VERSION")),
        "console": "",
        "memory": false,
        "game": GAME,
        "version": env!("CARGO_PKG_VERSION"),
    })
    .to_string()
        + "\n"
}

/// The thread: connects, again and again, until the run ends.
fn run(session: &str, s: &Shared, retry: Duration) {
    let mut seen = false;
    loop {
        match Conn::open(session) {
            Ok(c) => {
                println!("launcher: connected{}", if seen { " again" } else { "" });
                seen = true;
                let end = talk(c, s);
                if QUIET.swap(false, Relaxed) {
                    println!("launcher: the game shows its popup again");
                }
                match end {
                    Ok(()) => break,
                    Err(e) => println!("launcher: connection lost ({e})"),
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Unsupported => {
                println!("launcher: {e}");
                break;
            }
            Err(_) => {}
        }
        if s.wait(retry, |_| false) {
            break;
        }
    }
    let mut q = s.0 .0.lock().unwrap();
    q.stopped = true;
    s.0 .1.notify_all();
}

/// One connection, until it drops (Err) or the run ends (Ok).
fn talk(mut c: Conn, s: &Shared) -> io::Result<()> {
    // The line being sent: its text, how much has gone, whether it came from
    // the queue (it stays at its front until it has gone whole).
    let mut line = hello().into_bytes();
    let (mut at, mut queued) = (0, false);
    let mut input: Vec<u8> = Vec::new();
    let mut list = false;
    loop {
        // What the launcher says.
        let mut buf = [0u8; 16384];
        loop {
            let n = c.read(&mut buf)?;
            if n == 0 {
                break;
            }
            input.extend_from_slice(&buf[..n]);
            while let Some(end) = input.iter().position(|&b| b == b'\n') {
                list |= heard(&input[..end]);
                input.drain(..=end);
            }
            if input.len() > MAX_LINE {
                return Err(io::Error::other("a line without an end"));
            }
        }
        // What the game has to say.
        while at < line.len() {
            let n = c.write(&line[at..])?;
            if n == 0 {
                break; // The launcher is slow to read: later.
            }
            at += n;
        }
        if at == line.len() {
            let mut q = s.0 .0.lock().unwrap();
            if queued {
                q.lines.pop_front();
                queued = false;
            }
            if std::mem::take(&mut list) {
                // Nothing in our list is a rule on memory: the port's code
                // fires the events. Live only, so it isn't queued.
                line = (json!({ "t": "list_ok", "rules": 0, "boards": 0, "presence": false }).to_string() + "\n").into_bytes();
                at = 0;
                continue;
            }
            if let Some(l) = q.lines.front() {
                line = l.clone().into_bytes();
                (at, queued) = (0, true);
                continue;
            }
            if q.closing {
                return Ok(());
            }
        }
        let cut = at < line.len();
        if s.wait(POLL, |q| !cut && !q.lines.is_empty()) {
            // Ending with a line half-way: keep trying (finish() waits only LAST_LINES).
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// A line from the launcher; true when it is the list.
fn heard(line: &[u8]) -> bool {
    let Ok(v) = serde_json::from_slice::<Value>(line) else { return false };
    match v["t"].as_str() {
        Some("list") => {
            println!("launcher: list received ({} achievements)", v["achievements"].as_array().map_or(0, |a| a.len()));
            true
        }
        Some("quiet") => {
            if !QUIET.swap(true, Relaxed) {
                println!("launcher: it shows its own notices, the game's popup is hidden");
            }
            false
        }
        // (`peek` reads a console's memory, which this game doesn't have.)
        _ => false,
    }
}

// ---- The connection. `read` returns 0 when there is nothing to read now (an
// error when the other side has gone); `write` returns 0 when it can't take
// more now.

#[cfg(windows)]
struct Conn(std::fs::File);

#[cfg(windows)]
impl Conn {
    fn open(session: &str) -> io::Result<Conn> {
        if !session.to_ascii_lowercase().starts_with(r"\\.\pipe\") {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "RL_SESSION isn't a pipe name: achievements not reported"));
        }
        const ERROR_PIPE_BUSY: i32 = 231;
        let until = Instant::now() + Duration::from_millis(500);
        loop {
            match std::fs::OpenOptions::new().read(true).write(true).open(session) {
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                r => return r.map(Conn),
            }
        }
    }

    /// Only reads what is there: on one handle a read that waits would hold
    /// up every write.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{Foundation::HANDLE, System::Pipes::PeekNamedPipe};
        let mut n = 0u32;
        unsafe { PeekNamedPipe(HANDLE(self.0.as_raw_handle()), None, 0, None, Some(&mut n), None) }.map_err(io::Error::other)?;
        if n == 0 {
            return Ok(0);
        }
        let n = buf.len().min(n as usize);
        io::Read::read(&mut self.0, &mut buf[..n])
    }

    /// May wait for a launcher that doesn't read; only this thread does.
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        io::Write::write(&mut self.0, b)
    }
}

#[cfg(unix)]
struct Conn(std::os::unix::net::UnixStream);

#[cfg(unix)]
impl Conn {
    fn open(session: &str) -> io::Result<Conn> {
        // tcp:<port>:<key> is the Android launcher's.
        if session.starts_with("tcp:") {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "RL_SESSION isn't a socket path: achievements not reported"));
        }
        let s = std::os::unix::net::UnixStream::connect(session)?;
        s.set_nonblocking(true)?;
        Ok(Conn(s))
    }

    fn later(r: io::Result<usize>) -> io::Result<usize> {
        match r {
            Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => Ok(0),
            r => r,
        }
    }

    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match io::Read::read(&mut self.0, buf) {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            r => Conn::later(r),
        }
    }

    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        Conn::later(io::Write::write(&mut self.0, b))
    }
}

// ---- Test mode.

struct Test {
    /// Event name -> title, from the list file.
    list: Option<std::collections::HashMap<String, String>>,
    log: Option<std::fs::File>,
}

impl Test {
    fn new(list: &str, log: &str) -> Test {
        let mut t = Test { list: None, log: std::fs::File::create(log).ok() };
        if list == "1" {
            return t;
        }
        match std::fs::read_to_string(list).map_err(|e| e.to_string()).and_then(|s| titles(&s)) {
            Ok(m) => {
                t.say(&format!("list {list}: {} events", m.len()));
                t.list = Some(m);
            }
            Err(e) => t.say(&format!("PROBLEM: {list}: {e}")),
        }
        t
    }

    fn say(&mut self, s: &str) {
        println!("achievements test: {s}");
        if let Some(f) = &mut self.log {
            let _ = io::Write::write_all(f, format!("{s}\n").as_bytes());
        }
    }

    fn message(&mut self, v: &Value) {
        let text = self.describe(v);
        self.say(&text);
    }

    fn describe(&self, v: &Value) -> String {
        if v["t"] != "event" {
            return v.to_string();
        }
        let name = v["name"].as_str().unwrap_or("");
        let when = if v["earlier"] == true { " (earlier)" } else { "" };
        match &self.list {
            None => format!("event {name}{when}"),
            Some(l) => match l.get(name) {
                Some(title) => format!("event {name}{when}: {title}"),
                None => format!("PROBLEM: event {name}{when} isn't in the list"),
            },
        }
    }
}

/// A list file's events and their titles.
fn titles(text: &str) -> Result<std::collections::HashMap<String, String>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let a = v["achievements"].as_array().ok_or("no \"achievements\" in it")?;
    Ok(a.iter().filter_map(|a| Some((a["event"].as_str()?.to_string(), a["title"].as_str().unwrap_or("").to_string()))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievements::LIST;

    const FILE: &str = include_str!("../../release/achievements-list.json");

    /// The list for the launcher is the game's: ids, names and descriptions.
    #[test]
    fn list_file_matches_the_game() {
        let v: Value = serde_json::from_str(FILE).unwrap();
        assert_eq!((v["format"].as_u64(), v["source"].as_str(), v["game"].as_str()), (Some(1), Some("events"), Some(GAME)));
        let a = v["achievements"].as_array().unwrap();
        assert_eq!(a.len(), LIST.len());
        for (k, (row, &(event, title, score, _))) in a.iter().zip(&LIST).enumerate() {
            assert_eq!(row["id"].as_u64(), Some(k as u64 + 1));
            assert_eq!((row["event"].as_str(), row["title"].as_str()), (Some(event), Some(title)));
            assert!(!row["description"].as_str().unwrap().is_empty());
            // The launcher's own scale for the game's points.
            let points = match score { ..=10 => 5, ..=30 => 10, ..=75 => 25, _ => 50 };
            assert_eq!(row["points"].as_u64(), Some(points), "{row}");
            assert!(row["type"].is_null() || ["progression", "win", "missable"].contains(&row["type"].as_str().unwrap()));
        }
    }

    #[test]
    fn test_mode_names_what_is_wrong() {
        let t = Test { list: Some(titles(FILE).unwrap()), log: None };
        assert_eq!(t.describe(&json!({"t": "event", "name": "max_tmp", "frame": 1})), "event max_tmp: This Is Gonna Hurt");
        assert_eq!(t.describe(&json!({"t": "event", "name": "max_tmp", "earlier": true})), "event max_tmp (earlier): This Is Gonna Hurt");
        assert!(t.describe(&json!({"t": "event", "name": "max_tpm"})).starts_with("PROBLEM"));
    }

    /// No launcher there: the game's side returns at once, and so does the end.
    #[test]
    fn no_launcher_holds_nothing_up() {
        let s = Shared::default();
        let t = s.clone();
        let name = if cfg!(windows) { r"\\.\pipe\red-test-nobody" } else { "/tmp/red-test-nobody.sock" };
        std::thread::spawn(move || run(name, &t, RETRY));
        let t0 = Instant::now();
        for _ in 0..1000 {
            s.push(json!({"t": "event", "name": "max_tmp"}));
        }
        s.close(LAST_LINES);
        assert!(t0.elapsed() < Duration::from_millis(600), "{:?}", t0.elapsed());
    }

    #[cfg(unix)]
    mod socket {
        use super::*;
        use std::io::{BufRead, BufReader, Write};
        use std::os::unix::net::{UnixListener, UnixStream};

        fn line(r: &mut BufReader<UnixStream>) -> Value {
            let mut s = String::new();
            r.read_line(&mut s).unwrap();
            serde_json::from_str(&s).unwrap()
        }

        #[test]
        fn reconnects_and_says_hello_again() {
            let path = format!("/tmp/red-test-{}.sock", std::process::id());
            let _ = std::fs::remove_file(&path);
            let l = UnixListener::bind(&path).unwrap();
            let s = Shared::default();
            let (t, p) = (s.clone(), path.clone());
            std::thread::spawn(move || run(&p, &t, Duration::from_millis(50)));
            let mut a = BufReader::new(l.accept().unwrap().0);
            assert_eq!(line(&mut a)["t"], "hello");
            a.get_mut().write_all(b"{\"t\":\"list\",\"achievements\":[]}\n{\"t\":\"quiet\"}\n").unwrap();
            assert_eq!(line(&mut a)["t"], "list_ok");
            assert!(quiet());
            s.push(json!({"t": "event", "name": "one"}));
            assert_eq!(line(&mut a)["name"], "one");
            drop(a);
            // Gone: what comes now waits for the next connection.
            std::thread::sleep(Duration::from_millis(250));
            s.push(json!({"t": "event", "name": "two"}));
            let mut b = BufReader::new(l.accept().unwrap().0);
            assert_eq!(line(&mut b)["t"], "hello");
            assert!(!quiet(), "the new connection hasn't said quiet");
            assert_eq!(line(&mut b)["name"], "two");
            s.push(json!({"t": "event", "name": "last"}));
            s.close(Duration::from_secs(5));
            assert_eq!(line(&mut b)["name"], "last");
            let _ = std::fs::remove_file(&path);
        }
    }
}
