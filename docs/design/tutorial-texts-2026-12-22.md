# Tutorial texts without touch (spec, 2026-12-22)

The user: "Fix the known issues"; one is "Some tutorial texts still talk about touching the screen".
**Status: wording approved by the user and built, 2026-12-22 (`tutorial.rs`).**

The game's own texts are not copied here (public repo). They are named by script name and id; the old / new comparison is in
`temp/known-issues/wording.md` (not in git), the findings in `temp/known-issues/tutorial-texts.md`.

## Goal

The 16 texts a player can meet (14 hints at the top, 1 radio line, 1 cutscene line) say what to press on the device in use, in the
game's five languages. Same font, panel, place and timing: only the words change. The sentences stay as close to the game's as possible.

## 1. How the texts are put in

- The port replaces the text's place in the game's loaded table (`0x530bc` looks it up; table `0x237d94`). No game file changes.
- Put in again when the table is filled again (language change, reload). A text whose id is not found: leave the game's, one log line.
- The language is the game's current one (Options > Language), not the system's. Unknown language: leave the game's text.
- One template per text and language, with the names of section 2 filled in. The device comes from where the prompts take it
  (`notice::scheme`, `actions::device()`), so hint and prompt can never name different buttons.
- The port has no key remapping, so the names are fixed. If remapping is ever added, these names must come from it.

## 2. Names in the texts

**Plain names, no pictures of keys** (recommended). The game's text can only hold letters, plain names keep its look, and the port's
prompt already shows the picture of the key for the seven actions done with Interact. Pictures would mean finding the gap after each
line break, in five languages and five devices, and would need a mock.

Checked against `input.rs` (`gameplay`, `interact_press`, `reload_button`, `dodge_key`) and `actions.rs` (`Device::pill`):

| Name | Keyboard and mouse | Xbox | PlayStation | Switch | Steam Deck |
|---|---|---|---|---|---|
| {act} Interact | E | A | Cross | A | A |
| {aim} Aim, held | right mouse button | LT | L2 | ZL | L2 |
| {fire} Fire | left mouse button (Space works too, not named) | RT | R2 | ZR | R2 |
| {knife} Knife out / away | F | LB | L1 | L | L1 |
| {reload} Reload | R | X | Square | Y | X |
| Move, turn, aim | W S / A D; the mouse aims | left stick | left stick | left stick | left stick |
| Quick turn (walking) | Shift + S | D-pad down | D-pad down | D-pad down | D-pad down |

An unknown controller gets the Xbox names, as its prompts do. As words in the sentence:

| | English | French | German | Italian | Spanish |
|---|---|---|---|---|---|
| Key E (F and R alike) | E | la touche E | E | il tasto E | la tecla E |
| Right mouse button | the right mouse button | le bouton droit de la souris | die rechte Maustaste | il tasto destro del mouse | el botón derecho del ratón |
| Left mouse button | the left mouse button | le bouton gauche de la souris | die linke Maustaste | il tasto sinistro del mouse | el botón izquierdo del ratón |
| Letters, LT, L2, ZL ... | as printed | as printed | as printed | as printed | as printed |
| Cross | Cross | Croix | die Kreuz-Taste | il tasto croce | el botón cruz |
| Square | Square | Carré | die Quadrat-Taste | il tasto quadrato | el botón cuadrado |

The port's own interface is English only, so it has no translated key names to reuse. "Shift" stays "Shift" everywhere, as on the
controls picture (F1).

**W and A on a French keyboard.** The port reads keys by their place, so on AZERTY "W" and "A" are the keys marked Z and Q. The French
move and turn hints therefore name the arrow keys, which also move Leon and are right on every keyboard. E, R, F and S are the same on
all five layouts. (The controls picture and the circles still show W A S D there; not part of this work.)

## 3. The texts

"KB" keyboard and mouse, "Pad" every controller; one line where only the names differ. The form "To do this, press that" is on purpose:
the scheme notice covers the first 12 letters or so of the hint for its 3 seconds, and the key's name must not be under it.

