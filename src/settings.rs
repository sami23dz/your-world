//! Player settings: what they are, how they are listed on the settings screen,
//! how the touch controls are laid out, and how all of it is saved.
//! Settings are about the player's device and taste. They are not world rules.

use std::path::PathBuf;

use bevy::{app::AppExit, prelude::*, window::AppLifecycle};

pub use crate::stream::{MAX_VIEW, MIN_VIEW};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Video,
    Controls,
}

pub const TABS: [(Tab, &str); 2] = [(Tab::Video, "Video"), (Tab::Controls, "Controls")];

/// One setting, as a row on the settings screen. Every setting is a short list of
/// options, so the screen can draw any of them the same way.
pub struct Def {
    pub tab: Tab,
    pub label: &'static str,
    pub count: usize,
    pub get: fn(&Settings) -> usize,
    pub set: fn(&mut Settings, usize),
    pub text: fn(usize) -> String,
}

/// How far the horizon reaches for each option, in blocks. Option 0 is off.
pub const HORIZON_REACH: [f32; 6] = [0.0, 288.0, 576.0, 1152.0, 2304.0, 4608.0];

/// The view distances (chunks) a player can pick; option 0 is Auto.
pub const VIEW_STEPS: [i32; 13] = [3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 32];

/// Fractions of the screen resolution the 3D world is drawn at. Option 0 is full.
pub const RENDER_SCALES: [f32; 5] = [1.0, 0.85, 0.75, 0.6, 0.5];

pub const DEFS: [Def; 9] = [
    Def {
        tab: Tab::Video,
        label: "View distance",
        count: VIEW_STEPS.len() + 1,
        // A file edited by hand may hold a value between two steps: show the nearest one.
        get: |s| s.view.map_or(0, |v| 1 + (0..VIEW_STEPS.len()).min_by_key(|&i| (VIEW_STEPS[i] - v).abs()).unwrap_or(0)),
        set: |s, i| s.view = i.checked_sub(1).map(|i| VIEW_STEPS[i.min(VIEW_STEPS.len() - 1)]),
        text: |i| if i == 0 { "Auto".into() } else { format!("{} chunks", VIEW_STEPS[i - 1]) },
    },
    Def {
        tab: Tab::Video,
        label: "Horizon",
        count: HORIZON_REACH.len(),
        get: |s| s.horizon,
        set: |s, i| s.horizon = i.min(HORIZON_REACH.len() - 1),
        text: |i| if i == 0 { "Off".into() } else { format!("{} chunks", HORIZON_REACH[i] as i32 / 16) },
    },
    Def {
        tab: Tab::Video,
        label: "Resolution",
        count: RENDER_SCALES.len(),
        get: |s| s.scale,
        set: |s, i| s.scale = i.min(RENDER_SCALES.len() - 1),
        text: |i| format!("{}%", (RENDER_SCALES[i] * 100.0).round() as i32),
    },
    Def {
        tab: Tab::Video,
        label: "Shadows",
        count: 4,
        get: |s| s.shadows.map_or(0, |v| v as usize + 1),
        set: |s, i| s.shadows = (i > 0).then(|| i as u8 - 1),
        text: |i| ["Auto", "Off", "Medium", "High"][i].into(),
    },
    Def {
        tab: Tab::Video,
        label: "Field of view",
        count: 13,
        get: |s| ((s.fov - 50.0) / 5.0).round().clamp(0.0, 12.0) as usize,
        set: |s, i| s.fov = 50.0 + 5.0 * i as f32,
        text: |i| format!("{} deg", 50 + 5 * i),
    },
    Def {
        tab: Tab::Video,
        label: "Leaves",
        count: 2,
        get: |s| s.solid_leaves as usize,
        set: |s, i| s.solid_leaves = i == 1,
        text: |i| ["See-through", "Solid"][i].into(),
    },
    Def {
        tab: Tab::Video,
        label: "Info screen",
        count: crate::info::LEVELS,
        get: |s| s.info.min(crate::info::LEVELS - 1),
        set: |s, i| s.info = i.min(crate::info::LEVELS - 1),
        text: |i| ["Basic", "Full", "Off"][i].into(),
    },
    Def {
        tab: Tab::Controls,
        label: "Look sensitivity",
        count: 10,
        get: |s| (s.sensitivity * 4.0).round().clamp(1.0, 10.0) as usize - 1,
        set: |s, i| s.sensitivity = (i + 1) as f32 / 4.0,
        text: |i| format!("{}%", 25 * (i + 1)),
    },
    Def {
        tab: Tab::Controls,
        label: "Invert vertical",
        count: 2,
        get: |s| s.invert_y as usize,
        set: |s, i| s.invert_y = i == 1,
        text: |i| ["Off", "On"][i].into(),
    },
];

