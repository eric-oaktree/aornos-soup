//! The zoo: creatures kept to breed from, or to release into later worlds.
//!
//! Each is a small JSON file with its DNA, which is all it takes to grow it again.
use engine::genome::{split, Dna, FIELDS};
use engine::rules::Rules;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const FORMAT: u64 = 1;
const ENDING: &str = ".json";
/// Letters in a name.
pub const LONGEST: usize = 60;
const NONE: &str = "there is no such creature in the zoo";
const BAD: &str = "that is not valid creature DNA";

/// Always there, so that an empty world can be filled before anything has been kept: key, name and what it is.
pub const STARTERS: [(&str, &str, &str); 6] = [
    ("first-cell", "First cell", "Lives on broth, in the sea. Worlds usually start from this."),
    ("water-plant", "Water plant", "Lives on light, in the sea."),
    ("land-plant", "Land plant", "Lives on light, and has roots to drink with."),
    ("walker", "Walking grazer", "Eats plants on land."),
    ("fish", "Swimming grazer", "Eats plants in the sea."),
    ("hunter", "Hunter", "Eats animals on land."),
];

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// Values that three letters can tell apart.
const FINE: f64 = 262_144.0;

/// DNA as it is in the address of a page: three letters for each value.
pub fn encode(dna: &Dna) -> String {
    let mut out = String::with_capacity(dna.len() * FIELDS.len() * 3);
    for v in dna.iter().flatten() {
        let whole = (v * FINE).round().clamp(0.0, FINE - 1.0) as usize;
        [whole >> 12, whole >> 6, whole].iter().for_each(|part| out.push(LETTERS[part & 63] as char));
    }
    out
}

pub fn decode(text: &str) -> Result<Dna, String> {
    let letters: Option<Vec<usize>> = text.bytes().map(|b| LETTERS.iter().position(|l| *l == b)).collect();
    let letters = letters.filter(|l| l.len() % (3 * FIELDS.len()) == 0).ok_or(BAD)?;
    let values: Vec<f64> = letters.chunks(3).map(|l| (l[0] << 12 | l[1] << 6 | l[2]) as f64 / FINE).collect();
    checked(split(&values))
}

/// The same DNA, if it is any. Files and addresses can be edited or damaged.
fn checked(dna: Dna) -> Result<Dna, String> {
    let fine = !dna.is_empty() && dna.len() <= Rules::usual().genome.max_genes as usize;
    let fine = fine && dna.iter().flatten().all(|v| (0.0..=1.0).contains(v));
    fine.then_some(dna).ok_or_else(|| BAD.into())
}

