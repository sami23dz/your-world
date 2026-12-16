//! The first-person player.

use std::sync::Arc;

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
};

use crate::clock::Clock;
use crate::controls::{Action, Intent};
use crate::horizon::{Horizon, Palette};
use crate::material::{BlockMaterial, Kind};
use crate::menu::{Home, MENU_TIME, Screen};
use crate::stream::{START_VIEW, Terrain, fog_range};
use crate::world::{CROUCH_HEIGHT, STAND_HEIGHT, World, chunk_of};
use crate::{Blocks, Rules, generate::Generator, mods, package, render, save, worlds};

const REACH: f32 = 6.0;
const REPEAT: f32 = 0.25;
const SKY: Color = Color::srgb(0.55, 0.77, 0.97);
/// How often mods get to run their `on_tick`.
const MOD_TICK: f32 = 0.1;

/// A small cube picture of every block, for the hotbar and the bag.
#[derive(Resource)]
pub struct Icons(pub Handle<Image>);

#[derive(Component)]
pub struct Status;

#[derive(Component, Default)]
pub struct Player {
    feet: Vec3,
    yaw: f32,
    pitch: f32,
    fall: f32,
    height: f32,
    flying: bool,
    grounded: bool,
    since_jump_tap: f32,
    cooldown: [f32; 2],
    /// Set by the `/speed` command; `None` is normal speed.
    speed: Option<f32>,
}

/// The world to load next, and whether to start playing it at once. Set at startup (the
/// world played last, shown behind the menu) and by the Worlds screen.
#[derive(Resource, Default)]
pub struct PendingWorld(pub Option<(String, bool)>);

pub fn pending(world: Res<PendingWorld>) -> bool {
    world.0.is_some()
}

/// Spawns the camera and the status text, and picks the world to show behind the menu.
pub fn setup(mut commands: Commands) {
    let base = save::folder();
    let wanted: Option<u64> = std::env::var("YW_SEED").ok().and_then(|s| s.parse().ok());
    match worlds::start_world(&base, wanted) {
        Ok(id) => commands.insert_resource(PendingWorld(Some((id, std::env::var("YW_PLAY").is_ok_and(|v| v == "1"))))),
        Err(error) => {
            error!("Could not open or make a world: {error}");
            commands.spawn(Text::new(format!("Could not open or make a world: {error}")));
        }
    }
    commands.insert_resource(Screen::Menu);
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 70f32.to_radians(), ..default() }),
        // Colors are used as painted, which also skips a full-screen pass.
        Tonemapping::None,
        Transform::from_translation(Vec3::new(0.0, 100.0, 0.0)),
        // MSAA crashes some Android GPUs.
        #[cfg(target_os = "android")]
        Msaa::Off,
        Player::default(),
    ));
    commands.spawn((
        Status,
        // Shown once the game starts.
        Visibility::Hidden,
        Text::default(),
        TextFont { font_size: FontSize::Px(13.0), ..default() },
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, top: px(10), left: px(40), ..default() },
    ));
}

/// `YW_CAM=x,z,yaw,pitch[,lift]` (degrees; lift = blocks above the ground, default 2) puts the player
/// there, flying, for repeatable screenshots. Together with `YW_TIME`, `YW_SEED` and `YW_PLAY=1`.
fn capture_view(generator: &Generator) -> Option<save::PlayerState> {
    let text = std::env::var("YW_CAM").ok()?;
    let n: Vec<f32> = text.split(',').filter_map(|v| v.trim().parse().ok()).collect();
    let [x, z, yaw, pitch] = n.get(..4)? else { return None };
    let ground = generator.column(x.floor() as i32, z.floor() as i32).height;
    Some(save::PlayerState {
        feet: Vec3::new(*x, ground as f32 + 1.0 + n.get(4).copied().unwrap_or(2.0), *z),
        yaw: yaw.to_radians(),
        pitch: pitch.to_radians(),
        flying: true,
    })
}

