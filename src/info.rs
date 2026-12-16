//! The info screen: small text at the top left (Basic), a Minecraft-style panel with two
//! columns (Full), or nothing (Off). The "i" button, the F3 key and the Video setting
//! "Info screen" all change the same setting.

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    render::renderer::RenderAdapterInfo,
    ui_widgets::Activate,
};

use crate::clock::Clock;
use crate::menu::{Screen, Theme, button, label};
use crate::objects::Objects;
use crate::player::{Player, Status};
use crate::settings::Settings;
use crate::stream::Terrain;
use crate::world::{CHUNK, chunk_of};
use crate::{Blocks, Rules};

const REACH: f32 = 6.0;
/// Basic, Full, Off.
pub const LEVELS: usize = 3;

#[derive(Component)]
struct Right;
#[derive(Component)]
struct InfoButton;

pub struct InfoPlugin;

impl Plugin for InfoPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_observer(pressed)
            .add_systems(Update, (keys, show_button, show.run_if(crate::menu::playing)).chain());
    }
}

fn spawn(mut commands: Commands, theme: Res<Theme>) {
    commands.spawn((
        Right,
        Visibility::Hidden,
        Text::default(),
        TextFont { font_size: FontSize::Px(12.0), ..default() },
        TextShadow { offset: Vec2::splat(1.0), ..default() },
        TextLayout::justify(Justify::Right),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4)),
        Node { position_type: PositionType::Absolute, top: px(66), right: px(12), padding: UiRect::all(px(4)), ..default() },
    ));
    commands.spawn((
        Visibility::Hidden,
        Node { position_type: PositionType::Absolute, right: px(64), top: px(12), ..default() },
        InfoButton,
        children![(button(&theme, 44.0, 44.0), InfoTag, children![label(&theme, "i", 22.0)])],
    ));
}

#[derive(Component)]
struct InfoTag;

fn pressed(event: On<Activate>, tags: Query<(), With<InfoTag>>, screen: Res<Screen>, mut settings: ResMut<Settings>) {
    if tags.contains(event.entity) && *screen == Screen::Playing {
        settings.info = (settings.info + 1) % LEVELS;
    }
}

fn keys(keys: Res<ButtonInput<KeyCode>>, screen: Res<Screen>, mut settings: ResMut<Settings>) {
    if *screen == Screen::Playing && keys.just_pressed(KeyCode::F3) {
        settings.info = (settings.info + 1) % LEVELS;
    }
}

