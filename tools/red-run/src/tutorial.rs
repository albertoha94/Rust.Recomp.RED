//! The game's texts that speak of touching the screen, in the words of the
//! device in use (spec `docs/design/tutorial-texts-2026-12-22.md`; the user
//! approved the wording, 2026-12-22): the 14 hints of the first chapter, the
//! radio's line about the quick turn and the line under the first circles.
//!
//! The game looks a text up by its id (0x530bc) in the table at TABLE: +0
//! how many, +8 the ids (sorted), +0xc their numbers (u16), +0x14 where the
//! texts start, +0x18 each text's distance from there (all ones: not
//! loaded). The port writes its own text's distance into that list. The
//! hints are looked up again on every step they stand, so they change with
//! the device; the radio's line once, when its page opens. No game file
//! changes, and the port gives no other text.
//!
//! The table is filled again when the language changes: the entries are
//! looked at on every step and put in again when they are the game's. The
//! language is the one those texts were loaded for (its name in the texts'
//! object, TEXTS +4), not the saved choice, which can be "the device's".
//!
//! **The hint about aiming** ends when the game's pad tells the hints of a
//! tilt (event 0x8038 to 0xdaaa8). The mouse and a Steam Deck's trackpad turn
//! the aim's angles themselves (aim.rs), so that hint stayed until W A S D
//! was used. `aimed` ends it as the game does.
//!
//! **The hints about doors, ladders, edges, items, windows and talking** end
//! on the action button's event (0x8000, button 0: 0xda99a), which a touch on
//! the icon sends to everyone. E / A does the action in the player only
//! (player.rs), so those hints never ended: they went with the offer and came
//! back at the next door or ladder. `acted` passes that event on to them.
//!
//! **The highlights.** A hint also lights up touch controls: its record's
//! +0x20 has a bit for each of the HUD's pulsing pictures (0 the button at
//! the action icon's place: action, aim or fire; 4 the knife; 6 to 13 the
//! marks round the pad). The port draws none of those controls, so a ring or
//! four blue marks pulsed round nothing (the user, 2026-12-26). `highlights`
//! answers for the game that no control is to be lit, as it says itself while
//! no hint is up. Only the hints ask there: the take screen lights its
//! buttons by itself.
//!
//! A text's memory is never changed or given back once the game has seen it
//! (it may keep the pointer): one block for each sentence, made when first
//! needed, and none while the player is choosing buttons.
//!
//! **Buttons the player changed** (bindings.rs; the user, 2026-12-28): the same
//! sentence with the button's name in brackets. One that is where it always
//! was keeps today's words, letter for letter.

use crate::actions::{device, Device, Scheme};
use crate::bindings::{self, Action, AimMode, Bind, Mouse, Set, Stick, Table, ACTIONS};
use crate::glyphs::{self, Glyph};
use crate::window::Scancode;
use crate::sound::UPDATE;
use crate::{Cpu, Host};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

const TABLE: u32 = 0x237d94;
/// The object that loads the texts.
const TEXTS: u32 = 0x238d84;
/// The names of the game's text files, in the order of `Text`'s lists.
const LANGUAGES: [&str; 5] = ["IPHONE_ENGLISH", "IPHONE_FRENCH", "IPHONE_ITALIAN", "IPHONE_GERMAN", "IPHONE_SPANISH"];
const NOT_LOADED: u32 = u32::MAX;

