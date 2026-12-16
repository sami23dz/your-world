//! Generates and meshes chunks around the player on background threads,
//! hides unseen caves and adjusts the view distance to the frame rate.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::{
    app::TaskPoolOptions,
    camera::primitives::Aabb,
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};

use crate::Blocks;
use crate::generate::Generator;
use crate::lighting::{MAX_SHADOWS, Quality};
use crate::settings::{HORIZON_REACH, Settings};
use crate::material::BlockMaterial;
use crate::player::Player;
use crate::render::{Area, ChunkMeshes, DEEP, NO_TINT, chunk_mesh};
use crate::water::Water;
use crate::world::{CHUNK, Chunk, World, chunk_of};

/// View distance in chunks, adjusted automatically within these limits.
pub const MIN_VIEW: i32 = 3;
/// The most a player can choose by hand. Every chunk holds 64 KB of blocks, so 32 chunks is
/// about 280 MB: fine on a PC, a real choice on a phone.
pub const MAX_VIEW: i32 = 32;
/// The most Auto will ever pick.
pub const AUTO_MAX_VIEW: i32 = 8;
pub const START_VIEW: i32 = 5;

/// Where the distance haze starts and where it hides the end of the loaded world.
pub fn fog_range(view: i32) -> (f32, f32) {
    let end = (view * CHUNK - 8) as f32;
    (end * 0.55, end)
}
/// Half the cores build chunks (Bevy's default is a quarter). The game loads no files
/// through Bevy, so one IO thread is enough.
pub fn thread_pools() -> TaskPoolOptions {
    let mut options = TaskPoolOptions::default();
    options.io.max_threads = 1;
    options.async_compute.percent = 0.5;
    options
}

/// Chunk jobs in flight: enough that no thread runs dry between two frames.
fn max_tasks(threads: usize) -> usize {
    (threads * 3).max(6)
}
/// Water moves this often, works on this many cells each time, and its changes
/// are redrawn a few chunks per frame so a big flood never stalls a phone.
const WATER_TICK: f32 = 0.2;
const WATER_CELLS: usize = 48;
const FLOW_REMESH: usize = 3;

#[derive(Resource)]
pub struct Terrain {
    pub world: World,
    pub generator: Generator,
    materials: [Handle<BlockMaterial>; 3],
    pub view: i32,
    /// The Leaves setting, given to every chunk mesh.
    solid_leaves: bool,
    generating: HashMap<IVec2, Task<Chunk>>,
    meshing: HashMap<IVec2, Task<ChunkMeshes>>,
    /// Chunks on screen: one entity per mesh kind.
    shown: HashMap<IVec2, [Entity; 4]>,
    /// Edited chunks that must be redrawn this frame.
    dirty: Vec<IVec2>,
    /// Chunks changed by flowing water, redrawn a few at a time.
    dirty_flow: Vec<IVec2>,
    pub water: Water,
}

impl Terrain {
    pub fn new(generator: Generator, water: u8, materials: [Handle<BlockMaterial>; 3]) -> Self {
        Terrain {
            world: World::new(water),
            generator,
            materials,
            view: START_VIEW,
            solid_leaves: false,
            generating: HashMap::new(),
            meshing: HashMap::new(),
            shown: HashMap::new(),
            dirty: Vec::new(),
            dirty_flow: Vec::new(),
            water: Water::default(),
        }
    }

    /// Switches the Leaves setting and redraws what is on screen, a few chunks per frame.
    /// Chunks being made, chunks being drawn up, and chunks on screen.
    pub fn work(&self) -> (usize, usize, usize) {
        (self.generating.len(), self.meshing.len(), self.shown.len())
    }

    pub fn set_solid_leaves(&mut self, on: bool) {
        if self.solid_leaves != on {
            self.solid_leaves = on;
            self.dirty_flow = self.shown.keys().copied().collect();
        }
    }

    /// Whether every chunk around `center` within the view is loaded and drawn, with no work left.
    pub fn settled(&self, center: IVec2) -> bool {
        self.generating.is_empty()
            && self.meshing.is_empty()
            && (-self.view..=self.view).all(|z| (-self.view..=self.view).all(|x| self.shown.contains_key(&(center + IVec2::new(x, z)))))
    }

