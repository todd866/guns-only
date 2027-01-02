//! How a line of capitals is shown: in sentence case, with the names kept. The words in the code stay as they are
//! written, in capitals; what changes is only what is drawn, and only a line that is all capitals. Instruments
//! never come here, and neither do key caps, plates or signs, which keep their capitals.
//!
//! [`shown`] is the one function. [`names`] are the words that keep their capitals: places, people, aircraft, cars,
//! units and keys. The cars come from their own list of makes; the rest is one list here. `tests/words.rs` goes
//! through every line the pages can show and fails for a word that is neither a name nor an English word.

use std::borrow::Cow;

use guns_render::overlay;

/// Places, people and makes that the game's own data keeps elsewhere than here, in capitals as the code has them.
/// A name of several words is kept together: "HATCHER PASS" is shown as "Hatcher Pass".
pub const NAMES: &[(&str, &str)] = &[
    ("ALASKA", "Alaska"),
    ("ALDER CREEK", "Alder Creek"),
    ("ALYESKA", "Alyeska"),
    ("ANCHORAGE", "Anchorage"),
    ("APPLE", "Apple"),
    ("ARC", "Arc"),
    ("ARCTIC", "Arctic"),
    ("BEAR CUB", "Bear Cub"),
    ("BELUGA", "Beluga"),
    ("BIRD CREEK", "Bird Creek"),
    ("BIRD POINT", "Bird Point"),
    ("BIRD PT", "Bird Pt"),
    ("CAIRN", "Cairn"),
    ("CHINA", "China"),
    ("CHUGACH", "Chugach"),
    ("DEE", "Dee"),
    ("DOT", "Dot"),
    ("EARTH", "Earth"),
    ("ELMENDORF", "Elmendorf"),
    ("FALLS CREEK", "Falls Creek"),
    ("FJORD", "Fjord"),
    ("FLUX", "Flux"),
    ("FRIDAY", "Friday"),
    ("GIRDWOOD", "Girdwood"),
    ("GRANT", "Grant"),
    ("GUNS ONLY", "Guns Only"),
    ("HALO", "Halo"),
    ("HATCHER", "Hatcher"),
    ("HATCHER PASS", "Hatcher Pass"),
    ("HILLTOP", "Hilltop"),
    ("INDIAN", "Indian"),
    ("INDY", "Indy"),
    ("INGRAM CREEK", "Ingram Creek"),
    ("JADE", "Jade"),
    ("JO", "Jo"),
    ("KENAI", "Kenai"),
    ("KNIK", "Knik"),
    ("KODIAK", "Kodiak"),
    ("LINHAI", "Linhai"),
    ("MAC", "Mac"),
    ("MACH", "Mach"),
    ("MARS", "Mars"),
    ("MATANUSKA", "Matanuska"),
    ("MCHUGH CREEK", "McHugh Creek"),
    ("MOON", "Moon"),
    ("NELL", "Nell"),
    ("NORTHLINE", "Northline"),
    ("ODYSSEY", "Odyssey"),
    ("PALMER", "Palmer"),
    ("PORTAGE", "Portage"),
    ("POTTER", "Potter"),
    ("POTTER MARSH", "Potter Marsh"),
    ("RAE", "Rae"),
    ("RAILBELT", "Railbelt"),
    ("SEPT", "Sept"),
    ("SEPTEMBER", "September"),
    ("SEWARD", "Seward"),
    ("SEWARD HWY", "Seward Hwy"),
    ("SPACE FLIGHT", "Space flight"), // and not the key
    ("SPENARD", "Spenard"),
    ("TANAKA", "Tanaka"),
    ("TED'S", "Ted's"),
    ("TIDELINE", "Tideline"),
    ("TURNAGAIN", "Turnagain"),
    ("VAL", "Val"),
    ("VARDEN", "Varden"),
    ("VEGAS", "Vegas"),
    ("VENUS", "Venus"),
    ("VIPS", "VIPs"),
    // Units that are not written in capitals.
    ("FT", "ft"),
    ("KJ", "kJ"),
    ("KM", "km"),
    ("KT", "kt"),
    ("KW", "kW"),
];

/// Units, what an instrument is called, and keys: they are written in capitals wherever they stand.
pub const KEPT: &[&str] = &[
    "ABC", "AETCMAN", "AFMAN", "AGL", "APC", "AUG", "AWD", "DEG", "DNF", "ELEV", "ESC", "EV", "FM", "FPM", "FPS", "FWD",
    "G", "GCAS", "HUD", "HWY", "I", "LB", "LT", "MPH", "NM", "OFL", "PHEV", "PT", "PTS", "RB", "RC", "RMS", "RT", "RWD",
    "SPACE", "TV", "WASD",
];

/// What the words before a key are, when the key is one letter: "PRESS A", "HOLD X", "THEN Y".
const BEFORE_A_KEY: &[&str] = &["PRESS", "HOLD", "TAP", "THEN", "AND", "OR", "SWAP", "IS", "=", "USE"];

