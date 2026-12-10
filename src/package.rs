//! Mod packages: one folder per mod.
//!
//! ```text
//! mymod/
//!   mod.toml        id, name, version, description, requires, conflicts, load_after, weight
//!   mod.wasm        logic (or mod.wat); optional
//!   textures/       16x16 .png files named after blocks: stone.png, grass_top.png ...
//!   outfits/        3D clothes and hair: <name>.toml (boxes) + <name>.png (texture), see docs/mods.md
//!   models/         .glb / .gltf (stored; used from the characters step on)
//!   sounds/         .ogg / .wav / .mp3 / .flac (stored; used from the sound step on)
//! ```
//! A loose `.wat` or `.wasm` file in the mods folder still works as a package without extras.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::mods::Registry;

pub const TEXTURE_SIZE: u32 = 16;
const WEIGHTS: [&str; 3] = ["light", "medium", "heavy"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// light, medium or heavy: how much a mod asks of the device. Stored for later; not enforced yet.
    pub weight: String,
    /// Mods that must be loaded first, or this one is skipped.
    pub requires: Vec<String>,
    /// Mods this one cannot run beside.
    pub conflicts: Vec<String>,
    /// Mods to load before this one if they are present.
    pub load_after: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AssetKind {
    Model,
    Sound,
}

/// A model or sound a package ships. The game keeps the list; nothing plays or draws them yet.
#[derive(Debug, Clone, PartialEq)]
pub struct Asset {
    pub package: String,
    pub kind: AssetKind,
    pub name: String,
    pub path: PathBuf,
}

/// What happened to one package at startup.
#[derive(Debug, Clone, PartialEq)]
pub struct ModReport {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Why it was not loaded, if it was not.
    pub skipped: Option<String>,
    /// Problems that did not stop it (a bad texture, say).
    pub notes: Vec<String>,
}

impl ModReport {
    fn new(manifest: &Manifest) -> Self {
        ModReport {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            skipped: None,
            notes: Vec::new(),
        }
    }

    pub fn line(&self) -> String {
        let mut text = match &self.skipped {
            None => format!("loaded  {} {}", self.id, self.version),
            Some(why) => format!("SKIPPED {} - {why}", self.id),
        };
        for note in &self.notes {
            text.push_str(&format!("\n          note: {note}"));
        }
        text
    }
}

pub(crate) fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

pub(crate) fn parse_string(value: &str) -> Option<String> {
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains('"')).then(|| inner.to_string())
}

pub(crate) fn parse_list(value: &str) -> Option<Vec<String>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    inner.split(',').map(str::trim).filter(|s| !s.is_empty()).map(parse_string).collect()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Reads a `mod.toml` (the simple `key = "text"` and `key = ["a", "b"]` form). Unknown keys are ignored.
pub fn parse_manifest(text: &str, fallback_id: &str) -> Result<Manifest, String> {
    let mut m = Manifest::default();
    for (n, raw) in text.lines().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let at = n + 1;
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {at}: expected key = value"));
        };
        let (key, value) = (key.trim(), value.trim());
        let text = || parse_string(value).ok_or(format!("line {at}: {key} must be text in quotes"));
        let list = || parse_list(value).ok_or(format!("line {at}: {key} must look like [\"a\", \"b\"]"));
        match key {
            "id" => m.id = text()?,
            "name" => m.name = text()?,
            "version" => m.version = text()?,
            "description" => m.description = text()?,
            "weight" => m.weight = text()?,
            "requires" => m.requires = list()?,
            "conflicts" => m.conflicts = list()?,
            "load_after" => m.load_after = list()?,
            _ => {}
        }
    }
    if m.id.is_empty() {
        m.id = fallback_id.to_string();
    }
    if !valid_id(&m.id) {
        return Err(format!("id '{}' must be 1-32 characters of a-z, 0-9, _ or -", m.id));
    }
    if m.name.is_empty() {
        m.name = m.id.clone();
    }
    if m.version.is_empty() {
        m.version = "0".into();
    }
    if m.weight.is_empty() {
        m.weight = WEIGHTS[0].into();
    }
    if !WEIGHTS.contains(&m.weight.as_str()) {
        return Err(format!("weight '{}' must be light, medium or heavy", m.weight));
    }
    Ok(m)
}