    /// How many rings of chunks around `center` are really drawn: 0 is the middle chunk alone,
    /// -1 not even that. The horizon is only hidden over these, so a chunk that is still loading
    /// shows the far land's solid shell instead of a hole you can see through.
    pub fn drawn_radius(&self, center: IVec2) -> i32 {
        let ring_drawn = |k: i32| (-k..=k).all(|z| (-k..=k).all(|x| (x.abs() != k && z.abs() != k) || self.shown.contains_key(&(center + IVec2::new(x, z)))));
        (0..=self.view).take_while(|&k| ring_drawn(k)).last().unwrap_or(-1)
    }

    /// Chunks whose faces or corner shadows a change at `cell` can reach.
    fn touched(cell: IVec3, list: &mut Vec<IVec2>) {
        for offset in [-1, 0, 1].into_iter().flat_map(|x| [-1, 0, 1].map(|z| IVec3::new(x, 0, z))) {
            let pos = chunk_of(cell + offset);
            if !list.contains(&pos) {
                list.push(pos);
            }
        }
    }

    pub fn edit(&mut self, cell: IVec3, id: u8) {
        self.world.set(cell, id);
        self.water.edited(cell);
        Self::touched(cell, &mut self.dirty);
    }

    /// Flowing water moves on. Returns how many cells changed.
    pub fn flow(&mut self) -> usize {
        let changed = self.water.step(&mut self.world, WATER_CELLS);
        for &cell in &changed {
            Self::touched(cell, &mut self.dirty_flow);
        }
        changed.len()
    }

    /// Removes everything this world put on screen, before another world replaces it.
    pub fn despawn_all(&mut self, commands: &mut Commands) {
        for entity in self.shown.drain().flat_map(|(_, entities)| entities) {
            commands.entity(entity).despawn();
        }
        self.generating.clear();
        self.meshing.clear();
        self.dirty.clear();
        self.dirty_flow.clear();
    }

    /// Redraws one chunk from its current blocks, if it is on screen.
    fn remesh(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, blocks: &[crate::mods::BlockType], pos: IVec2) {
        if (self.shown.contains_key(&pos) || self.meshing.contains_key(&pos))
            && let Some(area) = self.area(pos)
        {
            self.meshing.remove(&pos);
            let mut area = area;
            area.tint = self.generator.tint_nodes(pos);
            let mesh = chunk_mesh(&area, blocks);
            self.show(commands, meshes, pos, mesh);
        }
    }

    /// Builds a chunk's mesh on a background thread.
    fn start_mesh(&mut self, pos: IVec2, mut area: Area, blocks: &[crate::mods::BlockType]) {
        let blocks = blocks.to_vec();
        let generator = self.generator.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            area.tint = generator.tint_nodes(area.origin);
            chunk_mesh(&area, &blocks)
        });
        self.meshing.insert(pos, task);
    }

    /// The next water-changed chunks to redraw. One that is already being built waits,
    /// so its newer water is not lost; one that is not on screen needs no redraw.
    fn take_flow(&mut self) -> Vec<IVec2> {
        let mut now = Vec::new();
        let (shown, meshing) = (&self.shown, &self.meshing);
        self.dirty_flow.retain(|pos| {
            if meshing.contains_key(pos) {
                return true;
            }
            if !shown.contains_key(pos) {
                return false;
            }
            let wait = now.len() >= FLOW_REMESH;
            if !wait {
                now.push(*pos);
            }
            wait
        });
        now
    }

    fn area(&self, pos: IVec2) -> Option<Area> {
        let chunks: Vec<Arc<Chunk>> = (-1..=1)
            .flat_map(|z| (-1..=1).map(move |x| pos + IVec2::new(x, z)))
            .map_while(|p| self.world.chunk(p))
            .collect();
        Some(Area { chunks: chunks.try_into().ok()?, origin: pos, tint: NO_TINT, solid_leaves: self.solid_leaves })
    }

    fn show(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, pos: IVec2, built: ChunkMeshes) {
        let [opaque, cutout, water] = self.materials.clone();
        // Cave faces use the opaque material too.
        let materials = [opaque.clone(), cutout, water, opaque];
        let entities = *self.shown.entry(pos).or_insert_with(|| {
            let at = Transform::from_xyz((pos.x * CHUNK) as f32, 0.0, (pos.y * CHUNK) as f32);
            std::array::from_fn(|_| commands.spawn((at, Visibility::default())).id())
        });
        for ((entity, mesh), material) in entities.into_iter().zip(built).zip(materials) {
            let mut entity = commands.entity(entity);
            // The old bounding box would be stale, so let Bevy compute a new one.
            entity.remove::<(Mesh3d, Aabb)>();
            if let Some(mesh) = mesh {
                entity.insert((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material)));
            }
        }
    }
}

