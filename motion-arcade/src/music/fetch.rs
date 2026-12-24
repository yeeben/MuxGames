//! Fetches the sound of a YouTube video as a WAV file.
//!
//! This runs two programs that the owner of the Mac has installed (`brew
//! install yt-dlp ffmpeg`): yt-dlp fetches the sound, and ffmpeg turns it
//! into plain samples. Motion Arcade comes with neither. yt-dlp has to keep
//! up with changes to YouTube, and `brew upgrade` is how it does. No key and
//! no sign-in is needed for a public video.
//!
//! It is for the user's own use on their own machine: YouTube's terms do not
//! allow downloading where YouTube offers no download button.
//!
//! The way it is done, with a strict check of the link, no shell, and `--`
//! before the link so that nothing in it is read as an option, is taken from
//! another project of the same owner's.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// The longest video fetched, in seconds.
pub const LONGEST_SECONDS: u32 = 10 * 60;
/// A program that says nothing for this long is given up on.
const STALL: Duration = Duration::from_secs(60);
/// Folders a program may be in besides those on `PATH`: an app started from
/// the Dock is not given the shell's.
const EXTRA_FOLDERS: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// Why there is no song, in words for the player: what happened and what to
/// do about it. `None` if it was called off.
pub type Trouble = Option<String>;

/// The id of the YouTube video that `text` is a link to: on youtube.com (with
/// its `www.`, `m.` and `music.` forms) or youtu.be, over https or http. Only
/// the id is used from there on, so nothing else in the text goes anywhere.
pub fn video_id(text: &str) -> Option<String> {
    let link = text.trim();
    let rest = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://"))?;
    if rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (host, path) = rest.split_at(rest.find(['/', '?', '#'])?);
    let path = path.split('#').next()?;
    let id = match host.to_ascii_lowercase().as_str() {
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => {
            if let Some(query) = path.strip_prefix("/watch?") {
                query.split('&').find_map(|part| part.strip_prefix("v="))?
            } else {
                ["/shorts/", "/live/"].iter().find_map(|start| path.strip_prefix(start))?
            }
        }
        "youtu.be" => path.strip_prefix('/')?,
        _ => return None,
    };
    let id = id.split(['?', '&', '/']).next()?;
    let good = id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    // What follows the id must be a question mark's worth of settings, not
    // more of a path.
    let rest_is_settings = !path.contains(&format!("{id}/"));
    (good && rest_is_settings).then(|| id.to_string())
}

/// The two programs, and the `PATH` to run them with.
#[derive(Clone, Debug)]
pub struct Programs {
    pub yt_dlp: PathBuf,
    pub ffmpeg: PathBuf,
    pub path: OsString,
}

impl Programs {
    /// Looks for them on `PATH` and in Homebrew's folders.
    pub fn find() -> Result<Programs, String> {
        let mut folders: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
        folders.extend(EXTRA_FOLDERS.iter().map(PathBuf::from));
        Self::find_in(&folders)
    }

    pub fn find_in(folders: &[PathBuf]) -> Result<Programs, String> {
        let find = |name: &str| folders.iter().map(|folder| folder.join(name)).find(|path| path.is_file());
        let path = std::env::join_paths(folders).unwrap_or_default();
        match (find("yt-dlp"), find("ffmpeg")) {
            (Some(yt_dlp), Some(ffmpeg)) => Ok(Programs { yt_dlp, ffmpeg, path }),
            (yt_dlp, ffmpeg) => {
                let missing: Vec<&str> = [("yt-dlp", yt_dlp.is_none()), ("ffmpeg", ffmpeg.is_none())].iter().filter(|m| m.1).map(|m| m.0).collect();
                Err(format!(
                    "Adding a song needs {}, which this Mac does not have. In Terminal, type: brew install {}  Then try again. The built-in tune works without.",
                    missing.join(" and "),
                    missing.join(" ")
                ))
            }
        }
    }
}

/// Holds on to the program that is running, so that it can be stopped from
/// another thread with everything it has started itself.
#[derive(Default)]
pub struct Leash {
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    pulled: bool,
    group: Option<i32>,
}