/// Loads the world in `PendingWorld`: its mods, its save, its terrain. The old world's chunks
/// and horizon are removed first. Then it either waits behind the menu or starts playing.
pub fn load_world(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<BlockMaterial>>,
    mut pending: ResMut<PendingWorld>,
    mut objects: ResMut<crate::objects::Objects>,
    old: (Option<ResMut<Terrain>>, Option<ResMut<Horizon>>),
    mut player: Single<&mut Player>,
    mut status: Single<&mut Visibility, With<Status>>,
) {
    let Some((id, play)) = pending.0.take() else { return };
    let base = save::folder();
    let Some(info) = worlds::read(&base, &id) else {
        error!("World {id} is missing");
        return;
    };
    // Objects are not saved yet, so a new world starts without the old one's.
    objects.clear();
    let (old_terrain, old_horizon) = old;
    let view = old_terrain.as_ref().map(|t| t.view);
    if let Some(mut terrain) = old_terrain {
        terrain.despawn_all(&mut commands);
    }
    if let Some(mut horizon) = old_horizon {
        horizon.despawn_all(&mut commands);
    }

    let mut registry = mods::base_mod().unwrap_or_else(|error| {
        error!("Base mod failed: {error:?}");
        commands.spawn(Text::new(format!("Base mod FAILED: {error:?}")));
        mods::Registry::default()
    });
    // Extra mods: packages (folders) or loose .wat/.wasm files in the "mods" folder next to the saves,
    // minus the ones this world has turned off.
    let safe = std::env::var("YW_SAFE").is_ok_and(|v| v == "1");
    package::load_all(&mut registry, &base.join("mods"), safe, &info.off);
    let _ = std::fs::write(worlds::world_dir(&base, &id).join("mods-report.txt"), registry.report_text());

    let path = worlds::save_path(&base, &id);
    let id_of = |name: &str| registry.blocks.iter().rposition(|b| b.name == name).map(|i| i as u8 + 1);
    let saved = std::fs::read(&path).ok().and_then(|bytes| {
        let data = save::decode(&bytes, id_of);
        if data.is_none() {
            // Never overwrite a save that could not be read.
            let bad = path.with_extension("bad");
            warn!("Save {} is damaged; keeping it as {}", path.display(), bad.display());
            let _ = std::fs::rename(&path, bad);
        }
        data
    });
    let seed = info.seed;
    info!("World {} seed {seed}{}", info.name, if saved.is_some() { " (continuing a saved world)" } else { "" });
    // The menu shows a bright morning; Play goes back to the time the world was left at.
    let saved_time = saved.as_ref().map_or(crate::clock::START_TIME, |s| s.time);
    let day_length = registry.setting("day_length", 600.0);
    let mut clock = Clock::new(if play { saved_time } else { MENU_TIME }, day_length);
    let generator = Generator::new(seed, &registry).with_recipe(info.recipe);
    let spawn = generator.spawn();
    // For repeatable screenshots: freeze the clock at YW_TIME (0 to 1, 0.3 is morning).
    if let Some(time) = std::env::var("YW_TIME").ok().and_then(|v| v.parse().ok()) {
        clock = Clock::new(time, 1.0e9);
    }
    let capture = capture_view(&generator);
    commands.insert_resource(Rules(Arc::new(registry.clone())));
    commands.insert_resource(crate::breaking::GameMode(info.mode));
    commands.insert_resource(crate::breaking::Cracking::default());

    commands.insert_resource(Icons(images.add(render::icons(&render::atlas(&registry.blocks)))));
    // Shading is baked into vertex colors: cheap on phones.
    let layers = images.add(render::layers(&registry.blocks));
    let (fog_start, fog_end) = fog_range(START_VIEW);
    let range = Vec4::new(fog_start, fog_end, 64.0, clock.daylight());
    let [solid, cutout, water, far] = [Kind::Opaque, Kind::Cutout, Kind::Water, Kind::Horizon]
        .map(|kind| materials.add(BlockMaterial {
            layers: layers.clone(),
            sky: SKY.to_linear(),
            range,
            sun: clock.sun_uniform(),
            warm: clock.warm_uniform(),
            cover: Vec4::ZERO,
            lamp: crate::cave_light::lamp(0.0),
            kind,
        }));
    let mut terrain = Terrain::new(generator, registry.id("water"), [solid, cutout, water]);
    if let Some(view) = view {
        terrain.view = view;
    }
    if let Some(saved) = &saved {
        terrain.world.load_edits(saved.edits.clone());
    }
    commands.insert_resource(save::Slot::new(path, seed, terrain.world.edit_version()));
    commands.insert_resource(terrain);
    commands.insert_resource(clock);
    let layout = render::Layout::new(&registry.blocks);
    let palette = Palette::new(|name| {
        let id = registry.id(name) as usize;
        id.checked_sub(1).map_or((0x808080, 0x808080), |i| (registry.blocks[i].top, registry.blocks[i].side))
    })
        .with_blocks(registry.blocks.iter().enumerate().map(|(row, b)| {
        (b.top, b.side, [layout.far(row, 0), layout.far(row, 1)])
    }))
    .with_layers(|name, side| {
        let row = (registry.id(name) as usize).saturating_sub(1);
        layout.far(row, side as usize)
    });
    let far_edits = crate::horizon::FarEdits::new(
        registry.blocks.iter().enumerate().filter(|(_, b)| b.name.ends_with("leaves")).map(|(i, _)| i as u8 + 1).collect(),
        registry.id("water"),
    );
    commands.insert_resource(Horizon::new(far, palette, far_edits));
    commands.insert_resource(Blocks(registry.blocks));

    let start = capture.or(saved.as_ref().and_then(|s| s.player)).unwrap_or(save::PlayerState {
        feet: spawn.as_vec3() + Vec3::new(0.5, 0.0, 0.5),
        yaw: 0.0,
        pitch: -0.1,
        flying: false,
    });
    commands.insert_resource(Home { player: start });
    player.restore(start);
    commands.insert_resource(Intent::default());
    if play {
        worlds::touch(&base, &id);
        **status = Visibility::Inherited;
        commands.insert_resource(Screen::Playing);
    } else {
        **status = Visibility::Hidden;
        commands.insert_resource(Screen::Menu);
    }
}