pub fn stream_chunks(
    mut commands: Commands,
    mut terrain: ResMut<Terrain>,
    mut meshes: ResMut<Assets<Mesh>>,
    blocks: Res<Blocks>,
    player: Single<&Player>,
) {
    let center = chunk_of(player.feet().floor().as_ivec3());
    let view = terrain.view;
    let within = |p: IVec2, radius: i32| (p - center).abs().max_element() <= radius;
    let pool = AsyncComputeTaskPool::get();

    // Forget what is far away. One extra ring avoids reloading at the border.
    let gone: Vec<IVec2> = terrain.shown.keys().copied().filter(|&p| !within(p, view + 1)).collect();
    for pos in gone {
        for entity in terrain.shown.remove(&pos).into_iter().flatten() {
            commands.entity(entity).despawn();
        }
    }
    terrain.generating.retain(|&p, _| within(p, view + 2));
    terrain.meshing.retain(|&p, _| within(p, view + 1));
    terrain.world.retain(|p| within(p, view + 2));
    terrain.water.retain(|p| within(p, view + 2));

    // Collect finished work.
    let mut ready = Vec::new();
    terrain.generating.retain(|&pos, task| match block_on(future::poll_once(task)) {
        Some(chunk) => {
            ready.push((pos, chunk));
            false
        }
        None => true,
    });
    for (pos, chunk) in ready {
        terrain.world.insert(pos, chunk);
        // Where the player dug out a dam or drained a lake, water may need to move.
        for cell in terrain.world.edit_cells(pos) {
            terrain.water.wake(cell);
        }
    }
    let mut built = Vec::new();
    terrain.meshing.retain(|&pos, task| match block_on(future::poll_once(task)) {
        Some(mesh) => {
            built.push((pos, mesh));
            false
        }
        None => true,
    });
    for (pos, mesh) in built {
        terrain.show(&mut commands, &mut meshes, pos, mesh);
    }

    // Edits are redrawn right away so tapping feels instant.
    for pos in std::mem::take(&mut terrain.dirty) {
        terrain.remesh(&mut commands, &mut meshes, &blocks.0, pos);
    }
    // Water changes can touch many chunks: a few per frame, off the main thread.
    for pos in terrain.take_flow() {
        if let Some(area) = terrain.area(pos) {
            terrain.start_mesh(pos, area, &blocks.0);
        }
    }

    // Start new work, nearest first.
    let mut wanted: Vec<IVec2> = (-view - 1..=view + 1)
        .flat_map(|z| (-view - 1..=view + 1).map(move |x| center + IVec2::new(x, z)))
        .collect();
    wanted.sort_by_key(|&p| (p - center).length_squared());
    for pos in wanted {
        if terrain.generating.len() + terrain.meshing.len() >= max_tasks(pool.thread_num()) {
            break;
        }
        if !terrain.world.loaded(pos) {
            if !terrain.generating.contains_key(&pos) {
                let generator = terrain.generator.clone();
                terrain.generating.insert(pos, pool.spawn(async move { generator.chunk(pos) }));
            }
        } else if within(pos, view)
            && !terrain.shown.contains_key(&pos)
            && !terrain.meshing.contains_key(&pos)
            && let Some(area) = terrain.area(pos)
        {
            terrain.start_mesh(pos, area, &blocks.0);
        }
    }
}

/// The square of chunks `radius` rings around `center`, as min x, min z, max x, max z in blocks.
/// A negative radius gives an empty square.
pub fn cover_rect(center: IVec2, radius: i32) -> Vec4 {
    Vec4::new(
        ((center.x - radius) * CHUNK) as f32,
        ((center.y - radius) * CHUNK) as f32,
        ((center.x + radius + 1) * CHUNK) as f32,
        ((center.y + radius + 1) * CHUNK) as f32,
    )
}

