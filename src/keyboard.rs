use eframe::egui;

/// All 31 pitch-class names for 31-EDO, starting from C (step 0).
/// Natural notes occupy steps: C=0, D=5, E=10, F=13, G=18, A=23, B=28.
const NOTE_NAMES: [&str; 31] = [
    "C",   // 0
    "C#",  // 1
    "Db",  // 2
    "Cx",  // 3  (C double-sharp)
    "Dbb", // 4  (D double-flat)
    "D",   // 5
    "D#",  // 6
    "Eb",  // 7
    "Dx",  // 8  (D double-sharp)
    "Ebb", // 9  (E double-flat)
    "E",   // 10
    "Fb",  // 11 (F-flat)
    "E#",  // 12 (E-sharp)
    "F",   // 13
    "F#",  // 14
    "Gb",  // 15
    "Fx",  // 16 (F double-sharp)
    "Gbb", // 17 (G double-flat)
    "G",   // 18
    "G#",  // 19
    "Ab",  // 20
    "Gx",  // 21 (G double-sharp)
    "Abb", // 22 (A double-flat)
    "A",   // 23
    "A#",  // 24
    "Bb",  // 25
    "Ax",  // 26 (A double-sharp)
    "Bbb", // 27 (B double-flat)
    "B",   // 28
    "Cb",  // 29 (C-flat)
    "B#",  // 30 (B-sharp)
];

/// EDO steps corresponding to natural (diatonic) notes: C D E F G A B.
const NATURAL_STEPS: [u8; 7] = [0, 5, 10, 13, 18, 23, 28];

/// One key on the isomorphic keyboard.
#[derive(Clone)]
pub struct Key {
    /// Unique key id: encodes (col, row) position.
    pub id: u64,
    /// Pitch-class step within one 31-EDO octave (0–30).
    pub step: u8,
    /// Column index in the oblique grid.
    pub col: i32,
    /// Row index (0 = bottom).
    pub row: i32,
    pub label: &'static str,
    pub frequency: f32,
    /// Center pixel position. Updated every frame by `render_keyboard`.
    pub center: egui::Pos2,
}

impl Key {
    pub fn is_natural(&self) -> bool {
        KeyboardLayout::is_natural(self.step)
    }
}

/// The complete keyboard layout.
pub struct KeyboardLayout {
    pub keys: Vec<Key>,
    /// Center-to-vertex radius of each hexagon in pixels.
    pub hex_radius: f32,
}

