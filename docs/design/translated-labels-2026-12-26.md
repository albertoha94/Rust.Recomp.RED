# The port's own labels in the game's language (spec, 2026-12-26)

The user, playing 1.3.5 in Spanish: "I changed my language but the actions available still show the texts in English."

**Status: built 2026-12-26** (`tools/red-run/src/labels.rs`; what was made and checked: `../DEVELOPMENT.md`). The user approved the mocks: "Build as
shown"; achievement names stay in English, what to do for them is translated. Where this text and the mocks differ, the mocks were followed (German "Continue" is "Fortsetzen"
everywhere, also after the credits). It replaces the earlier "the port's interface is English only" (`tutorial-texts-2026-12-22.md`, `treasure-counter-2026-12-23.md`).

Places are the game's 480 x 320 points. The game's own texts are not copied here (public repo).

## 1. Scope

| Part | What | When |
|---|---|---|
| **A, the core** | Every label on the game's own screens: action rails, interact prompt, take, case full, dead, results, merchant, keypad, memo, chapter end, message, radio, cutscene Skip, Map floors, note pages, the two notices, the quit dialog | First |
| **B, the port's own pages** | F1 controls picture; "Recomp settings" (row and page); "Mouse Speed" row; "Achievements" (row, page, popup) | Straight after A, **in the same release** |
| Not translated | Key and button names; "Recomp by albertoha94"; achievement names; console, log and setup messages (they come before the game's language is known) | |

Why one release: with A alone, the Recomp settings and achievements pages would be English with a Spanish rail beside them, and F1 would be English
over a translated game. A can be built and tried by the user first. B needs more: accents in the game's font, a new layout for F1, more mocks.

English players see no change at all: every English word, size and place stays as approved.

## 2. What the port draws today

"Room" is for the word itself. "Grows" means the plate follows the word.

### Part A

| Where (file) | English texts | Size | Room |
|---|---|---|---|
| Action rail, left gutter (`actions.rs` `rail`) | Move, Scroll, Adjust, Page, Select, Read, Back, Close, Quit, Skip, Continue, Type | 16 | 40: the rail starts at x 4 and the phone's rows at x 49.5. Skip (Credits) and Continue (notices after them) stand alone: 60 |
| Cutscene row (`actions.rs` `row`, from `gfx.rs`) | Skip | 14 | Grows to the right, free |
| Interact prompt (`interact.rs`) | Open, Climb, Jump, Drop down, Struggle, Take, Kick, Climb over, Enter, Exit, Check, Talk | 16 | Grows from the middle, up to 200 |
| Take screen (`take.rs`) | OK, Use, Take, Leave | 16 | Three plates 104 apart: 58 with a one-letter key, 53 with Esc |
| Case full (`casefull.rs`) | OK, Items | 16 | 58 / 53 |
| You Are Dead (`dead.rs`) | Retry, Quit | 16 | 58 / 53 |
| Mercenary results (`results.rs`) | Retry, Scores | 16 | Plates 42 and 45 at x 435; may grow to 62 |
| Merchant (`shop.rs`) | Leave, Back, Close; Buy, Sell, Select, Tune up (14) | 16 | 40: plate 42 at the screen's edge |
| Keypad (`keypad.rs`) | Leave, Clear; Type in its rail | 16 | 40, Clear 42 |
| Memo (`notes.rs`) | Previous, Next, Close | 16 | Previous grows (x 4 to 86). Next and Close are 54 apart: both plates' halves together at most 50 |
| Chapter end, message (`notes.rs`) | Continue, OK | 16 | Grows, up to 80 |
| Radio (`take.rs` `radio`) | Skip, Next | 16 | 40 |
| Map (`pda.rs`) | Floor / up, Floor / down (two lines) | 14 | 40 a line |
| Note from the Log (`pda.rs`) | Previous, Next; "2 / 5" stays | 14 | 42 |
| Scheme notice (`notice.rs`) | Control scheme changed. / Control disconnected | 13 | Plate from x 52 to 182 at most (text 118), so that the hint under it stays readable |
| Quit dialog (`input.rs` `quit_dialog`) | QUIT, Quit game?, Yes, No | 16, 22, 18 | Panel 220, buttons 82 |

No words of their own: `qte.rs` (keys only; the line there is the game's, already done), `countdown.rs`, `sliders.rs`, `quickturn.rs`, `phone.rs`.
Already translated: `tutorial.rs`, `treasures.rs`.

### Part B

| Where (file) | Texts | Room |
|---|---|---|
| F1 picture (`controls_art.rs`, made by `tools/controls-art/gen_red.py`) | 2 titles, 13 labels, on 5 pictures | Fixed boxes at size 12: left of the drawing about 110, right about 117 |
| Recomp settings (`settings_ui.rs`, `settings.rs` `From::text`) | Row and heading, 6 names, values, "where it comes from", 9 bottom lines | Names 188 (Laser 138); values 120; On / Off 54 each; bottom line 369 at size 12. Game font, except the small texts |
| Mouse Speed (`mouse_speed.rs`) | 1 | 200, game font |
| Achievements (`achievements_ui.rs`, `achievements.rs`) | Row, heading, "points", popup (3 texts), 36 descriptions; the 36 names stay | Descriptions about 270 at 13.5; popup grows |

## 3. Part A: the texts

**Check:** Spanish by the user. French, Italian and German by a native speaker, first of all the words marked (?).

The style follows the tutorial hints: infinitive in French, German and Spanish, "tu" form in Italian. Number after a word: the size it needs if
not the usual one (worked out from Arial Bold's letter widths; the method gives today's plates of "Previous" and "Continue" exactly. The build's
test has the last word).

### Rails, plates and buttons

| English | French | Italian | German | Spanish |
|---|---|---|---|---|
| Move (the box) | Bouger (?) | Muovi | Bewegen 13 | Mover |
| Scroll | Défiler | Scorri | Scrollen 14 | Mover |
| Adjust | Régler | Regola | Ändern | Ajustar |
| Page | Page | Pagina | Seite | Página |
| Select | Choisir | Scegli | Wählen | Elegir |
| Read | Lire | Leggi | Lesen | Leer |
| Back | Retour | Indietro 14 | Zurück | Volver |
| Close | Fermer | Chiudi | Schließen 12 | Cerrar |
| Quit | Quitter | Esci | Beenden 13 | Salir |
| Skip | Passer | Salta | Überspringen; radio: Überspr. 13 (?) | Omitir |
| Continue | Continuer | Continua | Weiter | Continuar |
| Type (keypad) | Saisir | Digita | Tippen | Teclear |
| Next (radio) | Suite (?) | Avanti | Weiter | Seguir |
| Previous (memo) | Précédent | Precedente | Vorherige | Anterior |
| Previous (note) | Précédent 12 | Prec. (?) | Vorherige 12 | Anterior |
| Next (memo, note) | Suivant | Avanti | Weiter | Siguiente (memo 14, note 13) |
| OK | OK | OK | OK | OK |
| Use | Utiliser | Usa | Benutzen | Usar |
| Take | Prendre | Prendi | Nehmen | Recoger |
| Leave (the item) | Laisser | Lascia | Hierlassen 14 (?) | Dejar |
| Items | Objets | Oggetti | Inventar | Objetos |
| Retry | Réessayer | Riprova | Nochmal (?) | Reintentar |
| Scores | Scores | Punteggi | Punkte | Puntos |
| Leave (merchant, keypad) | Quitter | Esci | Gehen (?) | Salir |
| Buy | Acheter 14 | Compra 14 | Kaufen | Comprar 13 |
| Sell | Vendre | Vendi | Verkauf 14 (?) | Vender |
| Tune up | Améliorer 12 | Potenzia 13 | Aufrüsten 12 | Mejorar 14 |
| Clear (keypad) | Effacer | Cancella 14 | Löschen 14 | Borrar |
| Floor / up | Étage / supérieur 12 | Piano / su | Etage / hoch | Subir / piso |
| Floor / down | Étage / inférieur 12 | Piano / giù | Etage / runter | Bajar / piso |

"Take" is "Recoger", not "Coger": the hints already say "recoger", and "coger" is rude in much of Latin America.

### Interact prompt

| English | Game's text id | French | Italian | German | Spanish |
|---|---|---|---|---|---|
| Open | ID_Ingame_Open | Ouvrir | Apri | Öffnen | Abrir |
| Climb (ladder) | ID_Ingame_ClimbUp | Grimper | Sali | Klettern | Subir |
| Jump (window) | ID_Ingame_JumpThrough | Sauter | Salta | Springen | Saltar |
| Drop down | ID_Ingame_JumpDown | Descendre | Scendi | Hinabspringen (?) | Bajar |
| Struggle | ID_Ingame_ShakeOff, **not used** | Se débattre | Divincolati | Losreißen (?) | Forcejear |
| Take | ID_Ingame_Take | Prendre | Prendi | Nehmen | Recoger |
| Kick | ID_Ingame_Kick | Coup de pied | Calcia | Treten | Patear |
| Climb over | ID_Ingame_ClimbThrough | Enjamber (?) | Scavalca | Durchklettern (?) | Trepar |
| Enter | ID_Ingame_Enter | Entrer | Entra | Betreten | Entrar |
| Exit | ID_Ingame_Exit | Sortir | Esci | Verlassen | Salir |
| Check | ID_Ingame_Check | Examiner | Esamina | Untersuchen | Examinar |
| Talk | ID_Ingame_Talk | Parler | Parla | Sprechen | Hablar |

`ID_Ingame_Use` and unknown ids keep showing the key alone.

### Notices and quit dialog

| English | French | Italian | German | Spanish |
|---|---|---|---|---|
| Control scheme changed. | Commandes modifiées. | Comandi cambiati. | Steuerung gewechselt. | Cambio de controles. |
| Control disconnected | Manette déconnectée | Controller scollegato | Controller getrennt | Mando desconectado |
| QUIT | QUITTER | ESCI | BEENDEN | SALIR |
| Quit game? | Quitter le jeu ? | Uscire dal gioco? | Spiel beenden? | ¿Salir del juego? |
| Yes / No | Oui / Non | Sì / No | Ja / Nein | Sí / No |

## 4. The game's own words

The player's copy holds 1153 texts in each language. They can be read while the game runs, as `tutorial.rs` finds them: `number(h, id)` in the table
at `0x237d94` gives the text's number, +0x18 its distance, +0x14 the start. The id is `sound::hash` of the script name. Nothing is copied into our code.

**Rule:** outside English, a label with a game id shows the game's word when all of these hold; otherwise ours from section 3.

1. The text is loaded, one line, not empty.
2. It means the same as the English label and does not speak of touching, shaking or tilting. The developer looks this up once and fixes the list of
   labels that use the game's word; it isn't guessed at run time.
3. It fits its place at a size of at least 13 (section 5).

The one interact text we have seen is in capitals. Ours aren't: a text all in capitals becomes a first capital and small letters. If that spoils it
(two German nouns, "SS" for "ß"), use our word.

| Label | Where to read it |
|---|---|
| The interact prompt, except Struggle | The ids in section 3 |
| Take on the take screen | `ID_Ingame_Take`, the same word as the prompt before it |
| Skip | `ID_SoftKeyLabel_Skip` |
| Items | The heading of the phone's Items page (id to be found) |
| Buy, Sell, Tune up | The merchant's menu rows (ids to be found) |
| Continue | `fe_MM_Continue`, the title's first row (check that this is a text's name too) |
| Quit, Back, Yes, No, On, Off | Look for them; only if they fit |
| Struggle | Never: its texts say to shake |
| All others | Ours: the original has only pictures there |

**First task for the developer, before the mocks:** a list of these ids with the texts in all languages, in `temp/translated-labels/` (never in git), beside our words.
The user sees the Spanish column with both. A game word that sounds worse than ours is dropped from the list.

## 5. Rules for the drawing

**Fonts.** All of part A is `Ui::Label`: Arial Bold on Windows, Liberation Sans Bold on Mac and Deck, with the same widths (`systext.rs`). Both have every letter needed
(À Ä É Ü à á ä è é ê í ó ö ù ü ñ ß ¿ ¡). A test checks this for each text. The menu font (`gamefont.rs`) is only for part B, see section 6.

**A word too long for its place,** in this order:

1. **Widen** where the table in section 2 says "grows", from the plate's middle. Plates keep 6 points between them and 4 from the screen's edge. The click area and
   the box follow the plate (they use the same function today; keep it so).
2. **Shrink** in fixed steps: 16, 14, 13, 12. Never below 12 (20 pixels of capital height at 1080p). Fixed steps because a picture is kept for each text and size.
3. **Our shorter word** from section 3 ("Überspr.", "Prec.").
4. Never cut, never "...", never two lines (the Map's floors have two already), never over a neighbour.

- One size for all words of a rail, and for the plates of one row or pair: the smallest any of them needs. German rails are 13, Italian ones with Back 14, the common
  Spanish ones 16.
- The size depends on the texts of that screen in that language, not on the key shown: changing device never changes it.
- Rail width: at least 42 as today, at most 44 beside a list, 64 when it stands alone (Credits, notices after them). Left edge, bottom, order and spacing don't change.
- Room is measured with `label_width`, not by counting letters.

**Key names stay as they are:** E, Q, R, F1, Esc, Enter, Tab, Backspace, Shift, 0-9, LT, L2, ZL, shapes. In sentences, as `tutorial.rs` says them.

**The scheme notice stays fixed at the top left** (icon 4, 4; text from x 52) on every screen and in every language. Only its width differs, to x 182 at most.

**Language and when it changes**

- The language is that of the texts loaded (`tutorial::language`), not the saved byte. Until it is known, and for any other language (Japanese), English.
- While a new language is being loaded, keep the last one: no frame may flash English.
- Choosing a language in Options takes effect at once: the rail changes in the same frame as the game's rows, on the Language page itself. No restart.
- A notice that is up changes its words too: it keeps which message it is, not the text.
- The cutscene row is made where there is no game memory at hand (`gfx.rs`), so the language must be kept where every drawing can read it.
- Fades compare what a button does, not its word, so a new language causes no crossfade and no second fade in.

**Names used inside the code must stay English.** `Btn::name`, `settings_ui::NAME`, `achievements_ui::NAME`, `mouse_speed::NAME`, `sliders.rs` and `menus.rs` find rows
by these; `shop.rs` picks icon and size by the word; the popup looks for " achievements" at the end; laser colour names are also options.txt values. Separate what
is shown from what identifies. This is the likeliest way to break menus here (compare the bug fixed in 1.3.5). Log lines stay English.

**No keys change,** so no key on the F1 picture or in the hints changes.

**States:** pause, focus loss, 30 or 60 fps and the device in use make no difference: words only. Things already in the same place keep their order: the notice over the
hint, the interact prompt hidden under a message, the take row and F1, the achievement notice waiting for its place. A wider prompt or take row must stay clear of the
ammo and health at the right; that is checked in the build with the longest words.

## 6. Part B: the texts

Same rules. Fitting is not worked out yet for the game's font: the developer measures, the mocks show it.

**Game font:** `Ui::Game` drops accented letters today, and `gamefont.rs` knows only É and Ä. The game writes its own menus with accents, so the pictures are in the font's
sheets: find the cells of at least à á è é í ó ú ü ä ñ ù and their capitals, and draw these rows with `Ui::GameSet`. If a letter doesn't exist, report it; don't drop the accent.
Sizes 1.0, then 0.87, then a shorter word.

### Rows and Recomp settings

| English | French | Italian | German | Spanish |
|---|---|---|---|---|
| Recomp settings (and in capitals) | Options Recomp | Opzioni Recomp | Recomp-Optionen | Ajustes Recomp |
| Mouse Speed | Vitesse souris | Velocità mouse | Maustempo | Velocidad ratón |
| Full screen | Plein écran | Schermo intero | Vollbild | Pantalla completa |
| Graphics | Graphismes | Grafica | Grafik | Gráficos |
| Sharpness | Netteté | Nitidezza | Schärfe | Nitidez |
| Laser color | Laser | Laser | Laser | Láser |
| Overall volume | Volume général | Volume totale | Lautstärke | Volumen general |
| Reset to defaults | Réinitialiser | Ripristina | Zurücksetzen | Restablecer |
| On / Off (first choice: the game's own words in Settings) | Oui / Non | Sì / No | Ein / Aus | Sí / No |
| Original / Upscaled | Originaux / Améliorés | Originale / Migliorata | Original / Verbessert | Originales / Mejorados |
| Auto (4x) | Auto (4x) | Auto (4x) | Auto (4x) | Auto (4x) |
| Red, Blue, Green, Yellow | Rouge, Bleu, Vert, Jaune | Rosso, Blu, Verde, Giallo | Rot, Blau, Grün, Gelb | Rojo, Azul, Verde, Amarillo |
| after a restart | après redémarrage | dopo il riavvio | nach Neustart | al reiniciar |
| Set in RecompLauncher / in options.txt | Réglé dans ... | Impostato in ... | Festgelegt in ... | Fijado en ... |
| Starts in full screen: set in ... | Démarre en plein écran : réglé dans ... | Parte a schermo intero: impostato in ... | Startet im Vollbild: festgelegt in ... | Inicia en pantalla completa: fijado en ... |
| Starts in a window: set in ... | Démarre en fenêtre : réglé dans ... | Parte in finestra: impostato in ... | Startet im Fenster: festgelegt in ... | Inicia en ventana: fijado en ... |
| Always on in Gaming Mode | Toujours actif en mode Jeu | Sempre attivo in modalità Gioco | Im Spielmodus immer an | Siempre activa en modo Juego |

Bottom line, one line, at most 369 wide at 12:

| English | French | Italian | German | Spanish |
|---|---|---|---|---|
| Couldn't save. These settings last until you close the game. | Échec de l'enregistrement. Réglages valables jusqu'à la fermeture du jeu. | Salvataggio non riuscito. Valide fino alla chiusura del gioco. | Speichern fehlgeschlagen. Gilt nur, bis du das Spiel schließt. | No se pudo guardar. Se aplican hasta que cierres el juego. |
| Fill the screen, or play in a window. | Remplir l'écran ou jouer en fenêtre. | A tutto schermo o in finestra. | Ganzer Bildschirm oder Fenster. | Llena la pantalla o juega en una ventana. |
| Alt+Enter switches too. | Alt+Enter fonctionne aussi. | Anche con Alt+Enter. | Geht auch mit Alt+Enter. | También con Alt+Enter. |
| Option+Return or the green button switch too. | Option+Return ou le bouton vert aussi. | Anche con Option+Return o il pulsante verde. | Geht auch mit Option+Return oder dem grünen Knopf. | También con Option+Return o el botón verde. |
| Upscaled: sharper menus, text and HUD made on your PC. Original: as on the iPhone. | Améliorés : menus et textes plus nets. Originaux : comme sur l'iPhone. | Migliorata: menu e testi più nitidi. Originale: come su iPhone. | Verbessert: schärfere Menüs und Texte. Original: wie auf dem iPhone. | Mejorados: menús y textos más nítidos. Originales: como en el iPhone. |
| Auto fits your screen. Lower it if the game is slow. | Auto s'adapte à l'écran. Baissez si le jeu est lent. | Auto si adatta allo schermo. Abbassa se il gioco è lento. | Auto passt zum Bildschirm. Niedriger, wenn das Spiel langsam ist. | Auto se adapta a tu pantalla. Bájala si el juego va lento. |
| The beam and the dot when you aim. | Le rayon et le point de visée. | Il raggio e il punto quando miri. | Strahl und Punkt beim Zielen. | El rayo y el punto al apuntar. |
| Music, effects and the movie together. | Musique, effets et vidéo ensemble. | Musica, effetti e filmato insieme. | Musik, Effekte und Film zusammen. | Música, efectos y vídeo a la vez. |
| Puts every setting on this page back. | Rétablit tous les réglages de cette page. | Ripristina tutte le opzioni di questa pagina. | Setzt alle Optionen dieser Seite zurück. | Restablece todos los ajustes de esta página. |

### F1 picture

| English | French | Italian | German | Spanish |
|---|---|---|---|---|
| Keyboard and mouse | Clavier et souris | Tastiera e mouse | Tastatur und Maus | Teclado y ratón |
| Controller | Manette | Controller | Controller | Mando |
| Controls | Commandes | Comandi | Steuerung | Controles |
| Interact | Interagir | Interagisci | Interagieren | Interactuar |
| Reload | Recharger | Ricarica | Nachladen | Recargar |
| Use knife | Couteau | Coltello | Messer | Cuchillo |
| Phone | Téléphone | Telefono | Telefon | Teléfono |
| Move / aim | Bouger / viser | Muovi / mira | Bewegen / zielen | Mover / apuntar |
| Aim (hold), Aim (hold L2) | Viser (maintenir) | Mira (tieni) | Zielen (halten) | Apuntar (mantener) |
| While aiming - Fire/Slash | En visée : tirer/couper | In mira: spara/taglia | Beim Zielen: Feuer/Hieb | Al apuntar: disparar/cortar |
| While aiming - Aim | En visée : ajuster | In mira: regola | Beim Zielen: Richtung | Al apuntar: mover la mira |
| With Shift: | Avec Shift : | Con Shift: | Mit Shift: | Con Shift: |
| Turn around | Demi-tour | Voltati | Umdrehen | Media vuelta |
| Aiming - Dodge | En visée : esquiver | In mira: schiva | Beim Zielen: ausweichen | Al apuntar: esquivar |
| Aiming - Step fwd / back | En visée : avancer / reculer | In mira: avanti / indietro | Beim Zielen: vor / zurück | Al apuntar: avanzar / retroceder |

One table of words used by all five pictures; the shapes stay the same in every language. Labels keep the side they are aligned to.

### Achievements

Names stay as they are: the same as in RecompLauncher, several are jokes on English phrases.

| English | French | Italian | German | Spanish |
|---|---|---|---|---|
| Achievements (and in capitals) | Succès | Obiettivi | Erfolge | Logros |
| points | points | punti | Punkte | puntos |
| Achievement unlocked | Succès déverrouillé | Obiettivo sbloccato | Erfolg freigeschaltet | Logro desbloqueado |
| {n} achievements / Unlocked | {n} succès / Déverrouillés | {n} obiettivi / Sbloccati | {n} Erfolge / Freigeschaltet | {n} logros / Desbloqueados |
| Complete Chapter {n} without dying | Terminer le chapitre {n} sans mourir | Completa il capitolo {n} senza morire | Kapitel {n} abschließen, ohne zu sterben | Completa el capítulo {n} sin morir |
| Max out Leon's health bar | Porter la santé de Leon au maximum | Porta al massimo la salute di Leon | Leons Gesundheit voll ausbauen | Lleva al máximo la salud de Leon |
| Collect more than $10,000 | Amasser plus de 10 000 $ | Raccogli più di 10.000 $ | Mehr als 10.000 $ sammeln | Reúne más de 10 000 $ |
| Max out the {weapon} | Améliorer au maximum : {weapon} | Potenzia al massimo: {weapon} | Voll aufrüsten: {weapon} | Mejora al máximo: {weapon} |
| Survive the {difficulty} difficulty | Survivre en difficulté {difficulty} | Sopravvivi a difficoltà {difficulty} | Schwierigkeit {difficulty} überleben | Sobrevive en dificultad {difficulty} |
| Complete the game in under 45 minutes | Terminer le jeu en moins de 45 minutes | Completa il gioco in meno di 45 minuti | Das Spiel in unter 45 Minuten abschließen | Completa el juego en menos de 45 minutos |
| Kill 100+ enemies | Tuer au moins 100 ennemis | Uccidi almeno 100 nemici | Mindestens 100 Gegner töten | Mata al menos a 100 enemigos |
| Defeat the first / second / third tyrant without dying | Vaincre le premier / deuxième / troisième Tyrant sans mourir | Sconfiggi il primo / secondo / terzo Tyrant senza morire | Den ersten / zweiten / dritten Tyrant besiegen, ohne zu sterben | Derrota al primer / segundo / tercer Tyrant sin morir |
| Perform {n} headshots | Réussir {n} tirs à la tête | Esegui {n} colpi alla testa | {n} Kopfschüsse erzielen | Consigue {n} disparos a la cabeza |
| Attain a 9 kill combo | Réussir un combo de 9 | Ottieni una combo da 9 | Eine 9er-Kombo erzielen | Logra un combo de 9 bajas |
| Gain a {n} Star ranking in {stage} Mercenary Mode | {n} étoiles en mode Mercenaire : {stage} | {n} stelle in modalità Mercenario: {stage} | {n} Sterne im Söldnermodus: {stage} | {n} estrellas en modo Mercenario: {stage} |
| Collect all treasure items | Trouver tous les trésors | Raccogli tutti i tesori | Alle Schätze sammeln | Consigue todos los tesoros |

{weapon}, {difficulty}, {stage} and the name of Mercenary mode come from the game's texts at run time, so they match its menus; if not found, the English word.

## 7. Mocks before building (designer-ui-ux; the user approves)

New sizes and wider plates are visual. Real screenshots in the language, 1920 x 1080. Spanish for the user to read, German (Italian or French where noted) for the longest words.

**Part A**

1. Rail: title and phone Items in Spanish and German; Italian for Back at 14.
2. Merchant buy page and keypad, German and Spanish; upgrades in French.
3. Take screen with three buttons, case full, dead: German and Spanish. Mercenary results: French.
4. Radio and memo: German and Spanish. Memo with Previous, Next and Close together.
5. Map in French (supérieur) and Spanish; a note with both arrows in Spanish.
6. Interact prompt: "Untersuchen" and "Forcejear". Notice over a tutorial hint in French. Quit dialog in Spanish.

**Part B**

7. F1, keyboard and Xbox, Spanish and German; then the other three pads in the longer of the two.
8. Recomp settings at the title and in the phone, Spanish and German, with a row set from outside.
9. Options, Extras and Settings with the port's rows; achievements page and popup in Spanish.

States with no known picture, to be looked at in the build: results after Mercenary in each language, the notices after the Credits, `ID_Ingame_ClimbThrough`, Kick.

## 8. Tests

Hidden and muted, one instance at a time, on a copy of the save folder, files in `temp/translated-labels/`. Never commit.

**Automatic**

1. Every label has five non-empty texts and every letter has a picture in its font.
2. Every label in every language fits its room at 12 or more; the size chosen is written out as a list for the report.
3. No two plates of one screen touch, in any language, on keyboard and pad; click areas equal the plates.
4. English: every rail, plate and size equal to 1.3.5's.
5. Row names used inside the code are unchanged in every language.

**In the game, developer**

6. All part A screens in five languages, keyboard and Xbox, one sheet per language. PS5, Switch and Deck in German and Spanish.
7. Language page: go through all five and Restore to Default. Rail and rows change in the same frame; no English frame between. Then into play without a restart; then restart the
   program: right from the first screen with a label.
8. Every button and row still does its action in each language, by key, pad and mouse. In particular: Options, Extras and Settings rows, sliders, merchant buy / sell / tune up, keypad Clear.
9. Device change and unplugging, with a hint up: notice in the language, not past x 182, always at the same place.
10. A door, item, ladder and zombie grab in play: the prompt's word; the fade as today; no crossfade after a language change.
11. The game's words: for each label on the list, the word shown is the one in the player's file; with the text missing (forced), ours.
12. Unchanged: tutorial hints, treasure counter, game texts, saves, 60 fps.
13. 1920 x 1080, 1280 x 800, 480 x 320.
14. Part B: every line of the settings page, a value set from options.txt and from RecompLauncher, the popup alone and with several, all 36 descriptions, the five F1 pictures.

**Testers:** Windows, then Mac and Steam Deck (other font renderer): German and Spanish, points 6 to 9 and F1. A machine that is off is named in the report.

**The user:** plays a chapter in Spanish with a controller.

## 9. Rules followed

Rail order and device prompts unchanged; notice fixed at the top left; F1 gameplay keys only and always with all pad types; no key changes; greyed entries, first focus
and fades unchanged; mocks before building; no game text in the repository. Breaks none.

## 10. For the user

1. Everything in one release (A, then B)? **Recommended: yes.**
2. Achievement names stay English, their descriptions are translated? **Recommended: yes**, as RecompLauncher shows the same names.
3. The Spanish columns: anything to change? In particular "Mando" or "Control", "Omitir" or "Saltar", "Forcejear", "Subir piso". **Recommended: as written**, close to the
   game's own Spanish (Spain).

## 11. Mocks

2026-12-26, designer-ui-ux; **approved by the user**. The built screens beside them: `build/review-2026-12-26/labels-built/`. In `build/review-2026-12-26/labels/` (never in git), five languages side by side:

- `index.html`: all of it on one page, with the table of texts that were shrunk, widened or shortened.
- Part A: `A1-rails.png`, `A2-merchant-keypad.png`, `A3-take-full-dead-results.png`, `A4-radio-memo-chapter-cutscene.png`, `A5-map-note.png`, `A6-prompts-notice-quit.png`.
- Part B: `B7-controls-keyboard-xbox.png`, `B7-controls-other-pads.png`, `B8-recomp-settings.png`, `B9-port-rows.png`, `B9-achievements.png`; to choose: `B9-achievements-names.png`.
- `scripts/`: how they were made (the captures stay in `temp/label-mocks/`).
