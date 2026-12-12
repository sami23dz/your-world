//! Commands typed in the command line (`/tp`, `/time`, `/fill`, ...). A command is a name and a
//! function that gets the parts of the line after the name and the game to change. Everything the
//! game ships is added in `CommandRegistry::builtin`; later mods can add their own with `add`.

use std::sync::Arc;

use bevy::prelude::*;

use crate::clock::Clock;
use crate::generate::Biome;
use crate::mods::BlockType;
use crate::player::Player;
use crate::stream::Terrain;
use crate::world::{HEIGHT, STAND_HEIGHT, chunk_of};

/// The most blocks `/fill` and `/clone` change in one go.
pub const MAX_BLOCKS: i64 = 32_768;
/// How far `/locate` looks, and how coarsely.
const LOCATE_RADIUS: i32 = 3000;
const LOCATE_STEP: i32 = 24;

/// What a command can see and change.
pub struct Env<'a> {
    pub terrain: &'a mut Terrain,
    pub clock: &'a mut Clock,
    pub player: &'a mut Player,
    pub blocks: &'a [BlockType],
    pub outfit: &'a mut crate::outfit::Outfit,
    pub objects: &'a mut crate::objects::Objects,
}

/// The text to show: `Ok` is a result, `Err` is a mistake the player can fix.
pub type Reply = Result<String, String>;
pub type Run = Arc<dyn Fn(&mut Env, &[&str]) -> Reply + Send + Sync>;

#[derive(Clone)]
pub struct Command {
    pub name: String,
    /// The shape of the arguments, such as `<x> <y> <z>`.
    pub usage: String,
    pub help: String,
    pub run: Run,
}

#[derive(Resource, Clone)]
pub struct CommandRegistry {
    list: Vec<Command>,
}

impl CommandRegistry {
    pub fn empty() -> Self {
        CommandRegistry { list: Vec::new() }
    }

    /// Adds a command. A command with the same name replaces the older one.
    pub fn add(&mut self, name: &str, usage: &str, help: &str, run: impl Fn(&mut Env, &[&str]) -> Reply + Send + Sync + 'static) {
        self.list.retain(|c| c.name != name);
        self.list.push(Command { name: name.into(), usage: usage.into(), help: help.into(), run: Arc::new(run) });
        self.list.sort_by(|a, b| a.name.cmp(&b.name));
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|c| c.name.as_str())
    }

    pub fn get(&self, name: &str) -> Option<&Command> {
        self.list.iter().find(|c| c.name == name)
    }

    /// Runs one line, with or without the leading `/`.
    pub fn run(&self, line: &str, env: &mut Env) -> Reply {
        let line = line.trim().trim_start_matches('/').trim();
        let parts: Vec<&str> = line.split_whitespace().collect();
        let Some((name, args)) = parts.split_first() else {
            return Err("Type a command, such as /help.".into());
        };
        let name = name.to_lowercase();
        let Some(command) = self.get(&name) else {
            let close: Vec<&str> = self.names().filter(|n| name.chars().next().is_some_and(|c| n.starts_with(c))).collect();
            let hint = if close.is_empty() { String::new() } else { format!(" Did you mean {}?", close.join(", ")) };
            return Err(format!("Unknown command \"{name}\".{hint} Type /help."));
        };
        // Words like Noon or Spawn work in any case; what /say prints is left as typed.
        let lowered: Vec<String> = args.iter().map(|a| a.to_lowercase()).collect();
        let typed: Vec<&str> = if command.name == "say" { args.to_vec() } else { lowered.iter().map(String::as_str).collect() };
        (command.run)(env, &typed).map_err(|e| format!("{e}\nUsage: /{} {}", command.name, command.usage))
    }

    /// Every command the game ships.
    pub fn builtin() -> Self {
        let mut registry = CommandRegistry::empty();
        registry.add("help", "[command]", "Lists the commands, or explains one.", help);
        registry.add("pos", "", "Shows where you are.", pos);
        registry.add("tp", "<x> <y> <z> | <x> <z> | spawn", "Moves you. ~ means \"where I am\", ~5 means 5 blocks from here.", tp);
        registry.add("kill", "", "Puts you back at the world's spawn point.", kill);
        registry.add("time", "set <day|noon|sunset|night|midnight|sunrise|0-1> | add <0-1> | query | daylength <seconds>", "Changes the time of day. 0 is midnight, 0.5 noon.", time);
        registry.add("setblock", "<x> <y> <z> <block>", "Puts one block in the world. Use air to remove.", setblock);
        registry.add("fill", "<x1> <y1> <z1> <x2> <y2> <z2> <block> [replace <block>]", "Fills a box with a block, or replaces one kind of block in it.", fill);
        registry.add("clone", "<x1> <y1> <z1> <x2> <y2> <z2> <x> <y> <z>", "Copies a box; the copy's lowest corner goes to x y z.", clone);
        registry.add("seed", "", "Shows the world seed.", seed);
        registry.add("say", "<text>", "Shows a message.", say);
        registry.add("fly", "[on|off]", "Turns flying on or off.", fly);
        registry.add("speed", "<0.1-20|reset>", "Changes how fast you move.", speed);
        registry.add("wear", "[<slot> <piece|none> [colour]]", "Lists your 3D clothes and hair, or puts one on (slots: hair, hat, top, legs, shoes, back, neck). Colours: a name like teal, or #rrggbb.", wear);
        registry.add("paint", "<slot> <colour>", "Recolours what you wear in a slot.", paint);
        registry.add("skin", "<colour>", "Changes your skin tone: pale, light, medium, tan, dark, deep, or #rrggbb.", skin);
        registry.add("eyes", "<colour>", "Changes your eye colour.", eyes);
        registry.add("object", "[<name> [seed] | remove | clear]", "Lists the objects, stands one where you look (it is a free shape, not a block), removes the one you look at, or clears them all.", object);
        registry.add("locate", "<biome>", "Finds the nearest biome: ocean, plains, forest, mountains, river, pines, desert.", locate);
        registry
    }
}