pub fn show_status(
    time: Res<Time>,
    mut wait: Local<f32>,
    diagnostics: Res<DiagnosticsStore>,
    terrain: Res<Terrain>,
    quality: Res<crate::lighting::Quality>,
    rules: Res<Rules>,
    player: Single<&Player>,
    mut text: Single<&mut Text, With<Status>>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.5;
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    let p = player.feet.floor().as_ivec3();
    let column = terrain.generator.column(p.x, p.z);
    let skipped: Vec<_> = rules.0.report.iter().filter(|r| r.skipped.is_some()).map(|r| r.id.as_str()).collect();
    let mods = if skipped.is_empty() {
        String::new()
    } else {
        format!("\nMods skipped: {} (see mods-report.txt)", skipped.join(", "))
    };
    text.0 = format!(
        "Seed {}   FPS {fps:.0}   View {}   Shadows {}\n{} {} {}   {:?}{mods}",
        terrain.generator.seed,
        terrain.view,
        quality.name(),
        p.x,
        p.y,
        p.z,
        column.biome
    );
}

pub fn move_player(
    time: Res<Time>,
    intent: Res<Intent>,
    terrain: Res<Terrain>,
    player: Single<(&mut Player, &mut Transform)>,
) {
    let (mut player, mut transform) = player.into_inner();
    // Long frames (app resume) must not teleport the player.
    let dt = time.delta_secs().min(0.05);
    player.yaw -= intent.look.x;
    player.pitch = (player.pitch - intent.look.y).clamp(-1.54, 1.54);

    // Double-tap jump toggles flying.
    player.since_jump_tap += dt;
    if intent.pressed[Action::Jump as usize] {
        if player.since_jump_tap < 0.35 {
            player.flying = !player.flying;
            player.fall = 0.0;
            player.since_jump_tap = 1.0;
        } else {
            player.since_jump_tap = 0.0;
        }
    }
    // Hold still until the ground under the player has been generated.
    if !terrain.world.loaded(chunk_of(player.feet.floor().as_ivec3())) {
        transform.translation = player.feet + Vec3::Y * (player.height - 0.2);
        return;
    }
    let body = (player.feet + Vec3::Y * 0.6).floor().as_ivec3();
    let swimming = !player.flying && terrain.world.get(body) == terrain.world.water;
    let jump = intent.held[Action::Jump as usize];
    let crouch = intent.held[Action::Crouch as usize];

    let wanted = if crouch && !player.flying { CROUCH_HEIGHT } else { STAND_HEIGHT };
    // Stay crouched under a low ceiling.
    if wanted < player.height || !terrain.world.collides(player.feet, wanted) {
        player.height = wanted;
    }

    let speed = if player.flying { 14.0 } else if swimming { 2.8 } else if player.height < STAND_HEIGHT { 2.0 } else { 4.5 };
    let speed = speed * player.speed.unwrap_or(1.0);
    let turn = Quat::from_rotation_y(player.yaw);
    let walk = turn * Vec3::new(intent.movement.x, 0.0, -intent.movement.y) * speed;

    if player.flying {
        player.fall = (jump as i32 - crouch as i32) as f32 * 10.0;
    } else if swimming {
        // Sink slowly; Jump rises and is strong enough to climb out.
        let target = if jump { 4.5 } else if crouch { -4.0 } else { -1.5 };
        player.fall += (target - player.fall) * (dt * 8.0).min(1.0);
    } else {
        if jump && player.grounded {
            player.fall = 8.2;
        }
        player.fall = (player.fall - 26.0 * dt).max(-40.0);
    }

    let mut feet = player.feet;
    let height = player.height;
    let blocked = terrain.world.slide(&mut feet, (walk + Vec3::Y * player.fall) * dt, height);
    player.feet = feet;
    player.grounded = blocked[1] && player.fall <= 0.0;
    // Landing ends flight.
    if player.flying && player.grounded && crouch {
        player.flying = false;
    }
    if blocked[1] {
        player.fall = 0.0;
    }

    transform.translation = player.feet + Vec3::Y * (player.height - 0.2);
    transform.rotation = turn * Quat::from_rotation_x(player.pitch);
}