/// A text in the five languages. In braces the names `name` fills in.
struct Text {
    id: u32,
    keyboard: [&'static str; 5],
    /// Controllers, where more than a name differs.
    pad: Option<[&'static str; 5]>,
}

/// What the player holds: None is the keyboard and mouse.
type Held = Option<Device>;

/// A key or button as a word in the sentence, as long as it is where version
/// 1.3.6 had it.
fn name(what: &str, held: Held, lang: usize) -> Option<&'static str> {
    Some(match (what, held) {
        ("act", None) => ["E", "la touche E", "il tasto E", "E", "la tecla E"][lang],
        ("reload", None) => ["R", "la touche R", "il tasto R", "R", "la tecla R"][lang],
        ("knife", None) => ["F", "la touche F", "il tasto F", "F", "la tecla F"][lang],
        ("aim", None) => [
            "the right mouse button",
            "le bouton droit de la souris",
            "il tasto destro del mouse",
            "die rechte Maustaste",
            "el botón derecho del ratón",
        ][lang],
        ("fire", None) => [
            "the left mouse button",
            "le bouton gauche de la souris",
            "il tasto sinistro del mouse",
            "die linke Maustaste",
            "el botón izquierdo del ratón",
        ][lang],
        ("act", Some(Device::Ps5)) => ["Cross", "Croix", "il tasto croce", "die Kreuz-Taste", "el botón cruz"][lang],
        ("reload", Some(Device::Ps5)) => ["Square", "Carré", "il tasto quadrato", "die Quadrat-Taste", "el botón cuadrado"][lang],
        ("act", Some(_)) => "A",
        ("reload", Some(Device::Switch)) => "Y",
        ("reload", Some(_)) => "X",
        ("aim", Some(d)) => d.pill("LT"),
        ("fire", Some(d)) => d.pill("RT"),
        ("knife", Some(d)) => d.pill("LB"),
        _ => return None,
    })
}

/// A button the player chose, as a word in the sentence: in brackets, without
/// an article, so it is right in every language and after every word.
fn chosen(b: Option<Bind>, held: Held, lang: usize) -> String {
    const WAYS: [[&str; 4]; 5] =
        [["up", "down", "left", "right"], ["haut", "bas", "gauche", "droite"], ["su", "giù", "sinistra", "destra"], ["oben", "unten", "links", "rechts"], ["arriba", "abajo", "izquierda", "derecha"]];
    let ps5 = held == Some(Device::Ps5);
    let word = match b {
        None => ["none", "aucune", "nessuno", "keine", "ninguno"][lang].into(),
        Some(Bind::Key(k)) => key_word(k),
        Some(Bind::Mouse(m)) => match m {
            Mouse::Left => ["Left mouse", "Clic gauche", "Mouse sinistro", "Maus links", "Ratón izquierdo"][lang].into(),
            Mouse::Right => ["Right mouse", "Clic droit", "Mouse destro", "Maus rechts", "Ratón derecho"][lang].into(),
            Mouse::Middle => ["Middle mouse", "Clic molette", "Mouse centrale", "Maus Mitte", "Ratón central"][lang].into(),
            Mouse::Side1 => "Mouse 4".into(),
            Mouse::Side2 => "Mouse 5".into(),
        },
        Some(Bind::WheelUp) => ["Wheel up", "Molette haut", "Rotellina su", "Mausrad hoch", "Rueda arriba"][lang].into(),
        Some(Bind::WheelDown) => ["Wheel down", "Molette bas", "Rotellina giù", "Mausrad runter", "Rueda abajo"][lang].into(),
        Some(b) => match glyphs::of(b) {
            Glyph::Face("A") if ps5 => ["Cross", "Croix", "Croce", "Kreuz", "Cruz"][lang].into(),
            Glyph::Face("B") if ps5 => ["Circle", "Rond", "Cerchio", "Kreis", "Círculo"][lang].into(),
            Glyph::Face("X") if ps5 => ["Square", "Carré", "Quadrato", "Quadrat", "Cuadrado"][lang].into(),
            Glyph::Face("Y") if ps5 => ["Triangle", "Triangle", "Triangolo", "Dreieck", "Triángulo"][lang].into(),
            Glyph::Face(n) | Glyph::Pill(n) => n.into(),
            Glyph::View => match held {
                Some(Device::Ps5) => "Create".into(),
                Some(Device::Switch) => "-".into(),
                _ => "View".into(),
            },
            Glyph::Menu => "Menu".into(),
            Glyph::Arm(d) => format!("{} {}", ["D-pad", "Croix", "Croce", "Steuerkreuz", "Cruceta"][lang], WAYS[lang][d as usize]),
            Glyph::Tilt(side, d) => format!("{} {}", stick(if side == "L" { Stick::Left } else { Stick::Right }, lang), WAYS[lang][d as usize]),
            Glyph::Touchpad => "Touchpad".into(),
            Glyph::Key(n) => n,
            _ => "?".into(),
        },
    };
    format!("[{word}]")
}

/// A button's name as words, for the controls picture.
pub fn button_words(b: Bind) -> String {
    chosen(Some(b), Some(device()), crate::labels::lang()).trim_matches(['[', ']']).into()
}

fn stick(s: Stick, lang: usize) -> &'static str {
    match s {
        Stick::Left => ["Left stick", "Stick gauche", "Levetta sinistra", "Linker Stick", "Stick izquierdo"][lang],
        Stick::Right => ["Right stick", "Stick droit", "Levetta destra", "Rechter Stick", "Stick derecho"][lang],
    }
}

/// A key's name in the letters the game's font has; else what a US keyboard
/// has there.
fn key_word(k: Scancode) -> String {
    let name = glyphs::key_name(k);
    let name = if name.chars().all(|c| in_font(c) || c == '=') { name } else { glyphs::us_name(k) };
    name.replace('=', "Equals").replace('&', "And").replace('|', "Or")
}

/// The game's font has it, and it isn't the brackets' own.
fn in_font(c: char) -> bool {
    c.is_ascii_graphic() && !"=&|[]{}".contains(c) || " àâäáçèéêëíîïñóôöùúûüßì¡òÜÖÄ".contains(c)
}