impl Leash {
    /// Stops whatever is running, at once, and lets nothing else start.
    pub fn pull(&self) {
        let mut held = self.held.lock().unwrap();
        held.pulled = true;
        if let Some(group) = held.group {
            stop_group(group);
        }
    }

    pub fn is_pulled(&self) -> bool {
        self.held.lock().unwrap().pulled
    }

    /// Starts a program in a group of its own, unless it has been called off.
    fn start(&self, command: &mut Command) -> Result<Child, Trouble> {
        let mut held = self.held.lock().unwrap();
        if held.pulled {
            return Err(None);
        }
        let name = command.get_program().to_string_lossy().into_owned();
        let child = command.process_group(0).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
        let child = child.map_err(|e| Some(format!("{name} could not be started: {e}.")))?;
        held.group = Some(child.id() as i32);
        Ok(child)
    }

    /// Whether the program has ended. Asked with the lock held, so that its
    /// number is never used once the system may have given it to another.
    fn ended(&self, child: &mut Child) -> Option<std::io::Result<std::process::ExitStatus>> {
        let mut held = self.held.lock().unwrap();
        let ended = child.try_wait().transpose()?;
        if let Some(group) = held.group.take() {
            // Nothing it started should outlive it.
            stop_group(group);
        }
        Some(ended)
    }
}

fn stop_group(group: i32) {
    // SAFETY: `kill` takes plain numbers. The group is one `Leash` started.
    unsafe { libc::killpg(group, libc::SIGKILL) };
}

/// Runs a program to its end, handing on each line it prints. Returns
/// whether it went well and what it said on its error output.
fn run(command: &mut Command, leash: &Leash, stall: Duration, mut line: impl FnMut(&str)) -> Result<(bool, String), Trouble> {
    let mut child = leash.start(command)?;
    let (tx, rx) = channel::<String>();
    let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let lines = std::thread::spawn(move || {
        for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            if tx.send(String::from_utf8_lossy(&line).trim_end().to_string()).is_err() {
                return;
            }
        }
    });
    let complaints = std::thread::spawn(move || {
        let mut said = Vec::new();
        // Enough for any message. A program with more to say than this has
        // gone wrong, and is left to fail when nobody reads the rest.
        let _ = err.take(4_000_000).read_to_end(&mut said);
        String::from_utf8_lossy(&said).into_owned()
    });
    let mut heard = Instant::now();
    let mut stalled = false;
    let ended = loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(text) => {
                heard = Instant::now();
                line(&text);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(10)),
        }
        if let Some(ended) = leash.ended(&mut child) {
            break ended;
        }
        if !stalled && heard.elapsed() > stall {
            stalled = true;
            stop_group(child.id() as i32);
        }
    };
    let _ = lines.join();
    let said = complaints.join().unwrap_or_default();
    // What it printed last may still be waiting.
    rx.try_iter().for_each(|text| line(&text));
    if leash.is_pulled() {
        return Err(None);
    }
    if stalled {
        return Err(Some("Nothing came for a minute, so it was given up. Check the internet connection and try again.".into()));
    }
    Ok((ended.is_ok_and(|status| status.success()), said))
}

/// Fetches the sound of a video into `folder`. Returns the file and the
/// video's title. `progress` is told how much has come, 0 to 1, or `None`
/// before that is known.
pub fn fetch(programs: &Programs, id: &str, folder: &Path, leash: &Leash, progress: impl FnMut(Option<f32>)) -> Result<(PathBuf, String), Trouble> {
    fetch_link(programs, &format!("https://www.youtube.com/watch?v={id}"), folder, leash, STALL, progress)
}

const TITLE: &str = "title=";
const SAVED: &str = "saved=";
const PROGRESS: &str = "progress=";