pub fn edit_blocks(
    time: Res<Time>,
    intent: Res<Intent>,
    mut terrain: ResMut<Terrain>,
    rules: Res<Rules>,
    mode: Res<crate::breaking::GameMode>,
    mut cracking: ResMut<crate::breaking::Cracking>,
    mut inventory: ResMut<crate::inventory::Inventory>,
    blocks: Res<Blocks>,
    player: Single<(&mut Player, &Transform)>,
    mut gizmos: Gizmos,
) {
    let (mut player, transform) = player.into_inner();
    let target = terrain.world.raycast(transform.translation, *transform.forward(), REACH);
    if let Some((hit, _)) = target {
        gizmos.cube(
            Transform::from_translation(hit.as_vec3() + 0.5).with_scale(Vec3::splat(1.01)),
            Color::srgb(0.1, 0.08, 0.14),
        );
    }
    // Outside Creative, breaking takes the block's time and cracks grow while Break is held.
    if !mode.instant() {
        match target.filter(|_| intent.held[Action::Break as usize]) {
            Some((hit, _)) => {
                if cracking.cell != Some(hit) {
                    cracking.cell = Some(hit);
                    cracking.time = 0.0;
                }
                cracking.time += time.delta_secs();
                let id = terrain.world.get(hit);
                let name = (id as usize).checked_sub(1).and_then(|i| rules.0.blocks.get(i)).map_or("", |b| b.name.as_str());
                if cracking.time >= crate::breaking::seconds(name) {
                    cracking.reset();
                    let before = terrain.world.get(hit);
                    apply(&mut terrain, &rules, Action::Break, hit, 0);
                    if terrain.world.get(hit) == 0 {
                        keep(&mut inventory, &mode, &blocks, before);
                    }
                }
            }
            None => cracking.reset(),
        }
    }
    for (slot, action) in [Action::Break, Action::Place].into_iter().enumerate() {
        player.cooldown[slot] -= time.delta_secs();
        if action == Action::Break && !mode.instant() {
            continue;
        }
        let i = action as usize;
        let go = intent.pressed[i] || (intent.held[i] && player.cooldown[slot] <= 0.0);
        let Some((hit, front)) = target.filter(|_| go) else { continue };
        player.cooldown[slot] = REPEAT;
        let (cell, id) = match action {
            Action::Break => (hit, 0),
            _ => match inventory.slots[intent.selected] {
                Some(stack) => (front, stack.id),
                None => continue,
            },
        };
        if id != 0 && World::overlaps_player(cell, player.feet, player.height) {
            continue;
        }
        let before = terrain.world.get(cell);
        apply(&mut terrain, &rules, action, cell, id);
        if action == Action::Break && terrain.world.get(cell) == 0 {
            keep(&mut inventory, &mode, &blocks, before);
        } else if action == Action::Place && !mode.instant() && terrain.world.get(cell) == id {
            inventory.use_one(intent.selected);
        }
        break;
    }
}