/// 16x16 RGBA bytes from a PNG file.
pub fn decode_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h, rgba) = decode_png_any(bytes, TEXTURE_SIZE)?;
    if (w, h) != (TEXTURE_SIZE, TEXTURE_SIZE) {
        return Err(format!("is {w}x{h}, must be {TEXTURE_SIZE}x{TEXTURE_SIZE}"));
    }
    Ok(rgba)
}

/// (width, height, RGBA bytes) from a PNG file no bigger than `max` pixels on a side.
pub fn decode_png_any(bytes: &[u8], max: u32) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w > max || h > max || w == 0 || h == 0 {
        return Err(format!("is {w}x{h}, must be at most {max}x{max}"));
    }
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("too big")?];
    let frame = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    let data = &buffer[..frame.buffer_size()];
    let rgba: Vec<u8> = match frame.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Indexed => return Err("unsupported color type".into()),
    };
    Ok((w, h, rgba))
}

struct Found {
    manifest: Manifest,
    logic: Option<Vec<u8>>,
    dir: Option<PathBuf>,
}

fn skipped(id: &str, why: String) -> ModReport {
    ModReport { id: id.into(), name: id.into(), version: String::new(), skipped: Some(why), notes: Vec::new() }
}

fn name_of(path: &Path) -> String {
    path.file_stem().or(path.file_name()).map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

fn discover(folder: &Path, reports: &mut Vec<ModReport>) -> Vec<Found> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    let mut found = Vec::new();
    for path in paths {
        let name = name_of(&path);
        if path.is_dir() {
            let toml = path.join("mod.toml");
            let logic = ["mod.wasm", "mod.wat"].iter().find_map(|f| std::fs::read(path.join(f)).ok());
            if !toml.exists() && logic.is_none() && !path.join("textures").is_dir() {
                continue;
            }
            let text = std::fs::read_to_string(&toml).unwrap_or_default();
            match parse_manifest(&text, &name) {
                Ok(manifest) => found.push(Found { manifest, logic, dir: Some(path) }),
                Err(why) => reports.push(skipped(&name, format!("mod.toml: {why}"))),
            }
        } else if path.extension().is_some_and(|e| e == "wat" || e == "wasm") {
            match (parse_manifest("", &name), std::fs::read(&path)) {
                (Ok(manifest), Ok(logic)) => found.push(Found { manifest, logic: Some(logic), dir: None }),
                (Err(why), _) => reports.push(skipped(&name, why)),
                (_, Err(why)) => reports.push(skipped(&name, why.to_string())),
            }
        }
    }
    found.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    found
}

/// Puts every package after the ones it must follow. Returns what could not be placed (a loop).
fn order(mut left: Vec<Found>) -> (Vec<Found>, Vec<Found>) {
    let mut placed: Vec<Found> = Vec::new();
    while !left.is_empty() {
        let waiting: HashSet<&str> = left.iter().map(|f| f.manifest.id.as_str()).collect();
        let ready = left.iter().position(|f| {
            f.manifest.requires.iter().chain(&f.manifest.load_after).all(|d| *d == f.manifest.id || !waiting.contains(d.as_str()))
        });
        match ready {
            Some(i) => placed.push(left.remove(i)),
            None => break,
        }
    }
    (placed, left)
}

type Faces = [Option<Vec<u8>>; 3];