/// The movable touch controls: the stick and the five buttons.
pub const PIECES: usize = 6;
pub const PIECE_NAMES: [&str; PIECES] = ["Stick", "Break", "Place", "Jump", "Crouch", "View"];
/// Radius of each piece at normal size.
const BASE_RADIUS: [f32; PIECES] = [62.0, 34.0, 34.0, 36.0, 30.0, 26.0];
pub const MIN_SCALE: f32 = 0.6;
pub const MAX_SCALE: f32 = 1.8;
/// Controls stay below this line while being moved, which keeps the editor's own panel clear.
pub const TOP_MARGIN: f32 = 96.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Item {
    /// Distance of the piece's center from its corner: bottom left for the stick,
    /// bottom right for the buttons. Offsets keep their meaning when the window changes size.
    pub offset: Vec2,
    pub scale: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct HudLayout {
    pub items: [Item; PIECES],
}

impl Default for HudLayout {
    fn default() -> Self {
        let item = |x: f32, y: f32| Item { offset: Vec2::new(x, y), scale: 1.0 };
        HudLayout { items: [item(125.0, 112.0), item(166.0, 146.0), item(80.0, 184.0), item(78.0, 92.0), item(164.0, 56.0), item(60.0, 268.0)] }
    }
}

impl HudLayout {
    pub fn radius(&self, piece: usize) -> f32 {
        BASE_RADIUS[piece] * self.items[piece].scale
    }

    /// Where the piece is on this screen. A layout made on a bigger screen (or before turning
    /// the phone) is pulled back inside the window here, without changing what is saved.
    pub fn center(&self, piece: usize, screen: Vec2) -> Vec2 {
        let o = self.items[piece].offset;
        self.on_screen(piece, if piece == 0 { Vec2::new(o.x, screen.y - o.y) } else { screen - o }, screen)
    }

    /// The point closest to `center` where the whole piece is still on screen.
    fn on_screen(&self, piece: usize, center: Vec2, screen: Vec2) -> Vec2 {
        let r = self.radius(piece);
        let low = TOP_MARGIN + r;
        let high = (screen.y - r).max(low);
        Vec2::new(center.x.clamp(r, (screen.x - r).max(r)), center.y.clamp(low, high))
    }

    /// Moves a piece so its center is as close to `center` as the screen allows.
    pub fn move_to(&mut self, piece: usize, center: Vec2, screen: Vec2) {
        let center = self.on_screen(piece, center, screen);
        self.items[piece].offset = if piece == 0 { Vec2::new(center.x, screen.y - center.y) } else { screen - center };
    }

    /// Resizes a piece around its center and keeps it on screen.
    pub fn resize(&mut self, piece: usize, factor: f32, screen: Vec2) {
        let center = self.center(piece, screen);
        let item = &mut self.items[piece];
        item.scale = (item.scale * factor).clamp(MIN_SCALE, MAX_SCALE);
        self.move_to(piece, center, screen);
    }

    /// The piece whose circle (a little larger, for fingers) holds the point.
    pub fn hit(&self, point: Vec2, screen: Vec2) -> Option<usize> {
        (0..PIECES)
            .map(|i| (i, point.distance(self.center(i, screen)) - self.radius(i)))
            .filter(|&(_, gap)| gap <= 8.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    /// None lets the game adjust to the device.
    pub view: Option<i32>,
    pub shadows: Option<u8>,
    /// Index into `HORIZON_REACH`.
    pub horizon: usize,
    /// Index into `RENDER_SCALES`.
    pub scale: usize,
    pub fov: f32,
    pub sensitivity: f32,
    pub invert_y: bool,
    /// Leaves are solid blocks without holes: less to draw.
    pub solid_leaves: bool,
    /// 0 Basic, 1 Full, 2 Off: how much the info screen shows.
    pub info: usize,
    pub layout: HudLayout,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { view: None, shadows: None, horizon: 2, scale: DEFAULT_SCALE, fov: 70.0, sensitivity: 1.0, invert_y: false, solid_leaves: false, info: 0, layout: HudLayout::default() }
    }
}

/// Phones start at 75%: the picture is a little softer and the game runs a lot lighter.
const DEFAULT_SCALE: usize = if cfg!(target_os = "android") { 2 } else { 0 };

const FILE: &str = "settings.txt";

pub fn path() -> PathBuf {
    crate::save::folder().join(FILE)
}

impl Settings {
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("view={}\n", self.view.map_or("auto".to_string(), |v| v.to_string())));
        out.push_str(&format!("shadows={}\n", self.shadows.map_or("auto", |v| ["off", "medium", "high"][v as usize])));
        out.push_str(&format!("horizon={}\nscale={}\n", self.horizon, self.scale));
        out.push_str(&format!("fov={}\nsensitivity={}\ninvert_y={}\nsolid_leaves={}\ninfo={}\n", self.fov, self.sensitivity, self.invert_y, self.solid_leaves, self.info));
        for (i, item) in self.layout.items.iter().enumerate() {
            out.push_str(&format!("piece{i}={},{},{}\n", item.offset.x, item.offset.y, item.scale));
        }
        out
    }

    /// Reads settings. Anything missing or invalid keeps its default, so an old or
    /// hand-edited file can never break the game.
    pub fn from_text(text: &str) -> Settings {
        let mut s = Settings::default();
        let number = |v: &str| v.trim().parse::<f32>().ok().filter(|n| n.is_finite());
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "view" => {
                    s.view = match value {
                        "auto" => None,
                        v => v.parse::<i32>().ok().filter(|v| (MIN_VIEW..=MAX_VIEW).contains(v)).or(s.view),
                    }
                }
                "shadows" => {
                    s.shadows = match value {
                        "auto" => None,
                        "off" => Some(0),
                        "medium" => Some(1),
                        "high" => Some(2),
                        _ => s.shadows,
                    }
                }
                "horizon" => s.horizon = value.parse::<usize>().ok().filter(|&v| v < HORIZON_REACH.len()).unwrap_or(s.horizon),
                "scale" => s.scale = value.parse::<usize>().ok().filter(|&v| v < RENDER_SCALES.len()).unwrap_or(s.scale),
                "fov" => s.fov = number(value).map_or(s.fov, |v| v.clamp(50.0, 110.0)),
                "sensitivity" => s.sensitivity = number(value).map_or(s.sensitivity, |v| v.clamp(0.25, 2.5)),
                "invert_y" => s.invert_y = value == "true",
                "solid_leaves" => s.solid_leaves = value == "true",
                "info" => s.info = value.parse::<usize>().ok().filter(|&v| v < crate::info::LEVELS).unwrap_or(s.info),
                key => {
                    let Some(i) = key.strip_prefix("piece").and_then(|n| n.parse::<usize>().ok()).filter(|&i| i < PIECES) else {
                        continue;
                    };
                    let parts: Vec<_> = value.split(',').map(number).collect();
                    if let [Some(x), Some(y), Some(scale)] = parts[..] {
                        s.layout.items[i] = Item {
                            offset: Vec2::new(x.clamp(0.0, 4000.0), y.clamp(0.0, 4000.0)),
                            scale: scale.clamp(MIN_SCALE, MAX_SCALE),
                        };
                    }
                }
            }
        }
        s
    }

    pub fn load() -> Settings {
        std::fs::read_to_string(path()).map_or_else(|_| Settings::default(), |text| Settings::from_text(&text))
    }
}

