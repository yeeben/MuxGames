//! `arcade`: makes, packages and installs Motion Arcade games.
//!
//!   arcade new NAME        start a new game from the template
//!   arcade pack GAME       build a game and write its package
//!   arcade install GAME    build a game and put its package where the app looks
//!   arcade dev GAME        install, then rebuild and reinstall on every change
//!
//! A game is a crate with a `manifest.toml` beside its `Cargo.toml`. Its
//! package is a folder, `<id>.mgame`, holding that manifest, the built
//! library as `game.dylib`, and the crate's `assets` folder if it has one.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use arcade_sdk::abi;
use arcade_sdk::manifest::Manifest;

const USAGE: &str = "\
arcade new NAME [--dir DIR]
    Start a new game from the template. NAME is its id: lower-case letters,
    digits and dashes, such as dot-tap. It goes in games/NAME beside the
    built-in games unless --dir says where.

arcade pack GAME [--to DIR]
    Build GAME and write its package, <id>.mgame, into DIR
    (default: target/games in the Motion Arcade folder).

arcade install GAME [--to DIR]
    Build GAME and put its package where the app looks for games
    (default: ~/Library/Application Support/MotionArcade/games).
    A running app picks it up within a second or two.

arcade dev GAME [--to DIR]
    Install GAME, then rebuild and reinstall it whenever its files change.
    If the app is running the game, it swaps to the new build where it stands.

GAME is the folder of a game's crate, or the name of one in games/.";

const TEMPLATE_CARGO: &str = include_str!("../template/Cargo.toml");
const TEMPLATE_MANIFEST: &str = include_str!("../template/manifest.toml");
const TEMPLATE_LIB: &str = include_str!("../template/lib.rs");

/// The Motion Arcade folder this tool was built in: where the SDK and the
/// built-in games are.
fn home_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the tool's crate sits inside the Motion Arcade folder").to_path_buf()
}

/// "dot-tap" to "DotTap" (`joiner` empty) or "Dot Tap" (`joiner` a space).
fn title_case(id: &str, joiner: &str) -> String {
    let word = |part: &str| {
        let mut letters = part.chars();
        letters.next().map_or(String::new(), |first| first.to_ascii_uppercase().to_string() + letters.as_str())
    };
    id.split('-').filter(|part| !part.is_empty()).map(word).collect::<Vec<_>>().join(joiner)
}

fn new(name: &str, dir: Option<PathBuf>) -> Result<(), String> {
    let fine = name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && !name.ends_with('-')
        && !name.contains("--");
    if !fine {
        return Err(format!("\"{name}\" cannot be a game's id. Use lower-case letters, digits and single dashes, starting with a letter: dot-tap."));
    }
    let home = home_folder();
    let (dir, sdk_path) = match dir {
        Some(dir) => (dir, home.join("sdk").display().to_string()),
        // Beside the built-in games, where the workspace picks it up.
        None => (home.join("games").join(name), "../../sdk".to_string()),
    };
    if dir.exists() {
        return Err(format!("{} is already there. Pick another name, or another place with --dir.", dir.display()));
    }
    let fill = |text: &str| {
        text.replace("__SDK_PATH__", &sdk_path)
            .replace("__SDK_VERSION__", abi::VERSION)
            .replace("__IDENT__", &name.replace('-', "_"))
            .replace("__ID__", name)
            .replace("__TYPE__", &title_case(name, ""))
            .replace("__UPPER__", &title_case(name, " ").to_uppercase())
            .replace("__NAME__", &title_case(name, " "))
    };
    let write = |path: PathBuf, text: &str| std::fs::write(&path, fill(text)).map_err(|e| format!("Could not write {}: {e}", path.display()));
    std::fs::create_dir_all(dir.join("src")).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    write(dir.join("Cargo.toml"), TEMPLATE_CARGO)?;
    write(dir.join("manifest.toml"), TEMPLATE_MANIFEST)?;
    write(dir.join("src/lib.rs"), TEMPLATE_LIB)?;
    println!("Made {} in {}.", title_case(name, " "), dir.display());
    println!("The game is src/lib.rs. Try it with:  arcade dev {}", dir.display());
    Ok(())
}

