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
}

impl CommaApp {
    pub fn new(layout: KeyboardLayout, audio: AudioEngine) -> Self {
        CommaApp { layout, audio, held_keys: HashSet::new(), pressed_key_id: None }
    }
}

impl eframe::App for CommaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let half_height = ctx.screen_rect().height() / 2.0;

        // Top half — placeholder for the future mhz timeline.
        egui::TopBottomPanel::top("timeline_panel")
            .exact_height(half_height)
            .show(ctx, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label("Timeline (coming soon)");
                });
            });

        // Bottom half — the Bosanquet-Wilson keyboard.
        egui::CentralPanel::default().show(ctx, |ui| {
            self.render_keyboard(ui, ctx);
        });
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
        let row_shift_x = col_step_x / 2.0; // 0.75 * r — parallelogram diagonal shift

        let panel_rect = ui.available_rect_before_wrap();

        // Origin: center of key at (col=0, row=0).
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

        // On button press: find which key is under the cursor and start its note.
        if btn_pressed {
            if let Some(pos) = mouse_pos {
                let hit = self.layout.key_at(pos).map(|k| (k.id, k.frequency));
                if let Some((id, freq)) = hit {
                    self.audio.start_note(id, freq);
                    self.held_keys.insert(id);
                    self.pressed_key_id = Some(id);
                }
            }
        }

        // On button release: stop whichever key was being held.
        if btn_released {
            if let Some(id) = self.pressed_key_id.take() {
                self.audio.stop_note(id);
                self.held_keys.remove(&id);
            }
        }

        // If the button is still held but the cursor moved off the key,
        // keep the note playing (lift-to-release model, like a real key).
        // If the mouse button is not down at all, ensure no keys are stuck.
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
                Color32::from_rgb(255, 180, 60)      // orange: active
            } else if key.is_natural() {
                Color32::from_rgb(215, 215, 210)     // off-white: natural
            } else {
                Color32::from_rgb(55, 55, 60)        // near-black: accidental
            };

            let text_color = if key.is_natural() && !is_held {
                Color32::from_rgb(20, 20, 20)
            } else {
                Color32::from_rgb(245, 245, 245)
            };

            let verts = KeyboardLayout::hex_vertices(key.center, r);
            let points: Vec<Pos2> = verts.to_vec();

            painter.add(Shape::convex_polygon(
                points,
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

        // Repaint continuously while any key is held; otherwise on next event.
        if !self.held_keys.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}
