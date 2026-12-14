//! The story save's own award flags.
//!
//! The body is an ASAV file: a header, then an AES-256-CTR payload, then a
//! tag. Save Garage documents that framing
//! (https://github.com/NotHGM/save-garage). Inside, LZ4 wraps a JSAV document
//! whose challenge list is JSON. The names and scores are the Xbox list, so a
//! locked row can stay hidden until the player asks to see it.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use aes::Aes256;
use aes::cipher::{KeyIvInit, StreamCipher};
use ctr::Ctr128BE;
use serde::Serialize;
use sha2::digest::generic_array::GenericArray;

const HEADER: usize = 0x170;
const MAX_SAVE: u64 = 32 * 1024 * 1024;
const TAG: usize = 32;
const CHALLENGES: u32 = 0x3000010d;
const SCORE_TOTAL: u16 = 1000;

const SAVE_KEY: [u8; 32] = [
    0x76, 0xa1, 0x50, 0x74, 0xd1, 0xda, 0xee, 0xa8, 0x7a, 0x1d, 0x19, 0xef, 0xac, 0x61, 0xe8, 0xba, 0xb3, 0xcc, 0xe5, 0xa1, 0x96, 0x58, 0xc5, 0xf5, 0xcb, 0x99, 0x8d, 0x22, 0x61, 0x91, 0x9e, 0xb2,
];
const COUNTER: [u8; 16] = [0x63, 0x70, 0xed, 0xc3, 0xc5, 0x8a, 0xa5, 0x6e, 0xaa, 0xc4, 0x55, 0x0b, 0x68, 0x55, 0x6e, 0x06];
const INNER: [u32; 8] = [0x4710eaaa, 0x037ccc2c, 0x6f0951e4, 0xf47e5cab, 0x4336b48a, 0xd406ccbd, 0xffb06142, 0x3ab12b69];
const OUTER: [u32; 8] = [0x249f1d72, 0x38af7fb4, 0xfb751a8b, 0x18cc9974, 0x1983ca88, 0x9600194a, 0x1f423665, 0x81b17751];

#[derive(Clone, Copy)]
struct AwardDef {
    id: &'static str,
    points: u16,
    secret: bool,
    name: &'static str,
    about: &'static str,
    save_key: Option<&'static str>,
}

fn catalog() -> Vec<AwardDef> {
    include_str!("awards.tsv")
        .lines()
        .filter(|l| !l.is_empty())
        .map(|line| {
            let mut f = line.split('\t');
            let id = f.next().unwrap_or("");
            let points = f.next().unwrap_or("0").parse().unwrap_or(0);
            let secret = f.next().unwrap_or("") == "secret";
            let name = f.next().unwrap_or("");
            let about = f.next().unwrap_or("");
            let key = f.next().filter(|k| k.starts_with("0x"));
            AwardDef { id, points, secret, name, about, save_key: key }
        })
        .collect()
}

#[derive(Serialize, Clone)]
pub struct Award {
    id: String,
    name: String,
    about: String,
    points: u16,
    secret: bool,
    unlocked: bool,
}

#[derive(Serialize, Clone)]
pub struct Awards {
    score: u16,
    score_total: u16,
    unlocked: u16,
    total: u16,
    /// Story completion from the same header, when it is a real 0–100.
    percent: Option<f32>,
    items: Vec<Award>,
}

/// Read award flags from an ASAV body (`vN/0`). `Err` means the file was not
/// that format, so the page says it has not been read.
pub fn read(path: &Path) -> Result<Awards, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    file.take(MAX_SAVE + 1).read_to_end(&mut raw).map_err(|e| e.to_string())?;
    if raw.len() as u64 > MAX_SAVE {
        return Err("save is too large".into());
    }
    decode(&mut raw, path)
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap_or([0; 4]))
}

fn header_checksum(header: &[u8]) -> u32 {
    let mut sum = 0x4bf672edu32;
    for (offset, &byte) in header.iter().enumerate() {
        if !(0x160..0x164).contains(&offset) {
            sum = sum.wrapping_add_signed(i32::from(byte as i8));
        }
        sum = sum.wrapping_add(sum << 10);
        sum ^= sum >> 6;
    }
    sum = sum.wrapping_add(sum << 3);
    sum ^= sum >> 11;
    sum.wrapping_add(sum << 15)
}

