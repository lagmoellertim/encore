//! Player emojis (a Rune port of `lib/emojis.ts`): the picker's categories with the words search finds them by, and
//! which emoji each singer of a round shows.

use std::collections::{HashMap, HashSet};

pub const CATEGORIES: &[(&str, &[(&str, &str)])] = &[
    (
        "Animals",
        &[
            ("🐶", "dog puppy animal"),
            ("🐱", "cat kitten animal"),
            ("🦊", "fox animal"),
            ("🐻", "bear animal"),
            ("🐼", "panda bear animal"),
            ("🐨", "koala animal"),
            ("🐯", "tiger animal"),
            ("🦁", "lion animal"),
            ("🐮", "cow animal"),
            ("🐷", "pig animal"),
            ("🐸", "frog animal"),
            ("🐵", "monkey animal"),
            ("🐔", "chicken hen animal bird"),
            ("🐧", "penguin animal bird"),
            ("🦉", "owl animal bird"),
            ("🦄", "unicorn horse animal"),
            ("🐝", "bee insect animal"),
            ("🦋", "butterfly insect animal"),
            ("🐞", "ladybug beetle insect animal"),
            ("🐢", "turtle animal"),
            ("🐙", "octopus animal sea"),
            ("🦀", "crab animal sea"),
            ("🐳", "whale animal sea"),
            ("🐬", "dolphin animal sea"),
            ("🦈", "shark animal sea fish"),
            ("🐠", "fish tropical animal sea"),
            ("🦖", "dinosaur t-rex animal"),
            ("🐉", "dragon animal"),
            ("🦒", "giraffe animal"),
            ("🐘", "elephant animal"),
            ("🦔", "hedgehog animal"),
            ("🐰", "rabbit bunny animal"),
            ("🐭", "mouse animal"),
            ("🦩", "flamingo animal bird pink"),
            ("🦜", "parrot animal bird"),
            ("🐌", "snail animal"),
        ],
    ),
    (
        "Food",
        &[
            ("🍕", "pizza food"),
            ("🍔", "burger hamburger food"),
            ("🌮", "taco food"),
            ("🍩", "donut doughnut food sweet"),
            ("🍦", "ice cream food sweet"),
            ("🧁", "cupcake cake food sweet"),
            ("🍪", "cookie biscuit food sweet"),
            ("🍫", "chocolate food sweet"),
            ("🍿", "popcorn food"),
            ("🥨", "pretzel food"),
            ("🍓", "strawberry fruit food"),
            ("🍒", "cherry cherries fruit food"),
            ("🍉", "watermelon melon fruit food"),
            ("🍌", "banana fruit food"),
            ("🍍", "pineapple fruit food"),
            ("🥑", "avocado fruit food"),
            ("🍋", "lemon fruit food yellow"),
            ("🍎", "apple fruit food red"),
            ("🥕", "carrot vegetable food"),
            ("🍆", "aubergine eggplant vegetable food"),
            ("🌶️", "chili pepper hot food"),
            ("🍄", "mushroom food"),
            ("☕", "coffee drink hot"),
            ("🍹", "cocktail drink"),
            ("🍺", "beer drink"),
            ("🥂", "cheers champagne drink"),
        ],
    ),
    (
        "Nature",
        &[
            ("🌵", "cactus plant nature"),
            ("🌻", "sunflower flower nature"),
            ("🌹", "rose flower nature"),
            ("🌸", "blossom cherry flower nature"),
            ("🍀", "clover luck nature"),
            ("🌴", "palm tree nature"),
            ("🍁", "maple leaf nature autumn"),
            ("🌈", "rainbow sky"),
            ("☀️", "sun sky"),
            ("🌙", "moon night sky"),
            ("⭐", "star sky"),
            ("⚡", "lightning bolt zap"),
            ("🔥", "fire flame hot"),
            ("❄️", "snowflake snow cold winter"),
            ("💧", "drop water"),
            ("🌊", "wave water sea"),
            ("🪐", "planet saturn space"),
            ("☄️", "comet space"),
        ],
    ),
    (
        "Fun",
        &[
            ("🎤", "microphone mic sing karaoke music"),
            ("🎸", "guitar music rock"),
            ("🥁", "drum music"),
            ("🎹", "piano keyboard music"),
            ("🎺", "trumpet music"),
            ("🎷", "saxophone sax music"),
            ("🎻", "violin music"),
            ("🎧", "headphones music"),
            ("🎵", "note music"),
            ("💃", "dancer dance woman"),
            ("🕺", "dancer dance man disco"),
            ("🪩", "disco ball mirror party"),
            ("🎉", "party popper celebrate"),
            ("🎈", "balloon party"),
            ("🎁", "gift present party"),
            ("🎂", "birthday cake party"),
            ("🎮", "game controller video"),
            ("🎲", "dice game"),
            ("🧩", "puzzle piece game"),
            ("🎯", "target dart bullseye"),
            ("🎨", "art palette paint"),
            ("🎬", "movie film clapper"),
        ],
    ),
    (
        "Sport",
        &[
            ("⚽", "soccer football ball sport"),
            ("🏀", "basketball ball sport"),
            ("🎾", "tennis ball sport"),
            ("🏈", "american football ball sport"),
            ("🏐", "volleyball ball sport"),
            ("🏓", "ping pong table tennis sport"),
            ("⛳", "golf sport"),
            ("🛹", "skateboard sport"),
            ("🏆", "trophy cup winner"),
            ("🥇", "gold medal winner first"),
        ],
    ),
    (
        "Things",
        &[
            ("👑", "crown king queen royal"),
            ("💎", "gem diamond jewel"),
            ("🚀", "rocket space"),
            ("🛸", "ufo flying saucer alien space"),
            ("✈️", "airplane plane travel"),
            ("🚗", "car"),
            ("🏎️", "race car"),
            ("🚲", "bicycle bike"),
            ("⚓", "anchor sea"),
            ("🎩", "top hat"),
            ("🕶️", "sunglasses cool"),
            ("🧢", "cap hat"),
            ("💡", "light bulb idea"),
            ("🔑", "key"),
            ("⏰", "alarm clock time"),
            ("📷", "camera photo"),
            ("📚", "books"),
            ("✏️", "pencil"),
            ("🧲", "magnet"),
            ("🔮", "crystal ball magic"),
            ("🪄", "magic wand"),
            ("🧸", "teddy bear toy"),
            ("🪁", "kite"),
            ("☂️", "umbrella rain"),
        ],
    ),
    (
        "People",
        &[
            ("😎", "cool sunglasses face"),
            ("😄", "smile happy face"),
            ("😂", "laugh tears face"),
            ("😍", "heart eyes love face"),
            ("🤩", "star struck face"),
            ("🥳", "party face celebrate"),
            ("😜", "wink tongue face"),
            ("🤠", "cowboy face"),
            ("🤓", "nerd glasses face"),
            ("😇", "angel halo face"),
            ("😈", "devil face"),
            ("🤖", "robot face"),
            ("👽", "alien face space"),
            ("👻", "ghost boo"),
            ("💀", "skull"),
            ("🎃", "pumpkin halloween"),
            ("🤡", "clown face"),
            ("🥷", "ninja"),
            ("🧙", "wizard mage magic"),
            ("🧛", "vampire"),
            ("🧜", "mermaid sea"),
            ("🦸", "superhero hero"),
            ("👸", "princess"),
            ("🤴", "prince"),
            ("👍", "thumbs up"),
            ("✌️", "peace victory hand"),
            ("🤘", "rock horns hand"),
            ("👋", "wave hello hand"),
        ],
    ),
    (
        "Hearts",
        &[
            ("❤️", "heart red love"),
            ("🧡", "heart orange love"),
            ("💛", "heart yellow love"),
            ("💚", "heart green love"),
            ("💙", "heart blue love"),
            ("💜", "heart purple love"),
            ("🖤", "heart black love"),
            ("💖", "heart sparkle love"),
            ("✨", "sparkles stars"),
            ("💥", "boom collision"),
            ("💫", "dizzy star"),
            ("🍭", "lollipop candy sweet"),
        ],
    ),
];

