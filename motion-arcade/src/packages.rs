//! Finds game packages and loads their libraries.
//!
//! A package is a folder whose name ends in `.mgame`:
//!
//! ```text
//! blade-rush.mgame/
//!     manifest.toml    what the game is called, who can play, what it needs
//!     game.dylib       the game, built against arcade-sdk
//!     assets/          anything else the game ships (optional)
//! ```
//!
//! The app looks in its own bundle (`Contents/Resources/games`), then in
//! `~/Library/Application Support/MotionArcade/games`, then in any folder
//! given with `--games`. A package found later replaces an earlier one with
//! the same id, so an installed game can stand in for a bundled one.
//!
//! Loading a package runs its code with everything this app is allowed to
//! do, camera included. Only install games you trust.

use std::ffi::{CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use arcade_sdk::abi::{self, CoverFn, CreateFn, FingerprintFn};
use arcade_sdk::manifest::Manifest;
use arcade_sdk::{Game, Shapes};

/// A game that is linked into the app, where it may not load libraries: what
/// a package would have held. `ios/src/lib.rs` lists them.
pub struct BuiltIn {
    pub manifest: &'static str,
    pub create: CreateFn,
    pub cover: CoverFn,
}

/// A loaded game library's entry points.
#[derive(Clone, Copy)]
pub struct Loaded {
    create: CreateFn,
    cover: CoverFn,
}

impl Loaded {
    /// Makes the game. With `saved` false it keeps scores in memory only.
    pub fn create(&self, saved: bool, seed: u64) -> Box<dyn Game> {
        // Safe because the fingerprint matched: the library was built from
        // this same SDK by this same compiler, so the types agree.
        let boxed = unsafe { Box::from_raw((self.create)(saved, seed)) };
        boxed.0
    }

    /// Draws the picture for the game's library card.
    pub fn draw_cover(&self, g: &mut Shapes, cx: f32, cy: f32, unit: f32) {
        unsafe { (self.cover)(g, cx, cy, unit) }
    }
}

pub enum State {
    Ready(Loaded),
    /// Built against a different SDK or compiler, so it cannot be run. Says which.
    RebuildNeeded(String),
    /// Something else is wrong with the package. Says what.
    Broken(String),
}

/// When a package's files were last written: its manifest and its library.
type Stamp = (Option<SystemTime>, Option<SystemTime>);

pub struct Package {
    pub dir: PathBuf,
    /// The manifest's name, or the folder's name if the manifest cannot be read.
    pub title: String,
    pub manifest: Option<Manifest>,
    pub state: State,
    /// Goes up every time any package is loaded, so a reloaded package can
    /// be told from the one it replaced.
    pub generation: u64,
    stamp: Stamp,
}

impl Package {
    pub fn id(&self) -> &str {
        self.manifest.as_ref().map_or("", |manifest| manifest.id.as_str())
    }

    pub fn loaded(&self) -> Option<Loaded> {
        match &self.state {
            State::Ready(loaded) => Some(*loaded),
            _ => None,
        }
    }

    /// One line for the log.
    pub fn describe(&self) -> String {
        match &self.state {
            State::Ready(_) => format!("{} ready", self.dir.display()),
            State::RebuildNeeded(why) => format!("{} needs rebuilding: {why}", self.dir.display()),
            State::Broken(why) => format!("{} cannot be used: {why}", self.dir.display()),
        }
    }
}

fn stamp_of(dir: &Path) -> Stamp {
    let modified = |name: &str| std::fs::metadata(dir.join(name)).and_then(|meta| meta.modified()).ok();
    (modified("manifest.toml"), modified("game.dylib"))
}

/// Where copies of game libraries are kept while this run uses them.
fn scratch_dir() -> PathBuf {
    std::env::temp_dir().join(format!("motion-arcade-{}", std::process::id()))
}

/// Removes this run's copies of game libraries. Call it on the way out.
pub fn clean_up() {
    let _ = std::fs::remove_dir_all(scratch_dir());
}

fn last_dl_error() -> String {
    let message = unsafe { libc::dlerror() };
    if message.is_null() {
        return "unknown error".into();
    }
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy().into_owned();
    // macOS lists every place it tried, each with the reason in brackets.
    // The first reason says it all.
    match (text.find("' ("), text.find("), '")) {
        (Some(start), Some(end)) if start + 3 < end => text[start + 3..end].to_string(),
        _ => text,
    }
}

/// Opens a package's library and checks it was built against this SDK.
fn load(dir: &Path, manifest: &Manifest, generation: u64) -> State {
    if manifest.sdk != abi::VERSION {
        return State::RebuildNeeded(format!("it was made for SDK {}; this app has SDK {}", manifest.sdk, abi::VERSION));
    }
    let library = dir.join("game.dylib");
    if !library.is_file() {
        return State::Broken("game.dylib is missing".into());
    }
    // Open a private copy, so the package can be replaced on disk while the
    // game runs, and so a rebuilt library is seen as a new one: macOS hands
    // back the library it already has for a path it has opened before.
    let scratch = scratch_dir();
    let copy = scratch.join(format!("{}-{generation}.dylib", manifest.id));
    if let Err(e) = std::fs::create_dir_all(&scratch).and_then(|_| std::fs::copy(&library, &copy)) {
        return State::Broken(format!("could not copy game.dylib: {e}"));
    }
    let Ok(path) = CString::new(copy.as_os_str().as_bytes()) else {
        return State::Broken("the path to game.dylib has a NUL in it".into());
    };
    let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        return State::Broken(format!("game.dylib would not load: {}", last_dl_error()));
    }
    let names = abi::symbols(&manifest.id);
    let find = |name: &str| {
        let name = CString::new(name).expect("entry point names have no NUL");
        unsafe { libc::dlsym(handle, name.as_ptr()) }
    };
    let fingerprint = find(&names[0]);
    if fingerprint.is_null() {
        unsafe { libc::dlclose(handle) };
        return State::Broken(format!("game.dylib is not the game \"{}\": it has no {}", manifest.id, names[0]));
    }
    // This one call is safe whatever the library was built with: it takes
    // nothing and returns a pointer to a NUL-terminated string.
    let theirs = unsafe {
        let fingerprint: FingerprintFn = std::mem::transmute(fingerprint);
        CStr::from_ptr(fingerprint()).to_string_lossy().into_owned()
    };
    if theirs != abi::fingerprint() {
        unsafe { libc::dlclose(handle) };
        return State::RebuildNeeded(format!("it was built with {theirs}; this app was built with {}", abi::fingerprint()));
    }
    let (create, cover) = (find(&names[1]), find(&names[2]));
    if create.is_null() || cover.is_null() {
        unsafe { libc::dlclose(handle) };
        return State::Broken(format!("game.dylib has no {} or no {}", names[1], names[2]));
    }
    // The library stays open for the rest of the run, even after a newer
    // build replaces it: a game made from it may still be running.
    State::Ready(unsafe { Loaded { create: std::mem::transmute::<*mut libc::c_void, CreateFn>(create), cover: std::mem::transmute::<*mut libc::c_void, CoverFn>(cover) } })
}

