//! Motion Arcade for iPhone and iPad.
//!
//! An app on iOS may not load libraries it was not built with, so the games
//! are linked in here where the Mac app finds them in packages. All the rest,
//! the host and the games themselves, is the same code.
//!
//! `build-rust.sh` makes a static library of this, which the Xcode project
//! turns into the app.

use arcade_sdk::abi::{CoverFn, CreateFn};
use motion_arcade::packages::BuiltIn;

/// Each game's crate, and the folder in `games/` with its manifest.
macro_rules! games {
    ($($krate:ident $folder:literal),* $(,)?) => {
        /// The games, in the order the library shows them.
        pub const GAMES: &[BuiltIn] = &[$(BuiltIn {
            manifest: include_str!(concat!("../../games/", $folder, "/manifest.toml")),
            create: $krate::__arcade_create as CreateFn,
            cover: $krate::__arcade_cover as CoverFn,
        }),*];
    };
}

games! {
    balloon_pump "balloon-pump",
    blade_rush "blade-rush",
    bubble_pop "bubble-pop",
    catch "catch",
    chop_chop "chop-chop",
    dance_routine "dance-routine",
    dodge "dodge",
    drum_roll "drum-roll",
    goalie "goalie",
    hippo_chomp "hippo-chomp",
    hurdles "hurdles",
    jump_rope "jump-rope",
    open_wide "open-wide",
    pose_match "pose-match",
    red_light "red-light",
    volleyball "volleyball",
    whack_a_mole "whack-a-mole",
}

/// Where the app starts. `app/main.m` calls it, and it does not return.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn motion_arcade_main() {
    motion_arcade::app::run_on_ios(GAMES);
}

#[cfg(test)]
mod tests {
    use super::*;
    use motion_arcade::packages::Packages;

    #[test]
    fn every_game_in_the_games_folder_is_linked_in_and_can_be_played() {
        let mut folders: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../games"))
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().join("manifest.toml").is_file())
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        folders.sort();
        let packages = Packages::built_in(GAMES);
        let ids: Vec<&str> = packages.list.iter().map(|package| package.id()).collect();
        assert_eq!(ids, folders);
        for package in &packages.list {
            let game = package.loaded().unwrap_or_else(|| panic!("{}", package.describe())).create(false, 1);
            assert!(!game.in_play(), "{} should open on its start screen", package.id());
        }
    }
}
