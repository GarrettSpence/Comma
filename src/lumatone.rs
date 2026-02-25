use eframe::egui;

/// A single hex key in the Lumatone-style dual-hand layout.
#[derive(Clone)]
pub struct HexKey {
    /// Which hand this key belongs to (0 = left, 1 = right).
    pub hand: u8,
    /// Index within the hand (0–18).
    pub index: u8,
    /// Ring: 0 = center, 1 = inner (6 keys), 2 = outer (12 keys).
    pub ring: u8,
    /// Center pixel position. Updated each frame.
    pub center: egui::Pos2,
    /// User-assigned ratio (numerator, denominator), e.g. Some((3, 2)) for 3:2.
    pub ratio: Option<(u32, u32)>,
}

/// Serialisable key map — "hand:index" → (numerator, denominator).
pub type KeyMap = std::collections::HashMap<String, (u32, u32)>;

/// Encode a key's identity as a map key string.
pub fn key_map_id(hand: u8, index: u8) -> String {
    format!("{}:{}", hand, index)
}

/// Hex grid offsets in standard flat-top axial coordinates (q, r).
///
/// Pixel conversion (y increases downward on screen):
///   px = cx + hex_radius * 1.5 * q
///   py = cy + hex_radius * (√3/2 * q + √3 * r)
///
/// The 6 ring-1 directions:
///   E  (+1,  0)   NE (+1, -1)   NW ( 0, -1)
///   W  (-1,  0)   SW (-1, +1)   SE ( 0, +1)
///
/// Ring-2 cells satisfy max(|q|, |r|, |q+r|) == 2, giving exactly 12 positions.

const RING0: [(i32, i32); 1] = [(0, 0)];

/// Ring 1 — 6 immediate neighbours, starting from E going clockwise.
const RING1: [(i32, i32); 6] = [
    ( 1,  0),   // E
    ( 1, -1),   // NE
    ( 0, -1),   // NW
    (-1,  0),   // W
    (-1,  1),   // SW
    ( 0,  1),   // SE
];

/// Ring 2 — 12 cells at axial distance 2, starting from E going clockwise.
const RING2: [(i32, i32); 12] = [
    ( 2,  0),   // E  + E
    ( 2, -1),   // E  + NE
    ( 2, -2),   // NE + NE
    ( 1, -2),   // NE + NW
    ( 0, -2),   // NW + NW
    (-1, -1),   // NW + W
    (-2,  0),   // W  + W
    (-2,  1),   // W  + SW
    (-2,  2),   // SW + SW
    (-1,  2),   // SW + SE
    ( 0,  2),   // SE + SE
    ( 1,  1),   // SE + E
];

/// The full Lumatone dual-hand layout.
pub struct LumatoneLayout {
    pub keys: Vec<HexKey>,
    /// Center-to-vertex radius of each hexagon (pixels).
    pub hex_radius: f32,
}

impl LumatoneLayout {
    pub fn new(hex_radius: f32) -> Self {
        let mut keys = Vec::with_capacity(38);

        for hand in 0u8..2 {
            for (idx, &_) in RING0.iter().enumerate() {
                keys.push(HexKey { hand, index: idx as u8, ring: 0, center: egui::Pos2::ZERO, ratio: None });
            }
            for (idx, &_) in RING1.iter().enumerate() {
                keys.push(HexKey { hand, index: 1 + idx as u8, ring: 1, center: egui::Pos2::ZERO, ratio: None });
            }
            for (idx, &_) in RING2.iter().enumerate() {
                keys.push(HexKey { hand, index: 7 + idx as u8, ring: 2, center: egui::Pos2::ZERO, ratio: None });
            }
        }

        LumatoneLayout { keys, hex_radius }
    }

    pub fn update_centers(&mut self, panel_rect: egui::Rect) {
        let r = self.hex_radius;
        let sq3 = 3.0_f32.sqrt();

        // Cluster spans q in -2..=2, r in -2..=2.
        // Max pixel extent from center: q=2 → px offset = 1.5*r*2 = 3r plus half a hex width.
        let cluster_half_w = 3.0 * r + sq3 * r / 2.0;
        // Max pixel extent vertically: r=2 → py offset = sq3*r*2, plus q contribution.
        let cluster_half_h = sq3 * r * 2.5;

        let mid_x = panel_rect.center().x;
        let mid_y = panel_rect.center().y;

        let gap = r * 2.0;
        let left_cx  = mid_x - cluster_half_w - gap / 2.0;
        let right_cx = mid_x + cluster_half_w + gap / 2.0;

        let cy = mid_y.clamp(
            panel_rect.top()    + cluster_half_h,
            panel_rect.bottom() - cluster_half_h,
        );

        // Build index → axial lookup.
        let mut axial: Vec<(i32, i32)> = Vec::with_capacity(19);
        axial.push(RING0[0]);
        axial.extend_from_slice(&RING1);
        axial.extend_from_slice(&RING2);

        for key in self.keys.iter_mut() {
            let (q, rv) = axial[key.index as usize];
            let cx = if key.hand == 0 { left_cx } else { right_cx };
            let px = cx + r * 1.5 * q as f32;
            let py = cy + r * (sq3 / 2.0 * q as f32 + sq3 * rv as f32);
            key.center = egui::Pos2::new(px, py);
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
        self.keys.iter().rev().find(|k| {
            Self::point_in_hex(pos, k.center, self.hex_radius)
        })
    }
}
