//! The port's own labels in the game's language (spec
//! `docs/design/translated-labels-2026-12-26.md`; words and sizes approved by
//! the user, 2026-12-26): what is written on the action rails, plates, notices
//! and the port's own pages. Only what is shown: rows and buttons are found by
//! their English names in the code, which never change.
//!
//! The language is the one of the texts the game has loaded (`tutorial.rs`
//! `language`), looked at on every step and as a frame is drawn, so the labels
//! change with the game's rows. While other texts are being loaded the last
//! one stays (the game says English for some frames then: `settled`); a
//! language the port has no words for gets English.
//!
//! **The game's own words.** Where the original has a word for the same thing
//! that word is shown, read from the player's copy by its id (none is written
//! here); without it, ours. The game writes them in capitals, the port with one.
//! Not used: "shake off" (nothing is shaken), the abbreviated and the literal
//! ones, and German "skip", whose first letter is missing in the game's file.
//!
//! **A word too long for its place:** the plate grows where it can, then all
//! the words of that bar or pair get smaller together (`size`), then it is a
//! shorter word. Never cut. English keeps the sizes it always had.

use crate::gfx::label_width;
use crate::{tutorial, Host};
use std::collections::HashSet;
use std::sync::Mutex;

/// A label on the game's screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    Move,
    Scroll,
    Adjust,
    Page,
    Select,
    Read,
    Back,
    Close,
    Quit,
    Skip,
    /// The radio's plate is narrow.
    SkipRadio,
    Continue,
    Type,
    NextRadio,
    Previous,
    /// A note's plate is narrow.
    PreviousNote,
    Next,
    Ok,
    Use,
    Take,
    LeaveItem,
    Items,
    Retry,
    Scores,
    Leave,
    Buy,
    Sell,
    TuneUp,
    Clear,
    FloorUp,
    Up,
    FloorDown,
    Down,
    Open,
    Climb,
    Jump,
    DropDown,
    Struggle,
    Kick,
    ClimbOver,
    Enter,
    Exit,
    Check,
    Talk,
    SchemeChanged,
    Disconnected,
    QuitTitle,
    QuitQuestion,
    Yes,
    No,
    On,
    Off,
    Set,
    Default,
}

