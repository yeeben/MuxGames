//! A package's `manifest.toml`: what the host knows about a game before it
//! loads any of its code.
//!
//! ```toml
//! id = "blade-rush"
//! name = "Blade Rush"
//! version = "1.0.0"
//! sdk = "0.1.0"
//! tagline = "Sweep a hand through fruit"
//! players = { min = 1, max = 2 }
//! scores = ["blade-rush"]
//!
//! [tracking]
//! hands = true
//! motion_grid = false
//! body = false
//! face = false
//!
//! [display]
//! camera_layer = "dim"
//! ```
//!
//! Only the part of TOML shown above is read: strings, whole numbers, true
//! and false, lists of strings, one-line tables and `[section]` headings.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    /// Lower-case letters, digits and dashes. Names the package folder, the
    /// library's entry points and (by convention) the score files.
    pub id: String,
    pub name: String,
    pub version: String,
    /// The SDK version the game was written for.
    pub sdk: String,
    /// One line for the library card.
    pub tagline: String,
    /// Fewest and most players. For a game whose most is two, the host
    /// counts the faces in view to choose between one player and two.
    pub players: (u8, u8),
    /// The score lists the game saves, for the best score on its card.
    pub scores: Vec<String>,
    /// Whether the game uses tracked hands.
    pub hands: bool,
    /// Whether the game uses the motion grid.
    pub motion_grid: bool,
    /// Whether the game tracks whole bodies. Such a game is played by
    /// everyone in view.
    pub body: bool,
    /// Whether the game tracks faces. Like a body game it is played by
    /// everyone in view.
    pub face: bool,
    /// How the camera picture sits behind the game: "dim", "full" or "off".
    pub camera_layer: String,
}

#[derive(Debug, PartialEq)]
enum Value {
    Text(String),
    Number(i64),
    Flag(bool),
    List(Vec<String>),
    Table(HashMap<String, Value>),
}

/// Splits on `separator` where it is not inside quotes.
fn split_outside_quotes(text: &str, separator: char) -> Vec<&str> {
    let (mut parts, mut start, mut quoted) = (Vec::new(), 0, false);
    for (i, ch) in text.char_indices() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch == separator && !quoted {
            parts.push(&text[start..i]);
            start = i + 1;
        }
    }
    parts.push(&text[start..]);
    parts
}