/// A game's crate folder, from a path or the name of one in games/.
fn game_folder(game: &str) -> Result<PathBuf, String> {
    let given = PathBuf::from(game);
    let named = home_folder().join("games").join(game);
    let dir = if given.join("Cargo.toml").is_file() { given } else { named };
    if !dir.join("Cargo.toml").is_file() || !dir.join("manifest.toml").is_file() {
        return Err(format!("{game} is not a game: it needs a Cargo.toml and a manifest.toml. Give a game's folder, or the name of one in games/."));
    }
    dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))
}

/// The crate's name, from the `name = "..."` line of its Cargo.toml's `[package]`.
fn crate_name(dir: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(dir.join("Cargo.toml")).map_err(|e| format!("Could not read Cargo.toml: {e}"))?;
    let mut in_package = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package {
            if let Some(value) = line.strip_prefix("name").map(str::trim_start).and_then(|rest| rest.strip_prefix('=')) {
                return Ok(value.trim().trim_matches('"').to_string());
            }
        }
    }
    Err("Cargo.toml has no name under [package]".into())
}

/// Builds the game and returns where its library ended up.
fn build(dir: &Path) -> Result<PathBuf, String> {
    let name = crate_name(dir)?;
    let file = format!("lib{}.dylib", name.replace('-', "_"));
    // Cargo says what it built as lines of JSON; errors still print as usual.
    let output = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "--release", "--lib", "--message-format=json-render-diagnostics", "--manifest-path"])
        .arg(dir.join("Cargo.toml"))
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("Could not run cargo: {e}"))?;
    if !output.status.success() {
        return Err("The build failed.".into());
    }
    let report = String::from_utf8_lossy(&output.stdout);
    // The last file of that name mentioned in a "compiler-artifact" line.
    let mut found = None;
    for line in report.lines().filter(|line| line.contains("\"compiler-artifact\"")) {
        for (end, _) in line.match_indices(&format!("{file}\"")) {
            let start = line[..end].rfind('"').map_or(0, |quote| quote + 1);
            found = Some(PathBuf::from(format!("{}{file}", &line[start..end])));
        }
    }
    found.filter(|path| path.is_file()).ok_or(format!(
        "The build made no {file}. Cargo.toml needs:  [lib]  crate-type = [\"cdylib\", \"rlib\"]"
    ))
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Puts a new file in place in one step, so a running app never reads half of it.
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    let staging = to.with_extension("incoming");
    std::fs::copy(from, &staging)?;
    std::fs::rename(&staging, to)
}

/// Builds the game in `dir` and writes its package into `into`.
fn pack(dir: &Path, into: &Path) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(dir.join("manifest.toml")).map_err(|e| format!("Could not read manifest.toml: {e}"))?;
    let manifest = Manifest::parse(&text).map_err(|e| format!("manifest.toml: {e}"))?;
    if manifest.sdk != abi::VERSION {
        return Err(format!(
            "manifest.toml says sdk = \"{}\", but this is SDK {}. Check the game against the new SDK, then change that line.",
            manifest.sdk,
            abi::VERSION
        ));
    }
    let library = build(dir)?;
    // The app finds the game by entry points named after the manifest's id.
    let entry = &abi::symbols(&manifest.id)[1];
    let bytes = std::fs::read(&library).map_err(|e| format!("Could not read {}: {e}", library.display()))?;
    if !bytes.windows(entry.len()).any(|window| window == entry.as_bytes()) {
        return Err(format!(
            "The library has no {entry}. The game needs the line  arcade_sdk::export_game!({}, YourGame, cover);  with the manifest's id as its first name.",
            manifest.id.replace('-', "_")
        ));
    }

    let package = into.join(format!("{}.mgame", manifest.id));
    let fail = |e: std::io::Error| format!("Could not write {}: {e}", package.display());
    std::fs::create_dir_all(&package).map_err(fail)?;
    replace_file(&library, &package.join("game.dylib")).map_err(fail)?;
    replace_file(&dir.join("manifest.toml"), &package.join("manifest.toml")).map_err(fail)?;
    if dir.join("assets").is_dir() {
        copy_folder(&dir.join("assets"), &package.join("assets")).map_err(fail)?;
    }
    Ok(package)
}