/// A word in the order of tutorial.rs's languages (English, French, Italian,
/// German, Spanish); the game's text for it (0: none) and the languages that
/// show that one, by their first letter ("s": Spanish).
type Row = (Word, [&'static str; 5], u32, &'static str);

#[rustfmt::skip]
const WORDS: [Row; 54] = [
    (Word::Move, ["Move", "Bouger", "Muovi", "Bewegen", "Mover"], 0, ""),
    (Word::Scroll, ["Scroll", "Défiler", "Scorri", "Scrollen", "Mover"], 0, ""),
    (Word::Adjust, ["Adjust", "Régler", "Regola", "Ändern", "Ajustar"], 0, ""),
    (Word::Page, ["Page", "Page", "Pagina", "Seite", "Página"], 0, ""),
    (Word::Select, ["Select", "Choisir", "Scegli", "Wählen", "Elegir"], 0, ""),
    (Word::Read, ["Read", "Lire", "Leggi", "Lesen", "Leer"], 0, ""),
    (Word::Back, ["Back", "Retour", "Indietro", "Zurück", "Volver"], 0, ""),
    (Word::Close, ["Close", "Fermer", "Chiudi", "Schließen", "Cerrar"], 0, ""),
    (Word::Quit, ["Quit", "Quitter", "Esci", "Beenden", "Salir"], 0, ""),
    (Word::Skip, ["Skip", "Passer", "Salta", "Überspringen", "Omitir"], 0, ""),
    (Word::SkipRadio, ["Skip", "Passer", "Salta", "Überspr.", "Omitir"], 0, ""),
    (Word::Continue, ["Continue", "Continuer", "Continua", "Weiter", "Continuar"], 0xc40d531a, "figs"),
    (Word::Type, ["Type", "Saisir", "Digita", "Tippen", "Teclear"], 0, ""),
    (Word::NextRadio, ["Next", "Suivant", "Avanti", "Weiter", "Seguir"], 0, ""),
    (Word::Previous, ["Previous", "Précédent", "Precedente", "Vorherige", "Anterior"], 0, ""),
    (Word::PreviousNote, ["Previous", "Précédent", "Prec.", "Vorherige", "Anterior"], 0, ""),
    (Word::Next, ["Next", "Suivant", "Avanti", "Weiter", "Siguiente"], 0, ""),
    (Word::Ok, ["OK", "OK", "OK", "OK", "OK"], 0, ""),
    (Word::Use, ["Use", "Utiliser", "Usa", "Benutzen", "Usar"], 0x8c25c90e, "figs"),
    (Word::Take, ["Take", "Prendre", "Prendi", "Nehmen", "Recoger"], 0, ""),
    (Word::LeaveItem, ["Leave", "Laisser", "Lascia", "Hierlassen", "Dejar"], 0, ""),
    (Word::Items, ["Items", "Objets", "Oggetti", "Inventar", "Objetos"], 0x361ae191, "figs"),
    (Word::Retry, ["Retry", "Réessayer", "Riprova", "Nochmal", "Reintentar"], 0, ""),
    (Word::Scores, ["Scores", "Scores", "Punteggi", "Punkte", "Puntos"], 0, ""),
    (Word::Leave, ["Leave", "Quitter", "Esci", "Gehen", "Salir"], 0, ""),
    (Word::Buy, ["Buy", "Acheter", "Compra", "Kaufen", "Comprar"], 0x8c257891, "figs"),
    (Word::Sell, ["Sell", "Vendre", "Vendi", "Verkauf", "Vender"], 0x10dd97d1, "fis"),
    (Word::TuneUp, ["Tune up", "Améliorer", "Potenzia", "Aufrüsten", "Mejorar"], 0x3b10d69d, "figs"),
    (Word::Clear, ["Clear", "Effacer", "Cancella", "Löschen", "Borrar"], 0, ""),
    (Word::FloorUp, ["Floor", "Étage", "Piano", "Etage", "Subir"], 0, ""),
    (Word::Up, ["up", "supérieur", "su", "hoch", "piso"], 0, ""),
    (Word::FloorDown, ["Floor", "Étage", "Piano", "Etage", "Bajar"], 0, ""),
    (Word::Down, ["down", "inférieur", "giù", "runter", "piso"], 0, ""),
    (Word::Open, ["Open", "Ouvrir", "Apri", "Öffnen", "Abrir"], 0x10db9433, "figs"),
    (Word::Climb, ["Climb", "Grimper", "Sali", "Klettern", "Subir"], 0xd37915cd, "figs"),
    (Word::Jump, ["Jump", "Sauter", "Salta", "Springen", "Saltar"], 0, ""),
    (Word::DropDown, ["Drop down", "Descendre", "Scendi", "Hinabspringen", "Bajar"], 0, ""),
    (Word::Struggle, ["Struggle", "Se débattre", "Divincolati", "Losreißen", "Forcejear"], 0, ""),
    (Word::Kick, ["Kick", "Coup de pied", "Calcia", "Treten", "Patear"], 0x10d944a3, "fig"),
    (Word::ClimbOver, ["Climb over", "Enjamber", "Scavalca", "Durchklettern", "Trepar"], 0, ""),
    (Word::Enter, ["Enter", "Entrer", "Entra", "Betreten", "Entrar"], 0x2b984bdf, "figs"),
    (Word::Exit, ["Exit", "Sortir", "Esci", "Verlassen", "Salir"], 0x10d63afb, "figs"),
    (Word::Check, ["Check", "Examiner", "Esamina", "Untersuchen", "Examinar"], 0x2b70907f, "figs"),
    (Word::Talk, ["Talk", "Parler", "Parla", "Sprechen", "Hablar"], 0x10de132d, "figs"),
    (Word::SchemeChanged, ["Control scheme changed.", "Commandes modifiées.", "Comandi cambiati.", "Steuerung gewechselt.", "Cambio de controles."], 0, ""),
    (Word::Disconnected, ["Control disconnected", "Manette déconnectée", "Controller scollegato", "Controller getrennt", "Mando desconectado"], 0, ""),
    (Word::QuitTitle, ["QUIT", "QUITTER", "ESCI", "BEENDEN", "SALIR"], 0, ""),
    (Word::QuitQuestion, ["Quit game?", "Quitter le jeu ?", "Uscire dal gioco?", "Spiel beenden?", "¿Salir del juego?"], 0, ""),
    (Word::Yes, ["Yes", "Oui", "Sì", "Ja", "Sí"], 0x51874581, "figs"),
    (Word::No, ["No", "Non", "No", "Nein", "No"], 0x500bd9ed, "figs"),
    (Word::On, ["On", "Oui", "Sì", "Ein", "Sí"], 0x500bda0d, "igs"),
    (Word::Off, ["Off", "Non", "No", "Aus", "No"], 0x51871b0b, "igs"),
    (Word::Set, ["Set", "Choisir", "Imposta", "Belegen", "Asignar"], 0, ""),
    (Word::Default, ["Default", "Défaut", "Predef.", "Original", "Inicial"], 0, ""),
];

/// The languages' letters in WORDS.
const LETTERS: [char; 5] = ['e', 'f', 'i', 'g', 's'];

impl Word {
    /// The word to show now.
    pub fn text(self) -> &'static str {
        let (_, ours, _, _) = &WORDS[self as usize];
        match lang() {
            0 => ours[0],
            l => games(self as usize).unwrap_or(ours[l]),
        }
    }
}