### English

| Script name | Id | New text |
|---|---|---|
| tutorialMove1 | 0x67903a3c | KB: To move Leon forwards or backwards, press W or S. |
| | | Pad: To move Leon forwards or backwards, push the left stick up or down. |
| tutorialMove2 | 0x67903a3d | KB: To make Leon turn on the spot, press A or D. |
| | | Pad: To make Leon turn on the spot, push the left stick left or right. |
| tutorialDoor | 0x09d6e079 | To open a door, press {act}. To kick the door open, press {act} again whilst the door is swinging open. |
| tutorialLadder | 0x4f851ab1 | When facing a ladder, press {act} to climb it. |
| tutorialEdge | 0x93c3957a | To drop down from a raised edge, press {act}. |
| tutorialPickup | 0x575714b1 | To pick up an item, press {act} whilst Leon is stood directly on top of the item. |
| tutorialTalk | 0x90c6b691 | To talk to the Merchant and other characters, press {act} whilst facing them. |
| tutorialJumpThrough | 0xd4330a02 | To jump through a window, press {act}. |
| tutorialClimbThrough | 0x1b39c96d | To climb through a broken window, press {act}. |
| tutorialEnterAim | 0x648ef87a | To enter aiming mode, hold {aim}. |
| tutorialAim | 0x39bbaafc | KB: To aim, move the mouse. |
| | | Pad: To aim, use the left stick. |
| tutorialFire | 0x1a91590b | To fire a weapon, press {fire} while in aiming mode. |
| tutorialExitKnife | 0x219c5bac | To exit knife aiming mode, press {knife}. |
| tutorialReload | 0xe0338f3c | To reload a weapon quickly, press {reload}. |
| mission1_Tap_Hint, line 2 | 0x8c2df0e5 | KB: If you want to make a quick turn, press Shift + S when you don't have a weapon readied. |
| | | Pad: If you want to make a quick turn, press down on the D-pad when you don't have a weapon readied. |
| staff area cutscene3 | 0x38f637d7 | KB: Press the key shown on each circle! |
| | | Pad: Press the direction on each circle! |

"Hold" for aiming: letting go lowers the gun and brings this hint back.

### French (check by a native speaker)

| Script name | New text |
|---|---|
| tutorialMove1 | KB: Pour faire avancer ou reculer Leon, appuyez sur les flèches haut ou bas. |
| | Pad: Pour faire avancer ou reculer Leon, poussez le stick gauche vers le haut ou le bas. |
| tutorialMove2 | KB: Pour faire pivoter Leon, appuyez sur les flèches gauche ou droite. |
| | Pad: Pour faire pivoter Leon, poussez le stick gauche vers la gauche ou la droite. |
| tutorialDoor | Pour ouvrir une porte, appuyez sur {act}. Pour l'ouvrir d'un coup de pied, appuyez de nouveau sur {act} pendant qu'elle s'ouvre. |
| tutorialLadder | En face d'une échelle, appuyez sur {act} pour grimper. |
| tutorialEdge | Pour sauter d'un rebord, appuyez sur {act}. |
| tutorialPickup | Pour ramasser un objet, appuyez sur {act} lorsque Leon se tient directement dessus. |
| tutorialTalk | Pour parler au Marchand et aux autres personnages, appuyez sur {act} en leur faisant face. |
| tutorialJumpThrough | Pour sauter à travers une fenêtre, appuyez sur {act}. |
| tutorialClimbThrough | Pour passer à travers une fenêtre cassée, appuyez sur {act}. |
| tutorialEnterAim | Pour passer en mode de visée, maintenez {aim} enfoncé. |
| tutorialAim | KB: Pour viser, déplacez la souris. |
| | Pad: Pour viser, utilisez le stick gauche. |
| tutorialFire | Pour tirer avec une arme, appuyez sur {fire} en mode de visée. |
| tutorialExitKnife | Pour sortir du mode de visée du couteau, appuyez sur {knife}. |
| tutorialReload | Pour recharger rapidement votre arme, appuyez sur {reload}. |
| mission1_Tap_Hint, line 2 | KB: Pour exécuter un demi-tour rapide, appuyez sur Shift + S quand vous n'êtes pas en mode de visée. |
| | Pad: Pour exécuter un demi-tour rapide, appuyez sur le bas de la croix directionnelle quand vous n'êtes pas en mode de visée. |
| staff area cutscene3 | KB: Appuyez sur la touche affichée ! |
| | Pad: Appuyez sur la direction affichée ! |

