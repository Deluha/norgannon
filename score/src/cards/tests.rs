use super::verdict::compare;
use super::*;
use crate::corpus::{Time, find, from_path};
use crate::engine::Nor;

/// Both lack lines, so they have real reports.
fn decks() -> Vec<Deck> {
    let named = |name: &str| {
        let mut deck = deck(&Nor, &find(name).unwrap()).unwrap();
        deck.name = page::file_name(name, std::iter::empty());
        deck
    };
    vec![named("checkout"), named("auth")]
}

fn original(name: &str) -> Vec<String> {
    let path = format!("{}/files/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(path).unwrap().lines().map(str::to_string).collect()
}

fn of(deck: &Deck, source: Source) -> Vec<&Card> {
    deck.cards.iter().filter(|card| card.source == source).collect()
}

/// The line that a deleted one left its gap below, in numbers of the copy.
fn gap(deck: &Deck, line: usize) -> usize {
    let mut kept = deck.lines.iter().peekable();
    let original = original(&deck.name);
    original[..line - 1].iter().filter(|line| kept.next_if_eq(line).is_some()).count()
}

#[test]
fn each_card_is_what_the_key_says() {
    for deck in decks() {
        let name = &deck.name;
        let (real, planted) = (of(&deck, Source::Real), of(&deck, Source::Planted));
        let misplaced = of(&deck, Source::Misplaced);
        assert!(!real.is_empty() && deck.left_out == 0, "{name}");
        assert_eq!(planted.len(), misplaced.len(), "{name}");
        assert!(planted.len() >= LEAST.max(real.len()), "{name}");

        let original = original(name);
        // More lines are gone than have a card, so the length of a text does not tell the mix.
        let gone = original.len() - deck.lines.len();
        assert!(gone > 2 * planted.len(), "{name}: {gone}");
        for card in &planted {
            let gap = gap(&deck, card.line.unwrap());
            assert!(card.place.0 <= gap && gap < card.place.1, "{name}: {card:?}, {gap}");
        }
        for card in &misplaced {
            let gap = gap(&deck, card.line.unwrap());
            assert!(
                gap + 10 <= card.place.0 || card.place.1 + 10 <= gap,
                "{name}: {card:?}, {gap}"
            );
        }
        // The same words on two cards would say that one of them is in a wrong place.
        for card in &misplaced {
            let twins = deck.cards.iter().filter(|other| other.line == card.line);
            assert_eq!(twins.count(), 1, "{name}: {card:?}");
        }
        assert!(real.iter().all(|card| card.line.is_none()));
    }
}

/// Takes the lines of the log out of a card, and every number. What is left must be the same for all.
#[test]
fn a_card_does_not_say_where_it_comes_from() {
    let decks = decks();
    let (files, key) = pages(&decks);
    let form = |text: &str| {
        let words = text.lines().filter(|line| {
            let first = line.chars().next().unwrap_or('-');
            let proposed = line.starts_with(" ?  ") || line.starts_with("or  ");
            !proposed && !(matches!(first, ' ' | '|') && !line.contains("are left out here"))
        });
        let words: Vec<String> =
            words.map(|line| line.replace(|c: char| c.is_ascii_digit(), "")).collect();
        words.join("\n")
    };
    let text = |name: &str| format!("Card \nText {name}\n\nProposed: a line is absent, somewhere");
    let (mut cards, mut copies) = (0, 0);
    for (name, content) in &files {
        if let Some(name) = name.strip_prefix("texts/") {
            let deck = decks.iter().find(|deck| deck.name == name).unwrap();
            assert_eq!(content.lines().collect::<Vec<_>>(), deck.lines);
            copies += 1;
            continue;
        }
        cards += 1;
        assert_eq!(*name, format!("{cards:03}.txt"));
        let form = form(content);
        let (head, rest) = form.split_once("somewhere").unwrap();
        let deck = decks.iter().find(|deck| head.contains(&deck.name)).unwrap();
        assert_eq!(format!("{head}somewhere"), text(&deck.name));
        let (place, rest) = rest.split_once('\n').unwrap();
        let places = [" between lines  and ", " above line ", " below line ", " in the whole text"];
        assert!(places.contains(&place), "{place}");
        let rest = rest.replace("|   lines are left out here. The text has them\n", "");
        assert_eq!(rest, "\n\n--- below here\n--- above here", "{name}");
        // Nor do the places that depend on it: a code, a label, a word of ours.
        let said = &key["cards"][cards - 1];
        assert!(!content.contains(said["code"].as_str().unwrap()), "{name}");
        for word in ["planted", "misplaced", "missing", "unusual", "deleted", "promise", "rebuild"]
        {
            assert!(!content.to_lowercase().contains(word), "{name}: {word}");
        }
    }
    assert_eq!((cards, copies), (key["cards"].as_array().unwrap().len(), 2));
    assert!(format!("{key:#}").starts_with("{\n  \"DO NOT OPEN\": \"Whoever judges"));
}

/// Where a card stands among the others says nothing. Each third of a deck would hold one origin if
/// it were not shuffled.
#[test]
fn the_order_is_mixed() {
    for deck in decks() {
        let sources: Vec<Source> = deck.cards.iter().map(|card| card.source).collect();
        let changes = sources.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(3 * changes >= sources.len(), "{}: {sources:?}", deck.name);
        for source in [Source::Planted, Source::Misplaced] {
            let middle = (sources.len() - 1) as f64 / 2.0;
            let of = sources.iter().enumerate().filter(|(_, is)| **is == source);
            let at: Vec<f64> = of.map(|(at, _)| at as f64).collect();
            let mean = at.iter().sum::<f64>() / at.len() as f64;
            assert!((mean - middle).abs() < sources.len() as f64 / 4.0, "{sources:?}");
        }
    }
}

#[test]
fn the_same_file_gives_the_same_cards() {
    let (first, second) = (pages(&decks()), pages(&decks()));
    assert!(first == second);
    // Also from another folder. A path has no other name than its last part.
    let path = std::env::temp_dir().join(format!("nor-cards-{}", std::process::id()));
    fs::create_dir_all(&path).unwrap();
    let copy = path.join("auth.log");
    fs::write(&copy, original("auth.log").join("\n") + "\n").unwrap();
    let both = [copy.to_str().unwrap(), &format!("{}/files/auth.log", env!("CARGO_MANIFEST_DIR"))]
        .map(|path| pages(&[deck(&Nor, &from_path(path)).unwrap()]));
    fs::remove_dir_all(&path).unwrap();
    assert!(both[0] == both[1]);
}

#[test]
fn hostile_text_cannot_move_the_cursor() {
    let text: String = original("auth.log")
        .iter()
        .map(|line| format!("{line} \x1b[2J\x07\u{202e}\x1b]0;title\x07\r\n"))
        .collect();
    let stamp = from_path(&format!("{}/files/auth.log", env!("CARGO_MANIFEST_DIR")));
    let time = Time((stamp.samples)().unwrap()[0].time.0.clone());
    let bytes = text.into_bytes();
    let sample = Sample { name: "x".into(), bytes, time, labels: None, protectable: None };
    let (files, _) = pages(&[from_sample(&Nor, &sample).unwrap()]);
    for (name, content) in &files {
        let bad = content.chars().find(|c| (c.is_control() && *c != '\n') || *c == '\u{202e}');
        assert_eq!(bad, None, "{name}");
    }
    assert!(files[0].1.contains("\\u{1b}]0;title\\u{7}"), "{}", files[0].1);
    let names = page::file_name("/a/b\x1b[2J.log", std::iter::empty());
    assert_eq!(names, "b__2J.log");
    assert_eq!(page::file_name("../x", ["X.log", "x-2.log"].into_iter()), "x-3.log");
}

#[test]
fn a_place_is_drawn_from_end_to_end() {
    let lines: Vec<String> = (1..=300).map(|n| format!("line {n}")).collect();
    let shown = |place| page::card(7, "x.log", &["a {?}".into(), "b".into()], place, &lines);
    let gap = shown((100, 101));
    assert!(gap.starts_with(
        "Card 007\nText x.log\n\nProposed: a line is absent, somewhere between lines 100 and 101\n\n \
         ?  a {?}\nor  b\n\n   61  line 61\n"
    ));
    assert!(gap.contains("  100  line 100\n--- below here\n--- above here\n  101  line 101\n"));
    assert!(gap.ends_with("  140  line 140\n") && gap.matches("  line ").count() == 80, "{gap}");
    let wide = shown((0, 301));
    assert!(wide.contains("in the whole text") && wide.contains("|  260 lines are left out here"));
    assert!(wide.contains("below here\n|   1  line 1\n"), "{wide}");
    assert!(wide.contains("|  20  line 20\n|  260 ") && wide.contains("them\n| 281  line 281\n"));
    let few = shown((290, 301));
    assert!(
        few.contains("somewhere below line 290\n") && few.ends_with("line 300\n--- above here\n")
    );
}

#[test]
fn what_cannot_be_judged_is_refused() {
    for (name, why) in [
        ("postgres", "known to be false"),
        ("sales", "for logs only"),
        ("small:300-300", "one log at a time"),
        ("heartbeat-nights", "known to be false"),
    ] {
        let error = deck(&Nor, &find(name).unwrap()).err().unwrap();
        assert!(error.contains(why), "{error}");
    }
    let path = std::env::temp_dir().join(format!("nor-cards-short-{}.log", std::process::id()));
    fs::write(&path, "one\ntwo\n").unwrap();
    let error = deck(&Nor, &from_path(path.to_str().unwrap())).err().unwrap();
    fs::remove_file(&path).unwrap();
    assert!(error.contains("too few lines"), "{error}");
}

/// Five planted cards, five misplaced ones and three real ones, in two texts of 100 lines.
fn key() -> String {
    let card = |n: usize, text: &str, source: Source, label: &str| {
        json!({"card": n, "text": text, "source": source.word(), "label": label,
               "code": "ab2c", "deleted_line": null, "place": [1, 2]})
    };
    let mut cards: Vec<Value> = vec![];
    for n in 1..=5 {
        cards.push(card(n, "a.log", Source::Planted, "missing"));
    }
    for n in 6..=10 {
        cards.push(card(n, "b.log", Source::Misplaced, "missing"));
    }
    cards.push(card(11, "a.log", Source::Real, "missing"));
    cards.push(card(12, "b.log", Source::Real, "missing"));
    cards.push(card(13, "b.log", Source::Real, "unusual"));
    let texts =
        ["a.log", "b.log"].map(|name| json!({"name": name, "lines": 100, "real_without_card": 2}));
    json!({"round": "0123abcd", "texts": texts, "cards": cards}).to_string()
}

fn verdicts(words: [&str; 13]) -> String {
    let lines = words.iter().enumerate().map(|(at, word)| format!("{:03} {word}\n", at + 1));
    format!("# mine\nround 0123abcd\n\n{}", lines.collect::<String>())
}

#[test]
fn verdicts_are_counted() {
    let good = [
        "lost 3",
        "Lost 3, 4",
        "stopped 100",
        "lost 7 # it never closed",
        "edge 9",
        "nonsense 1",
        "ordinary 1 2",
        "unknown",
        "unknown 5",
        "edge 4",
        "lost 2",
        "lost",
        "stopped 8",
    ];
    let (text, counts) = compare(&key(), &verdicts(good)).unwrap();
    assert!(counts, "{text}");
    for part in [
        "lines that were really deleted        4 of 5     80%\n",
        "reports moved to a wrong place        5 of 5    100%\n",
        "both together                         9 of 10    90%\n",
        "counted as unknown: 2\n",
        "  a.log         1 of 1        0 of 0     2\n",
        "  b.log         0 of 1        1 of 1     2\n",
        "  all           1 of 2        1 of 1     4\n",
        "  missing          1         0         0         0         0         1\n",
        "  unusual          0         1         0         0         0         0\n",
        "not right, by card: 012\n",
    ] {
        assert!(text.contains(part), "{part}{text}");
    }
    // Eight of ten are enough, seven are not. Then nothing is said about the real ones.
    let mut edge = good;
    edge[5] = "lost 1";
    assert!(compare(&key(), &verdicts(edge)).unwrap().1);
    edge[6] = "stopped 1";
    let (text, counts) = compare(&key(), &verdicts(edge)).unwrap();
    assert!(!counts && text.contains("DOES NOT COUNT") && !text.contains("by card"), "{text}");
    assert!(!text.contains("a.log") && !text.contains("unusual"), "{text}");
    // A verdict without a line number is worth nothing, however right it is.
    let (text, counts) = compare(&key(), &verdicts(["lost"; 13])).unwrap();
    assert!(!counts && text.contains("0 of 5      0%") && text.contains("unknown: 13"), "{text}");
}

#[test]
fn verdicts_with_a_mistake_are_refused() {
    let good = verdicts(["lost 3"; 13]);
    assert!(compare(&key(), &good).is_ok());
    for (old, new, why) in [
        ("004 lost 3\n", "", "no verdict on these cards: 004"),
        ("004 lost 3\n", "003 lost 3\n", "card 003 has a verdict already"),
        ("004 lost 3\n", "004 lost 101\n", "a.log has no line 101"),
        ("004 lost 3\n", "004 lost 0\n", "a.log has no line 0"),
        ("004 lost 3\n", "004 lost it\n", "a.log has no line it"),
        ("004 lost 3\n", "004 gone 3\n", "none of the six"),
        ("004 lost 3\n", "004\n", "a card, a verdict and line numbers"),
        ("013 lost 3\n", "014 lost 3\n", "no card 014"),
        ("round 0123abcd", "", "round 0123abcd"),
        ("round 0123abcd", "round 99999999", "about other cards"),
    ] {
        let error = compare(&key(), &good.replace(old, new)).err().unwrap();
        assert!(error.contains(why), "{error}");
    }
    assert!(compare("{}", &good).is_err());
}