/// Every name, with how it is shown. The cars' names come from their own list.
pub fn names() -> &'static [(String, String)] {
    static ALL: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    ALL.get_or_init(make)
}

fn make() -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = NAMES.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    // What a make is called: each of its words keeps a capital, but for a unit or a key on the list.
    for make in guns_flight::car::makes::ALL {
        let name = make.name;
        if name.starts_with("THE ") {
            continue; // "THE TUG" is a thing, and goes by sentence case
        }
        let shown: Vec<String> = name.split(' ').map(|word| if KEPT.contains(&word) || word.chars().any(|c| c.is_ascii_digit()) { word.to_string() } else { capital(word) }).collect();
        all.push((name.to_string(), shown.join(" ")));
    }
    all
}

/// Whether a line is all capitals, and so is shown another way: it has a letter and no small one.
pub fn is_shouted(text: &str) -> bool {
    text.chars().any(|c| c.is_uppercase() && c.is_alphabetic() && !("ⒶⒷⓍⓎ".contains(c))) && !text.chars().any(char::is_lowercase)
}

/// The letters and figures of a word, without what stands round them: "FM," is "FM".
fn core(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_ascii_alphanumeric())
}

/// What stands before and after them in the word.
fn around(word: &str) -> (&str, &str) {
    let at = word.find(core(word)).unwrap_or(0);
    let (head, rest) = word.split_at(at);
    (head, &rest[core(word).len()..])
}

fn small(word: &str) -> String {
    word.to_lowercase()
}

/// A word with its first letter a capital.
fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |c| c.to_uppercase().collect::<String>() + &small(letters.as_str()))
}

/// A name of several words that begins with these words, and how it is shown.
fn phrase<'a>(names: &'a [(String, String)], words: &[&str]) -> Option<(usize, &'a str)> {
    names.iter().filter(|(name, _)| name.contains(' ')).find_map(|(name, shown)| {
        let parts: Vec<&str> = name.split(' ').collect();
        let fits = words.len() >= parts.len() && parts.iter().zip(words).all(|(part, word)| core(word).eq_ignore_ascii_case(part));
        fits.then_some((parts.len(), shown.as_str()))
    })
}

/// A word with no small letter, as it is shown. `key` says a single letter is a key on a controller.
fn one_word(bare: &str, names: &[(String, String)], start: bool, key: bool) -> String {
    let kept = |word: &str| KEPT.iter().any(|k| k.eq_ignore_ascii_case(word)) || names.iter().any(|(name, _)| name.eq_ignore_ascii_case(word));
    if bare.chars().any(|c| c.is_ascii_digit()) || bare.contains('/') || (key && bare.chars().count() == 1) {
        return bare.to_string(); // V8, P1, KM/H and a key keep their own spelling
    }
    let parts: Vec<String> = bare.split('-').map(|part| if kept(part) || part.chars().any(|c| c.is_ascii_digit()) { part.to_string() } else { small(part) }).collect();
    let joined = parts.join("-");
    if !start {
        return joined;
    }
    // Only the first letter is made large: what is kept is kept at the head of a line too, "RT" and "HUD" and "AWD".
    let mut letters = joined.chars();
    letters.next().map_or_else(String::new, |c| c.to_uppercase().collect::<String>() + letters.as_str())
}

/// The line as it is shown. One that is all capitals comes in sentence case, and any other comes as it is.
pub fn shown(text: &str) -> Cow<'_, str> {
    if !is_shouted(text) {
        return Cow::Borrowed(text);
    }
    let names = names();
    let words: Vec<&str> = text.split(' ').collect();
    let mut out = Vec::with_capacity(words.len());
    let mut start = true; // a sentence begins with this word
    let mut at = 0;
    while at < words.len() {
        let word = words[at];
        let bare = core(word);
        let (head, tail) = around(word);
        if bare.is_empty() {
            out.push(word.to_string());
            at += 1;
            continue;
        }
        if let Some((more, together)) = phrase(names, &words[at..]) {
            // The name stands as written, with what stood round its first and last word.
            let last = words[at + more - 1];
            out.push(format!("{head}{together}{}", around(last).1));
            start = around(last).1.trim().ends_with(['.', '!', '?']);
            at += more;
            continue;
        }
        let one = |w: &str| core(w).chars().count() == 1;
        let next = words.get(at + 1).copied().unwrap_or("");
        let before = if at > 0 { words[..at].iter().rev().find(|w| !core(w).is_empty()).copied().unwrap_or("") } else { "" };
        // "AND A GRAVEL BAR": the word before a thing, and no key.
        let article = bare == "A"
            && ["AND", "OR", "IS", "USE"].iter().any(|w| core(before).eq_ignore_ascii_case(w))
            && core(next).chars().count() > 1
            && !["TO", "AND", "OR", "THEN", "FOR"].contains(&core(next));
        // One letter that is a key: named after PRESS or HOLD, with a colon after it, in a row of spaced letters,
        // or in the column of keys that a page of two columns has.
        let key = one(word)
            && (next.starts_with([':', '/'])
                || tail.starts_with([':', '/'])
                || (one(before) && (one(next) || next.is_empty()))
                || (one(before) && ["AND", "OR"].contains(&core(next)) && words.get(at + 2).is_some_and(|w| one(w)))
                || text.contains("   ")
                || (BEFORE_A_KEY.iter().any(|k| core(before).eq_ignore_ascii_case(k)) && !article));
        // A name of one word is shown as the list says it is: "ALYESKA" as "Alyeska".
        let named = names.iter().find(|(name, _)| name.eq_ignore_ascii_case(bare)).map_or_else(|| one_word(bare, names, start, key), |(_, shown)| shown.clone());
        out.push(format!("{head}{}{tail}", named));
        start = tail.trim().ends_with(['.', '!', '?']);
        at += 1;
    }
    Cow::Owned(out.join(" "))
}

