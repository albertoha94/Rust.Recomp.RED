# Handoff: from the RE: Mercenaries VS recomp to an RE4 iOS recomp

Written 2026-12-02 from `Rust.Recomp.ReVS` (branch `release/0.3.2`, version 0.3.2). It sums up what that project
learned about Capcom's iOS engine, how the port is built, what broke and how it was fixed, and what could carry over
to a **Resident Evil 4 (iOS)** recomp.

Read this first:
- **Every address below is from RE:VS 1.10.10** (`Resident_Evil_Mercenaries_VS._1.10.10_ios_4.2.ipa`, first Mach-O
  slice). None of them can be used in RE4. What carries over is the **names, layouts and methods**: find the same
  function in RE4 by its symbol, then check the offsets again.
- "Checked" means checked in RE:VS. Nothing here has been checked on RE4 yet. Section 10 lists what is likely
  to be different.
- Full sources in the ReVS repo: `docs/DEVELOPMENT.md` (every subsystem, with dates), `docs/RESEARCH.md` (engine
  research), `docs/FEATURES.md` (touchHLE patches turned into port code), `out/plans/` (split-screen, 8 players).

---

## 1. Why RE4 should be close

RE:VS is built on RE4 iOS's code base. The symbol table shows it directly: 466 functions are still named `Bio4_*`
(the RE4 iOS framework classes) and sit under the VS game code (`BioVS_*`, `GM_*`). Layers found in RE:VS (from
`build/functions.json`, 15,115 functions in the executable):

| Layer | Prefix | Functions | Likely in RE4 iOS? |
|---|---|---|---|
| RE4 iOS framework | `Bio4_` (FrameWork, ResourceMgr, ResAcvMgr, ResTextSys, Sound, SoundList, Input, Render, DispCtrl, Font, ItemInfo, ItemNode, WeaponNode, AttacheCase, StageInfo, UserData, Resume, Vibrate, CTTask_* screens) | 466 | **Yes: this is RE4's own code** |
| Capcom Touch framework | `CT_` (Application, Render, FrameBuf, Input, File, SoundResource, MoviePlayer...), `CMN_` (GameTaskManager, NormalAcv, HizArchive, Unzip, MemIStream, Timer, Rand), `CGC_` | ~400 | Very likely (maybe an older version) |
| Engine helpers | `rcx::` (font `ImageFont` / `TexFont` / `TextBoard`, `g3d::TexImage`, `snd::CT_SndAdapter30/50`, `tinx` XML, `json`, `util` CSV / SJIS readers) | 493 | Likely, maybe older |
| 3D engine | `mce*` / `_mce*` = **HI Corporation's Mascot Capsule eruption** (`mceLoader`, `mceGraphics3D`, `mceBoneDeformer`, `mceFigure`, `mceTransform`, `mceAppearance`, `mceTexture`...) and Capcom's wrapper `ERP_` (`ERP_Camera`, `ERP_G3D`, `ERP_Prim`, `ERP_CalcMtx`, `ERP_Obj_Fig/Tex/Act`) | 211 + `ERP_` | Very likely: same model formats |
| Menus / layout | `LYT_` (components), `SLYT_`, `LAS_`, `STED_`, `script::` | 844 | Likely in some form (RE4 iOS has touch menus) |
| Match / gameplay | `GM_*` (VS-specific), HUD `GM_CtrlLyt_*` | 2,888 | No: RE4 has its own game code |
| VS app / online | `BioVS_*`, `net::`, `gkcpp::` (GameKit), OpenSSL, Cloudia ads | — | No |
| Bundled libs | old GCC libstdc++ (in the binary), zlib + minizip, OpenSSL | — | libstdc++ / zlib yes |

So the **runtime layer** (OS, ObjC, UIKit, GL, sound, files) and the **engine knowledge** (Bio4 / CT / rcx / mce /
file formats) are the head start. The gameplay hooks (player states, HUD bits, items) are RE:VS's, but RE4's game code
probably descends from the same `Bio4_` sources, so the *names* are worth searching for.

---

## 2. The architecture that worked

Four Rust tools in one workspace, plus a small C runtime. All of them are game-independent; only the generated C
and the maps come from the `.ipa`.

