use std::collections::HashMap;

use eframe::egui;

/// Whether a key belongs to the main finger cluster or the thumb cluster.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Main,
    Thumb,
}

/// Actions that can be assigned to thumb keys.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ThumbAction {
    MelodicModeToggle,
    /// Hold to invert the current mode: in melodic mode the fundamental is frozen;
    /// in harmonic mode the fundamental tracks played notes. Releases on key-up.
    FundamentalLock,
}

impl ThumbAction {
    pub fn label(self) -> &'static str {
        match self {
            ThumbAction::MelodicModeToggle => "Melodic mode toggle",
            ThumbAction::FundamentalLock => "Fundamental lock (hold)",
        }
    }

    /// Round-trip to/from a stable string for JSON persistence.
    pub fn to_str(self) -> &'static str {
        match self {
            ThumbAction::MelodicModeToggle => "MelodicModeToggle",
            ThumbAction::FundamentalLock => "FundamentalLock",
        }
    }

    pub fn from_str(s: &str) -> Option<ThumbAction> {
        match s {
            "MelodicModeToggle" => Some(ThumbAction::MelodicModeToggle),
            "FundamentalLock" => Some(ThumbAction::FundamentalLock),
            _ => None,
        }
    }
}

pub const ALL_THUMB_ACTIONS: &[ThumbAction] =
    &[ThumbAction::MelodicModeToggle, ThumbAction::FundamentalLock];

/// A single hex key in the Hexlander-style dual-hand layout.
#[derive(Clone)]
pub struct HexKey {
    /// Which hand this key belongs to (0 = left, 1 = right).
    pub hand: u8,
    /// Index within the hand's section.
    ///   Main:  0 = center, 1–6 = ring 1, 7–18 = ring 2
    ///   Thumb: 0 = center, 1–6 = ring 1
    pub index: u8,
    /// Ring: 0 = center, 1 = inner (6 keys), 2 = outer (12 keys, main only).
    pub ring: u8,
    /// Which section this key belongs to.
    pub section: Section,
    /// Center pixel position. Updated each frame.
    pub center: egui::Pos2,
    /// User-assigned ratio (numerator, denominator). Never set for thumb keys.
    pub ratio: Option<(u32, u32)>,
    /// User-assigned action. Only meaningful for Section::Thumb keys.
    pub action: Option<ThumbAction>,
}

#[allow(dead_code)]
/// Serialisable key map — "hand:index" → (numerator, denominator).
pub type KeyMap = std::collections::HashMap<String, (u32, u32)>;

/// Encode a main-section key's identity as a map key string.
pub fn key_map_id(hand: u8, index: u8) -> String {
    format!("{}:{}", hand, index)
}

// ---------------------------------------------------------------------------
// Keyboard binding helpers
// ---------------------------------------------------------------------------

/// A physical key that can be bound to a Hexlander hex key.
/// Extends `egui::Key` with modifier keys that egui does not represent in its Key enum.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PhysicalKey {
    Key(egui::Key),
    Shift,
    Ctrl,
    Alt,
}

impl PhysicalKey {
    /// Stable string representation used for JSON persistence.
    pub fn to_str(self) -> String {
        match self {
            PhysicalKey::Shift => "Shift".to_owned(),
            PhysicalKey::Ctrl => "Ctrl".to_owned(),
            PhysicalKey::Alt => "Alt".to_owned(),
            PhysicalKey::Key(k) => serde_json::to_string(&k)
                .unwrap_or_default()
                .trim_matches('"')
                .to_owned(),
        }
    }

    pub fn from_str(s: &str) -> Option<PhysicalKey> {
        match s {
            "Shift" => Some(PhysicalKey::Shift),
            "Ctrl" => Some(PhysicalKey::Ctrl),
            "Alt" => Some(PhysicalKey::Alt),
            other => serde_json::from_str::<egui::Key>(&format!("\"{}\"", other))
                .ok()
                .map(PhysicalKey::Key),
        }
    }

    /// Human-readable label shown in the edit popup.
    pub fn display_name(self) -> String {
        match self {
            PhysicalKey::Shift => "Shift".to_owned(),
            PhysicalKey::Ctrl => "Ctrl".to_owned(),
            PhysicalKey::Alt => "Alt".to_owned(),
            PhysicalKey::Key(k) => format!("{:?}", k),
        }
    }
}

/// Deserialize an egui::Key from its serde string name.
/// Used in config migration for old save files that predate PhysicalKey.
pub fn key_from_str(s: &str) -> Option<egui::Key> {
    serde_json::from_str::<egui::Key>(&format!("\"{}\"", s)).ok()
}

