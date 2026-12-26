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
//! (it may keep the pointer): one block a text, language and device, made
//! when first needed.

use crate::actions::{device, Device, Scheme};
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

/// A key or button as a word in the sentence. The buttons are those of
/// input.rs: `interact_press`, `reload_button`, the triggers and the left
/// bumper of `gameplay`.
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

impl Text {
    /// The sentence to show. None: a name nobody knows (the test sees it).
    fn say(&self, held: Held, lang: usize) -> Option<String> {
        let list = if held.is_some() { self.pad.as_ref().unwrap_or(&self.keyboard) } else { &self.keyboard };
        let mut out = String::new();
        let mut rest = list[lang];
        while let Some((before, after)) = rest.split_once('{') {
            let (what, after) = after.split_once('}')?;
            out += before;
            out += name(what, held, lang)?;
            rest = after;
        }
        Some(out + rest)
    }
}

/// What was put in last.
#[derive(Default)]
struct State {
    /// The texts made so far: (text, language, held) to its address.
    made: HashMap<(usize, usize, Option<u8>), u32>,
    /// Ids already reported as missing.
    missing: Vec<u32>,
    last: Option<(usize, Held)>,
}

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
    let kind = held.map(|d| d as u8);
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
        let p = match st.made.get(&(k, lang, kind)) {
            Some(&p) => p,
            None => {
                let Some(s) = t.say(held, lang) else { continue };
                let p = make(h, &s);
                st.made.insert((k, lang, kind), p);
                p
            }
        };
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
                    let s = t.say(held, lang).unwrap_or_else(|| panic!("{:#x} {held:?} {lang}", t.id));
                    assert!(!s.contains(['{', '}']) && s.ends_with(['.', '!', ')']), "{s}");
                    assert!(s.chars().all(|c| c.is_ascii_graphic() || " àâäáçèéêëíîïñóôöùúûüßì¡òÜÖÄ\n".contains(c)), "{s}");
                    assert!(s.len() < 200, "{s}");
                }
            }
        }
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