### German (check by a native speaker)

| Script name | New text |
|---|---|
| tutorialMove1 | KB: Um Leon vorwärts oder rückwärts zu bewegen, drücke W oder S. |
| | Pad: Um Leon vorwärts oder rückwärts zu bewegen, bewege den linken Stick nach oben oder unten. |
| tutorialMove2 | KB: Um Leon auf der Stelle zu drehen, drücke A oder D. |
| | Pad: Um Leon auf der Stelle zu drehen, bewege den linken Stick nach links oder rechts. |
| tutorialDoor | Um eine Tür zu öffnen, drücke {act}. Um sie aufzutreten, drücke {act} erneut, während sie aufschwingt. |
| tutorialLadder | Um eine Leiter hinaufzuklettern, stell dich davor und drücke {act}. |
| tutorialEdge | Um dich von einer erhöhten Kante fallen zu lassen, drücke {act}. |
| tutorialPickup | Um einen Gegenstand aufzunehmen, drücke {act}, wenn Leon direkt darauf steht. |
| tutorialTalk | Um mit dem Händler oder anderen Charakteren zu sprechen, sieh sie an und drücke {act}. |
| tutorialJumpThrough | Um durch ein Fenster zu springen, drücke {act}. |
| tutorialClimbThrough | Um durch ein zerbrochenes Fenster zu klettern, drücke {act}. |
| tutorialEnterAim | Um in den Zielmodus zu wechseln, halte {aim} gedrückt. |
| tutorialAim | KB: Um zu zielen, bewege die Maus. |
| | Pad: Um zu zielen, benutze den linken Stick. |
| tutorialFire | Um eine Waffe abzufeuern, drücke im Zielmodus {fire}. |
| tutorialExitKnife | Um den Messerzielmodus zu verlassen, drücke {knife}. |
| tutorialReload | Um die Waffe schnell nachzuladen, drücke {reload}. |
| mission1_Tap_Hint, line 2 | KB: Wenn du dich schnell umdrehen willst, drücke Shift + S. (Wenn du keine Waffe bereithältst.) |
| | Pad: Wenn du dich schnell umdrehen willst, drücke auf dem Steuerkreuz nach unten. (Wenn du keine Waffe bereithältst.) |
| staff area cutscene3 | KB: Drücke die angezeigte Taste! |
| | Pad: Drücke die angezeigte Richtung! |

### Italian (check by a native speaker)

