use std::collections::HashSet;
use std::time::Duration;

use eframe::egui;
use eframe::egui::{Color32, FontId, Pos2, Shape, Stroke};

use crate::audio::AudioEngine;
use crate::keyboard::KeyboardLayout;
use crate::lumatone::LumatoneLayout;

/// Which keyboard layout is displayed in the bottom panel.
#[derive(Clone, Copy, PartialEq)]
pub enum LayoutMode {
    Bosanquet,
    Lumatone,
}

pub struct CommaApp {
    pub layout: KeyboardLayout,
    pub lumatone: LumatoneLayout,
    pub audio: AudioEngine,
    pub mode: LayoutMode,
    /// IDs of keys currently held down.
    held_keys: HashSet<u64>,
    /// ID of the key the pointer was pressing last frame (for release detection).
    pressed_key_id: Option<u64>,
    /// Frequency of the most recently pressed key, shown in the timeline panel.
    current_freq: Option<f32>,
}

impl CommaApp {
    pub fn new(layout: KeyboardLayout, audio: AudioEngine) -> Self {
        let hex_radius = layout.hex_radius;
        CommaApp {
            layout,
            lumatone: LumatoneLayout::new(hex_radius),
            audio,
            mode: LayoutMode::Bosanquet,
            held_keys: HashSet::new(),
            pressed_key_id: None,
            current_freq: None,
        }
    }
}

impl eframe::App for CommaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let half_height = ctx.screen_rect().height() / 2.0;

        // Top half — hz timeline visualizer + layout toggle.
        let current_freq = self.current_freq;
        let mode = &mut self.mode;
        egui::TopBottomPanel::top("timeline_panel")
            .exact_height(half_height)
            .show(ctx, |ui| {
                render_timeline(ui, current_freq, mode);
            });

        // Bottom half — the active keyboard layout.
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.mode {
                LayoutMode::Bosanquet => self.render_bosanquet(ui, ctx),
                LayoutMode::Lumatone  => self.render_lumatone(ui, ctx),
            }
        });
    }
}

/// Draw the hz/ratio visualizer in the top panel, plus a layout toggle button.
fn render_timeline(ui: &mut egui::Ui, freq: Option<f32>, mode: &mut LayoutMode) {
    let rect = ui.available_rect_before_wrap();

    // Dark background — scoped so painter is dropped before ui.put().
    {
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 18, 22));
    }

    // --- Toggle button (top-right corner) ---
    // ui.put() requires &mut ui with no live painter borrow.
    let btn_size = egui::vec2(110.0, 26.0);
    let btn_pos = egui::pos2(rect.right() - btn_size.x - 10.0, rect.top() + 10.0);
    let btn_rect = egui::Rect::from_min_size(btn_pos, btn_size);

    let btn_label = match mode {
        LayoutMode::Bosanquet => "Lumatone layout",
        LayoutMode::Lumatone  => "Bosanquet layout",
    };

    let btn_response = ui.put(
        btn_rect,
        egui::Button::new(egui::RichText::new(btn_label).size(12.0))
            .fill(Color32::from_rgb(40, 40, 55))
            .stroke(Stroke::new(1.0, Color32::from_rgb(100, 100, 160))),
    );

    if btn_response.clicked() {
        *mode = match *mode {
            LayoutMode::Bosanquet => LayoutMode::Lumatone,
            LayoutMode::Lumatone  => LayoutMode::Bosanquet,
        };
    }

    // Fresh painter for the frequency markers (previous borrow already dropped).
    let painter = ui.painter();

    // --- Frequency visualizer ---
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
        let t = (m.frequency - min_freq) / freq_range;
        let x = rect.left() + rect.width() * t;

        painter.line_segment(
            [Pos2::new(x, line_top), Pos2::new(x, line_bottom)],
            Stroke::new(1.5, Color32::from_rgb(100, 100, 130)),
        );

        painter.text(
            Pos2::new(x, label_y),
            egui::Align2::CENTER_TOP,
            format!("{:.2} Hz", m.frequency),
            FontId::proportional(13.0),
            Color32::from_rgb(220, 220, 240),
        );

        painter.text(
            Pos2::new(x, ratio_y),
            egui::Align2::CENTER_TOP,
            m.ratio_label,
            FontId::proportional(12.0),
            Color32::from_rgb(160, 200, 255),
        );
    }
}

// ---------------------------------------------------------------------------
// Bosanquet rendering (unchanged logic, extracted into its own method)
// ---------------------------------------------------------------------------

