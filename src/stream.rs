//! Generates and meshes chunks around the player on background threads.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::{
    camera::primitives::Aabb,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};

use crate::Blocks;
use crate::generate::Generator;
use crate::player::Player;
use crate::render::{Area, chunk_mesh};
use crate::world::{CHUNK, Chunk, World, chunk_of};

/// View distance in chunks. Lower it if a phone struggles.
pub const VIEW: i32 = 6;
const MAX_TASKS: usize = 6;

type Meshes2 = [Option<Mesh>; 2];

#[derive(Resource)]
pub struct Terrain {
    pub world: World,
    pub generator: Generator,
    materials: [Handle<StandardMaterial>; 2],
    generating: HashMap<IVec2, Task<Chunk>>,
    meshing: HashMap<IVec2, Task<Meshes2>>,
    /// Chunks on screen: their solid and water entities.
    shown: HashMap<IVec2, [Entity; 2]>,
    /// Edited chunks that must be redrawn this frame.
    dirty: Vec<IVec2>,
}

impl Terrain {
    pub fn new(generator: Generator, water: u8, materials: [Handle<StandardMaterial>; 2]) -> Self {
        Terrain {
            world: World::new(water),
            generator,
            materials,
            generating: HashMap::new(),
            meshing: HashMap::new(),
            shown: HashMap::new(),
            dirty: Vec::new(),
        }
    }

    pub fn edit(&mut self, cell: IVec3, id: u8) {
        self.world.set(cell, id);
        // Faces and corner shadows can reach into the neighbouring chunks.
        for offset in [-1, 0, 1].into_iter().flat_map(|x| [-1, 0, 1].map(|z| IVec3::new(x, 0, z))) {
            let pos = chunk_of(cell + offset);
            if !self.dirty.contains(&pos) {
                self.dirty.push(pos);
            }
        }
    }

    fn area(&self, pos: IVec2) -> Option<Area> {
        let chunks: Vec<Arc<Chunk>> = (-1..=1)
            .flat_map(|z| (-1..=1).map(move |x| pos + IVec2::new(x, z)))
            .map_while(|p| self.world.chunk(p))
            .collect();
        Some(Area { chunks: chunks.try_into().ok()? })
    }

    fn show(&mut self, commands: &mut Commands, meshes: &mut Assets<Mesh>, pos: IVec2, built: Meshes2) {
        let materials = self.materials.clone();
        let entities = *self.shown.entry(pos).or_insert_with(|| {
            let at = Transform::from_xyz((pos.x * CHUNK) as f32, 0.0, (pos.y * CHUNK) as f32);
            [commands.spawn((at, Visibility::default())).id(), commands.spawn((at, Visibility::default())).id()]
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
    let within = |p: IVec2, radius: i32| (p - center).abs().max_element() <= radius;
    let pool = AsyncComputeTaskPool::get();

    // Forget what is far away. One extra ring avoids reloading at the border.
    let gone: Vec<IVec2> = terrain.shown.keys().copied().filter(|&p| !within(p, VIEW + 1)).collect();
    for pos in gone {
        for entity in terrain.shown.remove(&pos).into_iter().flatten() {
            commands.entity(entity).despawn();
        }
    }
    terrain.generating.retain(|&p, _| within(p, VIEW + 2));
    terrain.meshing.retain(|&p, _| within(p, VIEW));
    for z in -VIEW - 4..=VIEW + 4 {
        for x in -VIEW - 4..=VIEW + 4 {
            let pos = center + IVec2::new(x, z);
            if !within(pos, VIEW + 2) {
                terrain.world.unload(pos);
            }
        }
    }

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
        if (terrain.shown.contains_key(&pos) || terrain.meshing.contains_key(&pos))
            && let Some(area) = terrain.area(pos)
        {
            terrain.meshing.remove(&pos);
            let mesh = chunk_mesh(&area, &blocks.0);
            terrain.show(&mut commands, &mut meshes, pos, mesh);
        }
    }

    // Start new work, nearest first.
    let mut wanted: Vec<IVec2> = (-VIEW - 1..=VIEW + 1)
        .flat_map(|z| (-VIEW - 1..=VIEW + 1).map(move |x| center + IVec2::new(x, z)))
        .collect();
    wanted.sort_by_key(|&p| (p - center).length_squared());
    for pos in wanted {
        if terrain.generating.len() + terrain.meshing.len() >= MAX_TASKS {
            break;
        }
        if !terrain.world.loaded(pos) {
            if !terrain.generating.contains_key(&pos) {
                let generator = terrain.generator.clone();
                terrain.generating.insert(pos, pool.spawn(async move { generator.chunk(pos) }));
            }
        } else if within(pos, VIEW)
            && !terrain.shown.contains_key(&pos)
            && !terrain.meshing.contains_key(&pos)
            && let Some(area) = terrain.area(pos)
        {
            let blocks = blocks.0.clone();
            terrain.meshing.insert(pos, pool.spawn(async move { chunk_mesh(&area, &blocks) }));
        }
    }
}
