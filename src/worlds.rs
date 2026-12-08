//! The list of worlds. Each world is a folder `worlds/<id>/` next to the settings, holding
//! its save (`world.yw`) and a small text file (`world.txt`) with its name, seed, game mode,
//! dates and the mods that are turned off for it.

use crate::generate::{CLASSIC, LATEST};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_NAME: usize = 24;
pub const DEFAULT_NAME: &str = "New world";

/// Game modes are only recorded for now: survival and hardcore do not exist yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Creative,
    Survival,
    Hardcore,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Creative, Mode::Survival, Mode::Hardcore];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Creative => "Creative",
            Mode::Survival => "Survival",
            Mode::Hardcore => "Hardcore",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Mode::Creative => "creative",
            Mode::Survival => "survival",
            Mode::Hardcore => "hardcore",
        }
    }

    fn from_key(key: &str) -> Mode {
        Mode::ALL.into_iter().find(|m| m.key() == key).unwrap_or_default()
    }

    pub fn step(self, direction: i32) -> Mode {
        let at = Mode::ALL.iter().position(|&m| m == self).unwrap_or(0) as i32;
        Mode::ALL[(at + direction).rem_euclid(Mode::ALL.len() as i32) as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorldInfo {
    pub id: String,
    pub name: String,
    pub seed: u64,
    pub mode: Mode,
    /// Seconds since 1970.
    pub created: u64,
    pub played: u64,
    /// Ids of mods turned off in this world.
    pub off: Vec<String>,
    /// Which land the world is made of. See `generate::LATEST`.
    pub recipe: u32,
}

pub fn dir(base: &Path) -> PathBuf {
    base.join("worlds")
}

pub fn world_dir(base: &Path, id: &str) -> PathBuf {
    dir(base).join(id)
}

pub fn save_path(base: &Path, id: &str) -> PathBuf {
    world_dir(base, id).join("world.yw")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn random_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 % 1_000_000_000)
}

/// Names are trimmed, lose control characters and stop at 24 characters. Empty becomes "New world".
pub fn clean_name(raw: &str) -> String {
    let name: String = raw.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(MAX_NAME).collect();
    let name = name.trim().to_string();
    if name.is_empty() { DEFAULT_NAME.to_string() } else { name }
}

/// A number is used as it is, any other text is turned into a number (so a word is a seed
/// too), and empty text gives `fallback`.
pub fn parse_seed(text: &str, fallback: u64) -> u64 {
    let text = text.trim();
    if text.is_empty() {
        return fallback;
    }
    if let Ok(n) = text.parse::<u64>() {
        return n;
    }
    // FNV-1a, kept small so seeds look like the random ones.
    text.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) % 1_000_000_000
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out: String = out.trim_matches('-').chars().take(20).collect();
    if out.is_empty() { "world".to_string() } else { out.trim_end_matches('-').to_string() }
}

fn unique_id(base: &Path, name: &str) -> String {
    let stem = slug(name);
    let mut id = stem.clone();
    let mut n = 2;
    while world_dir(base, &id).exists() {
        id = format!("{stem}-{n}");
        n += 1;
    }
    id
}

fn to_text(info: &WorldInfo) -> String {
    format!(
        "name={}\nseed={}\nmode={}\ncreated={}\nplayed={}\noff={}\nrecipe={}\n",
        info.name,
        info.seed,
        info.mode.key(),
        info.created,
        info.played,
        info.off.join(","),
        info.recipe
    )
}

fn from_text(id: &str, text: &str) -> Option<WorldInfo> {
    let mut info = WorldInfo { id: id.into(), name: id.into(), seed: 0, mode: Mode::default(), created: 0, played: 0, off: Vec::new(), recipe: CLASSIC };
    let mut has_seed = false;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        match key {
            "name" => info.name = clean_name(value),
            "seed" => {
                info.seed = value.trim().parse().ok()?;
                has_seed = true;
            }
            "mode" => info.mode = Mode::from_key(value.trim()),
            "created" => info.created = value.trim().parse().unwrap_or(0),
            "played" => info.played = value.trim().parse().unwrap_or(0),
            "recipe" => info.recipe = value.trim().parse().unwrap_or(CLASSIC),
            "off" => info.off = value.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect(),
            _ => {}
        }
    }
    has_seed.then_some(info)
}

pub fn read(base: &Path, id: &str) -> Option<WorldInfo> {
    if !valid_id(id) {
        return None;
    }
    from_text(id, &std::fs::read_to_string(world_dir(base, id).join("world.txt")).ok()?)
}

fn write(base: &Path, info: &WorldInfo) -> std::io::Result<()> {
    crate::save::write(&world_dir(base, &info.id).join("world.txt"), to_text(info).as_bytes())
}

