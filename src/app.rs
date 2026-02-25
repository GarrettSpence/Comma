use std::collections::HashSet;
use std::time::Duration;

use eframe::egui;
use eframe::egui::{Color32, FontId, Pos2, Shape, Stroke};

use crate::audio::AudioEngine;
use crate::keyboard::KeyboardLayout;
use crate::lumatone::{LumatoneLayout, Section};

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
    /// Whether the Lumatone layout is in key-mapping edit mode.
    edit_mode: bool,
    /// The (hand, index) of the key selected for editing.
    selected_key: Option<(u8, u8)>,
    /// Text buffer for the ratio input field (e.g. "3:2").
    ratio_input: String,
    /// Validation error shown below the input field.
    ratio_error: Option<String>,
}

impl CommaApp {
    pub fn new(layout: KeyboardLayout, audio: AudioEngine) -> Self {
        let hex_radius = layout.hex_radius;
        let mut lumatone = LumatoneLayout::new(hex_radius);
        crate::config::load(&mut lumatone);
        CommaApp {
            layout,
            lumatone,
            audio,
            mode: LayoutMode::Bosanquet,
            held_keys: HashSet::new(),
            pressed_key_id: None,
            current_freq: None,
            edit_mode: false,
            selected_key: None,
            ratio_input: String::new(),
            ratio_error: None,
        }
    }
}