/// Survival keeps the block that was just broken.
fn keep(inventory: &mut crate::inventory::Inventory, mode: &crate::breaking::GameMode, blocks: &Blocks, id: u8) {
    let names: Vec<String> = blocks.0.iter().map(|b| b.name.clone()).collect();
    crate::inventory::collect(inventory, mode, &names, id);
}

/// Breaks or places a block. Mods can forbid it, and can ask for blocks of their own to change.
fn apply(terrain: &mut Terrain, rules: &Rules, action: Action, cell: IVec3, id: u8) {
    let reply = match action {
        Action::Break => rules.0.on_break(cell, terrain.world.get(cell)),
        _ => rules.0.on_place(cell, id),
    };
    if !reply.cancel {
        terrain.edit(cell, id);
    }
    for (cell, id) in reply.changes {
        terrain.edit(cell, id);
    }
}

/// Gives mods their `on_tick` and applies the block changes they ask for.
pub fn run_mods(time: Res<Time>, mut wait: Local<f32>, rules: Res<Rules>, mut terrain: ResMut<Terrain>) {
    *wait += time.delta_secs();
    if *wait < MOD_TICK {
        return;
    }
    let ms = (*wait * 1000.0) as u32;
    *wait = 0.0;
    for (cell, id) in rules.0.on_tick(ms) {
        terrain.edit(cell, id);
    }
}

impl Player {
    /// Where the camera is.
    pub fn eye(&self) -> Vec3 {
        self.feet + Vec3::Y * (self.height - 0.2)
    }

    /// The way the camera looks.
    pub fn look(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch) * Vec3::NEG_Z
    }

    #[cfg(test)]
    pub fn look_down(&mut self) {
        self.pitch = -1.45;
    }

    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn grounded(&self) -> bool {
        self.grounded
    }

    /// Puts the player back where a save left them.
    pub fn restore(&mut self, state: save::PlayerState) {
        self.feet = state.feet;
        self.yaw = state.yaw;
        self.pitch = state.pitch.clamp(-1.54, 1.54);
        self.flying = state.flying;
        self.height = STAND_HEIGHT;
        self.fall = 0.0;
        self.grounded = false;
        self.since_jump_tap = 1.0;
        self.cooldown = [0.0; 2];
        self.speed = None;
    }

    /// Holds the player in the air while the menu camera flies, so the world keeps loading around it.
    pub fn hover(&mut self, feet: Vec3) {
        self.feet = feet;
        self.flying = true;
        self.fall = 0.0;
    }

    pub fn state(&self) -> save::PlayerState {
        save::PlayerState { feet: self.feet, yaw: self.yaw, pitch: self.pitch, flying: self.flying }
    }

    pub fn feet(&self) -> Vec3 {
        self.feet
    }

    pub fn flying(&self) -> bool {
        self.flying
    }

    pub fn set_flying(&mut self, on: bool) {
        self.flying = on;
        self.fall = 0.0;
    }

    pub fn speed_scale(&self) -> Option<f32> {
        self.speed
    }

    pub fn set_speed_scale(&mut self, scale: Option<f32>) {
        self.speed = scale;
    }

    /// Moves the player at once. The world holds them still until the ground there has loaded.
    pub fn teleport(&mut self, feet: Vec3) {
        self.feet = feet;
        self.fall = 0.0;
    }
}
