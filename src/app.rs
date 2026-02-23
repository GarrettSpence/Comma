use std::collections::HashSet;
use std::time::Duration;

use eframe::egui;
use eframe::egui::{Color32, FontId, Pos2, Shape, Stroke};

use crate::audio::AudioEngine;
use crate::keyboard::KeyboardLayout;

pub struct CommaApp {
    pub layout: KeyboardLayout,
    pub audio: AudioEngine,
    /// IDs of keys currently held down.
    held_keys: HashSet<u64>,
    /// ID of the key the pointer was pressing last frame (for release detection).
    pressed_key_id: Option<u64>,
    /// Frequency of the most recently pressed key, shown in the timeline panel.
    current_freq: Option<f32>,
}

impl CommaApp {
    pub fn new(layout: KeyboardLayout, audio: AudioEngine) -> Self {
        CommaApp {
            layout,
            audio,
            held_keys: HashSet::new(),
            pressed_key_id: None,
            current_freq: None,
        }
    }
}

impl eframe::App for CommaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let half_height = ctx.screen_rect().height() / 2.0;

        // Top half — hz timeline visualizer.
        let current_freq = self.current_freq;
        egui::TopBottomPanel::top("timeline_panel")
            .exact_height(half_height)
            .show(ctx, |ui| {
                render_timeline(ui, current_freq);
            });

        // Bottom half — the Bosanquet-Wilson keyboard.
        egui::CentralPanel::default().show(ctx, |ui| {
            self.render_keyboard(ui, ctx);
        });
    }
}

/// Draw the hz/ratio visualizer in the top panel.
fn render_timeline(ui: &mut egui::Ui, freq: Option<f32>) {
    let rect = ui.available_rect_before_wrap();
    let painter = ui.painter();

    // Dark background.
    painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 18, 22));

    let Some(hz) = freq else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "play a note",
            FontId::proportional(14.0),
            Color32::from_rgb(80, 80, 90),
        );
        return;
    };

    // Nine markers at harmonic multiples/divisions of the root frequency,
    // placed linearly across the panel from f/5 (left) to f×5 (right).
    let min_freq = hz / 2.0;
    let max_freq = hz * 2.0;
    let freq_range = max_freq - min_freq;

    struct Marker {
        ratio_label: &'static str,
        frequency: f32,
    }

    let markers = [
        Marker { ratio_label: "2:3", frequency: hz * (2.0/3.0) },
        Marker { ratio_label: "3:4", frequency: hz * (3.0/4.0) },
        Marker { ratio_label: "4:5", frequency: hz * (4.0/5.0) },
        Marker { ratio_label: "5:6", frequency: hz * (5.0/6.0) },
        Marker { ratio_label: "1:2", frequency: hz / 2.0 },
        Marker { ratio_label: "1:1", frequency: hz        },
        Marker { ratio_label: "2:1", frequency: hz * 2.0       },
        Marker { ratio_label: "3:2", frequency: hz * (3.0/2.0) },
        Marker { ratio_label: "4:3", frequency: hz * (4.0/3.0) },
        Marker { ratio_label: "5:4", frequency: hz * (5.0/4.0) },
        Marker { ratio_label: "6:5", frequency: hz * (6.0/5.0) },
    ];

    let line_top    = rect.top() + 4.0;
    let line_bottom = rect.bottom() - 4.0;
    let label_y     = rect.top() + 10.0;
    let ratio_y     = rect.top() + 28.0;

    for m in &markers {
        // Linear position: where this frequency falls between min and max.
        let t = (m.frequency - min_freq) / freq_range;
        let x = rect.left() + rect.width() * t;

        // Full-height vertical line.
        painter.line_segment(
            [Pos2::new(x, line_top), Pos2::new(x, line_bottom)],
            Stroke::new(1.5, Color32::from_rgb(100, 100, 130)),
        );

        // Hz label at top of line.
        painter.text(
            Pos2::new(x, label_y),
            egui::Align2::CENTER_TOP,
            format!("{:.2} Hz", m.frequency),
            FontId::proportional(13.0),
            Color32::from_rgb(220, 220, 240),
        );

        // Ratio label just below Hz.
        painter.text(
            Pos2::new(x, ratio_y),
            egui::Align2::CENTER_TOP,
            m.ratio_label,
            FontId::proportional(12.0),
            Color32::from_rgb(160, 200, 255),
        );
    }
}

impl CommaApp {
    fn render_keyboard(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let r = self.layout.hex_radius;

        // Flat-top hex rotated 15° CCW — center-to-center spacing is the same
        // as standard flat-top:
        //   col_step_x = 1.5 * r       (columns share one angled edge)
        //   row_step_y = r * √3        (rows are one full hex-height apart)
        //
        // Parallelogram: each row up shifts right by half a col_step so the
        // left and right edges are diagonal.
        let sq3 = 3.0_f32.sqrt();
        let col_step_x = 1.5 * r;
        let row_step_y = r * sq3;
        let row_shift_x = col_step_x / 2.0;

        let panel_rect = ui.available_rect_before_wrap();

        let origin_x = panel_rect.left() + r;
        let origin_y = panel_rect.bottom() - r;

        // Recompute center positions for all keys.
        for key in self.layout.keys.iter_mut() {
            key.center = Pos2::new(
                origin_x + key.col as f32 * col_step_x + key.row as f32 * row_shift_x,
                origin_y - key.row as f32 * row_step_y,
            );
        }

        // --- Input handling ---
        let mouse_pos: Option<Pos2> = ctx.input(|i| i.pointer.latest_pos());
        let btn_down = ctx.input(|i| i.pointer.primary_down());
        let btn_pressed = ctx.input(|i| i.pointer.primary_pressed());
        let btn_released = ctx.input(|i| i.pointer.primary_released());

        if btn_pressed {
            if let Some(pos) = mouse_pos {
                let hit = self.layout.key_at(pos).map(|k| (k.id, k.frequency));
                if let Some((id, freq)) = hit {
                    self.audio.start_note(id, freq);
                    self.held_keys.insert(id);
                    self.pressed_key_id = Some(id);
                    self.current_freq = Some(freq);
                }
            }
        }

        if btn_released {
            if let Some(id) = self.pressed_key_id.take() {
                self.audio.stop_note(id);
                self.held_keys.remove(&id);
            }
        }

        if !btn_down && !self.held_keys.is_empty() {
            for id in self.held_keys.drain() {
                self.audio.stop_note(id);
            }
            self.pressed_key_id = None;
        }

        // --- Drawing ---
        let painter = ui.painter();

        for key in self.layout.keys.iter() {
            let is_held = self.held_keys.contains(&key.id);

            let fill = if is_held {
                Color32::from_rgb(255, 180, 60)
            } else if key.is_natural() {
                Color32::from_rgb(215, 215, 210)
            } else {
                Color32::from_rgb(55, 55, 60)
            };

            let text_color = if key.is_natural() && !is_held {
                Color32::from_rgb(20, 20, 20)
            } else {
                Color32::from_rgb(245, 245, 245)
            };

            let verts = KeyboardLayout::hex_vertices(key.center, r);
            painter.add(Shape::convex_polygon(
                verts.to_vec(),
                fill,
                Stroke::new(1.5, Color32::from_rgb(0, 0, 0)),
            ));

            painter.text(
                key.center,
                egui::Align2::CENTER_CENTER,
                key.label,
                FontId::proportional(r * 0.38),
                text_color,
            );
        }

        if !self.held_keys.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}