```
.ipa ──revs-analyze functions──► build/*.json (functions, imports, vtables, switches, classes, objc methods,
   │                               code pointers, indirect calls)
   └─revs-analyze recompile────► build/recomp/rc_funcs_NNN.c + rc_table.c   (one C function per ARM function)
                                    │
               revs-check ◄─────────┤  (C vs. dynarmic, function by function, random or recorded inputs)
                                    ▼
               revs-run  ◄── compiles the C in (dev) or loads rc_game.dll (release) + native OS layer
               revs-prepare: release setup on the player's PC (copy .ipa, analyze, recompile, clang → dll, upscale)
```

### Decisions to keep

- **Static recompilation to C, whole functions only.** Each function becomes `rc_f_<addr>(Cpu*)` operating on a
  `Cpu` struct (`r[16]`, NZCV as separate 0/1 words, `ext[64]` VFP words, `fpscr`) and **one flat 4 GiB guest
  block** (guest address `a` = host `m + a`). Pointers stay 32-bit, so every game struct keeps its device layout and
  hooks can read guest memory with plain offsets. A function is translated whole or rejected with a reason; this
  kept failures visible.
- **Calls:** translated → direct C call; OS import stub → `rc_import(cpu, stub, index)`; unknown target →
  `rc_miss(cpu, target)` (looks up the function table; traps if missing). Indirect calls go through a lookup table.
- **Hooks without touching the generated C:** a per-function flag table (`rc_cov`, one entry per 2 bytes of code).
  Bit 2 = "call `rc_trace(cpu, addr)` on entry". `rc_trace` dispatches to the port's modules; returning 1 skips the
  game function (its result is whatever the hook left in r0). `main::add_hook(addr)` sets the flag. This one
  mechanism carried every feature: menu edits, input, colour variants, interpolation, split-screen, records.
- **Check every function against a real ARM CPU** (`revs-check`): runs the original on touchHLE's dynarmic and the C
  on the same registers / memory, compares registers, flags, VFP, and every written page (Windows write watch).
  Random inputs first; then **recorded real inputs** from a patched touchHLE (breakpoint on each translated
  function, record changed pages + CPU state, up to 4 samples per function). Result in RE:VS: 13,438 pass,
  0 differ. Do this from day one; it found the bugs that would have been days of debugging in the running game.
- **Bundled ARM libraries are recompiled with the game**, not replaced: libgcc, libstdc++, SQLite come from
  touchHLE's open-source ARM dylibs, mapped at their own bases (`--base=0x700000`, `0x800000`) and linked like dyld.
  The game inlines old libstdc++ and keeps `std::string` / `std::vector` / `std::map` in guest memory with the
  32-bit layout, so a host C++ library can't replace it.
- **Native OS layer in Rust**, written against guest memory (softfp ABI: r0-r3, then the stack). Unimplemented
  imports are listed in first-use order and return 0 (`--strict` stops instead). Same for ObjC messages with no
  implementation (`-[Class selector]` listed, returns nil). That list is the to-do list.
- **No game content anywhere in the repo or release.** The release ships a runner with no game code; the player's
  PC recompiles their own `.ipa` with a bundled, trimmed clang (llvm-mingw, ~50 MB zipped) into `rc_game.dll`.
  Setup checks the code first and refuses other versions / edited copies. `.gitignore` blocks `*.ipa`, `*.bin`,
  `*.mcms`, `*.mcts`, `*.mcas`, `*.h2z`, `build/`, `out/`. Any port feature that needs game data reads it from the
  player's `.ipa` at run time; shipped tweaks are numbers only (recipes, hashes, offsets).

### Memory map used

| Range | What |
|---|---|
| below `0x0070_0000` | game segments from the Mach-O |
| `0x0070_0000` / `0x0080_0000` | libgcc / libstdc++ (rebased) |
| `0x3642_2000` | SQLite (its own address) |
| `0x4000_0000 .. 0xD000_0000` | guest heap (size-class allocator, 8-byte header per block) |
| `0xD000_0000` | ObjC runtime area (fake class objects for Apple classes) |
| zeroed host block | OS data symbols with no native version |

On Linux / macOS the 4 GiB is one `mmap(MAP_NORESERVE)`.

---

## 3. Recompiler: lessons and traps