| Script name | New text |
|---|---|
| tutorialMove1 | KB: Per muovere Leon in avanti o all'indietro, premi W o S. |
| | Pad: Per muovere Leon in avanti o all'indietro, sposta la levetta sinistra in alto o in basso. |
| tutorialMove2 | KB: Per far girare Leon sul posto, premi A o D. |
| | Pad: Per far girare Leon sul posto, sposta la levetta sinistra a sinistra o a destra. |
| tutorialDoor | Per aprire una porta, premi {act}. Per aprirla con un calcio, premi di nuovo {act} mentre si sta aprendo. |
| tutorialLadder | Di fronte a una scala, premi {act} per salirla. |
| tutorialEdge | Per saltare giù da un piano elevato, premi {act}. |
| tutorialPickup | Per prendere un oggetto, premi {act} quando Leon gli è sopra. |
| tutorialTalk | Per parlare al mercante e agli altri personaggi, premi {act} quando gli sei di fronte. |
| tutorialJumpThrough | Per saltare attraverso una finestra, premi {act}. |
| tutorialClimbThrough | Per passare attraverso una finestra rotta, premi {act}. |
| tutorialEnterAim | Per entrare in modalità di puntamento, tieni premuto {aim}. |
| tutorialAim | KB: Per mirare, muovi il mouse. |
| | Pad: Per mirare, usa la levetta sinistra. |
| tutorialFire | Per sparare, premi {fire} mentre sei in modalità di puntamento. |
| tutorialExitKnife | Per uscire dalla modalità di puntamento con il coltello, premi {knife}. |
| tutorialReload | Per ricaricare rapidamente un'arma, premi {reload}. |
| mission1_Tap_Hint, line 2 | KB: Se vuoi voltarti velocemente, premi Shift + S ad arma non puntata. |
| | Pad: Se vuoi voltarti velocemente, premi giù sulla croce direzionale ad arma non puntata. |
| staff area cutscene3 | KB: Premi il tasto indicato! |
| | Pad: Premi la direzione indicata! |

### Spanish (check by a native speaker)

| Script name | New text |
|---|---|
| tutorialMove1 | KB: Para mover a Leon hacia delante o hacia atrás, pulsa W o S. |
| | Pad: Para mover a Leon hacia delante o hacia atrás, mueve el stick izquierdo hacia arriba o hacia abajo. |
| tutorialMove2 | KB: Para que Leon gire sobre sí mismo, pulsa A o D. |
| | Pad: Para que Leon gire sobre sí mismo, mueve el stick izquierdo a izquierda o a derecha. |
| tutorialDoor | Para abrir una puerta, pulsa {act}. Para abrirla de una patada, pulsa {act} otra vez mientras se abre. |
| tutorialLadder | Cuando estés enfrente de una escalera, pulsa {act} para subir por ella. |
| tutorialEdge | Para dejarte caer desde un borde elevado, pulsa {act}. |
| tutorialPickup | Para recoger un objeto, pulsa {act} mientras Leon está justo encima. |
| tutorialTalk | Para hablar con el Mercader y otros personajes, pulsa {act} estando enfrente de ellos. |
| tutorialJumpThrough | Para saltar a través de una ventana, pulsa {act}. |
| tutorialClimbThrough | Para entrar por una ventana rota, pulsa {act}. |
| tutorialEnterAim | Para apuntar, mantén pulsado {aim}. |
| tutorialAim | KB: Para mover la mira, mueve el ratón. |
| | Pad: Para mover la mira, usa el stick izquierdo. |
| tutorialFire | Para disparar un arma, pulsa {fire} mientras estés apuntando. |
| tutorialExitKnife | Para dejar de apuntar con el cuchillo, pulsa {knife}. |
| tutorialReload | Para recargar tu arma rápidamente, pulsa {reload}. |
| mission1_Tap_Hint, line 2 | KB: Si quieres dar un giro rápido, pulsa Shift + S cuando no estés apuntando. |
| | Pad: Si quieres dar un giro rápido, pulsa abajo en la cruceta cuando no estés apuntando. |
| staff area cutscene3 | KB: ¡Pulsa la tecla indicada! |
| | Pad: ¡Pulsa la dirección indicada! |

Least sure: the PlayStation button names in German, Italian and Spanish; "croce direzionale"; "cruceta"; "levetta".