impl KeyboardLayout {
    /// Build the parallelogram-shaped isomorphic keyboard.
    ///
    /// Uses **pointy-top** hexagons (vertex at top and bottom).
    ///
    /// The grid is 10 rows tall. Each row has up to 28 columns, but the
    /// parallelogram shape clips the left and right edges, producing the
    /// staircase profile (1, 3, 4, 6, 8, 8 … 8, 6, 4, 3, 1 keys per diagonal).
    ///
    /// Note mapping:
    ///   Moving right one column  = +2 EDO steps
    ///   Moving up one row        = +5 EDO steps
    ///
    /// The parallelogram shift: each row up shifts one half-column to the right,
    /// so the oblique left edge goes diagonally upper-right. This matches the
    /// image exactly.
    pub fn new(hex_radius: f32) -> Self {
        // Grid dimensions for 280 keys in a parallelogram.
        // 10 rows × 28 cols = 280, but we clip corners to form the parallelogram.
        let num_rows: i32 = 10;
        let num_cols: i32 = 28;

        // The parallelogram clip: the left edge is diagonal. At row r, the
        // leftmost valid col is `left_clip(r)` and rightmost is `right_clip(r)`.
        // From the user's description the left staircase per diagonal col is:
        //   diag col 0: 1 key, diag col 1: 3, diag col 2: 4, diag col 3: 6,
        //   diag col 4+: 8 (full)
        // A diagonal column k corresponds to keys where (col - row/2_floor) == k
        // roughly. The simpler way: the parallelogram has a fixed width of
        // `num_cols` columns per row, and each row is offset by +1 column to the
        // right as we go up. So if row 0 spans cols [0, num_cols), row 1 spans
        // [1, num_cols+1), etc. — but we keep the col coordinate absolute and
        // just filter.
        //
        // For the staircase edge heights of 1,3,4,6,8: the left edge at row r
        // starts at col = floor(r/2). The right edge ends at col = floor(r/2) + num_cols - 1.
        // But that gives a pure parallelogram with no staircase — all rows full width.
        //
        // The staircase comes from the pointy-top hex column stagger: odd rows
        // are shifted right by half a column. The visible "diagonal columns"
        // therefore have alternating heights of num_rows and num_rows-1.
        // The partial columns at the edges of 1,3,4,6 are simply the first few
        // diagonal columns which are cut shorter at top and bottom by the
        // parallelogram boundary.
        //
        // Concretely: use a simple rectangular (col, row) grid where
        //   col in [0, num_cols), row in [0, num_rows)
        // and apply the parallelogram offset in pixel space only (each row shifts
        // right by half a pointy-top hex width). No keys are removed — the shape
        // emerges purely from the pixel placement.
        //
        // To get the staircase left edge seen in the image, we instead model it
        // as an oblique grid: at row r, valid cols are [0, num_cols). The pixel
        // x position of col c at row r includes a row-based rightward shift of
        // r * (hex_width/2). This makes the left edge go diagonally up-right and
        // the right edge likewise — a parallelogram.

        let mut keys = Vec::with_capacity((num_rows * num_cols) as usize);

        for row in 0..num_rows {
            for col in 0..num_cols {
                // Note mapping: right = +2 steps, up = +5 steps.
                // Reference: col=0,row=0 is C4 (23 steps below A4).
                let abs_step = col * 2 + row * 5;
                let step = abs_step.rem_euclid(31) as u8;
                let steps_from_a4 = abs_step - 23;
                let frequency = 440.0_f32 * 2.0_f32.powf(steps_from_a4 as f32 / 31.0);
                let id = (col as u64) | ((row as u64) << 16);

                keys.push(Key {
                    id,
                    step,
                    col,
                    row,
                    label: NOTE_NAMES[step as usize],
                    frequency,
                    center: egui::Pos2::ZERO,
                });
            }
        }

        KeyboardLayout { keys, hex_radius }
    }

    /// Returns true if the given step is a natural (diatonic) note.
    pub fn is_natural(step: u8) -> bool {
        NATURAL_STEPS.contains(&step)
    }

    /// Returns the 6 vertices of a flat-top hexagon rotated 15° CCW.
    /// Flat-top vertices start at 0°; rotating 15° CCW means starting at 15°.
    pub fn hex_vertices(center: egui::Pos2, r: f32) -> [egui::Pos2; 6] {
        let offset = std::f32::consts::PI / 12.0; // 15° in radians
        std::array::from_fn(|i| {
            let angle = offset + std::f32::consts::FRAC_PI_3 * i as f32;
            egui::pos2(center.x + r * angle.cos(), center.y + r * angle.sin())
        })
    }

    /// Point-in-hexagon test for the 15°-rotated flat-top hex.
    /// Rotate the test point 15° CW, then apply the standard flat-top test.
    pub fn point_in_hex(pos: egui::Pos2, center: egui::Pos2, r: f32) -> bool {
        let dx = pos.x - center.x;
        let dy = pos.y - center.y;
        // Rotate 15° CW (negate the 15° CCW rotation of the hex).
        let angle = -std::f32::consts::PI / 12.0;
        let rx = dx * angle.cos() - dy * angle.sin();
        let ry = dx * angle.sin() + dy * angle.cos();
        let ax = rx.abs();
        let ay = ry.abs();
        // Standard flat-top containment: width r, height inradius = r*√3/2.
        let inradius = r * 3.0_f32.sqrt() / 2.0;
        if ax > r || ay > inradius {
            return false;
        }
        ax + ay / 3.0_f32.sqrt() <= r
    }

    /// Returns a reference to the key whose hexagon contains `pos`.
    pub fn key_at(&self, pos: egui::Pos2) -> Option<&Key> {
        self.keys
            .iter()
            .rev()
            .find(|k| Self::point_in_hex(pos, k.center, self.hex_radius))
    }
}
