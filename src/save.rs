//! Saving a world: its seed, the time, the player and every block the player changed.
//! Blocks are saved by name, so adding or removing a mod never shifts what they mean.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use bevy::{app::AppExit, prelude::*, window::AppLifecycle};

use crate::Blocks;
use crate::clock::Clock;
use crate::player::Player;
use crate::stream::Terrain;
use crate::world::{CHUNK, HEIGHT};

const MAGIC: &[u8; 8] = b"YWSAVE2\n";
/// The first format kept the height of an edit in one byte.
const MAGIC_V1: &[u8; 8] = b"YWSAVE1\n";
/// Save again this often while blocks are changing, and this often even when they are not
/// (the player keeps moving and the sun keeps going round).
const EDIT_DELAY: f32 = 5.0;
const IDLE_DELAY: f32 = 20.0;

pub type Edits = HashMap<IVec2, BTreeMap<(i32, i32, i32), u8>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerState {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
}

#[derive(Debug, PartialEq)]
pub struct SaveData {
    pub seed: u64,
    pub time: f32,
    pub player: Option<PlayerState>,
    pub edits: Edits,
}

fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend(v.to_le_bytes());
}

/// `names[i]` is the block with id `i + 1`. Id 0 is air and is saved as 0.
pub fn encode(data: &SaveData, names: &[String]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(data.seed.to_le_bytes());
    put_f32(&mut out, data.time);
    match data.player {
        Some(p) => {
            out.push(1);
            for v in [p.feet.x, p.feet.y, p.feet.z, p.yaw, p.pitch] {
                put_f32(&mut out, v);
            }
            out.push(p.flying as u8);
        }
        None => out.push(0),
    }
    out.push(names.len().min(255) as u8);
    for name in names.iter().take(255) {
        let bytes = &name.as_bytes()[..name.len().min(64)];
        out.push(bytes.len() as u8);
        out.extend(bytes);
    }
    let mut chunks: Vec<_> = data.edits.iter().filter(|(_, e)| !e.is_empty()).collect();
    chunks.sort_by_key(|(pos, _)| (pos.x, pos.y));
    out.extend((chunks.len() as u32).to_le_bytes());
    for (pos, edits) in chunks {
        out.extend(pos.x.to_le_bytes());
        out.extend(pos.y.to_le_bytes());
        out.extend((edits.len() as u32).to_le_bytes());
        for (&(x, y, z), &id) in edits {
            let [low, high] = (y as u16).to_le_bytes();
            out.extend([x as u8, low, high, z as u8, id]);
        }
    }
    out
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
}

/// Reads a save. `id_of` turns a block name into the id it has now, or None if no loaded
/// mod has it any more: those edits are dropped and the generated world shows through.
pub fn decode(bytes: &[u8], id_of: impl Fn(&str) -> Option<u8>) -> Option<SaveData> {
    let mut r = Reader(bytes);
    let magic = r.take(8)?;
    let tall = magic == MAGIC;
    if !tall && magic != MAGIC_V1 {
        return None;
    }
    let seed = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
    let time = r.f32()?;
    let player = match r.u8()? {
        0 => None,
        _ => {
            let (x, y, z, yaw, pitch) = (r.f32()?, r.f32()?, r.f32()?, r.f32()?, r.f32()?);
            let flying = r.u8()? != 0;
            let finite = [x, y, z, yaw, pitch].iter().all(|v| v.is_finite());
            finite.then_some(PlayerState { feet: Vec3::new(x, y, z), yaw, pitch, flying })
        }
    };
    let count = r.u8()? as usize;
    let mut remap = vec![Some(0u8)];
    for _ in 0..count {
        let len = r.u8()? as usize;
        let name = String::from_utf8_lossy(r.take(len)?).into_owned();
        remap.push(id_of(&name));
    }
    let mut edits: Edits = HashMap::new();
    for _ in 0..r.u32()? {
        let pos = IVec2::new(r.i32()?, r.i32()?);
        let n = r.u32()?;
        let chunk = edits.entry(pos).or_default();
        for _ in 0..n {
            let x = r.u8()? as i32;
            let y = if tall { u16::from_le_bytes([r.u8()?, r.u8()?]) as i32 } else { r.u8()? as i32 };
            let (z, id) = (r.u8()? as i32, r.u8()?);
            if x >= CHUNK || z >= CHUNK || y >= HEIGHT {
                return None;
            }
            if let Some(Some(id)) = remap.get(id as usize) {
                chunk.insert((x, y, z), *id);
            }
        }
    }
    edits.retain(|_, e| !e.is_empty());
    Some(SaveData { seed, time, player, edits })
}

/// Where saves and extra mods live: the app's private folder on Android,
/// `YW_DIR` or `./saves` on desktop.
pub fn folder() -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(path) = bevy::android::ANDROID_APP.get().and_then(|app| app.internal_data_path()) {
        return path;
    }
    std::env::var_os("YW_DIR").map_or_else(|| PathBuf::from("saves"), PathBuf::from)
}