fn object(env: &mut Env, args: &[&str]) -> Reply {
    object_with(env, &crate::objects::builtin(), args)
}

fn object_with(env: &mut Env, defs: &[crate::objects::ObjectDef], args: &[&str]) -> Reply {
    let aimed = || {
        let (hit, _) = env.terrain.world.raycast(env.player.eye(), env.player.look(), 24.0)?;
        Some(hit)
    };
    match args {
        [] if defs.is_empty() => Ok("No objects yet.".into()),
        [] => Ok(format!("Objects: {}. Look at the ground and type /object <name> [seed].", defs.iter().map(|d| d.id).collect::<Vec<_>>().join(", "))),
        ["clear"] => {
            let n = env.objects.len();
            env.objects.clear();
            Ok(format!("Cleared {n} objects."))
        }
        ["remove"] => {
            let hit = aimed().ok_or("Look at an object or the ground under it.")?;
            let found = [hit + IVec3::Y, hit].into_iter().find(|c| env.objects.at(*c).is_some()).ok_or("No object there.")?;
            env.objects.remove_at(defs, found);
            Ok("Removed.".into())
        }
        [name, rest @ ..] => {
            let seed = match rest {
                [] => (env.player.feet().x * 31.0 + env.player.feet().z * 17.0) as i32 as u32 ^ env.objects.len() as u32,
                [s] => s.parse::<u32>().map_err(|_| format!("\"{s}\" is not a seed number."))?,
                _ => return Err("Too many words: /object <name> [seed].".into()),
            };
            let hit = aimed().ok_or("Look at the ground (closer than 24 blocks).")?;
            let origin = hit + IVec3::Y;
            let turn = (env.player.yaw().rem_euclid(std::f32::consts::TAU) / std::f32::consts::FRAC_PI_2).round() as u8 % 4;
            let world = &env.terrain.world;
            env.objects.place(defs, name, origin, turn, seed, |c| world.solid(c))?;
            Ok(format!("Placed {name} at {} {} {} (seed {seed}).", origin.x, origin.y, origin.z))
        }
    }
}

fn number(token: &str) -> Result<f32, String> {
    token.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("\"{token}\" is not a number."))
}

/// The farthest a command may reach from the middle of the world (the world itself is far smaller in practice).
const FAR_LIMIT: f32 = 30_000_000.0;

/// A coordinate: a number, `~` (here) or `~5` (five from here).
fn coord(token: &str, here: f32) -> Result<f32, String> {
    let value = match token.strip_prefix('~') {
        Some("") => here,
        Some(offset) => here + number(offset)?,
        None => number(token)?,
    };
    if value.abs() > FAR_LIMIT {
        return Err(format!("{token} is too far; stay within {FAR_LIMIT} blocks of the middle."));
    }
    Ok(value)
}

fn cell(tokens: &[&str], here: Vec3) -> Result<IVec3, String> {
    let [x, y, z] = tokens else { return Err("Needs three coordinates.".into()) };
    Ok(IVec3::new(coord(x, here.x)?.floor() as i32, coord(y, here.y)?.floor() as i32, coord(z, here.z)?.floor() as i32))
}

