//! The parts that belong to the app and not to a game: the library, the count
//! of players, the pause screens and loading packages.

use std::path::Path;

use arcade_sdk::{Cursor, Game, Input, Level, Out, Shapes, device};
use catch::Catch;
use motion_arcade::app::entries;
use motion_arcade::library::Library;
use motion_arcade::packages::{Packages, State};
use motion_arcade::pause::{Pauser, Step};
use motion_arcade::players::Headcount;

use crate::built_in_entries;
use crate::stage::{DT, HEIGHT, Recorder, width, frame, open_hand};

pub fn library(rec: &mut Recorder) -> Result<(), String> {
    println!("Library");
    let (w, h) = (width() as f32, HEIGHT as f32);
    let mut library = Library::new(built_in_entries(), false);
    library.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let input = frame(0.0, Vec::new(), Vec::new());
    rec.shoot("0-library", 0x15181D, |g| library.render(g, &input, "ON"))?;

    // Hands choose nothing here. One resting on a card, on NEXT and on a
    // difficulty for five seconds each must pick no game, turn no page and
    // leave the difficulty alone.
    let next = library.next_button().ok_or("The library has only one page for seventeen games.")?;
    let mut now = 0.0f64;
    for (x, y) in [library.card(1), next, library.level_button(Level::Advanced)] {
        for _ in 0..(5.0 / DT) as usize {
            now += DT as f64;
            let input = frame(now, vec![Cursor { player: 0, id: 1, x, y }], Vec::new());
            let mut out = Out::default();
            let chosen = library.update(&input, w, h, &mut out);
            if chosen.is_some() || library.page() != 0 || library.level() != Level::Kids || !out.sounds.is_empty() {
                return Err(format!("A hand resting on the library at ({x:.0}, {y:.0}) chose something."));
            }
        }
    }
    println!("  a hand resting on a card, on NEXT and on a difficulty chose nothing");

    // A click on the second card chooses it.
    let click = |now: f64, at: (f32, f32)| Input { click: Some(at), mouse: Some(at), ..frame(now, Vec::new(), Vec::new()) };
    let mut out = Out::default();
    let chosen = library.update(&click(now + DT as f64, library.card(1)), w, h, &mut out);
    rec.hear(out);
    if chosen != Some(1) {
        return Err(format!("A click on the second card, Bubble Pop, chose {chosen:?}."));
    }

    // Six games fit on a page. Click NEXT, then pick the first card on the
    // second page by its key.
    now += 1.0;
    let turn = click(now, next);
    library.update(&turn, w, h, &mut Out::default());
    if library.page() != 1 {
        return Err("A click on NEXT did not turn the library's page.".into());
    }
    rec.shoot("54-library-page-2", 0x15181D, |g| library.render(g, &turn, "ON"))?;
    let mut input = frame(now + 2.0 * DT as f64, Vec::new(), Vec::new());
    input.typed = Some('1');
    let chosen = library.update(&input, w, h, &mut Out::default());
    if chosen != Some(6) {
        return Err(format!("Key 1 on the second page chose {chosen:?}, not the seventh game."));
    }
    let turn = click(now + 1.0, next);
    library.update(&turn, w, h, &mut Out::default());
    if library.page() != 2 {
        return Err("A second click on NEXT did not turn to the library's third page.".into());
    }
    rec.shoot("129-library-page-3", 0x15181D, |g| library.render(g, &turn, "ON"))?;

    // The difficulty: the library opens on Kids. A click on NORMAL chooses
    // that, and the cards then show the best scores at that level.
    let mut library = Library::new(built_in_entries(), false);
    library.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    if library.level() != Level::Kids {
        return Err(format!("With no level saved the library opened on {:?}, not Kids.", library.level()));
    }
    let input = click(DT as f64, library.level_button(Level::Normal));
    if library.update(&input, w, h, &mut Out::default()).is_some() {
        return Err("A click on NORMAL chose a game.".into());
    }
    if library.level() != Level::Normal {
        return Err("A click on NORMAL did not choose it.".into());
    }
    println!("  the library opened on KIDS, and a click on NORMAL chose it");
    let now = DT as f64;
    rec.shoot("61-library-normal", 0x15181D, |g| library.render(g, &input, "ON"))?;
    // The D key goes on to the next level, and a click picks one outright.
    let mut key = frame(now + DT as f64, Vec::new(), Vec::new());
    key.typed = Some('d');
    library.update(&key, w, h, &mut Out::default());
    let mut click = frame(now + 2.0 * DT as f64, Vec::new(), Vec::new());
    click.click = Some(library.level_button(Level::Kids));
    let after_key = library.level();
    library.update(&click, w, h, &mut Out::default());
    if (after_key, library.level()) != (Level::Advanced, Level::Kids) {
        return Err(format!("The D key then a click on KIDS gave {after_key:?} then {:?}.", library.level()));
    }

    // A click works on a screen's very first frames, with no waiting.
    let mut library = Library::new(built_in_entries(), false);
    library.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let mut click = frame(DT as f64, Vec::new(), Vec::new());
    click.click = library.next_button();
    library.update(&click, w, h, &mut Out::default());
    if library.page() != 1 {
        return Err("A mouse click on NEXT did not turn the library's page.".into());
    }
    library.update(&frame(2.0 * DT as f64, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let mut click = frame(3.0 * DT as f64, Vec::new(), Vec::new());
    click.click = Some(library.card(7));
    let chosen = library.update(&click, w, h, &mut Out::default());
    if chosen != Some(7) {
        return Err(format!("A mouse click on the eighth game's card chose {chosen:?}."));
    }
    println!("  a mouse click turns the page and chooses a game");
    Ok(())
}

/// Counting the players on a start screen, hands resting on buttons, and the
/// pause screens. The pause screens are the host's, so they need no game.
pub fn host_screens(rec: &mut Recorder) -> Result<(), String> {
    println!("Player count and pause");
    let (w, h) = (width() as f32, HEIGHT as f32);
    let backdrop = 0x4A5261;

    // Nobody chooses how many play. The app counts the faces in view while a
    // start screen is up: one makes it a one-player round, and a second face
    // that stays for half a second makes it two. Key T swaps it by hand.
    let mut game = Catch::new(false, 1);
    let mut count = Headcount::new();
    let (mut players, mut joined_at) = (1u8, None);
    for step in 0..(4.0 / DT) as usize {
        let now = step as f64 * DT as f64;
        // One face for the first second, then two.
        let faces = if step < 120 { 1 } else { 2 };
        players = count.update(faces, DT);
        let input = Input { players, ..frame(now, Vec::new(), Vec::new()) };
        let mut out = Out::default();
        game.update(&input, w, h, &mut out);
        if out.leave || game.in_play() {
            return Err("A second face coming into view left the start screen.".into());
        }
        rec.hear(out);
        if step == 119 {
            if players != 1 {
                return Err(format!("One face in view made {players} players."));
            }
            rec.shoot("20-players-one", backdrop, |g| game.render(g, &input))?;
        }
        if players == 2 && joined_at.is_none() {
            joined_at = Some(now);
        }
        if joined_at.is_some_and(|at| now >= at + 0.4) {
            rec.shoot("21-players-two", backdrop, |g| game.render(g, &input))?;
            break;
        }
    }
    let Some(joined_at) = joined_at else { return Err("A second face in view for 3 seconds never made it a two-player round.".into()) };
    println!("  a second face in view made it two players after {:.1} s", joined_at - 1.0);
    // A face the camera loses for a second does not end a pair's game.
    for _ in 0..(1.0 / DT) as usize {
        players = count.update(1, DT);
    }
    if players != 2 {
        return Err("One face lost for a second took a two-player game back to one player.".into());
    }
    count.swap();
    if count.update(2, DT) != 1 {
        return Err("Key T with two players in view did not make it one player.".into());
    }
    println!("  key T made it one player again");

    // Hands press no buttons. Two of them resting on the start screen's
    // START and LIBRARY must press neither, however long they stay.
    let mut probe = Catch::new(false, 1);
    probe.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let start = probe.button().ok_or("Catch has no start button on its start screen.")?;
    let u = h / 900.0;
    // LIBRARY is 300 units wide, just left of START, which is 360 wide.
    let back = (start.0 - (180.0 + arcade_sdk::ui::BUTTON_GAP + 150.0) * u, start.1);
    let mut game = Catch::new(false, 1);
    for step in 0..(6.0 / DT) as usize {
        // They are on the buttons after a second away from them.
        let at = if step < 120 { [(w / 2.0, h * 0.3), (w / 2.0, h * 0.3)] } else { [start, back] };
        let cursors = vec![Cursor { player: 0, id: 1, x: at[0].0, y: at[0].1 }, Cursor { player: 0, id: 2, x: at[1].0, y: at[1].1 }];
        let mut out = Out::default();
        game.update(&frame(step as f64 * DT as f64, cursors, Vec::new()), w, h, &mut out);
        if game.in_play() {
            return Err("A hand resting on START started the round.".into());
        }
        if out.leave {
            return Err("A hand resting on the back button left the game.".into());
        }
    }
    println!("  hands resting on START and on the back button pressed neither");
    // The mouse presses a game's buttons, at once.
    let mut game = Catch::new(false, 1);
    game.update(&frame(0.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    let mut click = frame(DT as f64, Vec::new(), Vec::new());
    click.click = Some(start);
    game.update(&click, w, h, &mut Out::default());
    if !game.in_play() {
        return Err("A mouse click on START did not start the round.".into());
    }
    println!("  a mouse click on START started the round");

    // Pause: first with the players gone, then the pause screen itself.
    let mut game = Catch::new(false, 1);
    let mut start = frame(0.0, Vec::new(), Vec::new());
    start.confirm = true;
    game.update(&start, w, h, &mut Out::default());
    let mut pauser = Pauser::new();
    let nobody = frame(0.0, Vec::new(), Vec::new());
    let mut held = false;
    for _ in 0..(2.5 / DT) as usize {
        let mut out = Out::default();
        match pauser.update(&nobody, game.in_play(), false, w, h, &mut out) {
            Step::Run => game.update(&nobody, w, h, &mut out),
            Step::Hold => held = true,
            Step::Leave => return Err("The pause logic left the game by itself.".into()),
        }
        rec.hear(out);
    }
    if !held {
        return Err("A round with nobody in view never paused.".into());
    }
    rec.shoot("22-paused-away", backdrop, |g| {
        game.render(g, &nobody);
        pauser.render(g);
    })?;
    // An open hand held still in view, as one resting at the side of a game
    // is, pauses nothing, in a round or on the pause screen. Esc pauses.
    let (cursor, pose) = open_hand(1, 0, 980.0, 300.0, 84.0);
    let resting = frame(0.0, vec![cursor], vec![pose]);
    let mut pauser = Pauser::new();
    for _ in 0..(5.0 / DT) as usize {
        if pauser.update(&resting, true, false, w, h, &mut Out::default()) != Step::Run {
            return Err("An open hand held still paused the round.".into());
        }
    }
    if pauser.update(&resting, true, true, w, h, &mut Out::default()) != Step::Hold {
        return Err("Esc did not pause the round.".into());
    }
    for _ in 0..(5.0 / DT) as usize {
        if pauser.update(&resting, true, false, w, h, &mut Out::default()) != Step::Hold {
            return Err("An open hand held still on the pause screen resumed or left the game.".into());
        }
    }
    println!("  an open hand held still for 5 seconds did not pause the round, and Esc did");
    if device::touch() {
        by_touch(w, h)?;
    }
    rec.shoot("23-paused-menu", backdrop, |g| {
        game.render(g, &resting);
        pauser.render(g);
    })?;
    rec.samples.clear();
    rec.sounds = 0;
    Ok(())
}

/// Without a keyboard: a tap on the button in the corner pauses a round and a
/// tap elsewhere does not, until the round waits for its players.
fn by_touch(w: f32, h: f32) -> Result<(), String> {
    // A frame of a round, with a hand in view or nobody, and perhaps a tap.
    let step = |pauser: &mut Pauser, here: bool, tap: Option<(f32, f32)>| {
        let (cursor, pose) = open_hand(1, 0, w * 0.6, h * 0.4, 84.0);
        let (cursors, hands) = if here { (vec![cursor], vec![pose]) } else { (Vec::new(), Vec::new()) };
        pauser.update(&Input { click: tap, ..frame(0.0, cursors, hands) }, true, false, w, h, &mut Out::default())
    };
    let middle = Some((w / 2.0, h / 2.0));

    let mut pauser = Pauser::new();
    step(&mut pauser, true, None);
    let button = pauser.pause_button();
    if button.0 > w - device::side() || button.1 > h {
        return Err(format!("The pause button is at {button:?}, where the screen is covered."));
    }
    if step(&mut pauser, true, middle) != Step::Run {
        return Err("A tap in the middle of a round paused it.".into());
    }
    if step(&mut pauser, true, Some(button)) != Step::Hold || step(&mut pauser, true, None) != Step::Hold {
        return Err("A tap on the pause button did not pause the round.".into());
    }

    let mut pauser = Pauser::new();
    if (0..(4.0 / DT) as usize).all(|_| step(&mut pauser, false, None) == Step::Run) {
        return Err("A round with nobody in view never paused.".into());
    }
    // On the pause screen a player coming back does not carry the round on.
    step(&mut pauser, false, middle);
    if (0..(4.0 / DT) as usize).any(|_| step(&mut pauser, true, None) != Step::Hold) {
        return Err("A tap while the round waited for its players did not open the pause screen.".into());
    }
    println!("  a tap on the button in the corner paused the round, and a tap while it waited opened the pause screen");
    Ok(())
}

/// Copies a package folder's files.
fn copy_package(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("Could not create {}: {e}", to.display()))?;
    for name in ["manifest.toml", "game.dylib"] {
        std::fs::copy(from.join(name), to.join(name)).map_err(|e| format!("Could not copy {name} from {}: {e}", from.display()))?;
    }
    Ok(())
}

/// Loads every package in `folder` the way the app does and plays a little
/// of each through its library. Then checks that packages the app must not
/// run are caught: one for another SDK, one whose library is another game's,
/// and one whose library is not a library.
pub fn packages(rec: &mut Recorder, folder: &Path) -> Result<(), String> {
    println!("Packages in {}", folder.display());
    let (w, h) = (width() as f32, HEIGHT as f32);
    let found = Packages::new(vec![folder.to_path_buf()]);
    if found.list.is_empty() {
        return Err(format!("No packages in {}. Pack the games first:  arcade pack blade-rush", folder.display()));
    }
    for package in &found.list {
        println!("  {}", package.describe());
        let Some(loaded) = package.loaded() else {
            return Err(format!("{} did not load.", package.dir.display()));
        };
        // The start screen, Return to begin, then two seconds of a round
        // with a hand sweeping about, drawing every frame.
        let mut game = loaded.create(false, 7);
        let mut drawn = 0;
        for step in 0..360 {
            let now = step as f64 * DT as f64;
            let (x, y) = (w * (0.5 + 0.4 * (now * 5.0).sin() as f32), h * (0.5 + 0.3 * (now * 7.0).cos() as f32));
            let (cursor, pose) = open_hand(1, 0, x, y, 60.0);
            let mut input = frame(now, vec![cursor], vec![pose]);
            input.confirm = step == 60;
            game.update(&input, w, h, &mut Out::default());
            let mut shapes = Shapes::new(w, h);
            game.render(&mut shapes, &input);
            drawn += shapes.len();
            if step == 61 && !game.in_play() {
                return Err(format!("{}: Return on the start screen did not start a round.", package.id()));
            }
        }
        if drawn == 0 {
            return Err(format!("{}: the game drew nothing.", package.id()));
        }
        // What a hot reload does: a new game takes over the old one's state.
        let mut fresh = loaded.create(false, 8);
        fresh.restore_state(&game.save_state());
        fresh.update(&frame(4.0, Vec::new(), Vec::new()), w, h, &mut Out::default());
    }

    let mut library = Library::new(entries(&found), false);
    let input = frame(0.0, Vec::new(), Vec::new());
    library.update(&input, w, h, &mut Out::default());
    rec.shoot("39-library-from-packages", 0x15181D, |g| library.render(g, &input, "ON"))?;

    // Three packages that must be turned away, made from the first good one.
    let good = &found.list[0];
    let id = good.id().to_string();
    let other = found.list.iter().find(|package| package.id() != id);
    let bad = rec.dir.join("bad-packages");
    let _ = std::fs::remove_dir_all(&bad);
    let manifest = std::fs::read_to_string(good.dir.join("manifest.toml")).map_err(|e| format!("manifest.toml: {e}"))?;
    let sdk_line = format!("sdk = \"{}\"", arcade_sdk::abi::VERSION);

    let older = bad.join("a-older-sdk.mgame");
    copy_package(&good.dir, &older)?;
    std::fs::write(older.join("manifest.toml"), manifest.replace(&sdk_line, "sdk = \"0.0.1\"").replace(&format!("id = \"{id}\""), "id = \"older-sdk\"")).map_err(|e| e.to_string())?;

    let garbage = bad.join("b-not-a-library.mgame");
    copy_package(&good.dir, &garbage)?;
    std::fs::write(garbage.join("manifest.toml"), manifest.replace(&format!("id = \"{id}\""), "id = \"not-a-library\"")).map_err(|e| e.to_string())?;
    std::fs::write(garbage.join("game.dylib"), b"this is not a library").map_err(|e| e.to_string())?;

    let unreadable = bad.join("c-no-manifest.mgame");
    copy_package(&good.dir, &unreadable)?;
    std::fs::write(unreadable.join("manifest.toml"), "name = Missing Quotes").map_err(|e| e.to_string())?;

    if let Some(other) = other {
        let swapped = bad.join("d-wrong-game.mgame");
        copy_package(&good.dir, &swapped)?;
        std::fs::copy(other.dir.join("game.dylib"), swapped.join("game.dylib")).map_err(|e| e.to_string())?;
    }

    let turned_away = Packages::new(vec![bad.clone()]);
    for package in &turned_away.list {
        println!("  {}", package.describe());
    }
    let state = |folder: &str| turned_away.list.iter().find(|package| package.dir.ends_with(folder)).map(|package| &package.state);
    if !matches!(state("a-older-sdk.mgame"), Some(State::RebuildNeeded(_))) {
        return Err("A package made for another SDK was not marked as needing a rebuild.".into());
    }
    for folder in ["b-not-a-library.mgame", "c-no-manifest.mgame"] {
        if !matches!(state(folder), Some(State::Broken(_))) {
            return Err(format!("{folder} was not marked as broken."));
        }
    }
    if other.is_some() && !matches!(state("d-wrong-game.mgame"), Some(State::Broken(_))) {
        return Err("A package holding another game's library was not marked as broken.".into());
    }

    // The library with good and bad packages together; picking a bad one explains it.
    let both = Packages::new(vec![folder.to_path_buf(), bad.clone()]);
    let mut library = Library::new(entries(&both), false);
    let Some(needs_rebuild) = both.list.iter().position(|package| matches!(package.state, State::RebuildNeeded(_))) else {
        return Err("The package needing a rebuild is missing from the combined library.".into());
    };
    let mut input = frame(0.0, Vec::new(), Vec::new());
    input.typed = Some(library.turn_to(needs_rebuild));
    if library.update(&input, w, h, &mut Out::default()).is_some() {
        return Err("A package that needs rebuilding could be started.".into());
    }
    let input = frame(0.0, Vec::new(), Vec::new());
    library.update(&input, w, h, &mut Out::default());
    rec.shoot("40-library-rebuild-needed", 0x15181D, |g| library.render(g, &input, "ON"))?;
    motion_arcade::packages::clean_up();
    Ok(())
}