fn hash_from(mut state: [u32; 8], bytes: &[u8]) -> [u8; TAG] {
    let mut i = 0;
    while i + 64 <= bytes.len() {
        let mut block = [0u8; 64];
        block.copy_from_slice(&bytes[i..i + 64]);
        sha2::compress256(&mut state, &[GenericArray::from(block)]);
        i += 64;
    }
    let tail = &bytes[i..];
    let mut padding = [0u8; 128];
    padding[..tail.len()].copy_from_slice(tail);
    padding[tail.len()] = 0x80;
    let end = if tail.len() < 56 { 64 } else { 128 };
    padding[end - 8..end].copy_from_slice(&((bytes.len() as u64 + 64) * 8).to_be_bytes());
    let mut block = [0u8; 64];
    block.copy_from_slice(&padding[..64]);
    sha2::compress256(&mut state, &[GenericArray::from(block)]);
    if end == 128 {
        block.copy_from_slice(&padding[64..128]);
        sha2::compress256(&mut state, &[GenericArray::from(block)]);
    }
    let mut hash = [0u8; TAG];
    for (word, chunk) in state.into_iter().zip(hash.chunks_exact_mut(4)) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    hash
}

/// The 93 main missions, in order. The same list the story bar uses.
const STORY: [&str; 93] = [
    "Prologue", "Gone Fishing", "Gear Up", "Just a Scratch", "Lab Fees", "Unwanted Attention", "Pipework", "Hey Arnold!", "Island Dreams", "Feng Shui", "Coming Home", "Buck Me", "Clean Up After Donnie", "Down to Earth", "Clear Skies", "Day Release", "Swamped", "Don Gone", "Recalibration", "Tourist Trap", "Home Sweet Home", "Discharge Time", "What's in the Bag?", "Ambulance Chaser", "Just Moved In", "Girls' Trip", "Moses", "Daily Driver", "Slam Dunk", "Breakfast Run", "Coffee Break", "Afternoon Delight", "Thrillbillies", "Twist Wrist, Smash, Grab", "Checking Out", "Welcome to Vice City", "Dealer's Choice", "Meet the Heders", "Dubious Provenance", "Mami Knows Best", "South Leonida Real Estate", "Tyrone", "Here, Kitty Kitty", "Kitty Litter Labs", "Car Service", "Top Billing", "Boobie Time", "First Impressions", "Crosstown Traffic", "Credit Check", "Steal the Zorruso for Randy", "Sinfrontera National Bank", "Security Expert", "Ride or Die", "Company Property", "The Missing Link", "Safe Word", "Cooties", "Bricked Up", "Hidden Charges", "The Cartel Heist", "Ocean Beach", "Another Life", "Company Cars", "Lawyer Up", "Party Hard", "Heavy Lifting", "Photo/Shoot", "Making Gainz", "Watch It", "Cash Injections", "Amateur Hour", "Dirty Work", "Too Much Baggage", "Adventures in Babysitting", "Fresh Evidence", "Power Play", "Child's Play", "Headliners", "Close Surveillance", "Delivery Method", "Team Building", "Fully Catered", "VCIA Takedown", "Sunset", "Starting from Zero", "Bird in the Hand", "Taking Liberties", "VC Baby", "Doggie Bag", "Operation Savage Glory", "Protective Custody", "The End of the Road",
];

/// Story awards, and the mission index (0-based) the save has to be past.
const MILESTONES: &[(&str, usize)] = &[
    ("just-like-paradise", 1),
    ("paradise-lost", 21),
    ("trust", 29),
    ("t-s-ass-drug-money", 34),
    ("vice-city-baby", 60),
    ("break-the-bank", 60),
    ("family-matters", 77),
    ("dwnfall", 78),
    ("hi-jacked", 83),
    ("top-of-the-world-ma", 85),
    ("snow-storm", 90),
    ("you-gotta-know-when-to-get-off", 92),
];