fn fetch_link(programs: &Programs, link: &str, folder: &Path, leash: &Leash, stall: Duration, mut progress: impl FnMut(Option<f32>)) -> Result<(PathBuf, String), Trouble> {
    let mut command = Command::new(&programs.yt_dlp);
    command
        .env("PATH", &programs.path)
        // Only what is written here counts, not the settings of whoever uses it.
        .args(["--ignore-config", "--no-playlist", "--no-warnings", "--no-simulate"])
        .args(["--format", "bestaudio/best", "--fixup", "never"])
        .args(["--match-filter", &format!("!is_live & duration <=? {LONGEST_SECONDS}")])
        .args(["--socket-timeout", "20", "--retries", "3"])
        .args(["--progress", "--newline"])
        .args(["--progress-template", &format!("download:{PROGRESS}%(progress.downloaded_bytes)s/%(progress.total_bytes)s/%(progress.total_bytes_estimate)s")])
        .args(["--print", &format!("before_dl:{TITLE}%(title)s")])
        .args(["--print", &format!("after_move:{SAVED}%(filepath)s")])
        .arg("--ffmpeg-location")
        .arg(&programs.ffmpeg)
        .arg("--paths")
        .arg(folder)
        .args(["--output", "fetched.%(ext)s"])
        // The link comes last, after `--`, so that nothing in it is an option.
        .arg("--")
        .arg(link);
    let (mut title, mut saved) = (String::new(), None);
    let (well, said) = run(&mut command, leash, stall, |line| {
        if let Some(text) = line.strip_prefix(TITLE) {
            title = text.to_string();
        } else if let Some(path) = line.strip_prefix(SAVED) {
            saved = Some(PathBuf::from(path));
        } else if let Some(numbers) = line.strip_prefix(PROGRESS) {
            // Bytes so far, bytes in all, and a guess at that; "NA" for none.
            let numbers: Vec<Option<f32>> = numbers.split('/').map(|n| n.trim().parse().ok()).collect();
            if let [Some(so_far), total, guess] = numbers[..] {
                progress(total.or(guess).filter(|&all| all > 0.0).map(|all| (so_far / all).clamp(0.0, 1.0)));
            }
        }
    })?;
    if !well {
        return Err(Some(explained(&said)));
    }
    match saved {
        Some(path) if path.is_file() => Ok((path, title)),
        Some(_) => Err(Some("The song was fetched, but its file is not there. Try again.".into())),
        // With the filter, a video that is too long is skipped without an
        // error, and nothing is printed.
        None => Err(Some(format!("That video is longer than {} minutes, or is live. Choose a shorter one.", LONGEST_SECONDS / 60))),
    }
}

/// What to tell the player when yt-dlp fails, from what it said.
fn explained(said: &str) -> String {
    let line = |wanted: fn(&str) -> bool| said.lines().rev().map(str::trim).find(|line| wanted(line));
    let why = line(|line| line.starts_with("ERROR")).or_else(|| line(|line| !line.is_empty())).unwrap_or("yt-dlp stopped without saying why");
    let why = why.trim_start_matches("ERROR:").trim();
    println!("Music: yt-dlp could not fetch the song: {why}");
    let has = |parts: &[&str]| parts.iter().any(|part| why.to_lowercase().contains(part));
    if has(&["getaddrinfo", "nodename nor servname", "failed to resolve", "network is unreachable", "timed out", "connection refused", "connection reset"]) {
        return "YouTube could not be reached. Check the internet connection and try again.".into();
    }
    if has(&["confirm your age", "age-restricted", "sign in", "members-only", "join this channel"]) {
        return "YouTube wants somebody to sign in for that video. Choose another one.".into();
    }
    if has(&["private video", "unavailable", "not available", "removed", "does not exist"]) && !has(&["format"]) {
        return "That video cannot be watched, or not from here. Check the link, or choose another one.".into();
    }
    let why: String = why.chars().take(160).collect();
    format!("YouTube did not give the sound: {}. If this keeps happening, YouTube may have changed. In Terminal, type: brew upgrade yt-dlp  Then try again.", why.trim_end_matches('.'))
}

/// Turns a fetched file into 48,000 samples a second, two channels, 16 bits.
pub fn decode(programs: &Programs, from: &Path, to: &Path, leash: &Leash) -> Result<(), Trouble> {
    let mut command = Command::new(&programs.ffmpeg);
    command
        .env("PATH", &programs.path)
        // It may read the file it is given and nothing that file points to.
        .args(["-nostdin", "-v", "error", "-y", "-protocol_whitelist", "file"])
        .arg("-i")
        .arg(from)
        .args(["-map", "0:a:0", "-t", &(LONGEST_SECONDS + 30).to_string()])
        .args(["-ac", "2", "-ar", "48000", "-c:a", "pcm_s16le", "-f", "wav"])
        .arg(to);
    let (well, said) = run(&mut command, leash, Duration::from_secs(180), |_| {})?;
    if well {
        return Ok(());
    }
    println!("Music: ffmpeg could not read what was fetched: {}", said.trim());
    Err(Some("The sound of that video could not be read. Choose another one, or in Terminal type: brew upgrade ffmpeg".into()))
}