fn parse_value(text: &str) -> Result<Value, String> {
    let text = text.trim();
    if let Some(inner) = text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
        if inner.contains('"') || inner.contains('\\') {
            return Err(format!("{text}: quotes and backslashes inside a string are not supported"));
        }
        return Ok(Value::Text(inner.to_string()));
    }
    if let Some(inner) = text.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
        let mut items = Vec::new();
        for item in split_outside_quotes(inner, ',').into_iter().filter(|item| !item.trim().is_empty()) {
            match parse_value(item)? {
                Value::Text(text) => items.push(text),
                _ => return Err(format!("{text}: a list may only hold strings")),
            }
        }
        return Ok(Value::List(items));
    }
    if let Some(inner) = text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
        let mut table = HashMap::new();
        for pair in split_outside_quotes(inner, ',').into_iter().filter(|pair| !pair.trim().is_empty()) {
            let (key, value) = pair.split_once('=').ok_or(format!("{pair}: expected key = value"))?;
            table.insert(key.trim().to_string(), parse_value(value)?);
        }
        return Ok(Value::Table(table));
    }
    match text {
        "true" => Ok(Value::Flag(true)),
        "false" => Ok(Value::Flag(false)),
        _ => text.parse().map(Value::Number).map_err(|_| format!("{text}: not a string, number, true, false, list or table")),
    }
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        // Keys under a `[section]` are stored as "section.key".
        let mut values: HashMap<String, Value> = HashMap::new();
        let mut section = String::new();
        for (number, line) in text.lines().enumerate() {
            let line = split_outside_quotes(line, '#')[0].trim();
            if line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                section = format!("{}.", name.trim());
                continue;
            }
            let (key, value) = line.split_once('=').ok_or(format!("line {}: expected key = value", number + 1))?;
            let value = parse_value(value).map_err(|e| format!("line {}: {e}", number + 1))?;
            match value {
                Value::Table(table) => {
                    for (inner, value) in table {
                        values.insert(format!("{section}{}.{inner}", key.trim()), value);
                    }
                }
                value => {
                    values.insert(format!("{section}{}", key.trim()), value);
                }
            }
        }

        let text_of = |key: &str| match values.get(key) {
            Some(Value::Text(text)) if !text.is_empty() => Ok(text.clone()),
            Some(_) => Err(format!("{key} must be a string in quotes")),
            None => Err(format!("{key} is missing")),
        };
        let number_of = |key: &str, default: i64| match values.get(key) {
            Some(Value::Number(n)) => Ok(*n),
            Some(_) => Err(format!("{key} must be a whole number")),
            None => Ok(default),
        };
        let flag_of = |key: &str, default: bool| match values.get(key) {
            Some(Value::Flag(flag)) => Ok(*flag),
            Some(_) => Err(format!("{key} must be true or false")),
            None => Ok(default),
        };

        let id = text_of("id")?;
        if !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') || id.starts_with('-') {
            return Err(format!("id \"{id}\" may only use lower-case letters, digits and dashes"));
        }
        let (min, max) = (number_of("players.min", 1)?, number_of("players.max", 1)?);
        if min < 1 || max < min || max > 8 {
            return Err(format!("players: min {min} and max {max} do not make sense"));
        }
        let scores = match values.get("scores") {
            Some(Value::List(list)) => list.clone(),
            Some(_) => return Err("scores must be a list of strings".into()),
            None => vec![id.clone()],
        };
        let camera_layer = match values.get("display.camera_layer") {
            None => "dim".to_string(),
            Some(Value::Text(text)) if ["dim", "full", "off"].contains(&text.as_str()) => text.clone(),
            Some(_) => return Err("display.camera_layer must be \"dim\", \"full\" or \"off\"".into()),
        };
        Ok(Self {
            name: text_of("name")?,
            version: text_of("version")?,
            sdk: text_of("sdk")?,
            tagline: values.get("tagline").map_or(Ok(String::new()), |_| text_of("tagline"))?,
            players: (min as u8, max as u8),
            scores,
            hands: flag_of("tracking.hands", true)?,
            motion_grid: flag_of("tracking.motion_grid", false)?,
            body: flag_of("tracking.body", false)?,
            face: flag_of("tracking.face", false)?,
            camera_layer,
            id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: &str = r#"
        # A comment.
        id = "bubble-pop"
        name = "Bubble Pop"   # the title on the card
        version = "1.2.0"
        sdk = "0.1.0"
        tagline = "Pop bubbles, with your #1 hand"
        players = { min = 1, max = 2 }
        scores = ["bubble-pop-zen", "bubble-pop-color-match"]

        [tracking]
        hands = true
        motion_grid = true
        body = true
        face = true

        [display]
        camera_layer = "full"
    "#;

    #[test]
    fn reads_every_field() {
        let manifest = Manifest::parse(FULL).unwrap();
        assert_eq!(manifest.id, "bubble-pop");
        assert_eq!(manifest.name, "Bubble Pop");
        assert_eq!((manifest.version.as_str(), manifest.sdk.as_str()), ("1.2.0", "0.1.0"));
        // A # inside quotes is not a comment.
        assert_eq!(manifest.tagline, "Pop bubbles, with your #1 hand");
        assert_eq!(manifest.players, (1, 2));
        assert_eq!(manifest.scores, ["bubble-pop-zen", "bubble-pop-color-match"]);
        assert!(manifest.hands && manifest.motion_grid && manifest.body && manifest.face);
        assert_eq!(manifest.camera_layer, "full");
    }

    #[test]
    fn fills_in_what_a_short_manifest_leaves_out() {
        let manifest = Manifest::parse("id = \"dot-tap\"\nname = \"Dot Tap\"\nversion = \"0.1.0\"\nsdk = \"0.1.0\"\n").unwrap();
        assert_eq!(manifest.players, (1, 1));
        assert_eq!(manifest.scores, ["dot-tap"]);
        assert!(manifest.hands && !manifest.motion_grid && !manifest.body && !manifest.face);
        assert_eq!((manifest.camera_layer.as_str(), manifest.tagline.as_str()), ("dim", ""));
    }

    #[test]
    fn says_what_is_wrong() {
        let without = |key: &str| FULL.lines().filter(|line| !line.trim().starts_with(key)).collect::<Vec<_>>().join("\n");
        assert_eq!(Manifest::parse(&without("name")).unwrap_err(), "name is missing");
        assert_eq!(Manifest::parse(&without("sdk")).unwrap_err(), "sdk is missing");
        assert!(Manifest::parse(&FULL.replace("\"bubble-pop\"", "\"Bubble Pop\"")).unwrap_err().starts_with("id \"Bubble Pop\""));
        assert!(Manifest::parse(&FULL.replace("max = 2", "max = 0")).unwrap_err().starts_with("players"));
        assert!(Manifest::parse(&FULL.replace("\"full\"", "\"sideways\"")).unwrap_err().starts_with("display.camera_layer"));
        assert!(Manifest::parse(&FULL.replace("hands = true", "hands = maybe")).unwrap_err().starts_with("line 12"));
        assert!(Manifest::parse("just some words").unwrap_err().starts_with("line 1"));
    }
}
