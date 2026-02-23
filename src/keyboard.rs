use eframe::egui;

/// All 31 pitch-class names for 31-EDO, starting from C (step 0).
/// Natural notes occupy steps: C=0, D=5, E=10, F=13, G=18, A=23, B=28.
/// Between whole-tone pairs the four intermediate steps are named with
/// sharps, flats, and double-accidentals reflecting the meantone structure.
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

/// One key on the Bosanquet-Wilson isomorphic keyboard.
#[derive(Clone)]
pub struct Key {
    /// Pitch-class step within one 31-EDO octave (0–30).
    pub step: u8,
    /// Column index in the isomorphic grid (increases pitch by 2 steps/col).
    pub col: i32,
    /// Row index in the isomorphic grid (increases pitch by 5 steps/row).
    pub row: i32,
    /// Display label drawn on the key face.
    pub label: &'static str,
    /// Frequency in Hz for this specific key (includes octave information).
    pub frequency: f32,
    /// Pixel-space bounding rectangle, updated every frame by `render_keyboard`.
    pub rect: egui::Rect,
}

impl Key {
    pub fn is_natural(&self) -> bool {
        KeyboardLayout::is_natural(self.step)
    }
}

/// The complete Bosanquet-Wilson keyboard layout for 31-EDO.
pub struct KeyboardLayout {
    pub keys: Vec<Key>,
    pub key_width: f32,
    pub key_height: f32,
}

impl KeyboardLayout {
    /// Build a keyboard layout.
    ///
    /// Grid: 5 rows × 13 columns (65 keys, spanning ~2 octaves).
    /// Reference: the key at (col=0, row=0) is C4, which is 23 steps below A4.
    /// Moving right (+1 col) raises pitch by 2 EDO steps (chromatic semitone).
    /// Moving up (+1 row) raises pitch by 5 EDO steps (diatonic whole tone).
    pub fn new(key_width: f32, key_height: f32) -> Self {
        let num_rows = 5usize;
        let num_cols = 13usize;
        let mut keys = Vec::with_capacity(num_rows * num_cols);

        for row in 0..num_rows {
            for col in 0..num_cols {
                // Absolute step count from C4 (no modulo — preserves octave info).
                let abs_step = col as i32 * 2 + row as i32 * 5;
                // Pitch-class within the 31-note chromatic octave.
                let step = abs_step.rem_euclid(31) as u8;
                // A4 is 23 steps above C4 in 31-EDO.
                let steps_from_a4 = abs_step - 23;
                let frequency = 440.0_f32 * 2.0_f32.powf(steps_from_a4 as f32 / 31.0);

                keys.push(Key {
                    step,
                    col: col as i32,
                    row: row as i32,
                    label: NOTE_NAMES[step as usize],
                    frequency,
                    rect: egui::Rect::ZERO,
                });
            }
        }

        KeyboardLayout { keys, key_width, key_height }
    }

    /// Returns true if the given 31-EDO step is a natural (diatonic) note.
    pub fn is_natural(step: u8) -> bool {
        NATURAL_STEPS.contains(&step)
    }

    /// Returns a reference to the key whose rect contains `pos`, if any.
    /// Rects must have been updated by `render_keyboard` before calling this.
    pub fn key_at(&self, pos: egui::Pos2) -> Option<&Key> {
        self.keys.iter().find(|k| k.rect.contains(pos))
    }
}