/// Reads `textures/*.png`. Returns (block name, per-face pixels), whole-block files first.
fn read_textures(dir: &Path, notes: &mut Vec<String>) -> Vec<(String, Faces)> {
    let Ok(entries) = std::fs::read_dir(dir.join("textures")) else { return Vec::new() };
    let mut files: Vec<PathBuf> =
        entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    files.sort();
    let mut out: Vec<(String, Faces)> = Vec::new();
    for path in files {
        let stem = name_of(&path);
        let (block, face) = match stem.rsplit_once('_') {
            Some((b, "top")) => (b, Some(0)),
            Some((b, "side")) => (b, Some(1)),
            Some((b, "bottom")) => (b, Some(2)),
            _ => (stem.as_str(), None),
        };
        let pixels = match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| decode_png(&b)) {
            Ok(p) => p,
            Err(why) => {
                notes.push(format!("texture {stem}.png ignored: {why}"));
                continue;
            }
        };
        let at = match out.iter().position(|(b, _)| b == block) {
            Some(i) => i,
            None => {
                out.push((block.to_string(), [None, None, None]));
                out.len() - 1
            }
        };
        let faces = &mut out[at].1;
        match face {
            Some(f) => faces[f] = Some(pixels),
            // A whole-block file fills only the faces that have no file of their own.
            None => faces.iter_mut().for_each(|slot| {
                slot.get_or_insert_with(|| pixels.clone());
            }),
        }
    }
    out
}

fn read_assets(dir: &Path, package: &str, out: &mut Vec<Asset>) {
    for (folder, kind, extensions) in [
        ("models", AssetKind::Model, &["glb", "gltf"][..]),
        ("sounds", AssetKind::Sound, &["ogg", "wav", "mp3", "flac"][..]),
    ] {
        let Ok(entries) = std::fs::read_dir(dir.join(folder)) else { continue };
        let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x))) {
                out.push(Asset { package: package.into(), kind, name: name_of(&path), path });
            }
        }
    }
}

/// The packages in `folder` that could be loaded (readable `mod.toml`), by id, for a mod list.
pub fn available(folder: &Path) -> Vec<Manifest> {
    discover(folder, &mut Vec::new()).into_iter().map(|f| f.manifest).collect()
}