/// Encode a keyboard-map value as "hand:index:section".
pub fn hexlander_kb_str(hand: u8, index: u8, section: Section) -> String {
    let s = match section {
        Section::Main => "main",
        Section::Thumb => "thumb",
    };
    format!("{}:{}:{}", hand, index, s)
}

/// Parse a "hand:index:section" string back into its components.
pub fn parse_hexlander_kb_str(s: &str) -> Option<(u8, u8, Section)> {
    let parts: Vec<&str> = s.splitn(3, ':').collect();
    if parts.len() != 3 {
        return None;
    }
    let hand = parts[0].parse::<u8>().ok()?;
    let index = parts[1].parse::<u8>().ok()?;
    let section = match parts[2] {
        "main" => Section::Main,
        "thumb" => Section::Thumb,
        _ => return None,
    };
    Some((hand, index, section))
}

// ---------------------------------------------------------------------------
// Default QWERTY keyboard mapping
// ---------------------------------------------------------------------------

/// Returns the default QWERTY keyboard map for the Hexlander layout.
/// Maps physical keys to (hand, index, section) tuples.
pub fn default_keyboard_map() -> HashMap<PhysicalKey, (u8, u8, Section)> {
    use egui::Key::*;
    let mut m: HashMap<PhysicalKey, (u8, u8, Section)> = HashMap::new();
    macro_rules! k {
        ($key:expr) => {
            PhysicalKey::Key($key)
        };
    }

    // Left hand — Main cluster (hand = 0)
    m.insert(k!(D), (0, 0, Section::Main)); // center

    m.insert(k!(V), (0, 1, Section::Main)); // ring1 E
    m.insert(k!(R), (0, 2, Section::Main)); // ring1 NE
    m.insert(k!(E), (0, 3, Section::Main)); // ring1 NW
    m.insert(k!(W), (0, 4, Section::Main)); // ring1 W
    m.insert(k!(X), (0, 5, Section::Main)); // ring1 SW
    m.insert(k!(C), (0, 6, Section::Main)); // ring1 SE

    m.insert(k!(F), (0, 7, Section::Main)); // ring2 E+E
    m.insert(k!(G), (0, 8, Section::Main)); // ring2 E+NE
    m.insert(k!(T), (0, 9, Section::Main)); // ring2 NE+NE
    m.insert(k!(Num4), (0, 10, Section::Main)); // ring2 NE+NW
    m.insert(k!(Num3), (0, 11, Section::Main)); // ring2 NW+NW
    m.insert(k!(Num2), (0, 12, Section::Main)); // ring2 NW+W
    m.insert(k!(S), (0, 13, Section::Main)); // ring2 W+W
    m.insert(k!(A), (0, 14, Section::Main)); // ring2 W+SW
    m.insert(k!(Z), (0, 15, Section::Main)); // ring2 SW+SW
    m.insert(k!(Equals), (0, 16, Section::Main)); // ring2 SW+SE
    m.insert(k!(ArrowLeft), (0, 17, Section::Main)); // ring2 SE+SE
    m.insert(k!(ArrowRight), (0, 18, Section::Main)); // ring2 SE+E

    // Right hand — Main cluster (hand = 1)
    m.insert(k!(L), (1, 0, Section::Main)); // center
    m.insert(k!(Semicolon), (1, 1, Section::Main)); // ring1 E
    m.insert(k!(P), (1, 2, Section::Main)); // ring1 NE
    m.insert(k!(O), (1, 3, Section::Main)); // ring1 NW
    m.insert(k!(K), (1, 4, Section::Main)); // ring1 W
    m.insert(k!(Comma), (1, 5, Section::Main)); // ring1 SW
    m.insert(k!(Period), (1, 6, Section::Main)); // ring1 SE
    m.insert(k!(OpenBracket), (1, 7, Section::Main)); // ring2 E+E
    m.insert(k!(CloseBracket), (1, 8, Section::Main)); // ring2 E+NE
    m.insert(k!(Num0), (1, 9, Section::Main)); // ring2 NE+NE
    m.insert(k!(Num9), (1, 10, Section::Main)); // ring2 NE+NW
    m.insert(k!(Num8), (1, 11, Section::Main)); // ring2 NW+NW
    m.insert(k!(Num7), (1, 12, Section::Main)); // ring2 NW+W
    m.insert(k!(Num6), (1, 13, Section::Main)); // ring2 W+W
    m.insert(k!(J), (1, 14, Section::Main)); // ring2 W+SW
                                             // index 15 (SW+SW) intentionally unbound
    m.insert(k!(Slash), (1, 16, Section::Main)); // ring2 SW+SE
    m.insert(k!(M), (1, 17, Section::Main)); // ring2 SE+SE
    m.insert(k!(N), (1, 18, Section::Main)); // ring2 SE+E

    // Left thumb (hand = 0, Section::Thumb)
    m.insert(k!(Space), (0, 0, Section::Thumb)); // center thumb — good for melodic mode toggle

    // Right thumb (hand = 1, Section::Thumb)
    m.insert(k!(Enter), (1, 0, Section::Thumb)); // center thumb

    m
}