/// Every world, the one played last first.
pub fn list(base: &Path) -> Vec<WorldInfo> {
    let Ok(entries) = std::fs::read_dir(dir(base)) else { return Vec::new() };
    let mut worlds: Vec<WorldInfo> =
        entries.filter_map(Result::ok).filter_map(|e| read(base, &e.file_name().to_string_lossy())).collect();
    worlds.sort_by(|a, b| b.played.cmp(&a.played).then(b.created.cmp(&a.created)).then(a.id.cmp(&b.id)));
    worlds
}

pub fn create(base: &Path, name: &str, seed_text: &str, mode: Mode, off: &[String]) -> std::io::Result<WorldInfo> {
    let name = clean_name(name);
    let stamp = now();
    let info = WorldInfo {
        id: unique_id(base, &name),
        name,
        seed: parse_seed(seed_text, random_seed()),
        mode,
        created: stamp,
        played: stamp,
        off: off.to_vec(),
        recipe: LATEST,
    };
    write(base, &info)?;
    Ok(info)
}

/// Saves new name, mode and turned-off mods for a world.
pub fn update(base: &Path, id: &str, name: &str, mode: Mode, off: &[String]) -> std::io::Result<()> {
    let mut info = read(base, id).ok_or_else(|| std::io::Error::other("no such world"))?;
    info.name = clean_name(name);
    info.mode = mode;
    info.off = off.to_vec();
    write(base, &info)
}

/// Marks a world as played just now, so it comes first in the list.
pub fn touch(base: &Path, id: &str) {
    if let Some(mut info) = read(base, id) {
        info.played = now();
        let _ = write(base, &info);
    }
}

pub fn duplicate(base: &Path, id: &str) -> std::io::Result<WorldInfo> {
    let from = read(base, id).ok_or_else(|| std::io::Error::other("no such world"))?;
    let name = clean_name(&format!("{} copy", from.name.chars().take(MAX_NAME - 5).collect::<String>()));
    let copy = WorldInfo { id: unique_id(base, &name), name, created: now(), played: now(), ..from };
    let target = world_dir(base, &copy.id);
    std::fs::create_dir_all(&target)?;
    if let Ok(files) = std::fs::read_dir(world_dir(base, id)) {
        for file in files.filter_map(Result::ok).filter(|f| f.path().is_file()) {
            std::fs::copy(file.path(), target.join(file.file_name()))?;
        }
    }
    write(base, &copy)?;
    Ok(copy)
}

pub fn delete(base: &Path, id: &str) -> std::io::Result<()> {
    if !valid_id(id) {
        return Err(std::io::Error::other("bad world id"));
    }
    std::fs::remove_dir_all(world_dir(base, id))
}

/// A save from before the worlds list (`world.yw` next to the settings) becomes the first world.
fn migrate(base: &Path) {
    let old = base.join("world.yw");
    if !list(base).is_empty() || !old.exists() {
        return;
    }
    let Some(seed) = std::fs::read(&old).ok().and_then(|b| crate::save::decode(&b, |_| Some(1))).map(|d| d.seed) else { return };
    if let Ok(mut info) = create(base, "My world", &seed.to_string(), Mode::Creative, &[]) {
        info.recipe = CLASSIC;
        if write(base, &info).is_err() || std::fs::rename(&old, save_path(base, &info.id)).is_err() {
            let _ = delete(base, &info.id);
        }
    }
}