/// Where the app looks for installed games.
fn install_folder() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set, so there is nowhere to install to. Use --to DIR.")?;
    Ok(PathBuf::from(home).join("Library/Application Support/MotionArcade/games"))
}

/// The newest change to anything the package is made from.
fn newest_change(dir: &Path) -> Option<SystemTime> {
    fn newest_in(path: &Path) -> Option<SystemTime> {
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_dir() {
            return meta.modified().ok();
        }
        std::fs::read_dir(path).ok()?.flatten().filter_map(|entry| newest_in(&entry.path())).max()
    }
    ["src", "assets", "Cargo.toml", "manifest.toml"].iter().filter_map(|name| newest_in(&dir.join(name))).max()
}

fn dev(dir: &Path, into: &Path) -> Result<(), String> {
    println!("Watching {}. Press Ctrl-C to stop.", dir.display());
    let mut built = None;
    loop {
        let newest = newest_change(dir);
        if newest != built {
            built = newest;
            match pack(dir, into) {
                Ok(package) => println!("Installed {}. A running app has it within a second or two.", package.display()),
                Err(e) => println!("{e}\nWaiting for the next change."),
            }
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let command = args.next().ok_or_else(String::new)?;
    let (mut subject, mut place) = (None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" | "--to" => place = Some(PathBuf::from(args.next().ok_or(format!("{arg} needs a folder"))?)),
            "--help" | "-h" => return Err(String::new()),
            other if other.starts_with('-') => return Err(format!("Unknown option {other}")),
            other if subject.is_none() => subject = Some(other.to_string()),
            other => return Err(format!("Unexpected extra word {other}")),
        }
    }
    let subject = subject.ok_or(format!("arcade {command} needs a name"));
    match command.as_str() {
        "new" => new(&subject?, place),
        "pack" => {
            let package = pack(&game_folder(&subject?)?, &place.unwrap_or(home_folder().join("target/games")))?;
            println!("Packed {}", package.display());
            Ok(())
        }
        "install" => {
            let package = pack(&game_folder(&subject?)?, &place.map_or_else(install_folder, Ok)?)?;
            println!("Installed {}", package.display());
            Ok(())
        }
        "dev" => dev(&game_folder(&subject?)?, &place.map_or_else(install_folder, Ok)?),
        "--help" | "-h" | "help" => Err(String::new()),
        other => Err(format!("Unknown command {other}")),
    }
}

fn main() {
    if let Err(message) = run() {
        if message.is_empty() {
            println!("{USAGE}");
            return;
        }
        eprintln!("{message}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_from_an_id() {
        assert_eq!(title_case("dot-tap", ""), "DotTap");
        assert_eq!(title_case("dot-tap", " "), "Dot Tap");
        assert_eq!(title_case("catch", " "), "Catch");
    }

    #[test]
    fn the_template_fills_in_to_a_manifest_the_app_can_read() {
        let text = TEMPLATE_MANIFEST.replace("__SDK_VERSION__", abi::VERSION).replace("__ID__", "dot-tap").replace("__NAME__", "Dot Tap");
        let manifest = Manifest::parse(&text).unwrap();
        assert_eq!((manifest.id.as_str(), manifest.name.as_str(), manifest.sdk.as_str()), ("dot-tap", "Dot Tap", abi::VERSION));
        assert_eq!(manifest.scores, ["dot-tap"]);
    }

    #[test]
    fn bad_names_for_a_new_game_are_refused_before_anything_is_written() {
        for name in ["Dot Tap", "dot_tap", "9lives", "-dot", "dot-", "dot--tap", ""] {
            assert!(new(name, Some(PathBuf::from("/nonexistent/never-made"))).is_err(), "{name:?} was accepted");
        }
    }
}