fn block_id(blocks: &[BlockType], name: &str) -> Result<u8, String> {
    let name = name.to_lowercase();
    if name == "air" {
        return Ok(0);
    }
    blocks
        .iter()
        .rposition(|b| b.name == name)
        .map(|i| i as u8 + 1)
        .ok_or_else(|| format!("No block called \"{name}\". Blocks: air, {}.", blocks.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ")))
}

fn help(env: &mut Env, args: &[&str]) -> Reply {
    // The registry is not reachable from here, so `help` is answered by the console; see `console::help_text`.
    let _ = (env, args);
    Err("help is answered by the command line".into())
}

fn pos(env: &mut Env, _: &[&str]) -> Reply {
    let feet = env.player.feet();
    let column = env.terrain.generator.column(feet.x.floor() as i32, feet.z.floor() as i32);
    Ok(format!("You are at {:.1} {:.1} {:.1} in {}.", feet.x, feet.y, feet.z, format!("{:?}", column.biome).to_lowercase()))
}

fn tp(env: &mut Env, args: &[&str]) -> Reply {
    let here = env.player.feet();
    let target = match args {
        ["spawn"] => env.terrain.generator.spawn().as_vec3() + Vec3::new(0.5, 0.0, 0.5),
        [x, z] => {
            let (x, z) = (coord(x, here.x)?, coord(z, here.z)?);
            // On the surface, or on the water above it.
            let column = env.terrain.generator.column(x.floor() as i32, z.floor() as i32);
            Vec3::new(x, (column.height.max(column.water) + 1) as f32, z)
        }
        [x, y, z] => Vec3::new(coord(x, here.x)?, coord(y, here.y)?, coord(z, here.z)?),
        _ => return Err("Needs x y z, or x z, or spawn.".into()),
    };
    if !(0.0..HEIGHT as f32).contains(&target.y) {
        return Err(format!("Height must be between 0 and {HEIGHT}."));
    }
    env.player.teleport(target);
    Ok(format!("Moved to {:.1} {:.1} {:.1}. The ground there loads first.", target.x, target.y, target.z))
}

fn kill(env: &mut Env, _: &[&str]) -> Reply {
    let spawn = env.terrain.generator.spawn().as_vec3() + Vec3::new(0.5, 0.0, 0.5);
    env.player.teleport(spawn);
    env.player.set_flying(false);
    env.player.set_speed_scale(None);
    Ok("Back at spawn.".into())
}

const TIMES: [(&str, f32); 6] = [("midnight", 0.0), ("sunrise", 0.25), ("day", 0.3), ("noon", 0.5), ("sunset", 0.75), ("night", 0.85)];

fn time(env: &mut Env, args: &[&str]) -> Reply {
    let describe = |clock: &Clock| {
        let hours = clock.time * 24.0;
        format!("It is {:02}:{:02} (time {:.3}, a day lasts {} s).", hours as u32, ((hours.fract()) * 60.0) as u32, clock.time, clock.day_length)
    };
    match args {
        ["set", value] => {
            let named = TIMES.iter().find(|(name, _)| name == value).map(|(_, t)| *t);
            let t = match named {
                Some(t) => t,
                None => number(value)?,
            };
            env.clock.time = t.rem_euclid(1.0);
            Ok(describe(env.clock))
        }
        ["add", value] => {
            env.clock.time = (env.clock.time + number(value)?).rem_euclid(1.0);
            Ok(describe(env.clock))
        }
        ["query"] => Ok(describe(env.clock)),
        ["daylength", value] => {
            let seconds = number(value)?;
            if !(10.0..=86_400.0).contains(&seconds) {
                return Err("A day must last between 10 and 86400 seconds.".into());
            }
            env.clock.day_length = seconds;
            Ok(describe(env.clock))
        }
        _ => Err("Try /time set day.".into()),
    }
}

fn setblock(env: &mut Env, args: &[&str]) -> Reply {
    let [x, y, z, name] = args else { return Err("Needs x y z and a block.".into()) };
    let at = cell(&[x, y, z], env.player.feet())?;
    let id = block_id(env.blocks, name)?;
    if !(0..HEIGHT).contains(&at.y) {
        return Err(format!("Height must be between 0 and {}.", HEIGHT - 1));
    }
    if !env.terrain.world.loaded(chunk_of(at)) {
        return Err("That place is not loaded yet; go closer.".into());
    }
    env.terrain.edit(at, id);
    free_player(env);
    Ok(format!("Set {} {} {} to {}.", at.x, at.y, at.z, name.to_lowercase()))
}

/// The two corners as a box (lowest corner, highest corner), and how many cells it holds.
fn region(tokens: &[&str], here: Vec3) -> Result<(IVec3, IVec3, i64), String> {
    let a = cell(&tokens[..3], here)?;
    let b = cell(&tokens[3..6], here)?;
    let (low, high) = (a.min(b), a.max(b));
    let size = high.as_i64vec3() - low.as_i64vec3() + bevy::math::I64Vec3::ONE;
    let count = size.x * size.y * size.z;
    if count > MAX_BLOCKS {
        return Err(format!("That is {count} blocks; the limit is {MAX_BLOCKS}."));
    }
    Ok((low, high, count))
}

fn fill(env: &mut Env, args: &[&str]) -> Reply {
    if args.len() != 7 && args.len() != 9 {
        return Err("Needs two corners and a block.".into());
    }
    let (low, high, _) = region(args, env.player.feet())?;
    let id = block_id(env.blocks, args[6])?;
    let only = match &args[7..] {
        [] => None,
        ["replace", name] => Some(block_id(env.blocks, name)?),
        _ => return Err("After the block, only \"replace <block>\" is allowed.".into()),
    };
    let (mut changed, mut skipped) = (0, 0);
    for x in low.x..=high.x {
        for y in low.y.max(0)..=high.y.min(HEIGHT - 1) {
            for z in low.z..=high.z {
                let at = IVec3::new(x, y, z);
                if !env.terrain.world.loaded(chunk_of(at)) {
                    skipped += 1;
                    continue;
                }
                let old = env.terrain.world.get(at);
                if old != id && only.is_none_or(|o| o == old) {
                    env.terrain.edit(at, id);
                    changed += 1;
                }
            }
        }
    }
    free_player(env);
    Ok(unloaded(format!("Changed {changed} blocks."), skipped))
}

fn clone(env: &mut Env, args: &[&str]) -> Reply {
    if args.len() != 9 {
        return Err("Needs two corners and where the copy goes.".into());
    }
    let here = env.player.feet();
    let (low, high, _) = region(args, here)?;
    let target = cell(&args[6..9], here)?;
    // Read everything first, so a copy that overlaps the original is still a copy of the original.
    let mut blocks = Vec::new();
    let mut skipped = 0;
    for x in low.x..=high.x {
        for y in low.y.max(0)..=high.y.min(HEIGHT - 1) {
            for z in low.z..=high.z {
                let at = IVec3::new(x, y, z);
                if env.terrain.world.loaded(chunk_of(at)) {
                    blocks.push((at - low, env.terrain.world.get(at)));
                } else {
                    skipped += 1;
                }
            }
        }
    }
    let mut changed = 0;
    for (offset, id) in blocks {
        let at = target + offset;
        if (0..HEIGHT).contains(&at.y) && env.terrain.world.loaded(chunk_of(at)) {
            env.terrain.edit(at, id);
            changed += 1;
        } else {
            skipped += 1;
        }
    }
    free_player(env);
    Ok(unloaded(format!("Copied {changed} blocks."), skipped))
}

/// A block placed on the player would hold them for good, so lift them to the first free spot above.
fn free_player(env: &mut Env) {
    let mut feet = env.player.feet();
    if !env.terrain.world.collides(feet, STAND_HEIGHT) {
        return;
    }
    while env.terrain.world.collides(feet, STAND_HEIGHT) && feet.y < HEIGHT as f32 {
        feet.y = feet.y.floor() + 1.0;
    }
    env.player.teleport(feet);
}

fn unloaded(text: String, skipped: i64) -> String {
    if skipped > 0 { format!("{text} {skipped} were out of range or not loaded yet.") } else { text }
}

fn seed(env: &mut Env, _: &[&str]) -> Reply {
    Ok(format!("Seed: {}", env.terrain.generator.seed))
}

fn say(_: &mut Env, args: &[&str]) -> Reply {
    if args.is_empty() {
        return Err("Needs some text.".into());
    }
    Ok(args.join(" "))
}

fn fly(env: &mut Env, args: &[&str]) -> Reply {
    let on = match args {
        [] => !env.player.flying(),
        ["on"] => true,
        ["off"] => false,
        _ => return Err("Say on or off.".into()),
    };
    env.player.set_flying(on);
    Ok(if on { "Flying is on. Crouch while landed to stop." } else { "Flying is off." }.into())
}

fn wear(env: &mut Env, args: &[&str]) -> Reply {
    match args {
        [] => Ok(env.outfit.describe()),
        [slot, piece] => env.outfit.wear(slot, piece, None),
        [slot, piece, colour] => env.outfit.wear(slot, piece, Some(colour)),
        _ => Err("Say /wear, or /wear <slot> <piece or none> [colour].".into()),
    }
}

fn paint(env: &mut Env, args: &[&str]) -> Reply {
    match args {
        [slot, colour] => env.outfit.paint(slot, colour),
        _ => Err("Say /paint <slot> <colour>.".into()),
    }
}

fn skin(env: &mut Env, args: &[&str]) -> Reply {
    match args {
        [colour] => env.outfit.set_skin(colour),
        _ => Err("Say /skin <colour>.".into()),
    }
}

fn eyes(env: &mut Env, args: &[&str]) -> Reply {
    match args {
        [colour] => env.outfit.set_eyes(colour),
        _ => Err("Say /eyes <colour>.".into()),
    }
}

fn speed(env: &mut Env, args: &[&str]) -> Reply {
    match args {
        ["reset"] => {
            env.player.set_speed_scale(None);
            Ok("Speed is back to normal.".into())
        }
        [value] => {
            let scale = number(value)?;
            if !(0.1..=20.0).contains(&scale) {
                return Err("Speed must be between 0.1 and 20.".into());
            }
            env.player.set_speed_scale(Some(scale));
            Ok(format!("Speed is {scale} times normal."))
        }
        _ => Err("Needs a number or reset.".into()),
    }
}

const BIOMES: [Biome; 10] = [
    Biome::Ocean,
    Biome::Plains,
    Biome::Forest,
    Biome::Mountains,
    Biome::River,
    Biome::Pines,
    Biome::Desert,
    Biome::Savanna,
    Biome::Jungle,
    Biome::Oasis,
];

fn biome_named(name: &str) -> Option<Biome> {
    BIOMES
        .into_iter()
        .find(|b| format!("{b:?}").eq_ignore_ascii_case(name))
}

/// The nearest column of a biome, searched in growing squares around `from`.
pub fn find_biome(terrain: &Terrain, biome: Biome, from: IVec2) -> Option<IVec2> {
    let at = |p: IVec2| terrain.generator.column(p.x, p.y).biome == biome;
    if at(from) {
        return Some(from);
    }
    let mut best: Option<(i64, IVec2)> = None;
    let mut ring = LOCATE_STEP;
    while ring <= LOCATE_RADIUS {
        let mut x = -ring;
        while x <= ring {
            for z in [-ring, ring] {
                for p in [IVec2::new(from.x + x, from.y + z), IVec2::new(from.x + z, from.y + x)] {
                    if at(p) {
                        let d = (p - from).as_i64vec2().length_squared();
                        if best.is_none_or(|(b, _)| d < b) {
                            best = Some((d, p));
                        }
                    }
                }
            }
            x += LOCATE_STEP;
        }
        // A hit on this ring beats anything on a bigger one.
        if best.is_some() {
            break;
        }
        ring += LOCATE_STEP;
    }
    best.map(|(_, p)| p)
}

fn locate(env: &mut Env, args: &[&str]) -> Reply {
    let [name] = args else { return Err("Needs a biome name.".into()) };
    let biome = biome_named(name).ok_or_else(|| format!("No biome called \"{name}\"."))?;
    let feet = env.player.feet();
    let from = IVec2::new(feet.x.floor() as i32, feet.z.floor() as i32);
    match find_biome(env.terrain, biome, from) {
        Some(p) => Ok(format!("Nearest {} is at x {} z {}, {} blocks away. Go there with /tp {} {}.", name.to_lowercase(), p.x, p.y, (p - from).as_vec2().length().round(), p.x, p.y)),
        None => Err(format!("No {} within {LOCATE_RADIUS} blocks.", name.to_lowercase())),
    }
}

/// One tappable suggestion: what the button says, and the whole line the box gets when it is tapped.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub label: String,
    pub line: String,
}

/// Most suggestions shown at once.
pub const MAX_SUGGESTIONS: usize = 12;

/// The words that make sense for the next part of a line, for commands whose parts are words.
fn choices(registry: &CommandRegistry, blocks: &[BlockType], name: &str, done: &[&str]) -> Vec<String> {
    let words = |list: &[&str]| list.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let block_names = || std::iter::once("air".to_string()).chain(blocks.iter().map(|b| b.name.clone())).collect::<Vec<_>>();
    match (name, done.len()) {
        ("help", 0) => registry.names().map(String::from).collect(),
        ("tp", 0) => words(&["spawn", "~"]),
        ("time", 0) => words(&["set", "add", "query", "daylength"]),
        ("time", 1) if done[0] == "set" => TIMES.iter().map(|(n, _)| n.to_string()).collect(),
        ("setblock", 3) | ("fill", 6) => block_names(),
        ("fill", 7) => words(&["replace"]),
        ("fill", 8) if done[7] == "replace" => block_names(),
        ("fly", 0) => words(&["on", "off"]),
        ("speed", 0) => words(&["reset"]),
        ("locate", 0) => BIOMES.iter().map(|b| format!("{b:?}").to_lowercase()).collect(),
        _ => Vec::new(),
    }
}

/// Suggestions for the line being typed: command names first, then the words that fit the next part.
pub fn suggest(registry: &CommandRegistry, blocks: &[BlockType], line: &str) -> Vec<Suggestion> {
    let text = line.trim_start().trim_start_matches('/');
    let ends_in_space = text.ends_with(char::is_whitespace);
    let mut parts: Vec<&str> = text.split_whitespace().collect();
    // The part being typed (empty when the line ends in a space).
    let typing = if ends_in_space || parts.is_empty() { "" } else { parts.pop().unwrap_or("") };
    let typing = typing.to_lowercase();
    let (head, options): (String, Vec<String>) = match parts.split_first() {
        None => (String::new(), registry.names().map(String::from).collect()),
        Some((name, done)) => {
            let name = name.to_lowercase();
            if registry.get(&name).is_none() {
                return Vec::new();
            }
            (format!("{name} {}", done.join(" ")), choices(registry, blocks, &name, done))
        }
    };
    let head = head.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut found: Vec<String> = options.into_iter().filter(|o| o.starts_with(&typing)).collect();
    found.sort();
    found.dedup();
    // Nothing left to suggest once the word is typed in full.
    if found.len() == 1 && found[0] == typing && !typing.is_empty() && !head.is_empty() {
        return Vec::new();
    }
    found
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|word| {
            let line = if head.is_empty() { format!("{word} ") } else { format!("{head} {word} ") };
            Suggestion { label: word, line }
        })
        .collect()
}