/// The category an emoji is in; none when it isn't on the list (one typed into the search).
pub fn category_of(emoji: &str) -> Option<usize> {
    CATEGORIES
        .iter()
        .position(|(_, l)| l.iter().any(|(e, _)| *e == emoji))
}

fn starts_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x2190..=0x21FF | 0x2300..=0x23FF)
}

/// Every emoji in a text, in order, each once (a flag or a family counts as one). Other characters are ignored.
pub fn emojis_in(s: &str) -> Vec<String> {
    let flag = |c: char| matches!(c as u32, 0x1F1E6..=0x1F1FF);
    let mut found: Vec<String> = Vec::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if !starts_emoji(c) {
            continue;
        }
        let mut e = String::from(c);
        if flag(c) {
            if let Some(d) = it.next_if(|d| flag(*d)) {
                e.push(d);
            }
        }
        while let Some(d) =
            it.next_if(|d| matches!(*d as u32, 0xFE0F | 0x200D | 0x20E3 | 0x1F3FB..=0x1F3FF))
        {
            e.push(d);
            if d == '\u{200d}' {
                if let Some(x) = it.next() {
                    e.push(x);
                }
            }
        }
        if !found.contains(&e) {
            found.push(e);
        }
    }
    found
}

/// Emojis typed into the search first, then the list's with a word that starts with each word searched for. An empty
/// search shows the whole list.
pub fn search(query: &str) -> Vec<String> {
    let typed = emojis_in(query);
    let cleaned: String = query
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let all = CATEGORIES.iter().flat_map(|(_, l)| l.iter());
    if words.is_empty() {
        return if typed.is_empty() {
            all.map(|(e, _)| e.to_string()).collect()
        } else {
            typed
        };
    }
    let mut out = typed;
    for (e, w) in all {
        if words.iter().all(|q| w.split(' ').any(|o| o.starts_with(q)))
            && !out.iter().any(|t| t == e)
        {
            out.push(e.to_string());
        }
    }
    out
}