/// Lets flowing water move on a few times a second.
pub fn flow_water(time: Res<Time>, mut wait: Local<f32>, mut terrain: ResMut<Terrain>) {
    *wait += time.delta_secs();
    if *wait >= WATER_TICK {
        *wait = 0.0;
        terrain.flow();
    }
}

/// Cave faces are drawn only near the player or while underground.
pub fn hide_caves(
    terrain: Res<Terrain>,
    player: Single<&Player>,
    mut visible: Query<&mut Visibility>,
) {
    let feet = player.feet().floor().as_ivec3();
    let center = chunk_of(feet);
    let underground = feet.y + 4 < terrain.generator.column(feet.x, feet.z).height;
    for (&pos, entities) in &terrain.shown {
        let show = underground || (pos - center).abs().max_element() <= 1;
        let wanted = if show { Visibility::Inherited } else { Visibility::Hidden };
        if let Ok(mut visibility) = visible.get_mut(entities[DEEP]) {
            visibility.set_if_neq(wanted);
        }
    }
}

/// How long the frame rate has been too low or comfortably high.
#[derive(Default)]
pub struct Pace {
    slow: f32,
    fast: f32,
}

/// Returns the view distance change, if one is due.
fn judge(pace: &mut Pace, fps: f32, dt: f32) -> i32 {
    pace.slow = if fps < 30.0 { pace.slow + dt } else { 0.0 };
    pace.fast = if fps > 52.0 { pace.fast + dt } else { 0.0 };
    let change = if pace.slow > 4.0 { -1 } else if pace.fast > 12.0 { 1 } else { 0 };
    if change != 0 {
        *pace = Pace::default();
    }
    change
}