/// How `/help` reads: every command, or one command in full.
pub fn help_text(registry: &CommandRegistry, args: &[&str]) -> Reply {
    match args {
        [] => Ok(format!("Commands: {}. Type /help <command> for details.", registry.names().map(|n| format!("/{n}")).collect::<Vec<_>>().join(" "))),
        [name] => {
            let name = name.trim_start_matches('/').to_lowercase();
            let command = registry.get(&name).ok_or_else(|| format!("Unknown command \"{name}\"."))?;
            Ok(format!("/{} {}\n{}", command.name, command.usage, command.help))
        }
        _ => Err("Needs at most one command name.".into()),
    }
}

/// Runs a line against the game, answering `/help` itself because it needs the registry.
pub fn execute(registry: &CommandRegistry, line: &str, env: &mut Env) -> Reply {
    let parts: Vec<&str> = line.trim().trim_start_matches('/').split_whitespace().collect();
    if parts.first().is_some_and(|p| p.eq_ignore_ascii_case("help")) {
        return help_text(registry, &parts[1..]);
    }
    registry.run(line, env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::Generator;
    use crate::mods::base_mod;
    use crate::world::Chunk;

    struct Game {
        terrain: Terrain,
        clock: Clock,
        player: Player,
        blocks: Vec<BlockType>,
        registry: CommandRegistry,
        outfit: crate::outfit::Outfit,
        objects: crate::objects::Objects,
    }

    impl Game {
        fn new() -> Self {
            let mods = base_mod().unwrap();
            let generator = Generator::new(42, &mods);
            let mut terrain = Terrain::new(generator, mods.id("water"), Default::default());
            for x in -2..2 {
                for z in -2..2 {
                    terrain.world.insert(IVec2::new(x, z), Chunk::empty());
                }
            }
            Game { terrain, clock: Clock::new(0.3, 600.0), player: Player::default(), blocks: mods.blocks, registry: CommandRegistry::builtin(), outfit: Default::default(), objects: Default::default() }
        }

        fn run(&mut self, line: &str) -> Reply {
            let mut env = Env { terrain: &mut self.terrain, clock: &mut self.clock, player: &mut self.player, blocks: &self.blocks, outfit: &mut self.outfit, objects: &mut self.objects };
            execute(&self.registry, line, &mut env)
        }

        fn id(&self, name: &str) -> u8 {
            block_id(&self.blocks, name).unwrap()
        }
    }

    #[test]
    fn suggestions_follow_what_is_typed() {
        let game = Game::new();
        let labels = |line: &str| suggest(&game.registry, &game.blocks, line).into_iter().map(|s| s.line).collect::<Vec<_>>();
        assert_eq!(labels("ti"), ["time "]);
        assert_eq!(labels("/TI"), ["time "]);
        assert!(labels("").len() == MAX_SUGGESTIONS.min(game.registry.names().count()));
        assert_eq!(labels("time "), ["time add ", "time daylength ", "time query ", "time set "]);
        assert_eq!(labels("time set ni"), ["time set night "]);
        assert!(labels("setblock 0 0 0 ").contains(&"setblock 0 0 0 air ".to_string()));
        assert!(labels("setblock 0 0 ").is_empty());
        assert_eq!(labels("locate de"), ["locate desert "]);
        assert!(labels("nonsense ").is_empty());
        assert!(labels("fill 1 2 3 4 5 6 stone r").contains(&"fill 1 2 3 4 5 6 stone replace ".to_string()));
    }

    #[test]
    fn object_stands_where_you_look_and_removes_it() {
        use crate::objects::ObjectDef;
        let defs = [ObjectDef { id: "post", name: "Post", footprint: IVec3::new(1, 2, 1), build: |_| crate::shapes::Geo::default() }];
        let mut game = Game::new();
        let stone = game.id("stone");
        for x in -4..5 {
            for z in -4..5 {
                game.terrain.world.set(IVec3::new(x, 60, z), stone);
            }
        }
        let mut run = |game: &mut Game, line: &str| -> Reply {
            let mut env = Env { terrain: &mut game.terrain, clock: &mut game.clock, player: &mut game.player, blocks: &game.blocks, outfit: &mut game.outfit, objects: &mut game.objects };
            let parts: Vec<&str> = line.split_whitespace().collect();
            object_with(&mut env, &defs, &parts)
        };
        game.player.teleport(Vec3::new(0.5, 61.0, 0.5));
        assert!(run(&mut game, "").unwrap().contains("post"));
        game.player.teleport(Vec3::new(0.5, 200.0, 0.5));
        assert!(run(&mut game, "post").is_err(), "nothing within reach to stand on");
        game.player.teleport(Vec3::new(0.5, 61.0, 0.5));
        game.player.look_down();
        let reply = run(&mut game, "post 5").unwrap();
        assert!(reply.contains("Placed post"), "{reply}");
        assert_eq!(game.objects.len(), 1);
        assert!(run(&mut game, "post 5").unwrap_err().contains("taken"));
        assert!(run(&mut game, "chair").is_err());
        run(&mut game, "remove").unwrap();
        assert!(game.objects.is_empty());
        run(&mut game, "post 1").unwrap();
        run(&mut game, "clear").unwrap();
        assert!(game.objects.is_empty());
        // The game itself ships no objects yet, so the real command says so.
        assert_eq!(game.run("object").unwrap(), "No objects yet.");
    }

    #[test]
    fn coordinates_can_be_relative() {
        assert_eq!(coord("~", 10.0), Ok(10.0));
        assert_eq!(coord("~-3", 10.0), Ok(7.0));
        assert_eq!(coord("4.5", 10.0), Ok(4.5));
        assert!(coord("abc", 0.0).is_err());
        assert!(coord("~x", 0.0).is_err());
    }

    #[test]
    fn unknown_and_empty_lines_say_what_to_do() {
        let mut game = Game::new();
        assert!(game.run("").unwrap_err().contains("/help"));
        let error = game.run("/teleport").unwrap_err();
        assert!(error.contains("Unknown command") && error.contains("/help"), "{error}");
        assert!(game.run("/help").unwrap().contains("/tp"));
        assert!(game.run("help fill").unwrap().contains("replace"));
    }

    #[test]
    fn tp_moves_the_player_and_checks_its_input() {
        let mut game = Game::new();
        game.run("/tp 5 70 -3").unwrap();
        assert_eq!(game.player.feet(), Vec3::new(5.0, 70.0, -3.0));
        game.run("tp ~1 ~ ~2").unwrap();
        assert_eq!(game.player.feet(), Vec3::new(6.0, 70.0, -1.0));
        assert!(game.run("tp 1 9999 1").is_err());
        assert!(game.run("tp one two three").is_err());
        assert!(game.run("tp 1 2").is_ok());
        assert!(game.player.feet().y > 1.0);
        game.run("tp spawn").unwrap();
    }

    #[test]
    fn kill_returns_to_spawn_and_resets_flight_and_speed() {
        let mut game = Game::new();
        game.run("fly on").unwrap();
        game.run("speed 5").unwrap();
        game.run("tp 100 80 100").unwrap();
        game.run("kill").unwrap();
        assert!(!game.player.flying());
        assert_eq!(game.player.speed_scale(), None);
        let spawn = game.terrain.generator.spawn().as_vec3();
        assert_eq!(game.player.feet().xz(), spawn.xz() + Vec2::splat(0.5));
    }

    #[test]
    fn time_sets_adds_and_rejects() {
        let mut game = Game::new();
        game.run("time set noon").unwrap();
        assert_eq!(game.clock.time, 0.5);
        game.run("time set 0.25").unwrap();
        assert_eq!(game.clock.time, 0.25);
        game.run("time add 0.9").unwrap();
        assert!((game.clock.time - 0.15).abs() < 1e-5);
        game.run("time daylength 120").unwrap();
        assert_eq!(game.clock.day_length, 120.0);
        assert!(game.run("time daylength 1").is_err());
        assert!(game.run("time set banana").is_err());
        assert!(game.run("time query").unwrap().contains("It is"));
    }

    #[test]
    fn setblock_changes_one_block_and_refuses_unloaded_places() {
        let mut game = Game::new();
        let stone = game.id("stone");
        game.run("setblock 3 60 4 stone").unwrap();
        assert_eq!(game.terrain.world.get(IVec3::new(3, 60, 4)), stone);
        game.run("setblock 3 60 4 air").unwrap();
        assert_eq!(game.terrain.world.get(IVec3::new(3, 60, 4)), 0);
        assert!(game.run("setblock 3 60 4 marshmallow").unwrap_err().contains("stone"));
        assert!(game.run("setblock 5000 60 4 stone").unwrap_err().contains("not loaded"));
        assert!(game.run("setblock 3 -5 4 stone").is_err());
        assert!(game.run("setblock 3 60 4").is_err());
    }

    #[test]
    fn fill_fills_replaces_and_has_a_limit() {
        let mut game = Game::new();
        let (stone, dirt) = (game.id("stone"), game.id("dirt"));
        game.run("fill 0 50 0 3 51 3 stone").unwrap();
        assert_eq!(game.terrain.world.get(IVec3::new(2, 51, 2)), stone);
        assert_eq!(game.terrain.world.get(IVec3::new(4, 51, 2)), 0);
        // The corners can come in any order.
        game.run("fill 3 51 3 0 50 0 dirt replace stone").unwrap();
        assert_eq!(game.terrain.world.get(IVec3::new(0, 50, 0)), dirt);
        assert!(game.run("fill 0 0 0 100 100 100 stone").unwrap_err().contains("limit"));
        // Part of the box outside the loaded world is skipped and said so.
        let reply = game.run("fill 20 50 20 40 50 20 stone").unwrap();
        assert!(reply.contains("not loaded"), "{reply}");
        assert!(game.run("fill 0 0 0 1 1 1").is_err());
        assert!(game.run("fill 0 0 0 1 1 1 stone with dirt").is_err());
    }

    #[test]
    fn clone_copies_even_when_the_boxes_overlap() {
        let mut game = Game::new();
        let (stone, dirt) = (game.id("stone"), game.id("dirt"));
        game.run("setblock 0 50 0 stone").unwrap();
        game.run("setblock 1 50 0 dirt").unwrap();
        game.run("clone 0 50 0 1 50 0 1 50 0").unwrap();
        assert_eq!(game.terrain.world.get(IVec3::new(1, 50, 0)), stone);
        assert_eq!(game.terrain.world.get(IVec3::new(2, 50, 0)), dirt);
        assert!(game.run("clone 0 0 0 1 1 1").is_err());
    }

    #[test]
    fn fly_speed_seed_say_and_pos_answer() {
        let mut game = Game::new();
        assert!(game.run("fly").unwrap().contains("on"));
        assert!(game.player.flying());
        game.run("fly off").unwrap();
        assert!(!game.player.flying());
        assert!(game.run("fly sideways").is_err());
        game.run("speed 2").unwrap();
        assert_eq!(game.player.speed_scale(), Some(2.0));
        assert!(game.run("speed 99").is_err());
        game.run("speed reset").unwrap();
        assert_eq!(game.player.speed_scale(), None);
        assert_eq!(game.run("seed").unwrap(), "Seed: 42");
        assert_eq!(game.run("say hello there").unwrap(), "hello there");
        assert!(game.run("say").is_err());
        assert!(game.run("pos").unwrap().contains("You are at"));
    }

    #[test]
    fn locate_finds_a_biome_or_says_it_cannot() {
        let mut game = Game::new();
        let reply = game.run("locate plains").or_else(|_| game.run("locate forest")).or_else(|_| game.run("locate ocean"));
        assert!(reply.is_ok(), "{reply:?}");
        assert!(game.run("locate narnia").unwrap_err().contains("No biome"));
        assert!(game.run("locate").is_err());
    }

    #[test]
    fn mods_can_add_and_replace_commands() {
        let mut game = Game::new();
        game.registry.add("hello", "", "Says hello.", |_, _| Ok("hi".into()));
        assert_eq!(game.run("hello").unwrap(), "hi");
        game.registry.add("hello", "", "Says hello.", |_, _| Ok("hey".into()));
        assert_eq!(game.run("hello").unwrap(), "hey");
        assert_eq!(game.registry.names().filter(|n| *n == "hello").count(), 1);
    }

    #[test]
    fn odd_input_does_not_crash_or_freeze() {
        let mut g = Game::new();
        assert!(g.run("/é").unwrap_err().contains("Unknown command"));
        assert!(g.run("fill -3e9 0 0 3e9 0 0 stone").is_err());
        assert!(g.run("fill -2e7 0 0 2e7 0 0 stone").unwrap_err().contains("limit"));
        assert!(g.run("clone 0 0 0 1 1 1 3e9 0 0").is_err());
        assert!(g.run("tp 1e30 70 0").unwrap_err().contains("too far"));
        assert!(g.run("tp 1e30 0").is_err());
    }

    #[test]
    fn words_work_in_any_case_but_say_keeps_its_text() {
        let mut g = Game::new();
        assert!(g.run("TIME set Noon").is_ok());
        assert!(g.run("tp Spawn").is_ok());
        assert_eq!(g.run("say Hello World").unwrap(), "Hello World");
    }

    #[test]
    fn a_block_on_the_player_lifts_them_out() {
        let mut g = Game::new();
        let feet = g.player.feet();
        g.run(&format!("setblock {} {} {} stone", feet.x.floor(), feet.y.floor(), feet.z.floor())).unwrap();
        assert!(!g.terrain.world.collides(g.player.feet(), STAND_HEIGHT), "stuck inside stone");
        g.run("fill ~-2 ~-1 ~-2 ~2 ~3 ~2 stone").unwrap();
        assert!(!g.terrain.world.collides(g.player.feet(), STAND_HEIGHT), "stuck after fill");
    }
}