Function discovery (`revs-analyze functions`):
- Starts come from the symbol table, `bl` / `blx` targets and ARM prologues. That missed **functions reached only
  through pointers**: leaf float helpers in tables, and qsort comparators in a literal pool. Fix: accept a pointer as
  a start when the code before it ends (maybe followed by its literal pool) and the target begins with an
  unconditional instruction; for literal-pool words also require a real return before, no branch into it from its
  function, no landing pad, no `nop`. That found the last 28 functions (12,035 / 12,035).
- **Jump tables:** ARM `add pc` / `ldr pc`, Thumb `tbb` / `tbh`, and Thumb **`mov pc` branch tables** with an
  `addw` / `adr` base (16-bit `adr` too) and `b.w` entries. 309 tables in RE:VS. Translate `mov pc` tables to a C
  `switch` on (reg − table) / 4.
- **SjLj exceptions:** landing pads are extra entry points; record them per function.
- Consistency checks that should all print 0: switch cases outside their function, call / target ARM-Thumb mode
  mismatches, tail calls into the middle of a function.

Instruction set:
- ARM, Thumb-16, Thumb-32. Most Thumb instructions are re-encoded as their ARM twin and share the ARM translator;
  pc-relative forms, IT blocks (translated as one unit), `cbz` / `cbnz`, `tbb` / `tbh`, `mov pc` tables and Thumb
  immediates need their own code.
- Packed extends `sxtb16` / `uxtb16` / `sxtab16` / `uxtab16` showed up only when a match started.
- **VFP** follows ARM with FPSCR = 0 (round to nearest, denormals kept, NaNs propagated, ARM NaN selection order).
  Values held as raw bits so NaN payloads survive.
- **NEON**: RE:VS only uses `vadd` / `vsub` / `vmul.f32` on d registers, with NEON's own rules (flush denormals,
  default NaN). RE4 (older, armv6 build likely) may use none.
- Compile the C with **`-ffp-contract=off`**: fused multiply-add on ARM hosts (Apple Silicon) changes results and
  makes networked games drift between machines.
- A loop guard (`budget` of backward branches) stops runaway code in the checker; the runner does without it.

**libgcc's hand-written ARM translates wrong.** `__udivdi3` calls libgcc's own `__udivsi3` directly, and that
hand-written routine gave wrong results, so `mach_absolute_time / x` read ~49 days and went backwards: match
timers never fired, the match "started" but input never turned on. Fix: `__udivdi3`, `__divdi3`, `__umoddi3`,
`__moddi3` (and the other integer division / soft-float helpers) run natively (`os::OVERRIDE`), also when libgcc
calls them itself. **Do this first in RE4.**

---

## 4. Native layer: what the engine needs from iOS

371 imported OS functions in RE:VS. Files in `tools/revs-run/src/` that are game-independent and can be copied
almost as they are:

| File | What it does | Notes for RE4 |
|---|---|---|
| `objc.rs` | ObjC runtime on the game's own ObjC2 metadata in guest memory. Each linked Apple class (`_OBJC_CLASS_$_UIView`) gets a real 32-bit class object at 0xD0000000; selectors uniqued by name; `objc_msgSend` walks the game's methods / categories first, then native ones | Same |
| `uikit.rs` | UIApplicationMain → reads `NSMainNibFile`, loads the **NIBArchive** nib like UIKit (`initWithCoder:` via a native decoder, outlets by setter or ivar), sends the delegate's launch message; UIView / UIWindow / UIViewController, CAEAGLLayer, EAGLContext (ES1 only), NSTimer, NSRunLoop, NSNotificationCenter, NSNumber, NSDictionary... Run loop fires due timers: the game's `-[Bio4AppView onTick]` | **`Bio4AppView` is RE4's class name**: expect the same tick |
| `nsfile.rs`, `fs.rs` | iOS sandbox: `HOME/<App>.app` read straight from the .ipa (nothing extracted), `Documents` / `Library` / `tmp` in the port's own folder. POSIX + stdio share one fd table; `FILE` is Darwin's layout (fd at +14). NSBundle, NSFileManager, NSFileHandle, NSData, NSString path methods, `NSSearchPathForDirectoriesInDomains` | Same |
| `audio.rs` | SFX: the game opens one **RemoteIO AudioUnit** and mixes in its own render callback; the port pulls two buffers at the hardware rate into an SDL queue (44.1 kHz stereo). Music: **AVAudioPlayer** with MP3, decoded by symphonia | `rcx::snd::CT_SndAdapter30/50` and `OutputCallback_OS30/50`: same path expected. touchHLE's SFX crackle was a byte-order bug, not the game |
| `gles/` + `gfx.rs` | touchHLE's OpenGL ES 1.1 on desktop GL 2.1 (MPL-2.0, copied unchanged), PVRTC via Imagination's `PVRTDecompress` (MIT). `gfx.rs` connects the game's GL imports, gives iPod touch GL strings, presents the 320x480 renderbuffer rotated per `UIInterfaceOrientation` | See section 6 |
| `touch.rs`, `input.rs` | Multi-touch (16 fingers, each a UITouch, sent as `touchesBegan/Moved/Ended:withEvent:` with an NSSet); clicks mapped back through the rotation and the letterbox | Same idea; mappings are game-specific |
| `net.rs` | Offline: `SCNetworkReachability` refs with flags 0, `socket` / `connect` fail, `select` reports nothing, `inet_pton` / `inet_aton` work, `CFArrayCreateMutable` → NSMutableArray. **`socket` must fail, not return 0**: OpenSSL's `RAND_query_egd_bytes` would read stdin | RE4 has no online mode, maybe fewer calls |
| `os.rs` | Heap, libc, time (`gettimeofday`, `localtime_r`, `gmtime_r` as UTC), division overrides | Same |
| `window.rs` | SDL2 window, borderless full screen at desktop size, Alt+Enter, 3:2 letterbox (`window::fit`) | Same |
| `watchdog*.rs` | `--watchdog=N`: stops a stuck run and names the last OS calls, the host function the main thread is in (Windows sampler), the UI log, the timers | Same |
| `import.rs` | Copies a touchHLE save into the port | Same |
| `gamekit.rs` | Own GKSession compatible with touchHLE's (UDP discovery 41794-41801, TCP frames). Needed `-[NSString longLongValue]` (64-bit peer IDs) | Only if RE4 uses GameKit (it doesn't, as far as known) |

Saves: the game writes them itself (RE:VS: `Documents/savevs7.dat` + `cloudiaDatabase.db`); touchHLE's preference
plist was empty. The port's save is byte-compatible with touchHLE's.

---

## 5. Engine knowledge (names to search for in RE4)

### Main loop
- `-[Bio4AppView onTick]` (NSTimer) → `CT_Application::Render()` **once per game step, 20 steps a second**. The game
  logic counts steps, not time.
- Some **step logic lives in drawing code**: `GM_MisConduct::Draw` consumes the step's event (sets it to −1 after
  passing it to the action button and message window); `SetItemInfo` is another. If you draw extra frames, those
  calls must be skipped or fed the saved event, or prompts vanish / flash.

### 3D engine (Mascot Capsule eruption + ERP_)
- Camera: the view matrix is built during the step (`GM_CtrlMain_Camera::Main`) but handed to the engine only while
  drawing: `ERP_Camera::Set_G3D()` → `_mceGraphics3D_setCamera(g3d, camera, transform*)` (the eye at camera +0x74).
- Models: every draw goes through `_mceGraphics3D_drawFigure(g3d, figure, transform*, flags)` with a world-space
  transform built while drawing (via `GM_Element_Model::Draw` / `Direct_Draw`).
- **Transform** (`tagTransform`): 16 floats = three axis vectors of 4 floats (length = scale), position at floats
  12-14 (+0x30; `ERP_CalcMtx::Set_Translate`).
- Animation: `_mceAnimatable_setFrame(anim, float)` and `_mceActionController_setFrameAll(ctrl, float, ...)`,
  frame advances 1.0 per step (animations authored at 20 fps).
- **Skinning is on the CPU** (`_mceBoneDeformer_transPoints` etc.). The GL matrix-palette path
  (`_hwalDrawMP_ES1`) was never called in RE:VS, so touchHLE's missing matrix palette didn't matter. **Check this
  in RE4**: if RE4 uses the GL path, `glMatrixIndexPointerOES` / `glWeightPointerOES` / `GL_MATRIX_PALETTE_OES` need
  a real implementation (CPU fallback in the GL layer, or a shader).