pub fn auto_quality(
    time: Res<Time>,
    diagnostics: Res<DiagnosticsStore>,
    mut pace: Local<Pace>,
    mut terrain: ResMut<Terrain>,
    mut quality: ResMut<Quality>,
    mut raised_again: Local<f32>,
    mut materials: ResMut<Assets<BlockMaterial>>,
    settings: Res<Settings>,
    player: Single<&Player>,
) {
    let dt = time.delta_secs().min(0.1);
    // What the player chose stays as chosen; only "Auto" follows the frame rate.
    let (auto_view, auto_shadows) = (settings.view.is_none(), settings.shadows.is_none());
    terrain.set_solid_leaves(settings.solid_leaves);
    if let Some(view) = settings.view
        && terrain.view != view
    {
        terrain.view = view;
    }
    if let Some(shadows) = settings.shadows.map(|s| s.min(MAX_SHADOWS))
        && quality.shadows != shadows
    {
        quality.shadows = shadows;
    }
    // Loading the first chunks is not a fair test.
    if (auto_view || auto_shadows)
        && time.elapsed_secs() > 15.0
        && let Some(fps) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed())
    {
        let now = time.elapsed_secs();
        // Shadows are the first thing given up and the last thing earned back.
        match judge(&mut pace, fps as f32, dt) {
            -1 if auto_shadows && quality.shadows > 0 => {
                quality.shadows -= 1;
                *raised_again = now + 90.0;
            }
            -1 if auto_view => terrain.view = (terrain.view - 1).clamp(MIN_VIEW, AUTO_MAX_VIEW),
            1 if auto_view && terrain.view < 6 => terrain.view += 1,
            1 if auto_shadows && quality.shadows < 1 && now > *raised_again => quality.shadows = 1,
            1 if auto_view && terrain.view < AUTO_MAX_VIEW => terrain.view += 1,
            1 if auto_shadows && quality.shadows < MAX_SHADOWS && now > *raised_again => quality.shadows = MAX_SHADOWS,
            _ => {}
        }
    }
    // Haze hides where the loaded world ends, or, with a horizon, where the horizon ends.
    let reach = HORIZON_REACH[settings.horizon.min(HORIZON_REACH.len() - 1)];
    let (start, end) = if reach > 0.0 { ((reach * 0.1).min(100.0), reach) } else { fog_range(terrain.view) };
    // The real chunks that are drawn: the player's chunk and as many rings around it as are
    // all on screen (at most `view`).
    let center = chunk_of(player.feet().floor().as_ivec3());
    let cover = cover_rect(center, terrain.drawn_radius(center));
    // Looking is free, but `iter_mut` marks every material as changed and makes Bevy check
    // every chunk again, so only ask for it when something really changed.
    if materials.iter().any(|(_, m)| m.range.y != end || m.cover != cover) {
        for (_, material) in materials.iter_mut() {
            material.range.x = start;
            material.range.y = end;
            material.cover = cover;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settled_when_every_chunk_in_view_is_drawn() {
        let mut terrain = Terrain::new(Generator::new(1, &crate::mods::base_mod().unwrap()), 0, Default::default());
        terrain.view = 1;
        let center = IVec2::new(5, -2);
        assert!(!terrain.settled(center));
        for z in -1..=1 {
            for x in -1..=1 {
                terrain.shown.insert(center + IVec2::new(x, z), [Entity::PLACEHOLDER; 4]);
            }
        }
        assert!(terrain.settled(center));
        terrain.shown.remove(&center);
        assert!(!terrain.settled(center));
    }

    #[test]
    fn the_horizon_is_only_hidden_over_chunks_that_are_drawn() {
        let mut terrain = Terrain::new(Generator::new(1, &crate::mods::base_mod().unwrap()), 0, Default::default());
        terrain.view = 2;
        let center = IVec2::new(-3, 4);
        assert_eq!(terrain.drawn_radius(center), -1);
        for z in -2..=2 {
            for x in -2..=2 {
                if (x, z) != (2, 2) {
                    terrain.shown.insert(center + IVec2::new(x, z), [Entity::PLACEHOLDER; 4]);
                }
            }
        }
        // One chunk in the outer ring is still loading: only the ring inside it counts.
        assert_eq!(terrain.drawn_radius(center), 1);
        let rect = cover_rect(center, 1);
        assert_eq!(rect, Vec4::new(-64.0, 48.0, -16.0, 96.0));
        terrain.shown.insert(center + IVec2::new(2, 2), [Entity::PLACEHOLDER; 4]);
        assert_eq!(terrain.drawn_radius(center), 2);
        // A hole in the middle leaves nothing covered, even with every outer chunk there.
        terrain.shown.remove(&center);
        assert_eq!(terrain.drawn_radius(center), -1);
        let empty = cover_rect(center, -1);
        assert!(empty.x > empty.z && empty.y > empty.w);
    }

    #[test]
    fn haze_ends_inside_the_loaded_world() {
        for view in MIN_VIEW..=MAX_VIEW {
            let (start, end) = fog_range(view);
            assert!(start < end && end < (view * CHUNK) as f32, "{view}: {start} {end}");
        }
        assert!(fog_range(8).1 > fog_range(3).1);
    }

    #[test]
    fn water_redraws_wait_for_a_running_build() {
        AsyncComputeTaskPool::get_or_init(Default::default);
        let mut terrain = Terrain::new(Generator::new(1, &crate::mods::base_mod().unwrap()), 0, Default::default());
        let at = |x| IVec2::new(x, 0);
        for x in 0..6 {
            terrain.shown.insert(at(x), [Entity::PLACEHOLDER; 4]);
        }
        let area = Area { chunks: std::array::from_fn(|_| Arc::new(Chunk::empty())), origin: IVec2::ZERO, tint: NO_TINT, solid_leaves: false };
        terrain.start_mesh(at(0), area, &[]);
        // 9 is not on screen.
        terrain.dirty_flow = [0, 9, 1, 2, 3, 4].map(at).to_vec();
        assert_eq!(terrain.take_flow(), [1, 2, 3].map(at));
        assert_eq!(terrain.dirty_flow, [0, 4].map(at));
    }

    #[test]
    fn more_threads_get_more_chunk_jobs() {
        assert_eq!(max_tasks(1), 6);
        assert_eq!(max_tasks(4), 12);
    }

    #[test]
    fn quality_reacts_only_to_lasting_changes() {
        let mut pace = Pace::default();
        let mut run = |fps: f32, seconds: i32| (0..seconds * 10).map(|_| judge(&mut pace, fps, 0.1)).sum::<i32>();
        assert_eq!(run(20.0, 2), 0);
        assert_eq!(run(45.0, 30), 0);
        assert_eq!(run(20.0, 5), -1);
        assert_eq!(run(60.0, 13), 1);
    }
}