/// What a creature is kept under, by FNV-1a. The same DNA always has the same key, so nothing is kept twice.
fn key_of(dna: &Dna) -> String {
    let mix = |hash: u64, byte: u8| (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3);
    format!("{:016x}", encode(dna).bytes().fold(0xcbf2_9ce4_8422_2325, mix))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Exhibit {
    pub key: String,
    pub name: String,
    pub species: String,
    /// Where it is from, in words.
    pub origin: String,
    /// When it was kept, in seconds since 1970, or nothing for those that are always there.
    pub kept: Option<u64>,
    pub dna: Dna,
}

#[derive(Clone)]
pub struct Zoo {
    folder: PathBuf,
}

impl Zoo {
    pub fn new(folder: PathBuf) -> Self {
        Zoo { folder }
    }

    /// The file of a creature that was kept by hand. Keys come from web addresses, so they can't be allowed to lead out of the folder.
    fn path(&self, key: &str) -> Result<PathBuf, String> {
        let fine = key.len() == 16 && key.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        fine.then(|| self.folder.join(format!("{key}{ENDING}"))).ok_or_else(|| NONE.into())
    }

    fn write(&self, e: &Exhibit) -> Result<(), String> {
        let path = self.path(&e.key)?;
        let told = json!({"format": FORMAT, "name": e.name, "species": e.species, "origin": e.origin, "kept": e.kept, "dna": e.dna});
        let draft = path.with_extension("part");
        fs::create_dir_all(&self.folder)
            .and_then(|_| fs::write(&draft, told.to_string()))
            .and_then(|_| fs::rename(&draft, &path)) // so a crash can't leave half a creature behind
            .map_err(|why| format!("it can’t be written to your zoo ({why})"))
    }

    pub fn has(&self, dna: &Dna) -> bool {
        self.path(&key_of(dna)).is_ok_and(|path| path.exists())
    }

    /// Keep a creature, unless it is there already. Returns its key.
    pub fn keep(&self, dna: &Dna, species: &str, origin: String) -> Result<String, String> {
        let (key, dna) = (key_of(dna), checked(dna.clone())?);
        if !self.path(&key)?.exists() {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs());
            self.write(&Exhibit { key: key.clone(), name: species.into(), species: species.into(), origin, kept: Some(now), dna })?;
        }
        Ok(key)
    }

    pub fn read(&self, key: &str) -> Result<Exhibit, String> {
        if let Some((_, name, about)) = STARTERS.iter().find(|(starter, ..)| *starter == key) {
            let s = Rules::usual().starters;
            let dna = match key {
                "first-cell" => s.first_cells,
                "water-plant" => s.water_plant,
                "land-plant" => s.plant,
                "walker" => s.ancestor,
                "fish" => s.fish,
                _ => s.hunter,
            };
            let (key, name, origin) = (key.into(), name.to_string(), about.to_string());
            return Ok(Exhibit { key, name, species: String::new(), origin, kept: None, dna: split(&dna) });
        }
        let text = fs::read(self.path(key)?).map_err(|_| NONE)?;
        let told: Value = serde_json::from_slice(&text).map_err(|_| "that creature can’t be read")?;
        let word = |name: &str| told[name].as_str().map(str::to_string);
        let found = (|| {
            let dna = serde_json::from_value::<Dna>(told["dna"].clone()).ok().and_then(|dna| checked(dna).ok())?;
            let kept = Some(told["kept"].as_u64()?);
            Some(Exhibit { key: key.into(), name: word("name")?, species: word("species")?, origin: word("origin")?, kept, dna })
        })();
        found.filter(|_| told["format"] == FORMAT).ok_or_else(|| "that creature can’t be read".into())
    }

    /// Every creature kept by hand, newest first. Any that can't be read are left out.
    pub fn kept(&self) -> Vec<Exhibit> {
        let files = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut found: Vec<Exhibit> =
            files.filter_map(|f| self.read(f.file_name().to_str()?.strip_suffix(ENDING)?).ok()).filter(|e| e.kept.is_some()).collect();
        found.sort_by(|a, b| b.kept.cmp(&a.kept).then_with(|| a.key.cmp(&b.key)));
        found
    }

    /// Give a creature a name of its own, or its species' name again if that is empty.
    pub fn rename(&self, key: &str, name: &str) -> Result<(), String> {
        let path = self.path(key)?; // which turns starters away
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.chars().count() > LONGEST {
            return Err(format!("a name can have at most {LONGEST} letters"));
        }
        let e = self.read(key)?;
        let name = if name.is_empty() { e.species.clone() } else { name };
        path.exists().then_some(()).ok_or(NONE)?;
        self.write(&Exhibit { name, ..e })
    }

    pub fn remove(&self, key: &str) -> Result<(), String> {
        fs::remove_file(self.path(key)?).map_err(|_| NONE.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::tests::Folder;

    #[test]
    fn dna_survives_an_address() {
        for (key, ..) in STARTERS {
            let dna = Zoo::new("none".into()).read(key).unwrap().dna;
            let again = decode(&encode(&dna)).unwrap();
            assert!(dna.iter().flatten().zip(again.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-5), "{key}");
            assert_eq!(decode(&encode(&again)).unwrap(), again, "and any number more");
        }
        for bad in ["", "A", "!!!", &"A".repeat(29), &"é".repeat(15), &"A".repeat(30 * 10_000)] {
            assert!(decode(bad).is_err());
        }
    }

    #[test]
    fn creatures_are_kept_renamed_and_removed() {
        let folder = Folder::new("zoo");
        let zoo = Zoo::new(folder.0.join("zoo"));
        assert!(zoo.kept().is_empty());
        let dna = zoo.read("fish").unwrap().dna;
        assert!(!zoo.has(&dna));
        let key = zoo.keep(&dna, "Some species", "Here.".into()).unwrap();
        assert!(zoo.has(&dna) && zoo.has(&decode(&encode(&dna)).unwrap()), "however it got here");
        zoo.rename(&key, "  Bub  bles ").unwrap();
        assert_eq!(zoo.keep(&dna, "Some species", "There.".into()).unwrap(), key);
        let found = zoo.kept().pop().unwrap();
        assert_eq!((&*found.name, &*found.origin, &found.dna), ("Bub bles", "Here.", &dna));
        zoo.rename(&key, "").unwrap();
        assert_eq!(zoo.read(&key).unwrap().name, "Some species");
        assert!(zoo.rename(&key, &"x".repeat(LONGEST + 1)).is_err());
        for other in ["fish", "../secret", "0123456789abcdef", ""] {
            assert!(zoo.rename(other, "Mine").is_err() && zoo.remove(other).is_err(), "{other}");
        }
        fs::write(folder.0.join("zoo/00000000000000aa.json"), "{\"format\":1,\"dna\":[[2,0,0,0,0,0,0,0,0,0]]}").unwrap();
        assert_eq!(zoo.kept().len(), 1, "damaged ones are left out");
        zoo.remove(&key).unwrap();
        assert!(zoo.kept().is_empty() && zoo.read(&key).is_err());
    }
}