**Room:** hints at most 5 lines (as the game's longest today), the radio 9, the cutscene 2. By letter count all fit; the build measures
them. One that doesn't fit is reported with a shorter wording, never made smaller.

## 4. What else is on screen

- **The port's prompt.** Door, ladder, edge, item, talk and both windows also show the game's icon low in the middle with label and key.
  Keep both: the hint explains once, the prompt reminds each time. They are far apart (hint above y 95, prompt from y 230).
- **Scheme notice** (top left, 4 to about 170 wide, 2.5 s and a fade). It never moves and is drawn over the hint, as today; the hint never
  covers it. The hint stays until the player has done what it says, so it is readable afterwards.
- **"?" with F1 / View, health and ammo:** the panel stays at x 70 to 398, between them. Its width must not change.
- **F1 picture:** no key changes, so no change there. While it is up, the hint is as today.
- **Case full screen:** hides the hint; unchanged. **Achievement notice:** low on the screen, no clash.
- **Cutscene circles:** the up circle overlaps the hint panel today; unchanged.

## 5. Changing device

- **Hints:** the words change at the next look-up (a few frames), together with the prompt and the notice. The hint does not start again
  and its progress is kept. Going from one controller kind to another does the same.
- **A controller unplugged:** the keyboard's words, as the prompts do.
- **Radio line:** the device in use when its page opens. A change on that page does not reword it; accepted, it is one page.
- **Cutscene line:** it comes three times; each time takes the device in use then. If it can change while up, good; not required.
- Focus loss, the phone and pause change nothing: the hint comes back in the words of the device then in use.

## 6. The radio and cutscene lines: is there a voice?

Not known: nothing in the project's notes says whether the radio line is spoken. The cutscene line is an instruction on the picture, beside
the subtitle, so a voice is unlikely. The developer checks both (does a sound start with that page or text?) and says so in the report.
Either way the text changes: a wrong instruction is worse than a line that differs from its voice. A voice is never cut or muted. If the
voice does say to touch or slide, tell the user before the build is called done.

## 7. Behaviour to check in the build (not wording)

1. **tutorialAim with the mouse.** The mouse writes the aim angles directly (`aim.rs`), not through the game's pad, and no code tells the
   tutorial. If moving the mouse does not end this hint, the new text would be a trap: make mouse aiming (and the Deck's trackpad) count as
   the pad's aiming does. Do not name W A S D instead.
2. **tutorialReload** must end on R / X. With a full clip reload does nothing (as in the game): note what the hint does then.
3. **tutorialExitKnife** must end when F / LB puts the knife away.
4. **tutorialMove1 / 2** must end with keys, arrows and stick.
5. The game's font must have "+" (Shift + S). If not: "Shift and S" and the same in each language.

## 8. How a developer checks it

Hidden and muted, one instance at a time, on a copy of the save folder, files in `temp/tutorial-texts/`. Never commit.

| Where (chapter 1) | Texts |
|---|---|
| New game, after the first radio call | Move1, then Move2 |
| First door, ladder, ledge, item, person and window in reach after it | Door, Ladder, Edge, Pickup, Talk, JumpThrough, ClimbThrough |
| First zombie | EnterAim, Aim, Fire; ExitKnife by drawing the knife instead |
| After the radio call that follows it | Reload |
| The trigger "Double_Tap_Hint" | the radio line (second of four) |
| Staff area, cutscene3 | the cutscene line, all three times |

1. **All texts, by hand in the panel:** 16 texts x 5 languages x 5 devices (`RED_DEVICE=xbox|ps5|switch|deck`, and the keyboard). One picture
   sheet per language with keyboard and Xbox; the other devices as a list of the final strings plus the longest text of each. Check the
   line counts, the accents, that no {name} is left, and no text runs out of its panel.
2. **In play, English, keyboard and Xbox:** each text at its place. Do exactly what it says; the action must happen and the hint must go.
   Name any place that could not be reached.
3. **Device change while a hint is up:** keyboard, Xbox, keyboard; hint, prompt and notice name the same device. Unplug too.
4. **Language change** in Options, then back in play: the new language's text. Restart and Continue as well.
5. **Unchanged:** the other three radio lines, texts not in the list, Japanese data, level loads, the 60 fps picture.
6. A unit test: every template has all five languages, uses only known names, and each name matches the button `input.rs` reads.

## Rules followed

Names follow the last device (rail rule), Switch by the printed letter, Reload on a button instead of tilting, notice always top left, F1
gameplay keys only and unchanged. **No mock needed:** no new shape, colour or place, only words. Pictures of keys would need one.