fn norm_title(raw: &str) -> String {
    let mut s = raw.trim();
    if s.len() >= 10 && s[..10].eq_ignore_ascii_case("(autosave)") {
        s = s[10..].trim();
    }
    if let Some(open) = s.rfind('(') {
        let tail = s[open..].trim();
        if tail.ends_with(')') && tail.contains('%') {
            s = s[..open].trim();
        }
    }
    let mut out = String::new();
    for c in s.chars() {
        if c == '\'' || c == '\u{2019}' {
            continue;
        }
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

fn mission_index(title: &str) -> Option<usize> {
    let key = norm_title(title);
    STORY.iter().position(|name| norm_title(name) == key)
}

/// The slot header beside an ASAV body (`vN/1`), which holds the mission name.
fn slot_title(body: &Path) -> String {
    let Some(dir) = body.parent() else { return String::new() };
    let bytes = std::fs::read(dir.join("1")).unwrap_or_default();
    let words: Vec<u16> = bytes.get(0x24..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&w| w != 0).take(128).collect();
    String::from_utf16_lossy(&words)
}

fn decode(raw: &mut [u8], path: &Path) -> Result<Awards, String> {
    if raw.len() < HEADER + TAG + 16 || &raw[..4] != b"ASAV" {
        return Err("not a story save".into());
    }
    let header = &raw[..HEADER];
    let packed_end = word(header, 0x18) as usize;
    let decoded_end = word(header, 0x1c) as usize;
    let pct_bits = word(header, 0x158);
    let percent = f32::from_bits(pct_bits);
    let percent = (percent.is_finite() && (0.0..=100.0).contains(&percent)).then_some(percent);
    if word(header, 4) != 2 || word(header, 20) as usize != HEADER || word(header, 0x168) as usize != raw.len() || header_checksum(header) != word(header, 0x160) {
        return Err("story save header does not check".into());
    }
    if packed_end <= HEADER || packed_end + TAG >= raw.len() || decoded_end <= HEADER || decoded_end - HEADER > 64 * 1024 * 1024 {
        return Err("story save sizes do not fit".into());
    }
    let (covered, tag) = raw.split_at_mut(raw.len() - TAG);
    let padding = covered.len() - packed_end;
    if !(1..=16).contains(&padding) || !(covered.len() - HEADER).is_multiple_of(16) || hash_from(OUTER, &hash_from(INNER, covered)) != *tag {
        return Err("story save did not check".into());
    }
    let mut cipher = Ctr128BE::<Aes256>::new(&SAVE_KEY.into(), &COUNTER.into());
    cipher.apply_keystream(&mut covered[HEADER..]);
    if covered[packed_end..].iter().any(|&b| b != padding as u8) {
        return Err("story save padding does not match".into());
    }
    let mut jsav = vec![0u8; decoded_end - HEADER];
    let len = lz4_flex::block::decompress_into(&covered[HEADER..packed_end], &mut jsav).map_err(|_| "story save did not unpack".to_string())?;
    if len != jsav.len() || jsav.len() < 16 || &jsav[..4] != b"JSAV" {
        return Err("story save data is not JSAV".into());
    }
    let code_count = word(&jsav, 8) as usize;
    let count = code_count + word(&jsav, 12) as usize;
    if count == 0 || count > 4096 {
        return Err("story save index is empty".into());
    }
    let index_end = 16 + count * 20;
    let index = jsav.get(16..index_end).ok_or("story save index is short")?;
    let block = index.chunks_exact(20).take(code_count).find(|e| word(e, 0) == CHALLENGES).ok_or("story save has no challenge list")?;
    let offset = word(block, 12) as usize;
    let size = word(block, 16) as usize;
    let end = offset.checked_add(size).ok_or("challenge list is out of range")?;
    let section = jsav.get(offset..end).ok_or("challenge list is short")?;
    let json: serde_json::Value = serde_json::from_slice(section).map_err(|_| "challenge list is not readable".to_string())?;
    let records = json["$0x7a47cb05"]["$0x3000010d"]["$0x0d01aa6b"]
        .as_array()
        .and_then(|sets| sets.iter().find(|set| set["$0xe3232852"]["$data"] == "0x348d4be2"))
        .and_then(|set| set["$0x272d68ad"].as_array())
        .ok_or("challenge list has no award set")?;

    let list = catalog();
    // A mid-story save that still marks 100% completion has the blank flags
    // this build writes for every award. Those do not mean it was earned.
    let blank = percent != Some(100.0) && records.iter().any(|r| r["$0xb96168ee"]["$data"] == "0x8b8e2c87" && r["$0x5b6d61b8"].as_bool() == Some(true));
    let mut on: Vec<&str> = Vec::new();
    if blank {
        if let Some(at) = mission_index(&slot_title(path)) {
            for (id, after) in MILESTONES {
                if at > *after {
                    on.push(id);
                }
            }
        }
    } else {
        for record in records {
            let key = record["$0xb96168ee"]["$data"].as_str().unwrap_or("");
            if record["$0x5b6d61b8"].as_bool() == Some(true) {
                if let Some(def) = list.iter().find(|a| a.save_key == Some(key)) {
                    on.push(def.id);
                }
            }
        }
        if percent == Some(100.0) {
            on.push("a-long-road");
        }
        if list.iter().filter(|a| a.save_key.is_some()).all(|a| on.contains(&a.id)) {
            on.push("vice-got-a-price");
        }
    }
    let items: Vec<Award> = list
        .iter()
        .map(|a| Award {
            id: a.id.to_string(),
            name: a.name.to_string(),
            about: a.about.to_string(),
            points: a.points,
            secret: a.secret,
            unlocked: on.contains(&a.id),
        })
        .collect();
    let unlocked = items.iter().filter(|a| a.unlocked).count() as u16;
    let score = items.iter().filter(|a| a.unlocked).map(|a| a.points).sum();
    Ok(Awards { score, score_total: SCORE_TOTAL, unlocked, total: items.len() as u16, percent, items })
}

#[cfg(test)]
mod tests {
    #[test]
    fn catalog_has_the_full_list() {
        let n = super::catalog().len();
        assert_eq!(n, 55, "award list");
    }

    #[test]
    fn reads_a_save_when_asked() {
        let Ok(path) = std::env::var("AWARD_SAVE") else { return };
        let awards = super::read(std::path::Path::new(&path)).expect("decode");
        if std::env::var("AWARD_DUMP").is_ok() {
            eprintln!("score {} unlocked {}", awards.score, awards.unlocked);
        }
        assert_eq!(awards.total, 55);
        if awards.percent.is_some_and(|p| p < 70.0) {
            assert!(awards.items.iter().any(|a| a.id == "paradise-lost" && a.unlocked), "chapter 1");
            assert!(!awards.items.iter().any(|a| a.id == "a-long-road" && a.unlocked));
            assert!(awards.unlocked <= 12, "blank flags counted as unlocked: {}", awards.unlocked);
        }
    }

    #[test]
    fn places_the_autosave_mission() {
        assert_eq!(super::STORY.len(), 93);
        assert_eq!(super::STORY[1], "Gone Fishing");
        assert_eq!(super::STORY[21], "Discharge Time");
        assert_eq!(super::STORY[29], "Breakfast Run");
        assert_eq!(super::STORY[34], "Checking Out");
        assert_eq!(super::STORY[38], "Dubious Provenance");
        assert_eq!(super::STORY[59], "Hidden Charges");
        assert_eq!(super::STORY[60], "The Cartel Heist");
        assert_eq!(super::STORY[77], "Child's Play");
        assert_eq!(super::STORY[78], "Headliners");
        assert_eq!(super::STORY[83], "VCIA Takedown");
        assert_eq!(super::STORY[85], "Starting from Zero");
        assert_eq!(super::STORY[90], "Operation Savage Glory");
        assert_eq!(super::STORY[92], "The End of the Road");
        assert_eq!(super::mission_index("(Autosave) Dubious Provenance"), Some(38));
    }
}