/// The sentence for a mode or buttons that aren't the ones of version 1.3.6,
/// in the five languages; in its braces what `chosen` names.
struct Other {
    id: u32,
    held: fn(Held, &Table) -> bool,
    text: [&'static str; 5],
}

/// The action's button in use isn't the one it always had.
fn moved(t: &Table, a: Action) -> bool {
    t.prompt(a) != Table::new(t.set()).prompt(a)
}

fn key_moved(held: Held, t: &Table, all: &[Action]) -> bool {
    held.is_none() && all.iter().any(|&a| moved(t, a))
}

static OTHERS: [Other; 7] = [
    Other {
        id: 0x67903a3c, // tutorialMove1
        held: |h, t| key_moved(h, t, &[Action::MoveForward, Action::MoveBack]),
        text: [
            "To move Leon forwards or backwards, press {forward} or {back}.",
            "Pour faire avancer ou reculer Leon, appuyez sur {forward} ou {back}.",
            "Per muovere Leon in avanti o all'indietro, premi {forward} o {back}.",
            "Um Leon vorwärts oder rückwärts zu bewegen, drücke {forward} oder {back}.",
            "Para mover a Leon hacia delante o hacia atrás, pulsa {forward} o {back}.",
        ],
    },
    Other {
        id: 0x67903a3c,
        held: |h, t| h.is_some() && t.stick() == Stick::Right,
        text: [
            "To move Leon forwards or backwards, push {stick} up or down.",
            "Pour faire avancer ou reculer Leon, poussez {stick} vers le haut ou le bas.",
            "Per muovere Leon in avanti o all'indietro, sposta {stick} in alto o in basso.",
            "Um Leon vorwärts oder rückwärts zu bewegen, bewege {stick} nach oben oder unten.",
            "Para mover a Leon hacia delante o hacia atrás, mueve {stick} hacia arriba o hacia abajo.",
        ],
    },
    Other {
        id: 0x67903a3d, // tutorialMove2
        held: |h, t| key_moved(h, t, &[Action::MoveLeft, Action::MoveRight]),
        text: [
            "To make Leon turn on the spot, press {left} or {right}.",
            "Pour faire pivoter Leon, appuyez sur {left} ou {right}.",
            "Per far girare Leon sul posto, premi {left} o {right}.",
            "Um Leon auf der Stelle zu drehen, drücke {left} oder {right}.",
            "Para que Leon gire sobre sí mismo, pulsa {left} o {right}.",
        ],
    },
    Other {
        id: 0x67903a3d,
        held: |h, t| h.is_some() && t.stick() == Stick::Right,
        text: [
            "To make Leon turn on the spot, push {stick} left or right.",
            "Pour faire pivoter Leon, poussez {stick} vers la gauche ou la droite.",
            "Per far girare Leon sul posto, sposta {stick} a sinistra o a destra.",
            "Um Leon auf der Stelle zu drehen, bewege {stick} nach links oder rechts.",
            "Para que Leon gire sobre sí mismo, mueve {stick} a izquierda o a derecha.",
        ],
    },
    Other {
        id: 0x648ef87a, // tutorialEnterAim
        held: |_, t| t.aim_mode() == AimMode::Toggle,
        text: [
            "To enter aiming mode, press {aim}.",
            "Pour passer en mode de visée, appuyez sur {aim}.",
            "Per entrare in modalità di puntamento, premi {aim}.",
            "Um in den Zielmodus zu wechseln, drücke {aim}.",
            "Para apuntar, pulsa {aim}.",
        ],
    },
    Other {
        id: 0x39bbaafc, // tutorialAim
        held: |h, t| h.is_some() && t.stick() == Stick::Right,
        text: ["To aim, use {stick}.", "Pour viser, utilisez {stick}.", "Per mirare, usa {stick}.", "Um zu zielen, benutze {stick}.", "Para mover la mira, usa {stick}."],
    },
    Other {
        id: 0x8c2df0e5, // mission1_Tap_Hint, line 2
        held: |h, t| moved(t, Action::TurnAround) || key_moved(h, t, &[Action::StepHold, Action::MoveBack]),
        text: [
            "If you want to make a quick turn, press {turn} when you don't have a weapon readied.",
            "Pour exécuter un demi-tour rapide, appuyez sur {turn} quand vous n'êtes pas en mode de visée.",
            "Se vuoi voltarti velocemente, premi {turn} ad arma non puntata.",
            "Wenn du dich schnell umdrehen willst, drücke {turn}. (Wenn du keine Waffe bereithältst.)",
            "Si quieres dar un giro rápido, pulsa {turn} cuando no estés apuntando.",
        ],
    },
];

/// What turns Leon around: its own button, or Shift and the back key.
fn turn(t: &Table, held: Held, lang: usize) -> String {
    let own = t.prompt(Action::TurnAround);
    let (hold, back) = (t.prompt(Action::StepHold), t.prompt(Action::MoveBack));
    if own.is_some() || held.is_some() || hold.is_none() || back.is_none() {
        return chosen(own, held, lang);
    }
    let shift = if moved(t, Action::StepHold) { chosen(hold, held, lang) } else { "[Shift]".into() };
    format!("{shift} + {}", chosen(back, held, lang))
}

/// What stands for a name in braces: today's words for a button that is where
/// it always was.
fn slot(what: &str, held: Held, lang: usize, t: &Table) -> Option<String> {
    let a = match what {
        "act" => Action::Interact,
        "reload" => Action::Reload,
        "knife" => Action::Knife,
        "aim" => Action::Aim,
        "fire" => Action::Fire,
        "forward" => Action::MoveForward,
        "back" => Action::MoveBack,
        "left" => Action::MoveLeft,
        "right" => Action::MoveRight,
        "turn" => return Some(turn(t, held, lang)),
        "stick" => return Some(format!("[{}]", stick(t.stick(), lang))),
        _ => return None,
    };
    match name(what, held, lang) {
        Some(n) if !moved(t, a) => Some(n.into()),
        _ => Some(chosen(t.prompt(a), held, lang)),
    }
}

impl Text {
    /// The sentence to show. None: a name nobody knows (the test sees it).
    fn say(&self, held: Held, lang: usize, t: &Table) -> Option<String> {
        let other = OTHERS.iter().find(|o| o.id == self.id && (o.held)(held, t)).map(|o| &o.text);
        let list = if let Some(o) = other { o } else if held.is_some() { self.pad.as_ref().unwrap_or(&self.keyboard) } else { &self.keyboard };
        let mut out = String::new();
        let mut rest = list[lang];
        while let Some((before, after)) = rest.split_once('{') {
            let (what, after) = after.split_once('}')?;
            out += before;
            out += &slot(what, held, lang, t)?;
            rest = after;
        }
        Some(out + rest)
    }
}

/// What was put in last.
#[derive(Default)]
struct State {
    /// The texts made so far and their addresses.
    made: HashMap<String, u32>,
    /// Those to show now, in the order of ALL, and what they were made for:
    /// language, device, the bindings and the keyboard's letters.
    now: Vec<Option<u32>>,
    made_for: Option<Made>,
    /// Ids already reported as missing.
    missing: Vec<u32>,
    last: Option<(usize, Held)>,
}

type Made = (usize, Held, u32, String);

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The number of the text with this id, as the game finds it (0x4cb74).
fn number(h: &Host, id: u32) -> Option<u32> {
    let ids = h.rd32(TABLE + 8);
    let (mut lo, mut hi) = (0, h.rd32(TABLE));
    while lo < hi {
        let mid = (lo + hi) / 2;
        match h.rd32(ids + 4 * mid) {
            v if v == id => return Some(h.rd16(h.rd32(TABLE + 0xc) + 2 * mid) as u32),
            v if v < id => lo = mid + 1,
            _ => hi = mid,
        }
    }
    None
}

/// The language of the texts loaded now (its place in LANGUAGES).
pub fn language(h: &Host) -> Option<usize> {
    let t = h.rd32(TEXTS);
    if t == 0 {
        return None;
    }
    let file = h.cstr(t + 4);
    LANGUAGES.iter().position(|l| file.eq_ignore_ascii_case(l))
}

/// The texts loaded now: their language (None: not one of LANGUAGES), where
/// they start and something that differs between two loads. None: no texts,
/// or they are being loaded (`probe`: a text the port never changes).
pub fn loaded(h: &Host, probe: u32) -> Option<(Option<usize>, u32, u32)> {
    let (base, list) = (h.rd32(TABLE + 0x14), h.rd32(TABLE + 0x18));
    if base == 0 || list == 0 || h.rd32(TABLE + 8) == 0 || h.rd32(TABLE + 0xc) == 0 || h.rd32(TEXTS) == 0 {
        return None;
    }
    let at = h.rd32(list + 4 * number(h, probe)?);
    (at != NOT_LOADED).then(|| (language(h), base, at))
}

/// The game's text with this id.
pub fn text(h: &Host, id: u32) -> Option<String> {
    let at = h.rd32(h.rd32(TABLE + 0x18) + 4 * number(h, id)?);
    (at != NOT_LOADED).then(|| h.cstr(h.rd32(TABLE + 0x14).wrapping_add(at)))
}

/// The game's memory with `text` in it.
fn make(h: &mut Host, text: &str) -> u32 {
    let p = crate::os::alloc_zeroed(h, text.len() as u32 + 1);
    for (i, b) in text.bytes().enumerate() {
        h.wr8(p + i as u32, b);
    }
    p
}

/// The hints (*TUTORIAL): +0x10 the list of those switched on, +0x14 how
/// many. A hint: +4 its name, +0x10 what ends it, +0x14 on, +0x15 shown. What
/// ends it: +8 set when it has happened.
const TUTORIAL: u32 = 0x238d74;
/// The name of "tutorialAim".
const AIM_HINT: u32 = 0xaea3a3d0;
/// The aim has turned this far (4096 a turn: about 5 degrees) since its hint
/// came up: a mouse that only shook has not aimed.
const AIMED: u32 = 60;
static TURNED: AtomicU32 = AtomicU32::new(0);

/// The mouse or the trackpad turned the aim by `units`.
pub fn aimed(h: &Host, units: u32) {
    let t = h.rd32(TUTORIAL);
    if t == 0 {
        return;
    }
    let (list, n) = (h.rd32(t + 0x10), h.rd32(t + 0x14));
    let hint = (0..n.min(64)).map(|i| h.rd32(list + 4 * i)).find(|&o| o != 0 && h.rd32(o + 4) == AIM_HINT);
    let Some(o) = hint.filter(|&o| h.rd8(o + 0x14) != 0 && h.rd8(o + 0x15) != 0) else {
        TURNED.store(0, Relaxed);
        return;
    };
    let end = h.rd32(o + 0x10);
    if TURNED.fetch_add(units, Relaxed) + units >= AIMED && end != 0 {
        TURNED.store(0, Relaxed);
        h.wr8(end + 8, 1);
    }
}

/// Gives event `ev` to receiver r1 (r2 goes to ev +0xc): its virtual +0x20.
const SEND: u32 = 0xe71ec;

/// E / A did the action of event `ev` (player.rs): the hints are told, as by
/// a touch on the icon. The one on screen ends, the door's 3 s later.
pub fn acted(h: &Host, c: &mut Cpu, ev: u32) {
    let t = h.rd32(TUTORIAL);
    if t != 0 {
        crate::guest_call(c, SEND, &[ev, t, 0]);
    }
}

/// Which controls the hint on screen lights up, as bits: (*TUTORIAL). Its one
/// caller, the hints' panel (0xcbdc8), hands them to the HUD on every step.
const HIGHLIGHTS: u32 = 0xfa12c;

pub fn hooks() -> [u32; 1] {
    [HIGHLIGHTS]
}

/// The answer to give instead of the game's function at `addr`: no control.
pub fn highlights(addr: u32) -> Option<u32> {
    (addr == HIGHLIGHTS).then_some(0)
}

/// Game thread, once a step (UPDATE is sound.rs's hook).
pub fn on_enter(h: &mut Host, addr: u32) {
    if addr != UPDATE {
        return;
    }
    crate::labels::update(h);
    let (base, list) = (h.rd32(TABLE + 0x14), h.rd32(TABLE + 0x18));
    if base == 0 || list == 0 || h.rd32(TABLE + 8) == 0 || h.rd32(TABLE + 0xc) == 0 {
        return;
    }
    let Some(lang) = language(h) else { return };
    let pads = h.gfx.as_ref().map_or(0, |g| g.window.pad_count());
    let held = (crate::notice::scheme(pads) == Scheme::Controller).then(device);
    let mut st = STATE.lock().unwrap();
    let st = st.get_or_insert_with(State::default);
    let b = bindings::now();
    let table = b.of(if held.is_some() { Set::Controller } else { Set::Keyboard });
    // (While the player is choosing buttons the old ones stay: every text made
    // stays in the game's memory.)
    let choosing = st.made_for.as_ref().is_some_and(|m| m.0 == lang && m.1 == held) && crate::settings_ui::choosing();
    // (What can change in it: the keys' letters, the buttons a controller has.)
    let names = ACTIONS.map(|a| table.prompt(a).map_or(String::new(), |b| chosen(Some(b), held, 0))).concat();
    let want = (lang, held, bindings::version(), names);
    if !choosing && st.made_for.as_ref() != Some(&want) {
        st.now = ALL
            .iter()
            .map(|t| {
                let s = t.say(held, lang, table)?;
                Some(*st.made.entry(s).or_insert_with_key(|s| make(h, s)))
            })
            .collect();
        st.made_for = Some(want);
    }
    let mut put = 0;
    for (k, t) in ALL.iter().enumerate() {
        let Some(n) = number(h, t.id) else {
            if !st.missing.contains(&t.id) {
                st.missing.push(t.id);
                println!("tutorial: no text {:#x} in the game", t.id);
            }
            continue;
        };
        let at = list + 4 * n;
        let old = h.rd32(at);
        if old == NOT_LOADED {
            continue;
        }
        let Some(p) = st.now.get(k).copied().flatten() else { continue };
        let new = p.wrapping_sub(base);
        if old != new {
            h.wr32(at, new);
            put += 1;
        }
    }
    if put > 0 {
        if st.last != Some((lang, held)) {
            println!("tutorial: {put} texts, {}, {held:?}", LANGUAGES[lang]);
        }
        st.last = Some((lang, held));
    }
}

/// In the order of LANGUAGES. "W" and "A" are named by what is printed on
/// them, but input.rs reads keys by their place, and on a French keyboard Z
/// and Q are there: French names the arrow keys.
static ALL: [Text; 16] = [
    Text {
        id: 0x67903a3c, // tutorialMove1
        keyboard: [
            "To move Leon forwards or backwards, press W or S.",
            "Pour faire avancer ou reculer Leon, appuyez sur les flèches haut ou bas.",
            "Per muovere Leon in avanti o all'indietro, premi W o S.",
            "Um Leon vorwärts oder rückwärts zu bewegen, drücke W oder S.",
            "Para mover a Leon hacia delante o hacia atrás, pulsa W o S.",
        ],
        pad: Some([
            "To move Leon forwards or backwards, push the left stick up or down.",
            "Pour faire avancer ou reculer Leon, poussez le stick gauche vers le haut ou le bas.",
            "Per muovere Leon in avanti o all'indietro, sposta la levetta sinistra in alto o in basso.",
            "Um Leon vorwärts oder rückwärts zu bewegen, bewege den linken Stick nach oben oder unten.",
            "Para mover a Leon hacia delante o hacia atrás, mueve el stick izquierdo hacia arriba o hacia abajo.",
        ]),
    },
    Text {
        id: 0x67903a3d, // tutorialMove2
        keyboard: [
            "To make Leon turn on the spot, press A or D.",
            "Pour faire pivoter Leon, appuyez sur les flèches gauche ou droite.",
            "Per far girare Leon sul posto, premi A o D.",
            "Um Leon auf der Stelle zu drehen, drücke A oder D.",
            "Para que Leon gire sobre sí mismo, pulsa A o D.",
        ],
        pad: Some([
            "To make Leon turn on the spot, push the left stick left or right.",
            "Pour faire pivoter Leon, poussez le stick gauche vers la gauche ou la droite.",
            "Per far girare Leon sul posto, sposta la levetta sinistra a sinistra o a destra.",
            "Um Leon auf der Stelle zu drehen, bewege den linken Stick nach links oder rechts.",
            "Para que Leon gire sobre sí mismo, mueve el stick izquierdo a izquierda o a derecha.",
        ]),
    },
    Text {
        id: 0x09d6e079, // tutorialDoor
        keyboard: [
            "To open a door, press {act}. To kick the door open, press {act} again whilst the door is swinging open.",
            "Pour ouvrir une porte, appuyez sur {act}. Pour l'ouvrir d'un coup de pied, appuyez de nouveau sur {act} pendant qu'elle s'ouvre.",
            "Per aprire una porta, premi {act}. Per aprirla con un calcio, premi di nuovo {act} mentre si sta aprendo.",
            "Um eine Tür zu öffnen, drücke {act}. Um sie aufzutreten, drücke {act} erneut, während sie aufschwingt.",
            "Para abrir una puerta, pulsa {act}. Para abrirla de una patada, pulsa {act} otra vez mientras se abre.",
        ],
        pad: None,
    },
    Text {
        id: 0x4f851ab1, // tutorialLadder
        keyboard: [
            "When facing a ladder, press {act} to climb it.",
            "En face d'une échelle, appuyez sur {act} pour grimper.",
            "Di fronte a una scala, premi {act} per salirla.",
            "Um eine Leiter hinaufzuklettern, stell dich davor und drücke {act}.",
            "Cuando estés enfrente de una escalera, pulsa {act} para subir por ella.",
        ],
        pad: None,
    },
    Text {
        id: 0x93c3957a, // tutorialEdge
        keyboard: [
            "To drop down from a raised edge, press {act}.",
            "Pour sauter d'un rebord, appuyez sur {act}.",
            "Per saltare giù da un piano elevato, premi {act}.",
            "Um dich von einer erhöhten Kante fallen zu lassen, drücke {act}.",
            "Para dejarte caer desde un borde elevado, pulsa {act}.",
        ],
        pad: None,
    },
    Text {
        id: 0x575714b1, // tutorialPickup
        keyboard: [
            "To pick up an item, press {act} whilst Leon is stood directly on top of the item.",
            "Pour ramasser un objet, appuyez sur {act} lorsque Leon se tient directement dessus.",
            "Per prendere un oggetto, premi {act} quando Leon gli è sopra.",
            "Um einen Gegenstand aufzunehmen, drücke {act}, wenn Leon direkt darauf steht.",
            "Para recoger un objeto, pulsa {act} mientras Leon está justo encima.",
        ],
        pad: None,
    },
    Text {
        id: 0x90c6b691, // tutorialTalk
        keyboard: [
            "To talk to the Merchant and other characters, press {act} whilst facing them.",
            "Pour parler au Marchand et aux autres personnages, appuyez sur {act} en leur faisant face.",
            "Per parlare al mercante e agli altri personaggi, premi {act} quando gli sei di fronte.",
            "Um mit dem Händler oder anderen Charakteren zu sprechen, sieh sie an und drücke {act}.",
            "Para hablar con el Mercader y otros personajes, pulsa {act} estando enfrente de ellos.",
        ],
        pad: None,
    },
    Text {
        id: 0xd4330a02, // tutorialJumpThrough
        keyboard: [
            "To jump through a window, press {act}.",
            "Pour sauter à travers une fenêtre, appuyez sur {act}.",
            "Per saltare attraverso una finestra, premi {act}.",
            "Um durch ein Fenster zu springen, drücke {act}.",
            "Para saltar a través de una ventana, pulsa {act}.",
        ],
        pad: None,
    },
    Text {
        id: 0x1b39c96d, // tutorialClimbThrough
        keyboard: [
            "To climb through a broken window, press {act}.",
            "Pour passer à travers une fenêtre cassée, appuyez sur {act}.",
            "Per passare attraverso una finestra rotta, premi {act}.",
            "Um durch ein zerbrochenes Fenster zu klettern, drücke {act}.",
            "Para entrar por una ventana rota, pulsa {act}.",
        ],
        pad: None,
    },
    Text {
        id: 0x648ef87a, // tutorialEnterAim
        keyboard: [
            "To enter aiming mode, hold {aim}.",
            "Pour passer en mode de visée, maintenez {aim} enfoncé.",
            "Per entrare in modalità di puntamento, tieni premuto {aim}.",
            "Um in den Zielmodus zu wechseln, halte {aim} gedrückt.",
            "Para apuntar, mantén pulsado {aim}.",
        ],
        pad: None,
    },
    Text {
        id: 0x39bbaafc, // tutorialAim
        keyboard: [
            "To aim, move the mouse.",
            "Pour viser, déplacez la souris.",
            "Per mirare, muovi il mouse.",
            "Um zu zielen, bewege die Maus.",
            "Para mover la mira, mueve el ratón.",
        ],
        pad: Some([
            "To aim, use the left stick.",
            "Pour viser, utilisez le stick gauche.",
            "Per mirare, usa la levetta sinistra.",
            "Um zu zielen, benutze den linken Stick.",
            "Para mover la mira, usa el stick izquierdo.",
        ]),
    },
    Text {
        id: 0x1a91590b, // tutorialFire
        keyboard: [
            "To fire a weapon, press {fire} while in aiming mode.",
            "Pour tirer avec une arme, appuyez sur {fire} en mode de visée.",
            "Per sparare, premi {fire} mentre sei in modalità di puntamento.",
            "Um eine Waffe abzufeuern, drücke im Zielmodus {fire}.",
            "Para disparar un arma, pulsa {fire} mientras estés apuntando.",
        ],
        pad: None,
    },
    Text {
        id: 0x219c5bac, // tutorialExitKnife
        keyboard: [
            "To exit knife aiming mode, press {knife}.",
            "Pour sortir du mode de visée du couteau, appuyez sur {knife}.",
            "Per uscire dalla modalità di puntamento con il coltello, premi {knife}.",
            "Um den Messerzielmodus zu verlassen, drücke {knife}.",
            "Para dejar de apuntar con el cuchillo, pulsa {knife}.",
        ],
        pad: None,
    },
    Text {
        id: 0xe0338f3c, // tutorialReload
        keyboard: [
            "To reload a weapon quickly, press {reload}.",
            "Pour recharger rapidement votre arme, appuyez sur {reload}.",
            "Per ricaricare rapidamente un'arma, premi {reload}.",
            "Um die Waffe schnell nachzuladen, drücke {reload}.",
            "Para recargar tu arma rápidamente, pulsa {reload}.",
        ],
        pad: None,
    },
    Text {
        id: 0x8c2df0e5, // mission1_Tap_Hint, line 2
        keyboard: [
            "If you want to make a quick turn, press Shift + S when you don't have a weapon readied.",
            "Pour exécuter un demi-tour rapide, appuyez sur Shift + S quand vous n'êtes pas en mode de visée.",
            "Se vuoi voltarti velocemente, premi Shift + S ad arma non puntata.",
            "Wenn du dich schnell umdrehen willst, drücke Shift + S. (Wenn du keine Waffe bereithältst.)",
            "Si quieres dar un giro rápido, pulsa Shift + S cuando no estés apuntando.",
        ],
        pad: Some([
            "If you want to make a quick turn, press down on the D-pad when you don't have a weapon readied.",
            "Pour exécuter un demi-tour rapide, appuyez sur le bas de la croix directionnelle quand vous n'êtes pas en mode de visée.",
            "Se vuoi voltarti velocemente, premi giù sulla croce direzionale ad arma non puntata.",
            "Wenn du dich schnell umdrehen willst, drücke auf dem Steuerkreuz nach unten. (Wenn du keine Waffe bereithältst.)",
            "Si quieres dar un giro rápido, pulsa abajo en la cruceta cuando no estés apuntando.",
        ]),
    },
    Text {
        // Two lines where one would reach the direction drawn on the circle.
        id: 0x38f637d7, // staff area cutscene3
        keyboard: [
            "Press the key shown on each circle!",
            "Appuyez sur la touche affichée !",
            "Premi il tasto indicato!",
            "Drücke die angezeigte Taste!",
            "¡Pulsa la tecla indicada!",
        ],
        pad: Some([
            "Press the direction\non each circle!",
            "Appuyez sur la direction affichée !",
            "Premi la direzione\nindicata!",
            "Drücke die angezeigte Richtung!",
            "¡Pulsa la dirección\nindicada!",
        ]),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: [Held; 5] = [None, Some(Device::Xbox), Some(Device::Ps5), Some(Device::Switch), Some(Device::Deck)];

    /// Every text can be said on every device, in every language, with no
    /// name left open; the letters are ones the game's font has.
    #[test]
    fn every_text_is_whole() {
        for t in &ALL {
            for held in HELD {
                for lang in 0..5 {
                    let s = t.say(held, lang, &Table::new(set(held))).unwrap_or_else(|| panic!("{:#x} {held:?} {lang}", t.id));
                    assert!(!s.contains(['{', '}']) && s.ends_with(['.', '!', ')']), "{s}");
                    assert!(s.chars().all(|c| c.is_ascii_graphic() || " àâäáçèéêëíîïñóôöùúûüßì¡òÜÖÄ\n".contains(c)), "{s}");
                    assert!(s.len() < 200, "{s}");
                }
            }
        }
    }

    fn set(held: Held) -> Set {
        if held.is_some() { Set::Controller } else { Set::Keyboard }
    }

    fn line(id: u32, held: Held, lang: usize, t: &Table) -> String {
        ALL.iter().find(|t| t.id == id).unwrap().say(held, lang, t).unwrap()
    }

    /// Any button in any sentence: whole, short enough and in the game's font.
    #[test]
    fn every_text_with_every_button() {
        use crate::window::Button::*;
        let mut pad: Vec<Bind> = [A, B, X, Y, Back, LeftStick, RightStick, LeftShoulder, RightShoulder, DPadUp, DPadDown, DPadLeft, DPadRight, Paddle1, Paddle2, Paddle3, Paddle4, Touchpad].map(Bind::Button).into();
        pad.extend([Bind::LeftTrigger, Bind::RightTrigger]);
        pad.extend([crate::bindings::Dir::Up, crate::bindings::Dir::Down, crate::bindings::Dir::Left, crate::bindings::Dir::Right].map(Bind::OtherStick));
        let mut keys: Vec<Bind> = (0..512).filter_map(Scancode::from_i32).map(Bind::Key).collect();
        keys.extend([Mouse::Left, Mouse::Right, Mouse::Middle, Mouse::Side1, Mouse::Side2].map(Bind::Mouse));
        keys.extend([Bind::WheelUp, Bind::WheelDown]);
        for held in HELD {
            for mode in [AimMode::Hold, AimMode::Toggle] {
                for &b in if held.is_some() { &pad } else { &keys } {
                    let mut table = Table::new(set(held));
                    table.choose_aim_mode(mode);
                    for a in ACTIONS {
                        let _ = table.put(a, 0, b);
                        let _ = table.clear(a, 1);
                        for lang in 0..5 {
                            for t in &ALL {
                                let s = t.say(held, lang, &table).unwrap();
                                assert!(!s.contains(['{', '}', '=', '&', '|', '?']) && !s.contains("[]") && s.len() < 200, "{s}");
                                assert!(s.chars().all(|c| in_font(c) || "[]\n".contains(c)), "{s}");
                            }
                        }
                        table.reset();
                        table.choose_aim_mode(mode);
                    }
                }
            }
        }
    }

    #[test]
    fn changed_buttons_in_brackets() {
        let door = 0x09d6e079;
        let mut t = Table::new(Set::Keyboard);
        t.put(Action::Interact, 0, Bind::Key(Scancode::Kp4)).unwrap();
        assert_eq!(line(door, None, 0, &t), "To open a door, press [Num 4]. To kick the door open, press [Num 4] again whilst the door is swinging open.");
        t.clear(Action::Interact, 0);
        assert!(line(door, None, 1, &t).starts_with("Pour ouvrir une porte, appuyez sur [aucune]."));
        // The reload hint is as ever.
        assert_eq!(line(0xe0338f3c, None, 0, &t), "To reload a weapon quickly, press R.");
        t.put(Action::MoveBack, 0, Bind::Key(Scancode::G)).unwrap();
        assert_eq!(line(0x67903a3c, None, 0, &t), "To move Leon forwards or backwards, press W or [G].".replace("W", "[W]"));
        assert!(line(0x8c2df0e5, None, 0, &t).contains("press [Shift] + [G] when"));
        t.put(Action::TurnAround, 0, Bind::Mouse(Mouse::Side1)).unwrap();
        assert!(line(0x8c2df0e5, None, 0, &t).contains("press [Mouse 4] when"));
        t.choose_aim_mode(AimMode::Toggle);
        assert_eq!(line(0x648ef87a, None, 3, &t), "Um in den Zielmodus zu wechseln, drücke die rechte Maustaste.");
        let mut t = Table::new(Set::Controller);
        t.choose_stick(Stick::Right);
        assert_eq!(line(0x39bbaafc, Some(Device::Xbox), 1, &t), "Pour viser, utilisez [Stick droit].");
        t.put(Action::TurnAround, 0, Bind::OtherStick(crate::bindings::Dir::Down)).unwrap();
        assert!(line(0x8c2df0e5, Some(Device::Xbox), 0, &t).ends_with("down] when you don't have a weapon readied."));
        t.put(Action::Reload, 0, Bind::Button(crate::window::Button::B)).unwrap();
        assert_eq!(line(0xe0338f3c, Some(Device::Ps5), 0, &t), "To reload a weapon quickly, press [Circle].");
    }

    /// The hints light no control, and nothing else is answered for the game.
    #[test]
    fn hints_light_nothing() {
        assert_eq!(hooks().map(highlights), [Some(0)]);
        // The hint's text, just after it, and the HUD's own switch, which the take screen uses too.
        assert_eq!([0xfa138, 0xdc60c, 0xc1104, UPDATE].map(highlights), [None; 4]);
    }

    #[test]
    fn no_id_twice() {
        for (i, t) in ALL.iter().enumerate() {
            assert!(ALL[..i].iter().all(|o| o.id != t.id));
        }
    }

    /// The names are the buttons input.rs reads.
    #[test]
    fn names_are_the_buttons() {
        let n = |what, d| name(what, Some(d), 0).unwrap();
        let of = |d| [n("act", d), n("aim", d), n("fire", d), n("knife", d), n("reload", d)];
        assert_eq!(of(Device::Xbox), ["A", "LT", "RT", "LB", "X"]);
        assert_eq!(of(Device::Ps5), ["Cross", "L2", "R2", "L1", "Square"]);
        assert_eq!(of(Device::Switch), ["A", "ZL", "ZR", "L", "Y"]);
        assert_eq!(of(Device::Deck), ["A", "L2", "R2", "L1", "X"]);
        assert_eq!(name("jump", None, 0), None);
    }
}