#[cfg(test)]
pub mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A folder for one test, empty.
    pub fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("motion-arcade-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Stand-ins for both programs: shell scripts that do what a test says.
    /// Nothing in the tests reaches the network.
    pub fn stand_ins(folder: &Path, yt_dlp: &str, ffmpeg: &str) -> Programs {
        for (name, script) in [("yt-dlp", yt_dlp), ("ffmpeg", ffmpeg)] {
            let path = folder.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        Programs { path: "/bin:/usr/bin".into(), ..Programs::find_in(&[folder.to_path_buf()]).unwrap() }
    }

    /// Finds the folder in yt-dlp's arguments, and leaves the arguments there.
    pub const TAKE_ARGUMENTS: &str = r#"out=""; prev=""
for a in "$@"; do [ "$prev" = "--paths" ] && out="$a"; prev="$a"; done
printf '%s\n' "$@" > "$out/arguments.txt""#;

    pub fn is_running(process: i32) -> bool {
        // SAFETY: signal 0 only asks whether the process is there.
        unsafe { libc::kill(process, 0) == 0 }
    }

    #[test]
    fn links_to_videos_are_told_from_other_text() {
        let id = "abcDEF123-_";
        for good in [
            "https://www.youtube.com/watch?v=abcDEF123-_",
            "  https://youtube.com/watch?v=abcDEF123-_&t=42s \n",
            "http://m.youtube.com/watch?list=xyz&v=abcDEF123-_",
            "https://music.youtube.com/watch?v=abcDEF123-_&list=xyz",
            "https://youtu.be/abcDEF123-_?si=123",
            "https://www.youtube.com/shorts/abcDEF123-_",
            "https://www.youtube.com/live/abcDEF123-_?feature=share",
            "https://WWW.YouTube.com/watch?v=abcDEF123-_#here",
        ] {
            assert_eq!(video_id(good).as_deref(), Some(id), "{good}");
        }
        for bad in [
            "",
            id,
            "www.youtube.com/watch?v=abcDEF123-_",
            "https://www.youtube.com/",
            "https://www.youtube.com",
            "https://www.youtube.com/@channel",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/watch?v=abcDEF123-_x",
            "https://www.youtube.com/watch?v=abcDEF/../_",
            "https://www.youtube.com/watch?v=abcDEF123-_/../x",
            "https://www.youtube.com/watch?list=abcDEF123-_",
            "https://youtu.be/",
            "https://youtube.com.example.org/watch?v=abcDEF123-_",
            "https://example.org/?https://www.youtube.com/watch?v=abcDEF123-_",
            "https://user@example.org/watch?v=abcDEF123-_",
            "ftp://youtube.com/watch?v=abcDEF123-_",
            "https://www.youtube.com/watch?v=abcDEF123-_ --exec rm",
            "--exec https://www.youtube.com/watch?v=abcDEF123-_",
        ] {
            assert_eq!(video_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_missing_program_is_named_with_how_to_get_it() {
        let folder = scratch("programs");
        let trouble = Programs::find_in(&[folder.clone()]).unwrap_err();
        assert!(trouble.contains("brew install yt-dlp ffmpeg"), "{trouble}");
        stand_ins(&folder, "", "");
        std::fs::remove_file(folder.join("yt-dlp")).unwrap();
        let trouble = Programs::find_in(&[folder.clone()]).unwrap_err();
        assert!(trouble.contains("brew install yt-dlp ") && !trouble.contains("ffmpeg"), "{trouble}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_link_comes_after_the_options_and_progress_and_title_are_read() {
        let folder = scratch("arguments");
        let script = format!(
            r#"{TAKE_ARGUMENTS}
echo "title=A Tune = Ça / va"
echo "progress=NA/NA/NA"
echo "progress=250/1000/NA"
echo "progress=900/NA/1000.0"
: > "$out/fetched.webm"
echo "saved=$out/fetched.webm""#
        );
        let programs = stand_ins(&folder, &script, "");
        let mut seen = Vec::new();
        let (file, title) = fetch(&programs, "abcDEF123-_", &folder, &Leash::default(), |p| seen.push(p)).unwrap();
        assert_eq!((file, title.as_str()), (folder.join("fetched.webm"), "A Tune = Ça / va"));
        assert_eq!(seen, [Some(0.25), Some(0.9)]);
        let arguments = std::fs::read_to_string(folder.join("arguments.txt")).unwrap();
        let arguments: Vec<&str> = arguments.lines().collect();
        assert_eq!(arguments[arguments.len() - 2..], ["--", "https://www.youtube.com/watch?v=abcDEF123-_"]);
        for wanted in ["--ignore-config", "--no-playlist", "!is_live & duration <=? 600"] {
            assert!(arguments.contains(&wanted), "{wanted} in {arguments:?}");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn each_failure_says_what_to_do() {
        let folder = scratch("failures");
        let fail = |script: &str| fetch(&stand_ins(&folder, script, ""), "abcDEF123-_", &folder, &Leash::default(), |_| {}).unwrap_err().unwrap();
        let said = |error: &str| fail(&format!("echo '[youtube] Downloading webpage' >&2\necho 'ERROR: [youtube] abc: {error}' >&2\nexit 1"));
        assert!(said("Video unavailable").contains("choose another"));
        assert!(said("Private video. Sign in if you have been granted access").contains("sign in"));
        assert!(said("Unable to download API page: Failed to resolve host").contains("internet connection"));
        assert!(said("Requested format is not available").contains("brew upgrade yt-dlp"));
        assert!(fail("exit 3").contains("without saying why"));
        assert!(fail("exit 0").contains("longer than 10 minutes"), "silence means it was skipped");
        assert!(fail("echo saved=/nowhere/at/all").contains("not there"));
        let trouble = decode(&stand_ins(&folder, "", "echo bad data >&2; exit 1"), Path::new("a"), Path::new("b"), &Leash::default()).unwrap_err().unwrap();
        assert!(trouble.contains("could not be read"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_program_that_goes_quiet_is_given_up_on() {
        let folder = scratch("stall");
        let programs = stand_ins(&folder, "echo title=x; exec sleep 30", "");
        let clock = Instant::now();
        let trouble = fetch_link(&programs, "x", &folder, &Leash::default(), Duration::from_millis(300), |_| {}).unwrap_err().unwrap();
        assert!(trouble.contains("given up") && clock.elapsed() < Duration::from_secs(5), "{trouble}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn pulling_the_leash_stops_the_program_and_everything_it_started() {
        let folder = scratch("leash");
        // It starts another program, as yt-dlp starts ffmpeg, and waits.
        let programs = stand_ins(&folder, &format!("{TAKE_ARGUMENTS}\nsleep 60 &\necho $! > \"$out/other.txt\"\necho $$ > \"$out/own.txt\"\nwait"), "");
        let leash = std::sync::Arc::new(Leash::default());
        let (held, at) = (leash.clone(), folder.clone());
        let worker = std::thread::spawn(move || fetch(&programs, "abcDEF123-_", &at, &held, |_| {}));
        let number = |name: &str| std::fs::read_to_string(folder.join(name)).ok().and_then(|text| text.trim().parse::<i32>().ok());
        let clock = Instant::now();
        while number("own.txt").is_none() && clock.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let (own, other) = (number("own.txt").unwrap(), number("other.txt").unwrap());
        assert!(is_running(own) && is_running(other));
        leash.pull();
        assert_eq!(worker.join().unwrap(), Err(None), "called off is not a failure");
        // The other one is not this program's child, so the system clears it up.
        let clock = Instant::now();
        while is_running(other) && clock.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!is_running(own) && !is_running(other));
        // Nothing else starts on a leash that has been pulled.
        assert_eq!(decode(&stand_ins(&folder, "", "touch ran"), Path::new("a"), Path::new("b"), &leash), Err(None));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