- Per-model colour: `GM_ObjBase::Set_MdlColor` / `Set_MdlBaseColor` → `_mceAppearance_setColor` (R, G, B, A floats
  at appearance +0xac..+0xb8). `ERP_Prim::Set_PolColor` for primitives (the laser beam).
- Texture creation: `__mceTexture_createGLTexture` → `_hwalCreateTexture_ES1`, which calls `glGetError` right
  after `glGenTextures` and **gives up on any pending error** (see bug list).
- The game uploads level 0 only (no mipmaps) and **re-sets texture filters on every draw**: LINEAR on 3D, NEAREST on
  most 2D.

### File formats (all little-endian, packed)

| Format | Layout |
|---|---|
| `Acv_*.bin` archive (`CMN_NormalAcv`, `Bio4_ResAcvMgr`) | u32 count, u32 names offset, u32 data offset, then count × (name start, length), count × (data start, size) |
| `.mcts` texture list | u32 count, (count+1) × u32 offsets (last = end), then `MCT_` entries |
| `MCT_` texture | byte 11 format flags (not reliable), u16 width at 0x22, u16 height at 0x24, data from 42 to end − 2 bytes (3D) or to the end (2D in `Acv_Tex.bin`). Format from the data size: w·h/2 PVRTC 4bpp, w·h/4 PVRTC 2bpp, w·h + 512 / 768 / 1024 = 8-bit palette (RGB565 / RGB8 / RGBA8) before the indices; 2D also plain RGBA8 / RGB8 |
| `.mcms` model (`MCM_`, read by `mceLoader.c` `__readModelData`) | u32 count, (count+1) offsets, `MCM_` blocks: "MCM_" u32 u8 u8[3], then 12 classes each `u16 count, objects`; object = u32 size, u32, u32 id, u32 user, body. VertexBuffer: u8 lzw, u32, 8 × (u16 count, u8 type, u8 comps), f32 uv scale, f32[3] uv offset, f32[4], arrays (slot 0 positions f32×3, slot 5 UVs i16×2 = v·scale + offset). IndexBuffer: u8 lzw, u32, u8 type (4 = triangle list), u8, i16, i16 segments, i16 count, u32 material, u32, segment lengths, u16 indices. BoneDeformer: per position u8 n, u8 copies, f32 weight[n], u8 slot[n] (a position is shared by `copies` consecutive vertices split by UV seams). TransformTree: per node i16 parent, 3 axes, translation, scale, u8, angle limits, damping. Mesh bound with the hips at the origin |
| `.mcas` | animations (not decoded yet) |
| `*.h2z` | compressed packs (`common.h2z` holds the 218 `.blyt` layouts; game probes `3d_*.h2z` that aren't in the .ipa: harmless) |
| `.blyt` | layout trees of `LYT_` components (class id per record, below) |

A `.glb` exporter / model-patch system for `.mcms` exists, parked in the ReVS repo as
`out/patches/model-patch-system.patch` (`model.rs`, `modpatch.rs`): a ready starting point for RE4 model work.

### Menus: the LYT component system
Every screen is a tree of `LYT_CmpProduct` parts. Part layout (RE:VS): +0x08 node (node +0x30 = name), +0x0c
children, +0x18 count, +0x3c x, y, w, h, +0x4c alpha, +0x50 enabled, +0x51 visible. Button class from vtable slot
12 (`doMsgProc`). Component ids: 0 Image, 1 String, 2 FillRect, 3 Panel, 4 Group, 5 Layout, 6 Button, 7
ActionButton, 8 VirtualPad, 9 Counter, 10 Switch, 11 Slider, 12 SliderButton, 13 TableView, 15 ToggleButton, 16
InputPanel, 17 TableViewItem, 19 PushButton (14 / 18 PageControl unused). Buttons have `Wait` / `Press` picture
children. Images point at a sheet (+0x90) and area (+0x98..+0xa4).

**The trick that made controller support clean:** hook `LYT_CmpProduct::Draw` (gets each visible root every frame),
walk the tree, and you know every button on screen, its name, rect and state. From that: a D-pad selection box,
"press the selected button" (touch at its centre), screen detection by button / root names (`Sub_lytScore#` =
gameplay, `Sub_lytAC` = inventory), hiding / moving / disabling parts before they draw. No pixel probes. Walk each
layout **once per presented frame** (with extra frames, a layout drawn several times per step made the button list
look like a new screen).

`LYT_Cmp_VirtualPad::_Set_InputPoint` clamps the finger to +0xb8 (45 points) from the centre and calls an axis
"strong" only from +0xb4 − 1 (44 points): stick-to-touch mapping must reach that for full speed.

### Other engine pieces
- **Text:** `Bio4_ResTextSys::Get_Game(id)`: text = [this+8] + [[this+4] + id·48 + lang·4]; `Get_HowtoInfo`
  similar (+0x58 / +0x5c). Language at this+0x8c. Text is UTF-16; fix strings in place at the same length.
- **Fonts:** `rcx::font::ImageFont`: +0x14 char height, +0x30 / +0x34 cell w / h, +0x38 / +0x3c image w / h,
  +0x444 / +0x448 glyph table (8 bytes, sorted: u16 code, u8 x offset, u8 width, u16 column, u16 row). Hook
  `ImageFont::FindGlyph` to find it; the port then draws its own UI text in the game's font.
- **Sound effects:** `Bio4_Sound::PlaySE(sound_obj, id, volume)`. The game prints its sound names at start.
- **Items:** `Bio4_ItemParam` (0x14 bytes: +0 index, +2 id, +0xc type, 0 weapon / 2 healing, +0xd sub, +0xe 1 for
  grenades), `Bio4_ItemInfo::GetHealing` (table of 4-byte entries by sub, +2 amount, −1 = full), `Bio4_ItemNode`
  (0x2c-byte linked slots: prev, next, item, count), attaché case (`BioVS_GameAttacheCase`, derived from
  `Bio4_AttacheCase`). RE4's inventory is likely the original of all of these.
- **Settings:** `Bio4_UserData` / `BioVS_UserData` static object, small byte fields (RE:VS: +6 icon transparency,
  +7 shake sensitivity).
- **Controller settings screens** are `Bio4_CTTask_ControllerSettingA/B`, `ControllerTop`, `ControllerPreview`:
  RE4's touch-control screens; likely the ones to simplify or hide once a real controller is supported.

---

## 6. Bugs that cost the most time (check these early in RE4)

1. **Integer division in libgcc** (section 3): wrong clock → timers and events never fire.
2. **A stray GL error kills textures.** The port's present called `glPopAttrib`, the desktop driver raised
   `GL_INVALID_OPERATION`, it stayed pending, and `_hwalCreateTexture_ES1` saw it after `glGenTextures` and failed:
   Chris's body was never drawn. Present must leave no GL error of its own (clear it, but keep any error the game
   left for the game's next `glGetError`). `REVS_GLERR=1` logs each game GL call that errors.
3. **Texture names are reused** (3D models get names of deleted 2D images). Per-name state you add (enlarged,
   mipmapped) must be dropped on `glDeleteTextures` and on any new upload, or a mipmap filter on a texture with no
   mipmaps makes it incomplete: draws white.
4. **Screenshots / readback:** read the back buffer before the swap; the front buffer after a swap is undefined
   (Mesa on Wayland gave garbage).
5. **Upload source addresses change between matches** (second match uploads outfits from another buffer). Matching
   textures to owners by pixel address needs a fallback (n-th upload = n-th character created).
6. Missing Foundation methods fail quietly: `-[NSString longLongValue]` missing made every peer ID 0. Watch the
   "no implementation" list.
7. Keys held across a screen change pressed things on the new screen (Esc closing the inventory opened pause):
   ignore keys already down when the layout changes until released.
8. Real speed vs. emulator speed changes scripted test timing: re-derive frame numbers after big fixes.

---

## 7. Improvements built on top, and how (reusable recipes)

| Feature | How it works | Effort to bring to RE4 |
|---|---|---|
| **60 fps** without touching game speed (`interp.rs`) | Game steps at 20 Hz; after each step draw 1-2 extra `Render()` calls. Hook `setCamera`, `drawFigure`, `setFrame`, `setFrameAll`: point the argument at a **blended copy** of the matrix / frame (never write the game's own). Key each model by its caller. Skip blending for things placed from an already-blended holder (held weapons, laser dot, effects) or they jitter. Skip step-logic-in-draw calls on extra frames. Modes: delay (one step behind, always right) or predict | Medium: same engine calls |
| **High render scale** (`gfx.rs`) | Render into a framebuffer N × 480x320; scale `glViewport` / `glScissor` up and the renderbuffer size the game reads back down. Default from the screen height / 320 (1080p = 4). Supersampling also made anisotropic filtering pointless | Small |
| **Texture replacement by hash** (`textures.rs`) | Hash each upload (format, size, data) → `textures/load/<hash>*.png` replaces it (any size; LINEAR + mipmaps). `--dump-textures` saves uploads; `--extract-textures` reads every `MCT_` from the archives without playing (PVRTC decoded to RGBA, transparent texels bled from neighbours so upscalers leave no fringes) | Small: same formats |
| **Built-in upscaler** | For 2D images in a hash list: Lanczos-2 kernel stretched along the local edge (structure tensor), clamped to the 2×2 neighbourhood, premultiplied alpha, then a clamped unsharp mask. ~0.18 s per 512² image | Copy as is |
| **AI upscaling at setup** (`esrgan.rs`) | Bundled `realesrgan-ncnn-vulkan` (x4plus / x4plus-anime) run by `revs-prepare` on the player's own images; falls back to the built-in path without Vulkan | Copy as is |
| **Outfit colour variants** (`recolor.rs`, `tools/colors.json`) | Recipes (numbers only): per character the outfit texture hash, masks (rects, polygons, ellipses, HSV limits), gray base, HLS colourize per colour. Applied when the outfit is uploaded. Owner found by hooking the character-create calls and the texture-entry call (`GM_Element_MdlTbl::Entry_ErpTex`) | Medium |
| **Controller / keyboard** | Gameplay: don't fake touches; OR the HUD's input bits into the input object at the start of the player's step (RE:VS `GM_CtrlLyt_Input` +0x24 press / +0x28 held; bits 0x80 gun, 0x10 lower, 0x20 event, 0x100 knife, 0x200 scope, 0x3000 reload, 0x4000-0x20000 double flicks). Menus: the LYT walk (section 5). Track the player state via the state-change function (`_Change_State`) | Medium: find RE4's equivalents |
| **UI on top of the game** | Port-drawn shapes (`gfx.rs` `Ui`: polys by ear clipping, labels in the game's font, icons from game sheets by GL name): actions bar, selection box, pointer, control-scheme notices, controls picture | Copy the drawing code |
| **Menu edits** | Before a root draws: remove parts (enabled = visible = 0 and touch rects off screen), move parts, repoint an image part at a free area of its sheet (title "Press any key", credit line) | Small |
| **Split-screen** (`split.rs`) | One process per player (one guest memory per process), children render off-screen and pass BGRA frames through named shared memory; player 1 composes and routes controller events to children's stdin | Only if RE4 gets a multiplayer mode |
| **Release pipeline** | `revs-prepare` + RecompLauncher manifest (`settings` → args, one `prepare` step with `done` markers) + GitHub Actions on `v*` tags | Copy and rename |

---

## 8. Debugging switches worth copying

| Switch | Use |
|---|---|
| `--watchdog=N`, `REVS_PROFILE=N` | Stop a stuck run, name the last OS calls and host / game function |
| `REVS_TRACE_FN=0xA,0xB` (+ `REVS_TRACE_FROM`, `_VEC`, `_MTX`) | Print each call of chosen game functions with r0-r3, lr, and pointed-to vectors / matrices |
| `REVS_WATCH=EXPR` | Print a guest value when it changes (`0xADDR`, `*0xADDR+0xOFF`, `b:` byte) |
| `RC_WATCH` build (`REVS_WATCH_BUILD=1`, branch `eight-players-0.4`) | Range check on every game memory access + shadow call stack: find every function that touches a struct |
| `--coverage=FILE` | Game functions that ran (find the code behind a screen) |
| `--dump=F:FILE` | Guest memory snapshot after frame F |
| `REVS_RENDER_DIFF=F` | What one extra `Render()` writes (find logic in draw code) |
| `REVS_GLDEBUG`, `REVS_GLERR`, `REVS_TEXLOG` | GL draws with screen positions, GL errors, every texture upload / parameter |
| `REVS_LYT=1/2`, `REVS_BTNLOG` | Layout trees, buttons, pictures on screen |
| `--tap`, `--hold`, `--key=F1-F2:NAME`, `Pad:a`, `Axis:leftx=0.8`, `--frames`, `--screenshot`, `--shots` | Fully scripted test runs with screenshots. Always look at the screenshots, not only logs |
| `REVS_GAMEOUT_LINES=N` | Show the game's own printf output (sound names etc.) |

`out/research8/*.py` (ReVS): scripts to scan compares per class, print a recompiled function, read the image, sweep
static access patterns. Handy for "where is the limit of N built in" questions.

---

## 9. Order that worked (and would for RE4)

1. Function map + consistency checks at 0. Recompile leaf functions, then all.
2. `revs-check` against dynarmic: random inputs, then recordings from touchHLE.
3. Native runner: link like dyld, static initialisers, `main`. Native division helpers. Implement imports in
   first-use order until the title screen draws.
4. Files from the .ipa, sound, touch, saves (compatible with touchHLE's).
5. Play a full level by script (taps / keys + screenshots). Compare with touchHLE whenever something looks off.
6. Then quality: render scale, 60 fps, texture pipeline, controller, menus.
7. Release split (no game code) as soon as there is something to share.

---

## 10. What is probably different in RE4 iOS (check first)

- **Older binary.** RE4 iOS came out in 2009 (iPhone OS 3). Expect armv6 (maybe armv6 + armv7 fat binary: pick
  one slice and keep all addresses on it), possibly no Thumb-2 / NEON, maybe more ARM-mode code, softfp VFP. Older
  `CT_` / `rcx::` versions (`CT_SndAdapter30`, `OutputCallback_OS30` are the OS 3 paths).
- **Different OS calls.** Older UIKit (no blocks, maybe `MPMoviePlayerController` for FMVs, older audio session API).
  Use the first-use list from the runner.
- **Matrix palette skinning** may be the GL path in RE4 (RE:VS skins on the CPU). Check for
  `glMatrixIndexPointerOES` / `glWeightPointerOES` calls early: touchHLE's GL layer doesn't do them.
- **Movies:** RE4 has cutscene FMVs (RE:VS's movie players were dropped). Needs a native video decoder or skip.
- **No GameKit / online / OpenSSL** expected: the network layer can be mostly stubs.
- **Real-time step rate** may differ from 20 Hz: measure `onTick` before writing interpolation.
- **Version pinning:** pick one RE4 version, hash its code in setup, refuse others (RE:VS: 1.10.10 only).
- touchHLE compatibility of RE4: if RE4 runs in touchHLE, its recorder (`tools/record`) and dynarmic checker work
  as they are; if not, random-input checking still works.

---

## 11. File map: copy, adapt, or leave

| Copy (game-independent) | Adapt (engine-shared, new addresses) | Leave (RE:VS gameplay) |
|---|---|---|
| `tools/revs-analyze/*` (macho, ipa, code, recomp, recomp_thumb, objc, data, subsystems: rename groups) | `interp.rs` (mce / ERP hooks) | `player.rs`, `actions.rs`, `controls.rs` (RE:VS controls) |
| `tools/revs-check/*` (`rc_cpu.h`, `rc_runtime.c`) | `lyt.rs` (LYT walk; screen names differ) | `colorui.rs`, `records.rs`, `laser.rs` |
| `revs-run`: `objc.rs`, `uikit.rs`, `nsfile.rs`, `fs.rs`, `os.rs`, `audio.rs`, `gles/`, `window.rs`, `touch.rs`, `watchdog*.rs`, `game.rs` (DLL loader), `esrgan.rs`, `import.rs` | `mcts.rs` (archive names), `textures.rs` (hash lists), `font.rs`, `tweaks.rs`, `recolor.rs` (engine part), `input.rs` (menu side) | `split.rs`, `autonav.rs`, `gamekit.rs`, `net.rs` details |
| `tools/revs-prepare`, `tools/release/*`, `.github/workflows/release.yml` | `notice.rs`, `gfx.rs` (present, UI drawing) | `tools/colors.json`, `tools/textures.txt` |
| `vendor/PVRTDecompress` | `main.rs` (hook dispatch, memory map, run loop) | |

Licences to carry: `gles/` is touchHLE's (MPL-2.0, keep headers); PVRTDecompress MIT; touchHLE's ARM dylibs come
with their own licences; the rest of ReVS is MIT.