// ---------------------------------------------------------------------------
// Axial offsets
// ---------------------------------------------------------------------------

const RING0: [(i32, i32); 1] = [(0, 0)];

/// Ring 1 — 6 immediate neighbours, starting from E going clockwise.
const RING1: [(i32, i32); 6] = [
    (1, 0),  // E
    (1, -1), // NE
    (0, -1), // NW
    (-1, 0), // W
    (-1, 1), // SW
    (0, 1),  // SE
];

/// Ring 2 — 12 cells at axial distance 2, starting from E going clockwise.
const RING2: [(i32, i32); 12] = [
    (2, 0),   // E  + E
    (2, -1),  // E  + NE
    (2, -2),  // NE + NE
    (1, -2),  // NE + NW
    (0, -2),  // NW + NW
    (-1, -1), // NW + W
    (-2, 0),  // W  + W
    (-2, 1),  // W  + SW
    (-2, 2),  // SW + SW
    (-1, 2),  // SW + SE
    (0, 2),   // SE + SE
    (1, 1),   // SE + E
];

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

/// The full Hexlander dual-hand layout (main + thumb clusters).
pub struct HexlanderLayout {
    pub keys: Vec<HexKey>,
    /// Center-to-vertex radius of each hexagon (pixels).
    pub hex_radius: f32,
    /// Maps physical keyboard keys to Hexlander hex keys (hand, index, section).
    pub keyboard_map: HashMap<PhysicalKey, (u8, u8, Section)>,
}

impl HexlanderLayout {
    pub fn new(hex_radius: f32) -> Self {
        // 2 hands × (19 main + 7 thumb) = 52 keys total.
        let mut keys = Vec::with_capacity(52);

        for hand in 0u8..2 {
            // --- Main cluster (19 keys) ---
            keys.push(HexKey {
                hand,
                index: 0,
                ring: 0,
                section: Section::Main,
                center: egui::Pos2::ZERO,
                ratio: None,
                action: None,
            });
            for (idx, &_) in RING1.iter().enumerate() {
                keys.push(HexKey {
                    hand,
                    index: 1 + idx as u8,
                    ring: 1,
                    section: Section::Main,
                    center: egui::Pos2::ZERO,
                    ratio: None,
                    action: None,
                });
            }
            for (idx, &_) in RING2.iter().enumerate() {
                keys.push(HexKey {
                    hand,
                    index: 7 + idx as u8,
                    ring: 2,
                    section: Section::Main,
                    center: egui::Pos2::ZERO,
                    ratio: None,
                    action: None,
                });
            }

            // --- Thumb cluster (7 keys: center + ring 1) ---
            keys.push(HexKey {
                hand,
                index: 0,
                ring: 0,
                section: Section::Thumb,
                center: egui::Pos2::ZERO,
                ratio: None,
                action: None,
            });
            for (idx, &_) in RING1.iter().enumerate() {
                keys.push(HexKey {
                    hand,
                    index: 1 + idx as u8,
                    ring: 1,
                    section: Section::Thumb,
                    center: egui::Pos2::ZERO,
                    ratio: None,
                    action: None,
                });
            }
        }

        HexlanderLayout {
            keys,
            hex_radius,
            keyboard_map: default_keyboard_map(),
        }
    }