fn open(dir: &Path, generation: u64) -> Package {
    let folder = dir.file_stem().map_or(String::new(), |name| name.to_string_lossy().into_owned());
    let stamp = stamp_of(dir);
    let manifest = std::fs::read_to_string(dir.join("manifest.toml"))
        .map_err(|e| format!("manifest.toml could not be read: {e}"))
        .and_then(|text| Manifest::parse(&text).map_err(|e| format!("manifest.toml: {e}")));
    match manifest {
        Ok(manifest) => Package {
            dir: dir.to_path_buf(),
            title: manifest.name.clone(),
            state: load(dir, &manifest, generation),
            manifest: Some(manifest),
            generation,
            stamp,
        },
        Err(why) => Package { dir: dir.to_path_buf(), title: folder, manifest: None, state: State::Broken(why), generation, stamp },
    }
}

/// Every package the app knows about, kept up to date with the folders
/// they came from.
pub struct Packages {
    /// Empty when the games are part of the app.
    folders: Vec<PathBuf>,
    pub list: Vec<Package>,
    loads: u64,
}

impl Packages {
    /// The folders the app looks in by default, plus `extra` ones.
    pub fn standard_folders(extra: &[PathBuf]) -> Vec<PathBuf> {
        let mut folders = Vec::new();
        // Inside the app bundle: Contents/MacOS/motion-arcade -> Contents/Resources/games.
        if let Some(contents) = std::env::current_exe().ok().as_deref().and_then(Path::parent).and_then(Path::parent) {
            folders.push(contents.join("Resources/games"));
        }
        if let Some(home) = std::env::var_os("HOME") {
            folders.push(PathBuf::from(home).join("Library/Application Support/MotionArcade/games"));
        }
        folders.extend(extra.iter().cloned());
        folders
    }