/// Saves settings a moment after they stop changing, so dragging a control
/// or tapping an arrow several times writes the file once.
pub fn save_settings(
    time: Res<Time>,
    settings: Res<Settings>,
    mut waiting: Local<Option<f32>>,
    mut first: Local<bool>,
    mut exits: MessageReader<AppExit>,
    mut lifecycle: MessageReader<AppLifecycle>,
) {
    // Leaving or pausing the app must not lose a change made a moment ago.
    let leaving = exits.read().count() > 0 || lifecycle.read().any(|e| matches!(e, AppLifecycle::WillSuspend | AppLifecycle::Suspended));
    if leaving && waiting.take().is_some() {
        if let Err(error) = crate::save::write(&path(), settings.to_text().as_bytes()) {
            error!("Could not save settings: {error}");
        }
        return;
    }
    if settings.is_changed() {
        // The first frame only reports the settings that were just loaded.
        if std::mem::replace(&mut *first, true) {
            *waiting = Some(0.6);
        }
        return;
    }
    if let Some(left) = waiting.as_mut() {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            *waiting = None;
            if let Err(error) = crate::save::write(&path(), settings.to_text().as_bytes()) {
                error!("Could not save settings: {error}");
            }
        }
    }
}

/// Keeps the camera's field of view at what the player chose.
pub fn apply_fov(settings: Res<Settings>, mut camera: Single<&mut Projection, With<Camera3d>>) {
    if !settings.is_changed() {
        return;
    }
    if let Projection::Perspective(p) = &mut **camera {
        p.fov = settings.fov.to_radians();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(873.0, 393.0);

    #[test]
    fn every_option_reads_back_what_it_wrote() {
        for def in &DEFS {
            for i in 0..def.count {
                let mut s = Settings::default();
                (def.set)(&mut s, i);
                assert_eq!((def.get)(&s), i, "{} option {i}", def.label);
                assert!(!(def.text)(i).is_empty());
            }
        }
        let mut s = Settings::default();
        (DEFS[0].set)(&mut s, DEFS[0].count - 1);
        assert_eq!(s.view, Some(MAX_VIEW));
        (DEFS[0].set)(&mut s, 0);
        assert_eq!(s.view, None);
    }

    #[test]
    fn settings_survive_saving() {
        let mut s = Settings { view: Some(5), shadows: Some(2), horizon: 5, scale: 3, fov: 95.0, sensitivity: 1.75, invert_y: true, solid_leaves: true, info: 1, ..default() };
        s.layout.move_to(2, Vec2::new(400.0, 250.0), SCREEN);
        s.layout.resize(3, 1.3, SCREEN);
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Settings::from_text(&Settings::default().to_text()), Settings::default());
    }

    #[test]
    fn bad_files_never_break_the_game() {
        let s = Settings::from_text("view=99\nfov=NaN\nsensitivity=-4\nshadows=ultra\npiece1=1,2\npiece9=1,1,1\nnonsense\n=\ninvert_y=maybe\ninfo=7\n");
        assert_eq!(s, Settings { sensitivity: 0.25, ..Settings::default() });
        let s = Settings::from_text("fov=500\nsensitivity=90\npiece0=-5,10,99\n");
        assert_eq!((s.fov, s.sensitivity), (110.0, 2.5));
        assert_eq!(s.layout.items[0], Item { offset: Vec2::new(0.0, 10.0), scale: MAX_SCALE });
        assert_eq!(Settings::from_text(""), Settings::default());
    }

    #[test]
    fn the_default_layout_matches_the_original_controls() {
        let l = HudLayout::default();
        assert_eq!(l.center(0, SCREEN), Vec2::new(125.0, 393.0 - 112.0));
        assert_eq!(l.center(3, SCREEN), SCREEN - Vec2::new(78.0, 92.0));
        assert_eq!(l.radius(3), 36.0);
        assert_eq!(l.hit(l.center(1, SCREEN), SCREEN), Some(1));
        assert_eq!(l.hit(Vec2::new(500.0, 150.0), SCREEN), None);
    }

    #[test]
    fn controls_stay_on_screen_and_below_the_panel() {
        let mut l = HudLayout::default();
        for target in [Vec2::new(-100.0, -100.0), Vec2::new(5000.0, 5000.0), Vec2::new(0.0, 5000.0)] {
            for piece in 0..PIECES {
                l.move_to(piece, target, SCREEN);
                let (c, r) = (l.center(piece, SCREEN), l.radius(piece));
                assert!(c.x >= r - 0.01 && c.x <= SCREEN.x - r + 0.01, "{piece} x {c}");
                assert!(c.y >= TOP_MARGIN + r - 0.01 && c.y <= SCREEN.y - r + 0.01, "{piece} y {c}");
            }
        }
        // Resizing is limited, and a piece that grows is pushed back on screen.
        for _ in 0..30 {
            l.resize(1, 1.2, SCREEN);
        }
        assert_eq!(l.items[1].scale, MAX_SCALE);
        let (c, r) = (l.center(1, SCREEN), l.radius(1));
        assert!(c.x + r <= SCREEN.x + 0.01 && c.y + r <= SCREEN.y + 0.01);
        for _ in 0..60 {
            l.resize(1, 0.8, SCREEN);
        }
        assert_eq!(l.items[1].scale, MIN_SCALE);
    }

    #[test]
    fn nearest_piece_wins_when_circles_overlap() {
        let mut l = HudLayout::default();
        l.move_to(2, l.center(1, SCREEN) + Vec2::new(30.0, 0.0), SCREEN);
        let at = l.center(2, SCREEN);
        assert_eq!(l.hit(at, SCREEN), Some(2));
    }

    #[test]
    fn a_layout_from_a_bigger_screen_is_pulled_back_on_screen() {
        let mut layout = HudLayout::default();
        layout.items[3].offset = Vec2::new(3000.0, 3000.0);
        layout.items[0].offset = Vec2::new(3000.0, 3000.0);
        let screen = Vec2::new(873.0, 393.0);
        for piece in 0..PIECES {
            let (c, r) = (layout.center(piece, screen), layout.radius(piece));
            assert!(c.x >= r && c.x <= screen.x - r && c.y >= r && c.y <= screen.y - r, "piece {piece} at {c}");
            assert_eq!(layout.hit(c, screen).is_some(), true);
        }
        assert_eq!(layout.items[3].offset, Vec2::new(3000.0, 3000.0), "the saved layout is left alone");
    }
}
