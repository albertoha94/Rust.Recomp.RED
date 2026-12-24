//! The program files the runner loads, as `recomp/images.json` lists them:
//! the game (its .ipa) and the two libraries.
//!
//! The setup keeps its own copies in the build folder (`game.ipa`,
//! `dylibs/<name>`), but up to 1.3.3 on Windows it wrote down where they were
//! instead of paths relative to that folder: once a player moved or renamed
//! the folder, the game stopped at the start (issue #4). Those lists stay on
//! the players' disks, so the runner looks for the copies itself:
//!
//! - **a setup's list** (all of its files were in one folder, as `game.ipa`
//!   and `dylibs/<name>`): the build folder's own copy first, so a copied or
//!   moved install never depends on the old folder; then the path written down;
//! - **a developer's list** (the .ipa anywhere): the path written down first,
//!   then the build folder's copy.

use std::path::{Path, PathBuf};

/// One image to load.
#[derive(Debug, PartialEq)]
pub struct Image {
    pub path: PathBuf,
    /// Where it loads (None: its own address).
    pub base: Option<u32>,
}

/// The images to load, the game first; a message for the player if the list
/// or one of the files is missing.
pub fn list(build: &Path) -> Result<Vec<Image>, String> {
    let file = build.join("recomp").join("images.json");
    let bad = |e: &dyn std::fmt::Display| format!("{}: {e} (the game isn't set up: run red-prepare, or `red-analyze recompile` in a developer's build)", file.display());
    let text = std::fs::read_to_string(&file).map_err(|e| bad(&e))?;
    let list: Vec<serde_json::Value> = serde_json::from_str(&text).map_err(|e| bad(&e))?;
    let stored: Vec<&str> = list.iter().filter_map(|im| im["path"].as_str()).collect();
    if stored.is_empty() || stored.len() != list.len() {
        return Err(bad(&"no images in it"));
    }
    let setup = by_setup(&stored);
    let mut images = Vec::new();
    for (k, (im, &path)) in list.iter().zip(&stored).enumerate() {
        let own = build.join(own_name(k, path));
        let written = build.join(path);
        let tries = if setup { [&own, &written] } else { [&written, &own] };
        let found = tries.into_iter().find(|p| p.exists()).ok_or_else(|| missing(k, &own))?;
        let base = im["base"].as_str().and_then(|b| u32::from_str_radix(b.trim_start_matches("0x"), 16).ok());
        images.push(Image { path: found.clone(), base });
    }
    Ok(images)
}

/// Folder and file name, whichever system wrote the path (`\\?\D:\a\game.ipa`).
fn split(path: &str) -> (&str, &str) {
    path.rsplit_once(['/', '\\']).unwrap_or(("", path))
}

/// The name of image `k`'s copy in a build folder.
fn own_name(k: usize, path: &str) -> String {
    if k == 0 { "game.ipa".into() } else { format!("dylibs/{}", split(path).1) }
}

/// red-prepare laid these files out: `game.ipa` and `dylibs/<name>` in one folder.
fn by_setup(stored: &[&str]) -> bool {
    let (root, game) = split(stored[0]);
    game == "game.ipa"
        && stored[1..].iter().all(|p| {
            let (dir, _) = split(p);
            split(dir) == (root, "dylibs")
        })
}

fn missing(k: usize, own: &Path) -> String {
    if k == 0 {
        format!("{} is missing: put your copy of the game back there under that name, or run the setup (red-prepare) again with your .ipa", own.display())
    } else {
        format!("{} is missing: copy it from the release's dylibs folder, or run the setup (red-prepare) again", own.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A build folder of its own with an images.json and the files named.
    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str, files: &[&str]) -> Dir {
            // A space and letters of other alphabets, as in a player's folder.
            let d = std::env::temp_dir().join(format!("red-run images {name} Игры ゲーム {}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            for f in files {
                let p = d.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, "x").unwrap();
            }
            Dir(d)
        }
        fn images(&self, game: &str, lib: &str) {
            std::fs::create_dir_all(self.0.join("recomp")).unwrap();
            let v = serde_json::json!([{ "path": game, "base": null }, { "path": lib, "base": "0x700000" }]);
            std::fs::write(self.0.join("recomp/images.json"), v.to_string()).unwrap();
        }
        fn at(&self, f: &str) -> String {
            self.0.join(f).to_str().unwrap().into()
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    const SETUP: [&str; 2] = ["game.ipa", "dylibs/libgcc_s.1.dylib"];

    #[test]
    fn a_moved_setup_uses_its_own_copies() {
        // The old folder is gone (the paths as 1.0.0 to 1.3.3 wrote them).
        let d = Dir::new("moved", &SETUP);
        d.images(r"\\?\C:\gone\game\game.ipa", r"\\?\C:\gone\game\dylibs\libgcc_s.1.dylib");
        let own = vec![Image { path: d.0.join(SETUP[0]), base: None }, Image { path: d.0.join(SETUP[1]), base: Some(0x70_0000) }];
        assert_eq!(list(&d.0).unwrap(), own);
        // It is still there: the new folder's copies all the same.
        let old = Dir::new("old", &SETUP);
        d.images(&old.at(SETUP[0]), &old.at(SETUP[1]));
        assert_eq!(list(&d.0).unwrap(), own);
        // The list as the setup writes it now.
        d.images(SETUP[0], SETUP[1]);
        assert_eq!(list(&d.0).unwrap(), own);
    }

    #[test]
    fn a_developers_ipa_stays_where_it_is() {
        let ipa = Dir::new("ipa", &["File/My game.ipa"]);
        let d = Dir::new("dev", &SETUP);
        d.images(&ipa.at("File/My game.ipa"), &d.at(SETUP[1]));
        assert_eq!(list(&d.0).unwrap()[0].path, ipa.0.join("File/My game.ipa"));
        // Libraries kept elsewhere, too, though the build folder has others.
        let libs = Dir::new("libs", &["dylibs/libgcc_s.1.dylib"]);
        d.images(&ipa.at("File/My game.ipa"), &libs.at("dylibs/libgcc_s.1.dylib"));
        assert_eq!(list(&d.0).unwrap()[1].path, libs.0.join("dylibs/libgcc_s.1.dylib"));
    }

    #[test]
    fn a_missing_file_is_named() {
        let d = Dir::new("missing", &[SETUP[1]]);
        assert!(list(&d.0).unwrap_err().contains("images.json"));
        d.images(r"\\?\C:\gone\game\game.ipa", r"\\?\C:\gone\game\dylibs\libgcc_s.1.dylib");
        let e = list(&d.0).unwrap_err();
        assert!(e.starts_with(&d.at("game.ipa")) && e.contains("is missing"), "{e}");
    }
}