/// Writes through a temporary file, so a crash mid-write never ruins the old save.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, bytes)?;
    std::fs::rename(&temp, path)
}

/// The world being played and when it was last written.
#[derive(Resource)]
pub struct Slot {
    pub path: PathBuf,
    seed: u64,
    saved_version: u64,
    since: f32,
}

impl Slot {
    pub fn new(path: PathBuf, seed: u64, version: u64) -> Self {
        Slot { path, seed, saved_version: version, since: 0.0 }
    }
}

/// Saves while the world changes, when the app is put away and when it closes.
pub fn autosave(
    time: Res<Time>,
    mut slot: ResMut<Slot>,
    terrain: Res<Terrain>,
    clock: Res<Clock>,
    blocks: Res<Blocks>,
    player: Single<&Player>,
    mut exits: MessageReader<AppExit>,
    mut lifecycle: MessageReader<AppLifecycle>,
) {
    slot.since += time.delta_secs();
    let leaving = exits.read().count() > 0
        || lifecycle.read().any(|e| matches!(e, AppLifecycle::WillSuspend | AppLifecycle::Suspended));
    let changed = terrain.world.edit_version() != slot.saved_version;
    let due = if changed { slot.since >= EDIT_DELAY } else { slot.since >= IDLE_DELAY };
    if !(leaving || due) {
        return;
    }
    slot.since = 0.0;
    // The world may have been deleted from the Worlds screen: never bring its folder back.
    if !slot.path.parent().is_some_and(Path::exists) {
        return;
    }
    let data = SaveData {
        seed: slot.seed,
        time: clock.time,
        player: Some(player.state()),
        edits: terrain.world.edits().clone(),
    };
    let names: Vec<String> = blocks.0.iter().map(|b| b.name.clone()).collect();
    match write(&slot.path, &encode(&data, &names)) {
        Ok(()) => slot.saved_version = terrain.world.edit_version(),
        Err(error) => error!("Could not save {}: {error}", slot.path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        ["grass", "dirt", "ruby"].map(String::from).to_vec()
    }

    fn sample() -> SaveData {
        let mut edits = Edits::new();
        edits.entry(IVec2::new(-3, 7)).or_default().extend([((1, 70, 2), 0), ((15, 255, 0), 3)]);
        edits.entry(IVec2::new(0, 0)).or_default().insert((0, 0, 15), 2);
        SaveData {
            seed: 123_456_789,
            time: 0.37,
            player: Some(PlayerState { feet: Vec3::new(-40.5, 71.0, 900.25), yaw: 1.5, pitch: -0.2, flying: true }),
            edits,
        }
    }

    #[test]
    fn a_save_comes_back_the_same() {
        let data = sample();
        let by_name = |n: &str| names().iter().position(|x| x == n).map(|i| i as u8 + 1);
        assert_eq!(decode(&encode(&data, &names()), by_name), Some(data));
    }

    #[test]
    fn blocks_follow_their_names_when_mods_change() {
        let bytes = encode(&sample(), &names());
        // A different mod order: ruby is now first, dirt is gone.
        let now = |n: &str| match n {
            "ruby" => Some(1),
            "grass" => Some(2),
            _ => None,
        };
        let loaded = decode(&bytes, now).unwrap();
        assert_eq!(loaded.edits[&IVec2::new(-3, 7)][&(15, 255, 0)], 1);
        // The dirt edit is dropped, not turned into some other block.
        assert!(!loaded.edits.contains_key(&IVec2::new(0, 0)));
        // Air stays air.
        assert_eq!(loaded.edits[&IVec2::new(-3, 7)][&(1, 70, 2)], 0);
    }

    #[test]
    fn damaged_saves_are_refused_not_crashed_on() {
        let bytes = encode(&sample(), &names());
        let any = |_: &str| Some(1);
        assert!(decode(b"nonsense", any).is_none());
        assert!(decode(&[], any).is_none());
        for cut in [9, 20, 40, bytes.len() - 1] {
            assert!(decode(&bytes[..cut], any).is_none(), "cut at {cut}");
        }
    }

    #[test]
    fn writing_replaces_the_old_file_whole() {
        let dir = std::env::temp_dir().join(format!("yw-test-{}", std::process::id()));
        let path = dir.join("world.yw");
        write(&path, b"first").unwrap();
        write(&path, b"second").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
        assert!(!path.with_extension("tmp").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn first_format_saves_still_load() {
        let mut bytes = MAGIC_V1.to_vec();
        bytes.extend(7u64.to_le_bytes());
        bytes.extend(0.5f32.to_le_bytes());
        bytes.extend([0, 1, 5]);
        bytes.extend(b"stone");
        bytes.extend(1u32.to_le_bytes());
        bytes.extend((-3i32).to_le_bytes());
        bytes.extend(7i32.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        bytes.extend([1, 200, 2, 1]);
        let data = decode(&bytes, |_| Some(3)).unwrap();
        assert_eq!(data.edits[&IVec2::new(-3, 7)][&(1, 200, 2)], 3);
    }
}