/// Loads every package in `folder` after the base game, in a safe order.
/// `safe` loads the base game only. A `disabled.txt` in the folder (one id per line) and `off` (a world's own list) turn mods off.
pub fn load_all(registry: &mut Registry, folder: &Path, safe: bool, off: &[String]) {
    let base = parse_manifest(include_str!("../mods/base/mod.toml"), "base").expect("base mod.toml");
    registry.report.push(ModReport::new(&base));
    let mut loaded: Vec<(String, Vec<String>)> = vec![("base".into(), Vec::new())];

    let mut reports = Vec::new();
    let found = discover(folder, &mut reports);
    let disabled: HashSet<String> = std::fs::read_to_string(folder.join("disabled.txt"))
        .unwrap_or_default()
        .lines()
        .map(|l| strip_comment(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .chain(off.iter().cloned())
        .collect();
    let (ordered, looping) = order(found);
    for f in looping {
        reports.push(skipped(&f.manifest.id, "needs or follows a mod that needs or follows it (loop)".into()));
    }

    for f in ordered {
        let m = &f.manifest;
        let mut report = ModReport::new(m);
        let why = if safe || disabled.contains(&m.id) || disabled.contains("*") {
            Some("turned off".to_string())
        } else if loaded.iter().any(|(id, _)| *id == m.id) {
            Some("another mod already uses this id".to_string())
        } else if let Some(r) = m.requires.iter().find(|r| !loaded.iter().any(|(id, _)| id == *r)) {
            Some(format!("needs mod '{r}', which is not loaded"))
        } else {
            loaded
                .iter()
                .find(|(id, theirs)| m.conflicts.contains(id) || theirs.contains(&m.id))
                .map(|(id, _)| format!("conflicts with '{id}' (list one of them in disabled.txt)"))
        };
        if let Some(why) = why {
            report.skipped = Some(why);
            reports.push(report);
            continue;
        }
        let textures = f.dir.as_deref().map(|d| read_textures(d, &mut report.notes)).unwrap_or_default();
        if let Some(logic) = &f.logic {
            if let Err(error) = registry.load(&m.id, logic) {
                report.skipped = Some(format!("failed to start: {error}"));
                reports.push(report);
                continue;
            }
        }
        for (block, faces) in textures {
            if !registry.retexture(&block, faces) {
                report.notes.push(format!("texture '{block}' matches no block"));
            }
        }
        if let Some(dir) = &f.dir {
            crate::outfit::read_folder(dir, &mut registry.outfits, &mut report.notes);
            read_assets(dir, &m.id, &mut registry.assets);
        }
        loaded.push((m.id.clone(), m.conflicts.clone()));
        reports.push(report);
    }
    for r in &reports {
        match &r.skipped {
            None => bevy::log::info!("Mod {}", r.line()),
            Some(_) => bevy::log::warn!("Mod {}", r.line()),
        }
    }
    registry.report.extend(reports);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn temp() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("yw-pkg-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, file: &str, text: &str) {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    const RUBY: &str = r#"(module
      (import "game" "block" (func $b (param i32 i32 i32 i32 i32 i32) (result i32)))
      (memory (export "memory") 1) (data (i32.const 0) "ruby")
      (func (export "init") (drop (call $b (i32.const 0) (i32.const 4) (i32.const 0xff0000) (i32.const 0xff0000) (i32.const 0xff0000) (i32.const 3)))))"#;

    fn png(size: u32, rgba: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, size, size);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&(0..size * size).flat_map(|_| rgba).collect::<Vec<u8>>()).unwrap();
        w.finish().unwrap();
        out
    }

    fn load(dir: &Path, safe: bool) -> Registry {
        let mut r = crate::mods::base_mod().unwrap();
        load_all(&mut r, dir, safe, &[]);
        r
    }

    fn status(r: &Registry, id: &str) -> Option<String> {
        r.report.iter().find(|x| x.id == id).map(|x| x.skipped.clone().unwrap_or_else(|| "ok".into()))
    }

    #[test]
    fn the_example_package_loads() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("mods/examples");
        let r = load(&dir, false);
        assert_eq!(status(&r, "ruby-pack").as_deref(), Some("ok"), "{}", r.report_text());
        let block = &r.blocks[r.id("ruby_block") as usize - 1];
        assert!(block.custom.as_ref().is_some_and(|c| c[0].is_some() && c[1].is_some() && c[2].is_some()));
        assert!(r.report.iter().all(|x| x.notes.is_empty()));
    }

    #[test]
    fn manifest_reads_text_lists_and_comments() {
        let m = parse_manifest(
            "id = \"gems\"  # short\nname = \"Gems # 1\"\nrequires = [\"a\", \"b\"]\nweight = \"heavy\"\nfuture = 3",
            "x",
        )
        .unwrap();
        assert_eq!((m.id.as_str(), m.name.as_str(), m.requires.len(), m.weight.as_str()), ("gems", "Gems # 1", 2, "heavy"));
        assert_eq!(parse_manifest("", "folder").unwrap().id, "folder");
        assert!(parse_manifest("id = \"Bad Id\"", "x").is_err());
        assert!(parse_manifest("weight = \"huge\"", "x").is_err());
        assert!(parse_manifest("name = Gems", "x").is_err());
    }

    #[test]
    fn package_folder_loads_logic_texture_and_assets() {
        let dir = temp();
        write(&dir, "ruby/mod.toml", "id = \"ruby\"\nversion = \"1.0\"");
        write(&dir, "ruby/mod.wat", RUBY);
        std::fs::create_dir_all(dir.join("ruby/textures")).unwrap();
        std::fs::write(dir.join("ruby/textures/ruby.png"), png(16, [1, 2, 3, 255])).unwrap();
        std::fs::write(dir.join("ruby/textures/ruby_top.png"), png(16, [9, 9, 9, 255])).unwrap();
        std::fs::write(dir.join("ruby/textures/stone_side.png"), png(16, [7, 7, 7, 255])).unwrap();
        std::fs::write(dir.join("ruby/textures/bad.png"), png(8, [0; 4])).unwrap();
        std::fs::write(dir.join("ruby/textures/ghost.png"), png(16, [0; 4])).unwrap();
        write(&dir, "ruby/sounds/pop.ogg", "x");
        write(&dir, "ruby/models/gem.glb", "x");
        write(&dir, "ruby/models/readme.txt", "x");
        let r = load(&dir, false);
        assert_eq!(status(&r, "ruby").as_deref(), Some("ok"));
        let ruby = &r.blocks[r.id("ruby") as usize - 1];
        let faces = ruby.custom.as_ref().unwrap();
        assert_eq!(&faces[0].as_ref().unwrap()[..4], &[9, 9, 9, 255]);
        assert_eq!(&faces[1].as_ref().unwrap()[..4], &[1, 2, 3, 255]);
        let stone = &r.blocks[r.id("stone") as usize - 1];
        let stone_faces = stone.custom.as_ref().unwrap();
        assert!(stone_faces[0].is_none() && stone_faces[1].is_some());
        let notes = r.report.iter().find(|x| x.id == "ruby").unwrap().notes.join("|");
        assert!(notes.contains("bad.png ignored") && notes.contains("'ghost' matches no block"), "{notes}");
        assert_eq!(r.assets.len(), 2);
    }

    #[test]
    fn loose_files_still_load_and_bad_mods_are_skipped_with_a_reason() {
        let dir = temp();
        write(&dir, "ruby.wat", RUBY);
        write(&dir, "broken.wat", "(module (func");
        write(&dir, "oddid/mod.toml", "id = \"Odd Id\"");
        let r = load(&dir, false);
        assert_eq!(status(&r, "ruby").as_deref(), Some("ok"));
        assert!(status(&r, "broken").unwrap().contains("failed to start"));
        assert!(status(&r, "oddid").unwrap().contains("mod.toml"));
        assert!(r.id("ruby") > 0);
    }

    #[test]
    fn requires_conflicts_and_load_after_decide_order_and_skips() {
        let dir = temp();
        write(&dir, "a/mod.toml", "requires = [\"b\"]");
        write(&dir, "b/mod.toml", "load_after = [\"c\"]");
        write(&dir, "c/mod.toml", "");
        write(&dir, "d/mod.toml", "requires = [\"missing\"]");
        write(&dir, "e/mod.toml", "conflicts = [\"c\"]");
        write(&dir, "f/mod.toml", "requires = [\"g\"]");
        write(&dir, "g/mod.toml", "requires = [\"f\"]");
        for id in ["a", "b", "c", "d", "e", "f", "g"] {
            write(&dir, &format!("{id}/mod.wat"), "(module (func (export \"init\")))");
        }
        let r = load(&dir, false);
        let order: Vec<_> = r.report.iter().filter(|x| x.skipped.is_none()).map(|x| x.id.as_str()).collect();
        assert_eq!(order, ["base", "c", "b", "a"]);
        assert!(status(&r, "d").unwrap().contains("needs mod 'missing'"));
        assert!(status(&r, "e").unwrap().contains("conflicts with 'c'"));
        assert!(status(&r, "f").unwrap().contains("loop"));
    }

    #[test]
    fn a_worlds_own_list_turns_mods_off_and_the_mod_list_shows_what_exists() {
        let dir = temp();
        write(&dir, "ruby.wat", RUBY);
        write(&dir, "gems/mod.toml", "name = \"Gems\"");
        let ids: Vec<_> = available(&dir).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["gems", "ruby"]);
        let mut r = crate::mods::base_mod().unwrap();
        load_all(&mut r, &dir, false, &["ruby".to_string()]);
        assert_eq!(r.id("ruby"), 0);
        assert_eq!(status(&r, "ruby").as_deref(), Some("turned off"));
        assert_eq!(status(&r, "gems").as_deref(), Some("ok"));
    }

    #[test]
    fn safe_mode_and_disabled_list_keep_only_the_base_game() {
        let dir = temp();
        write(&dir, "ruby.wat", RUBY);
        assert_eq!(load(&dir, true).id("ruby"), 0);
        write(&dir, "disabled.txt", "# off\nruby\n");
        let r = load(&dir, false);
        assert_eq!(r.id("ruby"), 0);
        assert_eq!(status(&r, "ruby").as_deref(), Some("turned off"));
        std::fs::remove_file(dir.join("disabled.txt")).unwrap();
        assert!(load(&dir, false).id("ruby") > 0);
    }
}