impl CommaApp {
    fn render_bosanquet(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let r = self.layout.hex_radius;

        let sq3 = 3.0_f32.sqrt();
        let col_step_x = 1.5 * r;
        let row_step_y = r * sq3;
        let row_shift_x = col_step_x / 2.0;

        let panel_rect = ui.available_rect_before_wrap();

        let origin_x = panel_rect.left() + r;
        let origin_y = panel_rect.bottom() - r;

        for key in self.layout.keys.iter_mut() {
            key.center = Pos2::new(
                origin_x + key.col as f32 * col_step_x + key.row as f32 * row_shift_x,
                origin_y - key.row as f32 * row_step_y,
            );
        }

        let mouse_pos: Option<Pos2> = ctx.input(|i| i.pointer.latest_pos());
        let btn_down     = ctx.input(|i| i.pointer.primary_down());
        let btn_pressed  = ctx.input(|i| i.pointer.primary_pressed());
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

    // -----------------------------------------------------------------------
    // Lumatone dual-hand rendering
    // -----------------------------------------------------------------------

    fn render_lumatone(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let panel_rect = ui.available_rect_before_wrap();
        let r = self.lumatone.hex_radius;

        self.lumatone.update_centers(panel_rect);

        // Input (no audio yet — just visual placeholder).
        let mouse_pos: Option<Pos2> = ctx.input(|i| i.pointer.latest_pos());
        let btn_down     = ctx.input(|i| i.pointer.primary_down());
        let btn_pressed  = ctx.input(|i| i.pointer.primary_pressed());
        let btn_released = ctx.input(|i| i.pointer.primary_released());

        if btn_pressed {
            if let Some(pos) = mouse_pos {
                let hit = self.lumatone.key_at(pos).map(|k| {
                    // Encode hand + index into a u64 id (in the Lumatone key-space,
                    // offset by a large constant to avoid collision with Bosanquet ids).
                    let id = 0x8000_0000_u64 | ((k.hand as u64) << 8) | k.index as u64;
                    id
                });
                if let Some(id) = hit {
                    // No frequency mapping yet — just track held state.
                    self.held_keys.insert(id);
                    self.pressed_key_id = Some(id);
                }
            }
        }

        if btn_released {
            if let Some(id) = self.pressed_key_id.take() {
                self.held_keys.remove(&id);
            }
        }

        if !btn_down && !self.held_keys.is_empty() {
            self.held_keys.clear();
            self.pressed_key_id = None;
        }

        // --- Draw the background.
        let painter = ui.painter();
        painter.rect_filled(panel_rect, 0.0, Color32::from_rgb(18, 18, 22));

        // --- Labels for the two hands.
        let mid_x = panel_rect.center().x;
        painter.text(
            Pos2::new(mid_x - 140.0, panel_rect.top() + 12.0),
            egui::Align2::CENTER_TOP,
            "Left Hand",
            FontId::proportional(13.0),
            Color32::from_rgb(140, 160, 200),
        );
        painter.text(
            Pos2::new(mid_x + 140.0, panel_rect.top() + 12.0),
            egui::Align2::CENTER_TOP,
            "Right Hand",
            FontId::proportional(13.0),
            Color32::from_rgb(140, 160, 200),
        );

        // --- Draw keys.
        // Collect the data we need (centers + ring) without holding a borrow.
        let key_data: Vec<(u64, u8, u8, Pos2)> = self.lumatone.keys.iter().map(|k| {
            let id = 0x8000_0000_u64 | ((k.hand as u64) << 8) | k.index as u64;
            (id, k.hand, k.ring, k.center)
        }).collect();

        for (id, hand, ring, center) in key_data {
            let is_held = self.held_keys.contains(&id);

            // Color scheme:
            //   Center key   : accent color per hand
            //   Inner ring   : medium tone
            //   Outer ring   : darker tone
            //   Held          : orange highlight
            let fill = if is_held {
                Color32::from_rgb(255, 180, 60)
            } else {
                match (hand, ring) {
                    // Left hand — cool blue palette
                    (0, 0) => Color32::from_rgb(80,  130, 200), // center
                    (0, 1) => Color32::from_rgb(55,  90,  150), // inner
                    (0, _) => Color32::from_rgb(35,  55,  100), // outer
                    // Right hand — warm teal palette
                    (1, 0) => Color32::from_rgb(60,  180, 150), // center
                    (1, 1) => Color32::from_rgb(40,  130, 110), // inner
                    (1, _) => Color32::from_rgb(25,  80,  70),  // outer
                    _      => Color32::from_rgb(60, 60, 60),
                }
            };

            let verts = LumatoneLayout::hex_vertices(center, r);
            painter.add(Shape::convex_polygon(
                verts.to_vec(),
                fill,
                Stroke::new(1.5, Color32::from_rgb(0, 0, 0)),
            ));

            // Ring label (temporary placeholder until note mapping is added).
            let ring_label = match ring {
                0 => "●",
                1 => "○",
                _ => "·",
            };
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                ring_label,
                FontId::proportional(r * 0.38),
                Color32::from_rgb(200, 200, 220),
            );
        }

        if !self.held_keys.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}