/// The page's and the controls picture's own texts: English, French, Italian,
/// German, Spanish. (A picture's text that isn't here is a key's name.)
#[rustfmt::skip]
const PAGES: &[[&str; 5]] = &[
    ["Recomp settings", "Options Recomp", "Opzioni Recomp", "Recomp-Optionen", "Ajustes Recomp"],
    ["RECOMP SETTINGS", "OPTIONS RECOMP", "OPZIONI RECOMP", "RECOMP-OPTIONEN", "AJUSTES RECOMP"],
    ["Mouse Speed", "Vitesse souris", "Velocità mouse", "Maustempo", "Velocidad ratón"],
    ["Full screen", "Plein écran", "Schermo intero", "Vollbild", "Pantalla completa"],
    ["Graphics", "Graphismes", "Grafica", "Grafik", "Gráficos"],
    ["Sharpness", "Netteté", "Nitidezza", "Schärfe", "Nitidez"],
    ["Laser color", "Laser", "Laser", "Laser", "Láser"],
    ["Overall volume", "Volume général", "Volume totale", "Lautstärke", "Volumen general"],
    ["Reset to defaults", "Réinitialiser", "Ripristina", "Zurücksetzen", "Restablecer"],
    ["Original", "Originaux", "Originale", "Original", "Originales"],
    ["Upscaled", "Améliorés", "Migliorata", "Verbessert", "Mejorados"],
    ["Red", "Rouge", "Rosso", "Rot", "Rojo"],
    ["Blue", "Bleu", "Blu", "Blau", "Azul"],
    ["Green", "Vert", "Verde", "Grün", "Verde"],
    ["Yellow", "Jaune", "Giallo", "Gelb", "Amarillo"],
    ["after a restart", "après redémarrage", "dopo il riavvio", "nach Neustart", "al reiniciar"],
    // Where a value is from: one of the first three, then one of the others.
    ["Set", "Réglé", "Impostato", "Festgelegt", "Fijado"],
    ["Starts in full screen: set", "Démarre en plein écran : réglé", "Parte a schermo intero: impostato", "Startet im Vollbild: festgelegt", "Inicia en pantalla completa: fijado"],
    ["Starts in a window: set", "Démarre en fenêtre : réglé", "Parte in finestra: impostato", "Startet im Fenster: festgelegt", "Inicia en ventana: fijado"],
    ["in RecompLauncher", "dans RecompLauncher", "in RecompLauncher", "in RecompLauncher", "en RecompLauncher"],
    ["in options.txt", "dans options.txt", "in options.txt", "in options.txt", "en options.txt"],
    ["at start", "au démarrage", "all'avvio", "beim Start", "al iniciar"],
    ["Always on in Gaming Mode", "Toujours actif en mode Jeu", "Sempre attivo in modalità Gioco", "Im Spielmodus immer an", "Siempre activa en modo Juego"],
    // The line at the bottom.
    ["Couldn't save. These settings last until you close the game.", "Échec de l'enregistrement. Réglages valables jusqu'à la fermeture du jeu.", "Salvataggio non riuscito. Valide fino alla chiusura del gioco.", "Speichern fehlgeschlagen. Gilt nur, bis du das Spiel schließt.", "No se pudo guardar. Se aplican hasta que cierres el juego."],
    ["Fill the screen, or play in a window.", "Remplir l'écran ou jouer en fenêtre.", "A tutto schermo o in finestra.", "Ganzer Bildschirm oder Fenster.", "Llena la pantalla o juega en una ventana."],
    ["Option+Return or the green button switch too.", "Option+Return ou le bouton vert aussi.", "Anche con Option+Return o il pulsante verde.", "Geht auch mit Option+Return oder dem grünen Knopf.", "También con Option+Return o el botón verde."],
    ["Alt+Enter switches too.", "Alt+Enter fonctionne aussi.", "Anche con Alt+Enter.", "Geht auch mit Alt+Enter.", "También con Alt+Enter."],
    ["Upscaled: sharper menus, text and HUD made on your PC. Original: as on the iPhone.", "Améliorés : menus et textes plus nets. Originaux : comme sur l'iPhone.", "Migliorata: menu e testi più nitidi. Originale: come su iPhone.", "Verbessert: schärfere Menüs und Texte. Original: wie auf dem iPhone.", "Mejorados: menús y textos más nítidos. Originales: como en el iPhone."],
    ["Auto fits your screen. Lower it if the game is slow.", "Auto s'adapte à l'écran. Baissez si le jeu est lent.", "Auto si adatta allo schermo. Abbassa se il gioco è lento.", "Auto passt zum Bildschirm. Niedriger, wenn das Spiel langsam ist.", "Auto se adapta a tu pantalla. Bájala si el juego va lento."],
    ["The beam and the dot when you aim.", "Le rayon et le point de visée.", "Il raggio e il punto quando miri.", "Strahl und Punkt beim Zielen.", "El rayo y el punto al apuntar."],
    ["Music, effects and the movie together.", "Musique, effets et vidéo ensemble.", "Musica, effetti e filmato insieme.", "Musik, Effekte und Film zusammen.", "Música, efectos y vídeo a la vez."],
    ["Puts every setting on this page back.", "Rétablit tous les réglages de cette page.", "Ripristina tutte le opzioni di questa pagina.", "Setzt alle Optionen dieser Seite zurück.", "Restablece todos los ajustes de esta página."],
    // Achievements.
    ["Achievements", "Succès", "Obiettivi", "Erfolge", "Logros"],
    ["ACHIEVEMENTS", "SUCCÈS", "OBIETTIVI", "ERFOLGE", "LOGROS"],
    ["points", "points", "punti", "Punkte", "puntos"],
    ["Achievement unlocked", "Succès déverrouillé", "Obiettivo sbloccato", "Erfolg freigeschaltet", "Logro desbloqueado"],
    ["achievements", "succès", "obiettivi", "Erfolge", "logros"],
    ["Unlocked", "Déverrouillés", "Sbloccati", "Freigeschaltet", "Desbloqueados"],
    // The controls picture.
    ["Keyboard and mouse", "Clavier et souris", "Tastiera e mouse", "Tastatur und Maus", "Teclado y ratón"],
    ["Controller", "Manette", "Controller", "Controller", "Mando"],
    ["Controls", "Touches", "Comandi", "Steuerung", "Controles"],
    ["Interact", "Interagir", "Interagisci", "Interagieren", "Interactuar"],
    ["Reload", "Recharger", "Ricarica", "Nachladen", "Recargar"],
    ["Use knife", "Couteau", "Coltello", "Messer", "Cuchillo"],
    ["Phone", "Téléphone", "Telefono", "Telefon", "Teléfono"],
    ["Move / aim", "Bouger / viser", "Muovi / mira", "Bewegen / zielen", "Mover / apuntar"],
    ["Aim (hold)", "Viser (maintenir)", "Mira (tieni)", "Zielen (halten)", "Apuntar (mantener)"],
    ["Aim (hold L2)", "Viser (maintenir L2)", "Mira (tieni L2)", "Zielen (L2 halten)", "Apuntar (mantener L2)"],
    ["While aiming - Fire/Slash", "En visée : tirer/couper", "In mira: spara/taglia", "Beim Zielen: Feuer/Hieb", "Al apuntar: disparar/cortar"],
    ["While aiming - Aim", "En visée : ajuster", "In mira: regola", "Beim Zielen: Richtung", "Al apuntar: mover la mira"],
    ["With Shift:", "Avec Shift :", "Con Shift:", "Mit Shift:", "Con Shift:"],
    ["Turn around", "Demi-tour", "Voltati", "Umdrehen", "Media vuelta"],
    ["Aiming - Dodge", "En visée : esquiver", "In mira: schiva", "Beim Zielen: ausweichen", "Al apuntar: esquivar"],
    ["Aiming - Step fwd / back", "En visée : avancer / reculer", "In mira: avanti / indietro", "Beim Zielen: vor / zurück", "Al apuntar: avanzar / atrás"],
    // The same with the player's own buttons (controls_rows.rs); the short ones
    // are for a row that would leave the panel.
    ["Aim", "Viser", "Mira", "Zielen", "Apuntar"],
    ["Aim (hold {})", "Viser (maintenir {})", "Mira (tieni {})", "Zielen ({} halten)", "Apuntar (mantener {})"],
    ["Aiming - Step forward", "En visée : avancer", "In mira: avanti", "Beim Zielen: vor", "Al apuntar: avanzar"],
    ["Aiming - Dodge left", "En visée : esquive gauche", "In mira: schiva a sinistra", "Beim Zielen: links ausweichen", "Al apuntar: esquivar izquierda"],
    ["Aiming - Dodge right", "En visée : esquive droite", "In mira: schiva a destra", "Beim Zielen: rechts ausweichen", "Al apuntar: esquivar derecha"],
    ["Aiming - Step", "En visée : pas", "In mira: passo", "Beim Zielen: Schritt", "Al apuntar: paso"],
    ["Fire / slash", "Tirer / couper", "Spara / taglia", "Feuer / Hieb", "Disparar / cortar"],
    ["Step forward", "Pas en avant", "Passo avanti", "Schritt vor", "Paso adelante"],
    ["Dodge left", "Esquive gauche", "Schiva a sinistra", "Links ausweichen", "Esquivar izquierda"],
    ["Dodge right", "Esquive droite", "Schiva a destra", "Rechts ausweichen", "Esquivar derecha"],
    ["Dodge", "Esquiver", "Schiva", "Ausweichen", "Esquivar"],
    ["Step fwd / back", "Pas avant / arrière", "Passo avanti / ind.", "Schritt vor / zurück", "Paso adel. / atrás"],
    ["More: Recomp settings", "Suite : Options Recomp", "Altro: Opzioni Recomp", "Mehr: Recomp-Optionen", "Más: Ajustes Recomp"],
    // The Controls page (customize.rs); {a} is an action, {b} a button.
    ["CONTROLS", "TOUCHES", "COMANDI", "STEUERUNG", "CONTROLES"],
    ["Move forward", "Avancer", "Avanti", "Vorwärts", "Avanzar"],
    ["Move back", "Reculer", "Indietro", "Rückwärts", "Retroceder"],
    ["Turn left", "Tourner à gauche", "Gira a sinistra", "Links drehen", "Girar a la izquierda"],
    ["Turn right", "Tourner à droite", "Gira a destra", "Rechts drehen", "Girar a la derecha"],
    ["Move with", "Se déplacer avec", "Muovi con", "Bewegen mit", "Moverse con"],
    ["Aim mode", "Mode de visée", "Modalità mira", "Zielmodus", "Modo de apuntar"],
    ["Step / dodge (hold)", "Pas / esquive (maintenir)", "Passo / schivata (tieni)", "Schritt / Ausweichen (halten)", "Paso / esquiva (mantener)"],
    ["Turn around / step back", "Demi-tour / reculer", "Voltati / passo indietro", "Umdrehen / Schritt zurück", "Media vuelta / paso atrás"],
    ["Controls picture", "Image des touches", "Schema dei comandi", "Steuerungsbild", "Imagen de controles"],
    ["In menus", "Dans les menus", "Nei menu", "In Menüs", "En los menús"],
    ["Previous page", "Page précédente", "Pagina precedente", "Vorige Seite", "Página anterior"],
    ["Next page", "Page suivante", "Pagina successiva", "Nächste Seite", "Página siguiente"],
    ["Map: floor up", "Carte : étage +", "Mappa: piano su", "Karte: Etage hoch", "Mapa: subir piso"],
    ["Map: floor down", "Carte : étage -", "Mappa: piano giù", "Karte: Etage runter", "Mapa: bajar piso"],
    ["Reset these buttons", "Réinitialiser ces touches", "Ripristina questi tasti", "Diese Tasten zurücksetzen", "Restablecer estos botones"],
    ["Left stick", "Stick gauche", "Levetta sinistra", "Linker Stick", "Stick izquierdo"],
    ["Right stick", "Stick droit", "Levetta destra", "Rechter Stick", "Stick derecho"],
    ["Hold", "Maintenir", "Tieni", "Halten", "Mantener"],
    ["Toggle", "Basculer", "Premi", "Umschalten", "Alternar"],
    ["Press a button", "Appuyez...", "Premi un pulsante", "Taste drücken", "Pulsa un botón"],
    ["Press a key", "Appuyez...", "Premi un tasto", "Taste drücken", "Pulsa una tecla"],
    ["{a} moved to {b}.", "{a} : maintenant {b}.", "{a}: ora {b}.", "{a}: jetzt {b}.", "{a}: ahora {b}."],
    ["{a} has no button now.", "{a} : plus de touche.", "{a}: nessun tasto.", "{a}: keine Taste mehr.", "{a}: sin botón."],
    ["{a} is now on {b}.", "{a} : {b}.", "{a}: {b}.", "{a}: {b}.", "{a}: {b}."],
    ["{a} is now only on {b}.", "{a} : il ne reste que {b}.", "{a}: resta solo {b}.", "{a}: nur noch {b}.", "{a}: solo queda {b}."],
    ["{a}: {b}.", "{a} : {b}.", "{a}: {b}.", "{a}: {b}.", "{a}: {b}."],
    ["While it has none, {b} does it: the way here must stay.", "Sans touche, {b} la remplace : l'accès à cette page doit rester.", "Senza tasto, lo fa {b}: questa pagina deve restare raggiungibile.", "Ohne Taste übernimmt {b}: Diese Seite muss erreichbar bleiben.", "Sin botón, lo hace {b}: esta página debe seguir accesible."],
    ["Not on this controller: {b} does it too.", "Absent de cette manette : {b} marche aussi.", "Non su questo controller: funziona anche {b}.", "Nicht an diesem Controller: {b} geht auch.", "No está en este mando: {b} también vale."],
    ["That one belongs to the system.", "Réservé au système.", "Riservato al sistema.", "Vom System belegt.", "Reservado al sistema."],
    ["Menus need that one.", "Les menus en ont besoin.", "Serve nei menu.", "Wird in Menüs gebraucht.", "Los menús lo necesitan."],
    ["The wheel can't be held.", "La molette ne peut pas être maintenue.", "La rotellina non si può tenere premuta.", "Das Mausrad kann man nicht halten.", "La rueda no se puede mantener."],
    ["That stick moves Leon.", "Ce stick déplace Leon.", "Questa levetta muove Leon.", "Dieser Stick bewegt Leon.", "Ese stick mueve a Leon."],
    ["Connect a controller first.", "Branchez d'abord une manette.", "Collega prima un controller.", "Schließe zuerst einen Controller an.", "Conecta antes un mando."],
    ["Reset the controller's buttons?", "Réinitialiser la manette ?", "Ripristinare il controller?", "Controller zurücksetzen?", "¿Restablecer el mando?"],
    ["Reset the keyboard and mouse?", "Réinitialiser clavier et souris ?", "Ripristinare tastiera e mouse?", "Tastatur und Maus zurücksetzen?", "¿Restablecer teclado y ratón?"],
    ["Choose your own buttons and keys.", "Choisissez vos propres touches.", "Scegli i tuoi pulsanti e tasti.", "Wähle deine eigenen Tasten.", "Elige tus propios botones y teclas."],
    ["Buttons are reset on the Controls page.", "Les touches se réinitialisent dans Touches.", "I comandi si ripristinano in Comandi.", "Tasten setzt du unter Steuerung zurück.", "Los botones se restablecen en Controles."],
];