fn show_button(screen: Res<Screen>, mut button: Query<&mut Visibility, With<InfoButton>>) {
    for mut v in &mut button {
        v.set_if_neq(if *screen == Screen::Playing { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Everything the Full panel says, gathered in one place so the wording can be tested.
pub struct Facts {
    pub fps: f32,
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub biome: String,
    /// 0 is midnight, 0.5 noon.
    pub time: f32,
    pub day_length: f32,
    pub target: Option<(IVec3, String)>,
    pub state: &'static str,
    pub seed: u64,
    pub view: i32,
    pub shadows: &'static str,
    pub leaves: &'static str,
    pub loaded: usize,
    pub drawn: usize,
    pub generating: usize,
    pub meshing: usize,
    pub objects: usize,
    pub gpu: String,
}

/// The way a look direction points. North is toward -Z, east toward +X.
pub fn compass(yaw: f32) -> &'static str {
    // Yaw 0 looks at -Z and turning left (positive) goes toward -X.
    let degrees = (-yaw.to_degrees()).rem_euclid(360.0);
    ["North", "North-east", "East", "South-east", "South", "South-west", "West", "North-west"][((degrees + 22.5) / 45.0) as usize % 8]
}

/// 24-hour clock time for a time of day where 0 is midnight.
pub fn clock_text(time: f32) -> String {
    let minutes = ((time.rem_euclid(1.0)) * 1440.0) as i32;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

impl Facts {
    pub fn left(&self) -> String {
        let p = self.pos;
        let cell = p.floor().as_ivec3();
        let chunk = chunk_of(cell);
        let inside = IVec3::new(cell.x.rem_euclid(CHUNK), cell.y, cell.z.rem_euclid(CHUNK));
        let mut out = format!(
            "Your World v{}\n{:.0} FPS ({:.1} ms)\nXYZ {:.2} / {:.2} / {:.2}\nBlock {} {} {}\nChunk {} {}   in chunk {} {} {}\nFacing {} ({:.0} deg, looking {:.0})\nBiome {}\nTime {} (day {:.0} min)\nYou are {}",
            env!("CARGO_PKG_VERSION"),
            self.fps,
            if self.fps > 0.0 { 1000.0 / self.fps } else { 0.0 },
            p.x,
            p.y,
            p.z,
            cell.x,
            cell.y,
            cell.z,
            chunk.x,
            chunk.y,
            inside.x,
            inside.y,
            inside.z,
            compass(self.yaw),
            (-self.yaw.to_degrees()).rem_euclid(360.0) + 0.0,
            self.pitch.to_degrees(),
            self.biome,
            clock_text(self.time),
            self.day_length / 60.0,
            self.state,
        );
        match &self.target {
            Some((at, name)) => out.push_str(&format!("\nLooking at {name} {} {} {}", at.x, at.y, at.z)),
            None => out.push_str("\nLooking at nothing"),
        }
        out
    }

    pub fn right(&self) -> String {
        format!(
            "Seed {}\nView {} chunks   Shadows {}\nLeaves {}\nChunks loaded {}   drawn {}\nWorking: {} making, {} drawing\nObjects {}\n{}",
            self.seed, self.view, self.shadows, self.leaves, self.loaded, self.drawn, self.generating, self.meshing, self.objects, self.gpu
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn show(
    time: Res<Time>,
    mut wait: Local<f32>,
    mut last: Local<Option<usize>>,
    settings: Res<Settings>,
    diagnostics: Res<DiagnosticsStore>,
    terrain: Res<Terrain>,
    quality: Res<crate::lighting::Quality>,
    rules: Res<Rules>,
    blocks: Res<Blocks>,
    clock: Res<Clock>,
    objects: Res<Objects>,
    adapter: Option<Res<RenderAdapterInfo>>,
    player: Single<&Player>,
    mut left: Single<(&mut Text, &mut Node, &mut BackgroundColor, &Visibility), (With<Status>, Without<Right>)>,
    mut right: Single<(&mut Text, &mut Node, &mut Visibility), (With<Right>, Without<Status>)>,
) {
    let level = settings.info.min(LEVELS - 1);
    // Off hides at once; the text is rebuilt twice a second, or at once when the level changes.
    let changed = *last != Some(level);
    *last = Some(level);
    let (shown, shown_right) = match level {
        2 => (Display::None, Display::None),
        1 => (Display::Flex, Display::Flex),
        _ => (Display::Flex, Display::None),
    };
    left.1.display = shown;
    right.1.display = shown_right;
    right.2.set_if_neq(*left.3);
    left.2.0 = if level == 1 { Color::srgba(0.0, 0.0, 0.0, 0.4) } else { Color::NONE };
    left.1.padding = if level == 1 { UiRect::all(px(4)) } else { UiRect::ZERO };

    *wait -= time.delta_secs();
    if *wait > 0.0 && !changed {
        return;
    }
    *wait = 0.5;
    if level == 2 {
        return;
    }
    let fps = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|d| d.smoothed()).unwrap_or(0.0) as f32;
    let p = player.feet().floor().as_ivec3();
    let biome = format!("{:?}", terrain.generator.column(p.x, p.z).biome);
    let skipped: Vec<_> = rules.0.report.iter().filter(|r| r.skipped.is_some()).map(|r| r.id.as_str()).collect();
    let mods = if skipped.is_empty() { String::new() } else { format!("\nMods skipped: {} (see mods-report.txt)", skipped.join(", ")) };
    if level == 0 {
        left.0.0 = format!(
            "Seed {}   FPS {fps:.0}   View {}   Shadows {}\n{} {} {}   {biome}{mods}",
            terrain.generator.seed,
            terrain.view,
            quality.name(),
            p.x,
            p.y,
            p.z
        );
        return;
    }
    let target = terrain.world.raycast(player.eye(), player.look(), REACH).map(|(cell, _)| {
        let id = terrain.world.get(cell) as usize;
        (cell, id.checked_sub(1).and_then(|i| blocks.0.get(i)).map_or("?".to_string(), |b| b.name.clone()))
    });
    let (generating, meshing, drawn) = terrain.work();
    let facts = Facts {
        fps,
        pos: player.feet(),
        yaw: player.yaw(),
        pitch: player.pitch(),
        biome,
        time: clock.time,
        day_length: clock.day_length,
        target,
        state: player.state_name(),
        seed: terrain.generator.seed,
        view: terrain.view,
        shadows: quality.name(),
        leaves: if settings.solid_leaves { "solid" } else { "see-through" },
        loaded: terrain.world.chunk_count(),
        drawn,
        generating,
        meshing,
        objects: objects.len(),
        gpu: adapter.map_or("GPU unknown".to_string(), |a| format!("{} ({:?})", a.name.split(" (").next().unwrap_or(""), a.backend)),
    };
    left.0.0 = format!("{}{mods}", facts.left());
    right.0.0 = facts.right();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            fps: 60.0,
            pos: Vec3::new(-649.5, 70.0, 875.25),
            yaw: 0.0,
            pitch: -0.1,
            biome: "Forest".into(),
            time: 0.5,
            day_length: 600.0,
            target: Some((IVec3::new(-650, 69, 874), "grass".into())),
            state: "walking",
            seed: 42,
            view: 8,
            shadows: "medium",
            leaves: "solid",
            loaded: 100,
            drawn: 90,
            generating: 2,
            meshing: 3,
            objects: 0,
            gpu: "Test GPU (Vulkan)".into(),
        }
    }

    #[test]
    fn compass_points_the_right_way() {
        assert_eq!(compass(0.0), "North");
        // Turning left (positive yaw) from north faces west.
        assert_eq!(compass(std::f32::consts::FRAC_PI_2), "West");
        assert_eq!(compass(-std::f32::consts::FRAC_PI_2), "East");
        assert_eq!(compass(std::f32::consts::PI), "South");
    }

    #[test]
    fn clock_reads_as_a_24_hour_clock() {
        assert_eq!(clock_text(0.0), "00:00");
        assert_eq!(clock_text(0.5), "12:00");
        assert_eq!(clock_text(0.75), "18:00");
        assert_eq!(clock_text(1.0), "00:00");
    }

    #[test]
    fn full_panel_names_position_chunk_and_target() {
        let f = facts();
        let left = f.left();
        // Negative coordinates: block -650, chunk -41, 6 blocks into it (x).
        assert!(left.contains("Block -650 70 875"), "{left}");
        assert!(left.contains("Chunk -41 54   in chunk 6 70 11"), "{left}");
        assert!(left.contains("Facing North"), "{left}");
        assert!(left.contains("Time 12:00"), "{left}");
        assert!(left.contains("Looking at grass -650 69 874"), "{left}");
        assert!(left.contains("Biome Forest"), "{left}");
        let right = f.right();
        assert!(right.contains("Seed 42") && right.contains("Chunks loaded 100   drawn 90"), "{right}");
        assert!(right.contains("Test GPU"), "{right}");
    }

    #[test]
    fn nothing_in_reach_says_so() {
        let mut f = facts();
        f.target = None;
        assert!(f.left().ends_with("Looking at nothing"));
    }
}
