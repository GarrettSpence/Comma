use std::collections::HashMap;
use std::time::Duration;

use eframe::egui;
use eframe::egui::{Color32, FontId, Pos2, Rect, Stroke, Vec2};

use crate::audio::AudioEngine;
use crate::keyboard::KeyboardLayout;

/// Pixel gap between adjacent keys.
const GAP: f32 = 2.0;

/// Duration in seconds a clicked key stays visually highlighted.
const HIGHLIGHT_SECS: f64 = 1.0;

/// Duration a sine tone plays after a click.
const NOTE_DURATION_SECS: f32 = 1.0;

pub struct CommaApp {
    pub layout: KeyboardLayout,
    pub audio: AudioEngine,
    /// Maps (col, row) of a clicked key to the wall-clock time of the click.
    /// Used to show the orange highlight for HIGHLIGHT_SECS after a click.
    active_key_times: HashMap<(i32, i32), f64>,
}

impl CommaApp {
    pub fn new(layout: KeyboardLayout, audio: AudioEngine) -> Self {
        CommaApp { layout, audio, active_key_times: HashMap::new() }
    }
}

impl eframe::App for CommaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Top half — placeholder for the future mhz timeline.
        let half_height = ctx.screen_rect().height() / 2.0;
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
        let now = ctx.input(|i| i.time);
        let clicked = ctx.input(|i| i.pointer.primary_clicked());
        let mouse_pos: Option<Pos2> = ctx.input(|i| i.pointer.latest_pos());

        let panel_rect = ui.available_rect_before_wrap();
        let kw = self.layout.key_width;
        let kh = self.layout.key_height;

        // Pixel origin: bottom-left corner of row 0, col 0.
        let origin_x = panel_rect.left() + GAP;
        let origin_y = panel_rect.bottom() - kh - GAP;

        // Recompute pixel rects for all keys (supports window resize).
        for key in self.layout.keys.iter_mut() {
            let x = origin_x
                + key.col as f32 * (kw + GAP)
                + key.row as f32 * (kw / 2.0);
            let y = origin_y - key.row as f32 * (kh + GAP);
            key.rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(kw, kh));
        }

        // Handle click: find the key under the cursor and enqueue a tone.
        if clicked {
            if let Some(pos) = mouse_pos {
                let hit = self.layout.key_at(pos).map(|k| (k.frequency, k.col, k.row));
                if let Some((freq, col, row)) = hit {
                    self.audio.play_note(freq, NOTE_DURATION_SECS);
                    self.active_key_times.insert((col, row), now);
                }
            }
        }

        // Drop highlights that are older than HIGHLIGHT_SECS.
        self.active_key_times.retain(|_, t| now - *t < HIGHLIGHT_SECS);

        // Draw all keys using the egui Painter.
        let painter = ui.painter();

        for key in self.layout.keys.iter() {
            let is_active = self.active_key_times.contains_key(&(key.col, key.row));

            let fill = if is_active {
                Color32::from_rgb(255, 180, 60) // orange highlight
            } else if key.is_natural() {
                Color32::from_rgb(220, 220, 215) // natural key: off-white
            } else {
                Color32::from_rgb(55, 55, 60)   // accidental key: near-black
            };

            let text_color = if key.is_natural() && !is_active {
                Color32::from_rgb(30, 30, 30)
            } else {
                Color32::from_rgb(240, 240, 240)
            };

            painter.rect_filled(key.rect, 3.0, fill);
            painter.rect_stroke(key.rect, 3.0, Stroke::new(1.0, Color32::from_rgb(0, 0, 0)));

            painter.text(
                key.rect.center(),
                egui::Align2::CENTER_CENTER,
                key.label,
                FontId::proportional(9.5),
                text_color,
            );
        }

        // Repaint frequently so highlights fade on time.
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}