/// One of the port's own texts, by its English; anything else as it is.
pub fn say(english: &str) -> &str {
    match lang() {
        0 => english,
        l => PAGES.iter().find(|p| p[0] == english).map_or(english, |p| p[l]),
    }
}

/// What to do for achievement `n` (from 0), as the game describes it. English
/// is achievements.rs's list, the same words.
pub fn achievement(n: usize) -> &'static str {
    match lang() {
        0 => None,
        _ => games(WORDS.len() + n),
    }
    .unwrap_or(crate::achievements::TEXTS[n])
}

/// The game's text about achievement `n`.
const fn achievement_id(n: usize) -> u32 {
    let n = n as u32;
    match n {
        0..=8 => 0x5f10d4bf + n,
        9..=18 => 0x5f10d4df + n - 9,
        19..=28 => 0x5f10d500 + n - 19,
        _ => 0x5f10d521 + n - 29,
    }
}

// --------------------------------------------------------------- the sizes

/// The sizes a word can have (a picture is kept for each).
const STEPS: [f32; 4] = [16.0, 14.0, 13.0, 12.0];
/// Two fonts and roundings: a word this much over its room still fits.
const SLACK: f32 = 0.2;

/// The size for words that stand together, each with its room: the largest of
/// STEPS, up to `usual`, at which all fit. English: `usual`.
pub fn size(usual: f32, words: &[(Word, f32)]) -> f32 {
    size_if(usual, |s| words.iter().all(|&(w, room)| label_width(w.text(), s) <= room + SLACK))
}