/// Hands [`shown`] to the words of every page, once. [`overlay::Overlay::text`] asks for it from then on.
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| overlay::set_shown(shown));
}

pub(crate) const STRIP: &str = "DRAG STRIP";
pub(crate) const KARTS: &str = "KARTS";
pub(crate) const DERBY: &str = "DRONE RACE";
pub(crate) const PLOUGH: &str = "SNOW PLOUGH";
pub(crate) const ROUGH: &str = "ROUGH TRACK";

pub(crate) fn strip_time(seconds: f64) -> String {
    format!("{seconds:.3}")
}

pub(crate) fn kart_place(place: usize) -> String { place.to_string() }

pub const TANDEM: &str = "ATTACK HELICOPTER";
pub const LOW_FLIGHT: &str = "LOW FLIGHT";

pub const SLED:&str="SNOWMOBILE";
pub const RIDE_SLED:&str="RIDE SNOWMOBILE";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_capitals_is_shown_in_sentence_case_with_its_names_kept() {
        for (written, shown_as) in [
            ("DOGFIGHT", "Dogfight"),
            ("PHOTOGRAPHS FOR DOT", "Photographs for Dot"),
            ("CAR: PICKUP", "Car: pickup"),
            ("RADIO: TURNAGAIN FM", "Radio: Turnagain FM"),
            ("HATCHER PASS 4X4", "Hatcher Pass 4X4"),
            ("FLY 250 KT AT 1500 FT. THEN 300.", "Fly 250 kt at 1500 ft. Then 300."),
            ("PRESS Ⓐ TO FLY", "Press Ⓐ to fly"),
            ("PRESS A TO FLY", "Press A to fly"),
            ("DOWN THEN X TO CATCH UP", "Down then X to catch up"),
            ("   B PASS", "   B pass"),
            ("THE F-15EX AND THE HUD", "The F-15EX and the HUD"),
            ("HOLD RT, TAP LB", "Hold RT, tap LB"),
            ("RT GO   LT BRAKE", "RT go   LT brake"),
            ("HUD SCALES OFF", "HUD scales off"),
            ("WASD   /   DROP PIN", "WASD   /   drop pin"),
            ("AWD  205 KW", "AWD  205 kW"),
            ("SWAP A AND B, X AND Y", "Swap A and B, X and Y"),
            ("TRAIN IN ALASKA OR CHOOSE A WORLD TO VISIT", "Train in Alaska or choose a world to visit"),
            ("THE AIRCRAFT, WHERE YOU BEGIN, AND A GRAVEL BAR", "The aircraft, where you begin, and a gravel bar"),
            ("HOLD B AND A TO LET GO", "Hold B and A to let go"),
            ("INDIAN TO BIRD CREEK", "Indian to Bird Creek"),
            ("MCHUGH CREEK", "McHugh Creek"),
            ("SHARE A SCREEN OR LINK MAC AND APPLE TV", "Share a screen or link Mac and Apple TV"),
            ("YOU ARE HERE", "You are here"),
            ("100", "100"),
            ("KM/H", "KM/H"),
            ("V8 FAST", "V8 fast"),
        ] {
            assert_eq!(shown(written), shown_as, "{written}");
        }
    }

    #[test]
    fn anything_with_a_small_letter_is_shown_as_it_is() {
        for text in ["Photographs for Dot", "Hatcher Pass", "km/h", "ABC def", "", "123", "Ⓐ Ⓑ"] {
            assert!(matches!(shown(text), Cow::Borrowed(_)), "{text}");
        }
        assert!(!is_shouted(""));
    }

    #[test]
    fn the_cars_names_come_from_their_own_list() {
        let names = names();
        for (written, shown_as) in [("TURNAGAIN TOURER", "Turnagain Tourer"), ("NORTHLINE V8", "Northline V8"), ("LINHAI JADE PHEV", "Linhai Jade PHEV")] {
            assert!(names.iter().any(|(a, b)| a == written && b == shown_as), "{written}");
        }
        assert!(!names.iter().any(|(a, _)| a == "THE TUG"), "the tug is a thing, not a make");
        assert_eq!(shown("DRIVE: NORTHLINE V8"), "Drive: Northline V8");
    }
}