/// The world to open first: the one played last. An old save is moved in, and a first
/// world is made if there are none. `YW_SEED` picks (or starts) a world by seed, for testing.
pub fn start_world(base: &Path, wanted_seed: Option<u64>) -> std::io::Result<String> {
    migrate(base);
    let worlds = list(base);
    if let Some(seed) = wanted_seed {
        return match worlds.iter().find(|w| w.seed == seed) {
            Some(world) => Ok(world.id.clone()),
            None => create(base, &format!("Seed {seed}"), &seed.to_string(), Mode::Creative, &[]).map(|w| w.id),
        };
    }
    match worlds.first() {
        Some(world) => Ok(world.id.clone()),
        None => create(base, "My world", "", Mode::Creative, &[]).map(|w| w.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("yw-worlds-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn names_and_seeds_are_cleaned() {
        assert_eq!(clean_name("  Hello\nWorld  "), "HelloWorld");
        assert_eq!(clean_name("   "), DEFAULT_NAME);
        assert_eq!(clean_name(&"x".repeat(60)).chars().count(), MAX_NAME);
        assert_eq!(parse_seed("12345", 9), 12345);
        assert_eq!(parse_seed("", 9), 9);
        assert_eq!(parse_seed("  ", 9), 9);
        // A word is a seed, always the same one.
        assert_eq!(parse_seed("banana", 9), parse_seed("banana", 1));
        assert_ne!(parse_seed("banana", 9), parse_seed("apple", 9));
        assert!(parse_seed("banana", 9) < 1_000_000_000);
    }

    #[test]
    fn create_list_update_and_delete() {
        let base = temp();
        let a = create(&base, "Home Base!", "42", Mode::Survival, &["ruby".into()]).unwrap();
        assert_eq!((a.id.as_str(), a.seed), ("home-base", 42));
        let b = create(&base, "Home Base!", "", Mode::Creative, &[]).unwrap();
        assert_eq!(b.id, "home-base-2");
        assert_ne!(b.seed, 0);
        assert_eq!(read(&base, "home-base").unwrap(), a);
        assert_eq!(list(&base).len(), 2);

        update(&base, &a.id, "Renamed", Mode::Hardcore, &["a".into(), "b".into()]).unwrap();
        let again = read(&base, &a.id).unwrap();
        assert_eq!((again.name.as_str(), again.mode, again.off.len(), again.seed), ("Renamed", Mode::Hardcore, 2, 42));

        delete(&base, &a.id).unwrap();
        assert!(read(&base, &a.id).is_none());
        assert_eq!(list(&base).len(), 1);
    }

    #[test]
    fn ids_cannot_escape_the_worlds_folder() {
        let base = temp();
        std::fs::write(base.join("precious.txt"), "x").unwrap();
        for bad in ["..", "../x", "", "a/b", "A"] {
            assert!(delete(&base, bad).is_err(), "{bad}");
            assert!(read(&base, bad).is_none());
        }
        assert!(base.join("precious.txt").exists());
    }

    #[test]
    fn duplicating_copies_the_save_and_leaves_the_original() {
        let base = temp();
        let a = create(&base, "Castle", "7", Mode::Creative, &[]).unwrap();
        std::fs::write(save_path(&base, &a.id), b"save bytes").unwrap();
        let copy = duplicate(&base, &a.id).unwrap();
        assert_eq!(copy.name, "Castle copy");
        assert_eq!(copy.seed, 7);
        assert_eq!(std::fs::read(save_path(&base, &copy.id)).unwrap(), b"save bytes");
        assert!(save_path(&base, &a.id).exists());
        assert_eq!(list(&base).len(), 2);
    }

    #[test]
    fn the_world_played_last_comes_first() {
        let base = temp();
        let a = create(&base, "A", "1", Mode::Creative, &[]).unwrap();
        let b = create(&base, "B", "2", Mode::Creative, &[]).unwrap();
        let mut info = read(&base, &a.id).unwrap();
        info.played = b.played + 100;
        write(&base, &info).unwrap();
        assert_eq!(list(&base)[0].id, a.id);
        assert_eq!(start_world(&base, None).unwrap(), a.id);
    }

    #[test]
    fn a_first_world_is_made_and_an_old_save_is_moved_in() {
        let fresh = temp();
        let id = start_world(&fresh, None).unwrap();
        assert_eq!(read(&fresh, &id).unwrap().name, "My world");
        assert_eq!(start_world(&fresh, None).unwrap(), id);

        let old = temp();
        let data = crate::save::SaveData { seed: 777, time: 0.5, player: None, edits: Default::default() };
        std::fs::write(old.join("world.yw"), crate::save::encode(&data, &[])).unwrap();
        let id = start_world(&old, None).unwrap();
        assert_eq!(read(&old, &id).unwrap().seed, 777);
        assert!(save_path(&old, &id).exists());
        assert!(!old.join("world.yw").exists());
        assert_eq!(list(&old).len(), 1);
    }

    #[test]
    fn a_damaged_old_save_is_left_alone() {
        let old = temp();
        std::fs::write(old.join("world.yw"), b"junk").unwrap();
        let id = start_world(&old, None).unwrap();
        assert!(old.join("world.yw").exists());
        assert_eq!(read(&old, &id).unwrap().name, "My world");
    }

    #[test]
    fn a_wanted_seed_finds_or_starts_its_world() {
        let base = temp();
        let a = start_world(&base, Some(123)).unwrap();
        assert_eq!(read(&base, &a).unwrap().seed, 123);
        assert_eq!(start_world(&base, Some(123)).unwrap(), a);
        assert_eq!(list(&base).len(), 1);
    }

    #[test]
    fn modes_step_round() {
        assert_eq!(Mode::Creative.step(-1), Mode::Hardcore);
        assert_eq!(Mode::Hardcore.step(1), Mode::Creative);
    }

    #[test]
    fn worlds_from_before_recipes_keep_the_classic_land() {
        assert_eq!(from_text("a", "seed=4\n").unwrap().recipe, CLASSIC);
        assert_eq!(from_text("a", "seed=4\nrecipe=2\n").unwrap().recipe, LATEST);
    }
}