/// The same by another rule.
pub fn size_if(usual: f32, fits: impl Fn(f32) -> bool) -> f32 {
    if english() {
        return usual;
    }
    STEPS.into_iter().filter(|&s| s <= usual).find(|&s| fits(s)).unwrap_or(STEPS[3])
}

/// The size for a line of small text: half a point less at a time.
pub fn line_size(usual: f32, text: &str, room: f32) -> f32 {
    let mut s = usual;
    while !english() && label_width(text, s) > room && s > usual - 2.0 {
        s -= 0.5;
    }
    s
}

// ------------------------------------------------------------ the language

pub fn english() -> bool {
    lang() == 0
}

#[derive(Default)]
struct Game {
    /// What the words were read from: language, the texts' place, one text's.
    from: (usize, u32, u32),
    /// WORDS' and then the achievements'.
    words: Vec<Option<&'static str>>,
    /// Every text read so far: kept for good, once.
    kept: HashSet<&'static str>,
    /// How many frames the language's name has been another while the texts are
    /// still the same ones, and the last of them.
    waits: (u32, u64),
}

/// A new name with the old texts counts after this many frames.
const WAIT: u32 = 30;

impl Game {
    /// Leaving a language for another, the game names English for some four
    /// frames, until the new texts are in: no change before that. (Should two
    /// languages have the texts at the same place, it only comes later.)
    fn settled(&mut self, l: usize, at: u32, mark: u32) -> bool {
        self.settled_at(l, at, mark, crate::frames())
    }