    pub fn update_centers(&mut self, panel_rect: egui::Rect) {
        let r = self.hex_radius;
        let sq3 = 3.0_f32.sqrt();

        // ---- Main cluster geometry ----
        // Spans q ∈ [-2, 2], r ∈ [-2, 2] in axial coords.
        let cluster_half_w = 3.0 * r + sq3 * r / 2.0;
        let cluster_half_h = sq3 * r * 2.5;

        // ---- Thumb cluster geometry ----
        // Spans q ∈ [-1, 1], r ∈ [-1, 1] — one hex radius in all directions.
        let thumb_half_h = sq3 * r * 1.0 + r * 0.5; // approx bottom of ring-1

        // Gap between clusters: one hex height (√3 * r).
        let hex_gap = sq3 * r;

        let mid_x = panel_rect.center().x;
        let mid_y = panel_rect.center().y;

        // Shift main clusters up slightly so thumbs fit beneath within the panel.
        let total_half_h = cluster_half_h + hex_gap + thumb_half_h;
        let clamp_min = panel_rect.top() + total_half_h;
        let clamp_max = panel_rect.bottom() - total_half_h;
        let layout_cy = if clamp_min <= clamp_max {
            mid_y.clamp(clamp_min, clamp_max)
        } else {
            mid_y // panel too small to fit layout; just center it and let it clip
        };

        // Main cluster horizontal centers (gap of 2r between them).
        let gap = r * 2.0;
        let left_cx = mid_x - cluster_half_w - gap / 2.0;
        let right_cx = mid_x + cluster_half_w + gap / 2.0;

        // Main cluster vertical center — shifted upward so thumbs fit.
        let main_cy = layout_cy - (hex_gap + thumb_half_h) / 2.0;

        // Bottom edge of each main cluster.
        let main_bottom = main_cy + cluster_half_h;

        // Thumb centers: one hex gap below the main bottom, shifted inward.
        let thumb_cy = main_bottom + hex_gap + r; // +r to account for thumb_half_h top

        // Thumbs sit inward toward center: half the main cluster width apart from
        // the screen center, with one hex gap between them.
        let thumb_half_gap = r * 1.5; // half the gap between the two thumb clusters
        let left_thumb_cx = mid_x - thumb_half_gap - sq3 * r; // center of left thumb
        let right_thumb_cx = mid_x + thumb_half_gap + sq3 * r; // center of right thumb

        // Build axial lookup tables.
        let main_axial: Vec<(i32, i32)> = {
            let mut v = Vec::with_capacity(19);
            v.push(RING0[0]);
            v.extend_from_slice(&RING1);
            v.extend_from_slice(&RING2);
            v
        };

        let thumb_axial: Vec<(i32, i32)> = {
            let mut v = Vec::with_capacity(7);
            v.push(RING0[0]);
            v.extend_from_slice(&RING1);
            v
        };

        for key in self.keys.iter_mut() {
            match key.section {
                Section::Main => {
                    let (q, rv) = main_axial[key.index as usize];
                    let cx = if key.hand == 0 { left_cx } else { right_cx };
                    let px = cx + r * 1.5 * q as f32;
                    let py = main_cy + r * (sq3 / 2.0 * q as f32 + sq3 * rv as f32);
                    key.center = egui::Pos2::new(px, py);
                }
                Section::Thumb => {
                    let (q, rv) = thumb_axial[key.index as usize];
                    let cx = if key.hand == 0 {
                        left_thumb_cx
                    } else {
                        right_thumb_cx
                    };
                    let px = cx + r * 1.5 * q as f32;
                    let py = thumb_cy + r * (sq3 / 2.0 * q as f32 + sq3 * rv as f32);
                    key.center = egui::Pos2::new(px, py);
                }
            }
        }
    }

    /// The 6 vertices of a flat-top hexagon.
    pub fn hex_vertices(center: egui::Pos2, r: f32) -> [egui::Pos2; 6] {
        std::array::from_fn(|i| {
            let angle = std::f32::consts::FRAC_PI_3 * i as f32;
            egui::pos2(center.x + r * angle.cos(), center.y + r * angle.sin())
        })
    }

    /// Point-in-flat-top-hexagon test.
    pub fn point_in_hex(pos: egui::Pos2, center: egui::Pos2, r: f32) -> bool {
        let dx = pos.x - center.x;
        let dy = pos.y - center.y;
        let ax = dx.abs();
        let ay = dy.abs();
        let inradius = r * 3.0_f32.sqrt() / 2.0;
        if ax > inradius || ay > r {
            return false;
        }
        ax / 3.0_f32.sqrt() + ay <= r
    }

    /// Returns the key under `pos`, if any.
    pub fn key_at(&self, pos: egui::Pos2) -> Option<&HexKey> {
        self.keys
            .iter()
            .rev()
            .find(|k| Self::point_in_hex(pos, k.center, self.hex_radius))
    }

    /// Returns the physical keyboard key bound to the given hex key, if any.
    pub fn bound_key(&self, hand: u8, index: u8, section: Section) -> Option<PhysicalKey> {
        self.keyboard_map
            .iter()
            .find(|(_, &(h, i, s))| h == hand && i == index && s == section)
            .map(|(&k, _)| k)
    }
}