/// A name's emoji: names are matched without regard to case, as the name list matches them.
pub fn emoji_of(by_name: &HashMap<String, String>, name: Option<&str>) -> Option<String> {
    let name = name.filter(|n| !n.is_empty())?;
    by_name
        .get(name)
        .or_else(|| {
            let lower = name.to_lowercase();
            by_name
                .iter()
                .find(|(n, _)| n.to_lowercase() == lower)
                .map(|(_, e)| e)
        })
        .cloned()
}

/// Each mic's emoji in this round: when two singers have saved the same one, the first keeps it.
pub fn round_emojis<'a>(
    singers: impl IntoIterator<Item = (u32, Option<&'a str>)>,
    by_name: &HashMap<String, String>,
) -> HashMap<u32, String> {
    let mut used = HashSet::new();
    let mut out = HashMap::new();
    for (mic, name) in singers {
        if let Some(e) = emoji_of(by_name, name) {
            if used.insert(e.clone()) {
                out.insert(mic, e);
            }
        }
    }
    out
}

/// The emojis other singers in the round have, with who has each.
pub fn taken_emojis<'a>(
    singers: impl IntoIterator<Item = Option<&'a str>>,
    by_name: &HashMap<String, String>,
    for_name: &str,
) -> HashMap<String, String> {
    let lower = for_name.to_lowercase();
    let mut out = HashMap::new();
    for name in singers
        .into_iter()
        .flatten()
        .filter(|n| n.to_lowercase() != lower)
    {
        if let Some(e) = emoji_of(by_name, Some(name)) {
            out.entry(e).or_insert_with(|| name.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_by_word_starts_and_typed_emojis() {
        assert_eq!(search("pengu"), vec!["🐧"]);
        assert_eq!(search("🇩🇪 x")[0], "🇩🇪");
        assert_eq!(emojis_in("a👨‍👩‍👧b❤️"), vec!["👨‍👩‍👧", "❤️"]);
        assert_eq!(
            search("").len(),
            CATEGORIES.iter().map(|c| c.1.len()).sum::<usize>()
        );
    }

    #[test]
    fn one_emoji_per_round() {
        let by: HashMap<String, String> = [
            ("Ann".to_string(), "🐶".to_string()),
            ("Bo".to_string(), "🐶".to_string()),
        ]
        .into();
        let r = round_emojis([(1, Some("ann")), (2, Some("Bo")), (3, None)], &by);
        assert_eq!(r.len(), 1);
        assert_eq!(
            taken_emojis([Some("Ann"), Some("Bo")], &by, "Bo")
                .get("🐶")
                .map(String::as_str),
            Some("Ann")
        );
    }
}