    fn settled_at(&mut self, l: usize, at: u32, mark: u32, frame: u64) -> bool {
        if l == self.from.0 || (at, mark) != (self.from.1, self.from.2) {
            self.waits = (0, 0);
            return true;
        }
        if self.waits.1 != frame {
            self.waits = (self.waits.0 + 1, frame);
        }
        self.waits.0 > WAIT
    }
}

static GAME: Mutex<Option<Game>> = Mutex::new(None);

fn games(at: usize) -> Option<&'static str> {
    GAME.lock().unwrap().as_ref()?.words.get(at).copied().flatten()
}

#[cfg(not(test))]
mod now {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static LANG: AtomicUsize = AtomicUsize::new(0);
    /// The language shown (its place in tutorial.rs's list).
    pub fn lang() -> usize {
        LANG.load(Relaxed)
    }
    pub fn set_lang(l: usize) {
        LANG.store(l, Relaxed);
    }
}

/// In tests each thread has its own.
#[cfg(test)]
mod now {
    thread_local!(static LANG: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    pub fn lang() -> usize {
        LANG.get()
    }
    pub fn set_lang(l: usize) {
        LANG.set(l);
    }
}
pub use now::lang;
#[cfg(test)]
pub use now::set_lang;

/// A word of the game as the port writes it: one line, one capital. None: not
/// a word for a label.
fn written(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.contains('\n') || t.chars().count() > 20 {
        return None;
    }
    if t.chars().any(char::is_lowercase) {
        return Some(t.into());
    }
    let mut letters = t.chars();
    Some(letters.next()?.to_string() + &letters.as_str().to_lowercase())
}

/// Looks at the texts the game has loaded (game thread; every step and frame).
pub fn update(h: &Host) {
    let Some((name, at, mark)) = tutorial::loaded(h, achievement_id(0)) else { return };
    // (English words are never the game's: nothing to read.)
    let l = name.unwrap_or(0);
    let mut g = GAME.lock().unwrap();
    let g = g.get_or_insert_with(Game::default);
    if g.from == (l, at, mark) || !g.settled(l, at, mark) {
        return;
    }
    let mut read = |id: u32, word: bool| {
        let t = tutorial::text(h, id)?;
        let t = if word { written(&t)? } else { Some(t).filter(|t| !t.is_empty() && !t.contains('\n'))? };
        if let Some(k) = g.kept.get(t.as_str()) {
            return Some(*k);
        }
        let k: &'static str = Box::leak(t.into_boxed_str());
        g.kept.insert(k);
        Some(k)
    };
    let mut words: Vec<Option<&'static str>> = Vec::new();
    if l != 0 {
        words.extend(WORDS.iter().map(|w| if w.3.contains(LETTERS[l]) { read(w.2, true) } else { None }));
        words.extend((0..crate::achievements::LIST.len()).map(|n| read(achievement_id(n), false)));
        let wanted = WORDS.iter().filter(|w| w.3.contains(LETTERS[l])).count() + crate::achievements::LIST.len();
        println!("labels: {}, {} of {wanted} texts from the game", ["English", "French", "Italian", "German", "Spanish"][l], words.iter().flatten().count());
    } else if lang() != 0 {
        println!("labels: English");
    }
    (g.words, g.from) = (words, (l, at, mark));
    now::set_lang(l);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::{rail_rect, Act, Confirm, Scheme, BOTTOM};
    use crate::gfx::Ui;

    const LANGUAGES: [&str; 5] = ["English", "French", "Italian", "German", "Spanish"];

    #[test]
    fn words_in_their_place() {
        for (i, w) in WORDS.iter().enumerate() {
            assert_eq!(w.0 as usize, i, "{:?}", w.0);
            assert!(w.1.iter().all(|t| !t.is_empty() && t.trim() == *t));
            assert_eq!(w.2 == 0, w.3.is_empty(), "{:?}", w.0);
            assert!(!w.3.contains('e'));
        }
        let names = ["Open", "Enter", "Exit", "Check", "Talk", "Kick", "Use"];
        for (w, n) in [Word::Open, Word::Enter, Word::Exit, Word::Check, Word::Talk, Word::Kick, Word::Use].into_iter().zip(names) {
            assert_eq!(WORDS[w as usize].2, crate::sound::hash(&format!("ID_Ingame_{n}")));
        }
        assert_eq!(WORDS[Word::Climb as usize].2, crate::sound::hash("ID_Ingame_ClimbUp"));
        assert_eq!([0, 8, 9, 18, 19, 28, 29, 35].map(achievement_id), [0x5f10d4bf, 0x5f10d4c7, 0x5f10d4df, 0x5f10d4e8, 0x5f10d500, 0x5f10d509, 0x5f10d521, 0x5f10d527]);
    }

    /// The game's capitals; what isn't a word for a label.
    #[test]
    fn the_games_words_as_the_port_writes_them() {
        assert_eq!(written("ÖFFNEN").as_deref(), Some("Öffnen"));
        assert_eq!(written(" TUNE UP ").as_deref(), Some("Tune up"));
        assert_eq!(written("Oui").as_deref(), Some("Oui"));
        assert_eq!((written(""), written("A\nB"), written("A LINE THAT IS A SENTENCE")), (None, None, None));
    }

    /// Without the game's texts: ours; English always.
    #[test]
    fn no_english_between_two_languages() {
        let mut g = Game { from: (1, 7, 0xa30b), ..Default::default() };
        // The new texts are in after four frames.
        assert!((10..14).all(|f| !g.settled_at(0, 7, 0xa30b, f) && !g.settled_at(0, 7, 0xa30b, f)));
        assert!(g.settled_at(2, 7, 0xa354, 14));
        // To English: when its texts are in.
        g.from = (2, 7, 0xa354);
        assert!(!g.settled_at(0, 7, 0xa354, 20) && g.settled_at(0, 7, 0x96b1, 24));
        // The same place: a little later.
        g.from = (2, 7, 0xa354);
        assert_eq!((30..90).position(|f| g.settled_at(0, 7, 0xa354, f)), Some(WAIT as usize));
    }

    #[test]
    fn the_language_changes_the_words() {
        for (l, w) in ["Take", "Prendre", "Prendi", "Nehmen", "Recoger"].into_iter().enumerate() {
            set_lang(l);
            assert_eq!(Word::Take.text(), w);
        }
        assert_eq!(say("Full screen"), "Pantalla completa");
        assert_eq!(say("Shift"), "Shift");
        assert_eq!(achievement(3), crate::achievements::TEXTS[3]);
        set_lang(0);
        assert_eq!(say("Full screen"), "Full screen");
    }

    /// The sizes the user approved (the mocks' table), and nothing wider
    /// than its room at them.
    #[test]
    fn sizes_as_in_the_mocks() {
        use Word::*;
        let r = |a: &[Word]| a.iter().map(|w| (*w, 40.0)).collect::<Vec<_>>();
        let e = |a: &[Word], rooms: &[f32]| a.iter().copied().zip(rooms.iter().copied()).collect::<Vec<_>>();
        let table: Vec<(&str, f32, Vec<(Word, f32)>, [f32; 4])> = vec![
            ("title rail", 16.0, r(&[Move, Select, Quit]), [16.0, 16.0, 13.0, 16.0]),
            ("menu rail", 16.0, r(&[Move, Select, Back]), [16.0, 14.0, 13.0, 16.0]),
            ("phone rail", 16.0, r(&[Move, Page, Select, Back]), [16.0, 14.0, 13.0, 16.0]),
            ("log rail", 16.0, r(&[Move, Page, Read, Back]), [16.0, 14.0, 13.0, 16.0]),
            ("note rail", 16.0, r(&[Close]), [16.0, 16.0, 12.0, 16.0]),
            ("settings rail", 16.0, r(&[Move, Adjust, Select, Back]), [16.0, 14.0, 13.0, 16.0]),
            ("achievements rail", 16.0, r(&[Scroll, Page, Back]), [16.0, 14.0, 14.0, 16.0]),
            ("keypad rail", 16.0, r(&[Move, Type, Select]), [16.0, 16.0, 13.0, 16.0]),
            ("keypad rail, controller", 16.0, r(&[Move, Select]), [16.0, 16.0, 13.0, 16.0]),
            ("merchant menu", 16.0, r(&[Leave]), [16.0, 16.0, 16.0, 16.0]),
            ("buy", 16.0, r(&[Back, Buy]), [14.0, 14.0, 16.0, 13.0]),
            ("sell", 16.0, r(&[Back, Sell]), [16.0, 14.0, 14.0, 16.0]),
            ("weapons", 16.0, r(&[Back, Select]), [16.0, 14.0, 16.0, 16.0]),
            ("upgrades", 16.0, r(&[Back, TuneUp]), [12.0, 13.0, 12.0, 14.0]),
            ("message", 16.0, r(&[Close]), [16.0, 16.0, 12.0, 16.0]),
            ("keypad", 16.0, e(&[Leave, Clear], &[40.0, 42.0]), [16.0, 14.0, 14.0, 16.0]),
            ("radio", 16.0, r(&[SkipRadio, NextRadio]), [14.0, 16.0, 13.0, 16.0]),
            ("take", 16.0, e(&[Take, Use, LeaveItem], &[58.0, 58.0, 53.0]), [16.0, 16.0, 14.0, 16.0]),
            ("dead", 16.0, e(&[Retry, Quit], &[58.0, 53.0]), [16.0; 4]),
            ("results", 16.0, e(&[Retry, Scores], &[62.0, 62.0]), [16.0; 4]),
            ("credits", 16.0, e(&[Skip], &[60.0]), [16.0, 16.0, 13.0, 16.0]),
            ("after the credits", 16.0, e(&[Continue], &[60.0]), [16.0; 4]),
            ("map", 14.0, r(&[FloorUp, Up, FloorDown, Down]), [12.0, 14.0, 14.0, 14.0]),
            ("note", 14.0, e(&[PreviousNote, Next], &[42.0, 42.0]), [12.0, 14.0, 12.0, 13.0]),
            ("notice", 13.0, e(&[SchemeChanged, Disconnected], &[118.0, 118.0]), [13.0; 4]),
            ("quit title", 16.0, e(&[QuitTitle], &[200.0]), [16.0; 4]),
        ];
        for (name, usual, words, want) in &table {
            set_lang(0);
            assert_eq!(size(*usual, words), *usual);
            for l in 1..5 {
                set_lang(l);
                let s = size(*usual, words);
                // (Italian "Buy" is the game's longer word in the player's copy: 13.)
                assert_eq!(s, want[l - 1], "{name}, {}", LANGUAGES[l]);
                for (w, room) in words {
                    assert!(label_width(w.text(), s) <= *room + SLACK, "{name}, {}: {}", LANGUAGES[l], w.text());
                }
                // The other font: the same, or one step larger where a word
                // just fits there (Italian "Potenzia": 14).
                let own = STEPS.into_iter().filter(|s| s <= usual).find(|s| words.iter().all(|(w, room)| width_in(OWN, w.text()) * s <= room + SLACK));
                assert!(own.is_some_and(|o| (s..=s + 2.0).contains(&o)), "{name}, {}: {own:?}", LANGUAGES[l]);
            }
        }
        for l in 0..5 {
            set_lang(l);
            assert!(label_width(QuitQuestion.text(), 22.0) <= 200.0 && label_width(Yes.text(), 18.0) <= 78.0 && label_width(No.text(), 18.0) <= 78.0);
        }
    }

    #[test]
    fn rails_grow_a_little_and_english_stays() {
        use Scheme::*;
        let list = [Act::Move("ud"), Act::Adjust, Act::Select(Confirm::E), Act::Back];
        for (acts, english, most) in [(&list[..], 42.3, 44.0), (&[Act::Skip], 42.0, 64.0), (&[Act::Continue], 56.4, 64.0)] {
            for scheme in [Keyboard, Controller] {
                set_lang(0);
                let w = |s| rail_rect(s, acts, BOTTOM).unwrap()[2];
                assert!((w(scheme) - english).abs() < 1.0, "{}", w(scheme));
                for l in 1..5 {
                    set_lang(l);
                    assert!((42.0..=most).contains(&w(scheme)), "{} {acts:?}: {}", LANGUAGES[l], w(scheme));
                    let words = crate::actions::rail(scheme, acts, BOTTOM);
                    let r = rail_rect(scheme, acts, BOTTOM).unwrap();
                    for u in &words {
                        if let Ui::Label((x, _), t, s, _) = u {
                            assert!(*x >= r[0] + 1.0 && x + label_width(t, *s) <= r[0] + r[2] - 1.0, "{t}");
                        }
                    }
                }
            }
        }
    }

    /// The controls picture: every text of it is a key's name or has its
    /// words, once each, and stays on the panel.
    #[test]
    fn every_page_text_is_there_once() {
        for (i, p) in PAGES.iter().enumerate() {
            assert!(p.iter().all(|t| !t.is_empty()));
            assert!(PAGES[..i].iter().all(|q| q[0] != p[0]), "{}", p[0]);
        }
    }

    /// How wide `label_width` finds a text (size 1) in a font file. Panics for
    /// a letter the font doesn't have.
    fn width_in(file: &[u8], t: &str) -> f32 {
        let f = ttf_parser::Face::parse(file, 0).unwrap();
        let n: u32 = t.chars().map(|c| f.glyph_hor_advance(f.glyph_index(c).unwrap_or_else(|| panic!("{c:?} of {t:?}"))).unwrap() as u32).sum();
        n as f32 / f.units_per_em() as f32 * 0.5 / 0.716
    }

    /// The font used off Windows.
    const OWN: &[u8] = include_bytes!("../../../vendor/LiberationSans/LiberationSans-Bold.ttf");

    /// Both fonts have every letter, and theirs are as wide.
    #[test]
    fn the_fonts_have_every_letter() {
        let arial = std::fs::read("C:/Windows/Fonts/arialbd.ttf").ok();
        let texts: Vec<&str> = WORDS.iter().flat_map(|w| w.1).chain(PAGES.iter().flat_map(|p| *p)).collect();
        for t in texts {
            let w = width_in(OWN, t) * 16.0;
            assert!((w - label_width(t, 16.0)).abs() <= 0.02 * w, "{t}: {w} and {}", label_width(t, 16.0));
            if let Some(a) = &arial {
                width_in(a, t);
            }
        }
    }
}