    pub fn new(folders: Vec<PathBuf>) -> Self {
        let mut packages = Self { folders, list: Vec::new(), loads: 0 };
        packages.refresh();
        packages
    }

    /// Games that are part of the app. There are no folders to look in, so
    /// nothing is ever added or reloaded.
    pub fn built_in(games: &[BuiltIn]) -> Self {
        let list = games.iter().enumerate().map(|(i, game)| {
            let (manifest, state) = match Manifest::parse(game.manifest) {
                Ok(manifest) => (Some(manifest), State::Ready(Loaded { create: game.create, cover: game.cover })),
                Err(why) => (None, State::Broken(format!("manifest.toml: {why}"))),
            };
            let title = manifest.as_ref().map_or("GAME".to_string(), |manifest| manifest.name.clone());
            Package { dir: PathBuf::from(&title), title, manifest, state, generation: i as u64, stamp: (None, None) }
        });
        Self { folders: Vec::new(), list: list.collect(), loads: games.len() as u64 }
    }

    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// The package with this id. If a broken copy is listed beside a working
    /// one, the working one.
    pub fn find(&self, id: &str) -> Option<&Package> {
        let mut matching = self.list.iter().filter(|package| package.id() == id);
        let first = matching.next()?;
        if first.loaded().is_some() { Some(first) } else { matching.find(|package| package.loaded().is_some()).or(Some(first)) }
    }

    /// Looks at the folders again. Loads packages that are new or whose
    /// files have changed, and forgets ones that are gone. Returns true if
    /// anything changed.
    pub fn refresh(&mut self) -> bool {
        if self.folders.is_empty() {
            return false;
        }
        let mut dirs: Vec<PathBuf> = Vec::new();
        for folder in &self.folders {
            let Ok(entries) = std::fs::read_dir(folder) else { continue };
            let mut found: Vec<PathBuf> =
                entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir() && path.extension().is_some_and(|ext| ext == "mgame")).collect();
            found.sort();
            dirs.extend(found);
        }

        let mut changed = false;
        let mut old: Vec<Package> = std::mem::take(&mut self.list);
        let mut list: Vec<Package> = Vec::new();
        for dir in dirs {
            let kept = old.iter().position(|package| package.dir == dir && package.stamp == stamp_of(&dir));
            let package = match kept {
                Some(index) => old.swap_remove(index),
                None => {
                    changed = true;
                    self.loads += 1;
                    open(&dir, self.loads)
                }
            };
            // A later folder's package replaces an earlier one with the same
            // id, unless that would swap a game that works for one that does
            // not: then both are listed, so the problem can be seen.
            let earlier = list.iter().position(|earlier| package.manifest.is_some() && earlier.id() == package.id());
            match earlier {
                Some(index) if package.loaded().is_some() || list[index].loaded().is_none() => list[index] = package,
                _ => list.push(package),
            }
        }
        // Anything left in `old` is a package whose folder has gone, or an
        // older build of one that was just reloaded.
        changed |= old.iter().any(|gone| !list.iter().any(|package| package.dir == gone.dir));
        self.list = list;
        changed
    }
}