impl eframe::App for CommaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let half_height = ctx.screen_rect().height() / 2.0;

        // Top half — hz timeline visualizer + layout toggle + edit toggle.
        let current_freq = self.current_freq;
        let mode = &mut self.mode;
        let edit_mode = &mut self.edit_mode;
        let selected_key = &mut self.selected_key;
        let ratio_input = &mut self.ratio_input;
        let ratio_error = &mut self.ratio_error;
        egui::TopBottomPanel::top("timeline_panel")
            .exact_height(half_height)
            .show(ctx, |ui| {
                render_timeline(ui, current_freq, mode, edit_mode, selected_key, ratio_input, ratio_error);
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

/// Draw the hz/ratio visualizer in the top panel, plus layout and edit toggles.
#[allow(clippy::too_many_arguments)]
fn render_timeline(
    ui: &mut egui::Ui,
    freq: Option<f32>,
    mode: &mut LayoutMode,
    edit_mode: &mut bool,
    selected_key: &mut Option<(u8, u8)>,
    ratio_input: &mut String,
    ratio_error: &mut Option<String>,
) {
    let rect = ui.available_rect_before_wrap();

    // Dark background — scoped so painter is dropped before ui.put().
    {
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 18, 22));
    }

    // --- Layout toggle button (top-right corner) ---
    let btn_size = egui::vec2(118.0, 26.0);
    let btn_pos = egui::pos2(rect.right() - btn_size.x - 10.0, rect.top() + 10.0);
    let btn_rect = egui::Rect::from_min_size(btn_pos, btn_size);

    let layout_label = match mode {
        LayoutMode::Bosanquet => "Lumatone layout",
        LayoutMode::Lumatone  => "Bosanquet layout",
    };

    if ui.put(
        btn_rect,
        egui::Button::new(egui::RichText::new(layout_label).size(12.0))
            .fill(Color32::from_rgb(40, 40, 55))
            .stroke(Stroke::new(1.0, Color32::from_rgb(100, 100, 160))),
    ).clicked() {
        *mode = match *mode {
            LayoutMode::Bosanquet => LayoutMode::Lumatone,
            LayoutMode::Lumatone  => LayoutMode::Bosanquet,
        };
        // Leave edit mode when switching layouts.
        *edit_mode = false;
        *selected_key = None;
        ratio_input.clear();
        *ratio_error = None;
    }

    // --- Edit keys button (only shown in Lumatone mode, to its left) ---
    if *mode == LayoutMode::Lumatone {
        let edit_size = egui::vec2(100.0, 26.0);
        let edit_pos = egui::pos2(btn_pos.x - edit_size.x - 8.0, rect.top() + 10.0);
        let edit_rect = egui::Rect::from_min_size(edit_pos, edit_size);

        let edit_label = if *edit_mode { "Done editing" } else { "Edit keys" };
        let edit_fill = if *edit_mode {
            Color32::from_rgb(80, 50, 20)
        } else {
            Color32::from_rgb(40, 40, 55)
        };

        if ui.put(
            edit_rect,
            egui::Button::new(egui::RichText::new(edit_label).size(12.0))
                .fill(edit_fill)
                .stroke(Stroke::new(1.0, Color32::from_rgb(180, 130, 60))),
        ).clicked() {
            *edit_mode = !*edit_mode;
            *selected_key = None;
            ratio_input.clear();
            *ratio_error = None;
        }
    }

    // Fresh painter for frequency markers.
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
// Bosanquet rendering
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

        let mouse_pos: Option<Pos2> = ctx.input(|i| i.pointer.latest_pos());
        let btn_down     = ctx.input(|i| i.pointer.primary_down());
        let btn_pressed  = ctx.input(|i| i.pointer.primary_pressed());
        let btn_released = ctx.input(|i| i.pointer.primary_released());
        // Don't process key clicks when the pointer is over a UI widget (e.g. the edit popup).
        let pointer_over_ui = ctx.is_pointer_over_area();

        if self.edit_mode {
            // In edit mode: clicking a Main key selects it; thumb keys are ignored.
            if btn_pressed && !pointer_over_ui {
                if let Some(pos) = mouse_pos {
                    if let Some(k) = self.lumatone.key_at(pos) {
                        if k.section == Section::Main {
                            let new_sel = (k.hand, k.index);
                            self.ratio_input = k.ratio
                                .map(|(n, d)| format!("{}:{}", n, d))
                                .unwrap_or_default();
                            self.ratio_error = None;
                            self.selected_key = Some(new_sel);
                        }
                    }
                }
            }
        } else {
            // Normal play mode. Thumb keys are silent for now (no action assigned yet).
            if btn_pressed && !pointer_over_ui {
                if let Some(pos) = mouse_pos {
                    if let Some(k) = self.lumatone.key_at(pos) {
                        if k.section == Section::Main {
                            let freq = key_frequency(k.ring, k.ratio);
                            if let Some(freq) = freq {
                                let id = lumatone_key_id(k.hand, k.index, k.section);
                                self.audio.start_note(id, freq);
                                self.held_keys.insert(id);
                                self.pressed_key_id = Some(id);
                                self.current_freq = Some(freq);
                            }
                        }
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
        }

        // --- Background ---
        let painter = ui.painter();
        painter.rect_filled(panel_rect, 0.0, Color32::from_rgb(18, 18, 22));

        // Edit-mode dim overlay hint.
        if self.edit_mode {
            painter.rect_filled(
                panel_rect,
                0.0,
                Color32::from_rgba_premultiplied(40, 25, 0, 60),
            );
        }

        // Hand labels.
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

        // Collect key data before borrowing self mutably for the popup.
        let key_data: Vec<(u8, u8, u8, Section, Pos2, Option<(u32, u32)>)> = self.lumatone.keys.iter()
            .map(|k| (k.hand, k.index, k.ring, k.section, k.center, k.ratio))
            .collect();

        // --- Draw keys ---
        for &(hand, index, ring, section, center, ratio) in &key_data {
            let id = lumatone_key_id(hand, index, section);
            let is_held = self.held_keys.contains(&id);
            let is_selected = self.edit_mode
                && section == Section::Main
                && self.selected_key == Some((hand, index));

            let fill = if is_selected {
                Color32::from_rgb(200, 150, 40)
            } else if is_held {
                Color32::from_rgb(255, 180, 60)
            } else {
                match (hand, ring, section) {
                    // Left main — blue palette
                    (0, 0, Section::Main) => Color32::from_rgb(80,  130, 200),
                    (0, 1, Section::Main) => Color32::from_rgb(55,  90,  150),
                    (0, _, Section::Main) => Color32::from_rgb(35,  55,  100),
                    // Right main — teal palette
                    (1, 0, Section::Main) => Color32::from_rgb(60,  180, 150),
                    (1, 1, Section::Main) => Color32::from_rgb(40,  130, 110),
                    (1, _, Section::Main) => Color32::from_rgb(25,  80,  70),
                    // Left thumb — muted purple
                    (0, 0, Section::Thumb) => Color32::from_rgb(100, 70,  140),
                    (0, _, Section::Thumb) => Color32::from_rgb(70,  50,  100),
                    // Right thumb — muted amber
                    (1, 0, Section::Thumb) => Color32::from_rgb(140, 100, 50),
                    (1, _, Section::Thumb) => Color32::from_rgb(100, 70,  35),
                    _                      => Color32::from_rgb(60,  60,  60),
                }
            };

            let stroke_color = if is_selected {
                Color32::from_rgb(255, 200, 80)
            } else {
                Color32::from_rgb(0, 0, 0)
            };

            let verts = LumatoneLayout::hex_vertices(center, r);
            painter.add(Shape::convex_polygon(
                verts.to_vec(),
                fill,
                Stroke::new(if is_selected { 2.5 } else { 1.5 }, stroke_color),
            ));

            // Label: ratio string for main keys if assigned, ring symbol otherwise.
            // Thumb keys always show their ring symbol (no ratio assignment).
            let label = match (section, ratio) {
                (Section::Main, Some((n, d))) => format!("{}:{}", n, d),
                _ => match ring {
                    0 => "●".to_string(),
                    1 => "○".to_string(),
                    _ => "·".to_string(),
                },
            };

            let font_size = if matches!(section, Section::Main) && ratio.is_some() {
                r * 0.32
            } else {
                r * 0.38
            };
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                &label,
                FontId::proportional(font_size),
                Color32::from_rgb(200, 200, 220),
            );
        }

        // --- Edit popup ---
        if self.edit_mode {
            if let Some((sel_hand, sel_index)) = self.selected_key {
                // Find the selected Main key's center for popup placement.
                let sel_center = key_data.iter()
                    .find(|&&(h, i, _, s, _, _)| h == sel_hand && i == sel_index && s == Section::Main)
                    .map(|&(_, _, _, _, c, _)| c);

                let hand_name = if sel_hand == 0 { "Left" } else { "Right" };
                let win_title = format!("Key — {} Hand · #{}", hand_name, sel_index);

                // Position the popup to the right of center; fall back to a fixed spot.
                let anchor_x = sel_center.map(|c| c.x + r * 2.0).unwrap_or(panel_rect.center().x + 40.0);
                let anchor_y = sel_center.map(|c| c.y).unwrap_or(panel_rect.center().y);

                let mut set_clicked = false;
                let mut clear_clicked = false;

                egui::Window::new(&win_title)
                    .id(egui::Id::new("key_edit_popup"))
                    .fixed_pos(egui::pos2(anchor_x, anchor_y))
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label("Enter ratio  (e.g.  3:2)");
                        let te = egui::TextEdit::singleline(&mut self.ratio_input)
                            .desired_width(80.0)
                            .hint_text("n:d");
                        let resp = ui.add(te);
                        // Auto-focus the text field when popup first opens.
                        resp.request_focus();

                        ui.horizontal(|ui| {
                            if ui.button("Set").clicked() {
                                set_clicked = true;
                            }
                            if ui.button("Clear").clicked() {
                                clear_clicked = true;
                            }
                        });

                        if let Some(err) = &self.ratio_error {
                            ui.colored_label(Color32::from_rgb(220, 80, 80), err);
                        }
                    });

                if set_clicked {
                    match parse_ratio(&self.ratio_input) {
                        Ok((n, d)) => {
                            if let Some(k) = self.lumatone.keys.iter_mut()
                                .find(|k| k.section == Section::Main && k.hand == sel_hand && k.index == sel_index)
                            {
                                k.ratio = Some((n, d));
                            }
                            self.ratio_error = None;
                            crate::config::save(&self.lumatone);
                        }
                        Err(msg) => {
                            self.ratio_error = Some(msg);
                        }
                    }
                }

                if clear_clicked {
                    if let Some(k) = self.lumatone.keys.iter_mut()
                        .find(|k| k.section == Section::Main && k.hand == sel_hand && k.index == sel_index)
                    {
                        k.ratio = None;
                    }
                    self.ratio_input.clear();
                    self.ratio_error = None;
                    crate::config::save(&self.lumatone);
                }
            }
        }

        if !self.held_keys.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Encode a Lumatone key's (hand, index, section) as a unique u64 id.
fn lumatone_key_id(hand: u8, index: u8, section: Section) -> u64 {
    let section_bit: u64 = if section == Section::Thumb { 1 << 16 } else { 0 };
    0x8000_0000_u64 | section_bit | ((hand as u64) << 8) | index as u64
}

/// Compute the frequency for a Lumatone key.
/// Center keys (ring 0) always play the fundamental (440 Hz).
/// Other keys play if they have an assigned ratio: freq = 440 * n / d.
/// Returns None if the key has no ratio and is not the center.
fn key_frequency(ring: u8, ratio: Option<(u32, u32)>) -> Option<f32> {
    if ring == 0 {
        return Some(440.0);
    }
    ratio.map(|(n, d)| 440.0 * n as f32 / d as f32)
}

/// Parse a ratio string like "3:2" into (numerator, denominator).
/// Returns an error message string on failure.
fn parse_ratio(s: &str) -> Result<(u32, u32), String> {
    let parts: Vec<&str> = s.trim().splitn(2, ':').collect();
    if parts.len() != 2 {
        return Err("Format must be  n:d  (e.g. 3:2)".into());
    }
    let n = parts[0].trim().parse::<u32>()
        .map_err(|_| "Numerator must be a positive integer".to_string())?;
    let d = parts[1].trim().parse::<u32>()
        .map_err(|_| "Denominator must be a positive integer".to_string())?;
    if n == 0 { return Err("Numerator must be > 0".into()); }
    if d == 0 { return Err("Denominator must be > 0".into()); }
    Ok((n, d))
}
