use std::collections::{HashMap, HashSet};
use std::time::Duration;

use eframe::egui;
use eframe::egui::{Color32, FontId, Pos2, Shape, Stroke};

use crate::audio::AudioEngine;
use crate::keyboard::KeyboardLayout;
use crate::lumatone::{LumatoneLayout, Section, ThumbAction, ALL_THUMB_ACTIONS};

/// Which keyboard layout is displayed in the bottom panel.
#[derive(Clone, Copy, PartialEq)]
pub enum LayoutMode {
    Bosanquet,
    Lumatone,
}

/// How the frequency axis is scaled in the timeline panel.
#[derive(Clone, Copy, PartialEq)]
pub enum TimelineScale {
    Linear,
    Logarithmic,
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
    /// The (hand, index) of the Main key selected for ratio editing.
    selected_key: Option<(u8, u8)>,
    /// Text buffer for the ratio input field (e.g. "3:2").
    ratio_input: String,
    /// Validation error shown below the input field.
    ratio_error: Option<String>,
    /// The (hand, index) of the Thumb key selected for action editing.
    selected_thumb: Option<(u8, u8)>,
    /// Index into ALL_THUMB_ACTIONS for the combo box selection (None = unassigned).
    thumb_action_selection: Option<usize>,
    /// Whether melodic mode is active (false = harmonic).
    melodic_mode: bool,
    /// The current fundamental frequency in Hz. Fixed at 440 in harmonic mode;
    /// updated to the last played note in melodic mode.
    fundamental_hz: f32,
    /// How the frequency axis is scaled in the timeline panel.
    timeline_scale: TimelineScale,
    /// True while waiting for the user to press a physical key to bind to the
    /// currently selected hex key in edit mode.
    awaiting_keyboard_bind: bool,
    /// IDs of Lumatone keys currently held via physical keyboard (separate from
    /// mouse-held keys so the two input paths don't interfere).
    kb_held_keys: HashSet<u64>,
    /// Map of note id → frequency for all currently held notes (used for waveform display).
    active_freqs: HashMap<u64, f32>,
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
            selected_thumb: None,
            thumb_action_selection: None,
            melodic_mode: false,
            fundamental_hz: 440.0,
            timeline_scale: TimelineScale::Logarithmic,
            awaiting_keyboard_bind: false,
            kb_held_keys: HashSet::new(),
            active_freqs: HashMap::new(),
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
        let selected_thumb = &mut self.selected_thumb;
        let melodic_mode = self.melodic_mode;
        let timeline_scale = &mut self.timeline_scale;
        // Collect unique user-assigned ratios from all Main keys.
        let mut assigned_ratios: Vec<(u32, u32)> = self.lumatone.keys.iter()
            .filter(|k| k.section == crate::lumatone::Section::Main)
            .filter_map(|k| k.ratio)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        assigned_ratios.sort_by(|a, b| {
            let fa = a.0 as f32 / a.1 as f32;
            let fb = b.0 as f32 / b.1 as f32;
            fa.partial_cmp(&fb).unwrap()
        });
        // Collect the active frequencies for the waveform display.
        let active_freq_list: Vec<f32> = self.active_freqs.values().copied().collect();
        egui::TopBottomPanel::top("timeline_panel")
            .exact_height(half_height)
            .show(ctx, |ui| {
                render_timeline(ui, current_freq, &assigned_ratios, &active_freq_list, timeline_scale, mode, edit_mode, selected_key, ratio_input, ratio_error, selected_thumb, melodic_mode);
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
    assigned_ratios: &[(u32, u32)],
    active_freqs: &[f32],
    timeline_scale: &mut TimelineScale,
    mode: &mut LayoutMode,
    edit_mode: &mut bool,
    selected_key: &mut Option<(u8, u8)>,
    ratio_input: &mut String,
    ratio_error: &mut Option<String>,
    selected_thumb: &mut Option<(u8, u8)>,
    melodic_mode: bool,
) {
    let rect = ui.available_rect_before_wrap();

    // Dark background — scoped so painter is dropped before ui.put().
    {
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 18, 22));
        // Panel title.
        painter.text(
            egui::pos2(rect.left() + 10.0, rect.top() + 10.0),
            egui::Align2::LEFT_TOP,
            "Harmonic View",
            FontId::proportional(13.0),
            Color32::from_rgb(90, 90, 110),
        );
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
        *selected_thumb = None;
    }

    // --- Timeline scale cycle button (always visible, left of layout button) ---
    {
        let scale_label = match *timeline_scale {
            TimelineScale::Linear      => "Scale: Linear",
            TimelineScale::Logarithmic => "Scale: Log",
        };
        let scale_size = egui::vec2(90.0, 26.0);
        let scale_pos = egui::pos2(btn_pos.x - scale_size.x - 8.0, rect.top() + 10.0);
        let scale_rect = egui::Rect::from_min_size(scale_pos, scale_size);
        if ui.put(
            scale_rect,
            egui::Button::new(egui::RichText::new(scale_label).size(12.0))
                .fill(Color32::from_rgb(30, 45, 40))
                .stroke(Stroke::new(1.0, Color32::from_rgb(80, 160, 120))),
        ).clicked() {
            *timeline_scale = match *timeline_scale {
                TimelineScale::Linear      => TimelineScale::Logarithmic,
                TimelineScale::Logarithmic => TimelineScale::Linear,
            };
        }
    }

    // --- Edit keys button (only shown in Lumatone mode, to its left of scale button) ---
    if *mode == LayoutMode::Lumatone {
        let scale_left = btn_pos.x - 90.0 - 8.0;
        let edit_size = egui::vec2(100.0, 26.0);
        let edit_pos = egui::pos2(scale_left - edit_size.x - 8.0, rect.top() + 10.0);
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
            *selected_thumb = None;
        }
    }

    // Fresh painter for frequency markers.
    let painter = ui.painter();

    // --- Melodic mode indicator (bottom-left of timeline panel) ---
    if *mode == LayoutMode::Lumatone {
        let (indicator, color) = if melodic_mode {
            ("● Melodic", Color32::from_rgb(255, 180, 60))
        } else {
            ("○ Harmonic", Color32::from_rgb(120, 140, 180))
        };
        painter.text(
            egui::pos2(rect.left() + 10.0, rect.bottom() - 14.0),
            egui::Align2::LEFT_BOTTOM,
            indicator,
            FontId::proportional(12.0),
            color,
        );
    }

    // --- Frequency visualizer ---
    // Split the panel: top portion for ratio markers, bottom portion for waveform.
    let wave_height = (rect.height() * 0.52).max(60.0);
    let marker_bottom = rect.bottom() - wave_height;
    let wave_top = marker_bottom;

    let Some(hz) = freq else {
        painter.text(
            egui::pos2(rect.center().x, (rect.top() + marker_bottom) * 0.5),
            egui::Align2::CENTER_CENTER,
            "play a note",
            FontId::proportional(14.0),
            Color32::from_rgb(80, 80, 90),
        );
        // Draw empty waveform area divider.
        painter.line_segment(
            [Pos2::new(rect.left(), wave_top), Pos2::new(rect.right(), wave_top)],
            Stroke::new(1.0, Color32::from_rgb(40, 40, 55)),
        );
        return;
    };

    let min_freq = hz / 2.0;
    let max_freq = hz * 2.0;

    // Build markers from user-assigned ratios. Always include 1:1, 1:2, 2:1 as anchors.
    struct Marker {
        ratio_label: String,
        frequency: f32,
    }

    let mut markers: Vec<Marker> = vec![
        Marker { ratio_label: "1:2".into(), frequency: hz / 2.0 },
        Marker { ratio_label: "1:1".into(), frequency: hz },
        Marker { ratio_label: "2:1".into(), frequency: hz * 2.0 },
    ];
    for &(n, d) in assigned_ratios {
        let frequency = hz * n as f32 / d as f32;
        // Only show if within the visible 1:2 – 2:1 range and not already an anchor.
        if frequency >= min_freq && frequency <= max_freq {
            let label = format!("{}:{}", n, d);
            if !matches!(label.as_str(), "1:1" | "1:2" | "2:1") {
                markers.push(Marker { ratio_label: label, frequency });
            }
        }
    }

    let line_top    = rect.top() + 4.0;
    let line_bottom = marker_bottom - 4.0;
    let label_y     = rect.top() + 10.0;
    let ratio_y     = rect.top() + 28.0;

    // Inset the usable drawing area so the edge labels stay readable.
    let pad = 36.0_f32;
    let draw_left  = rect.left()  + pad;
    let draw_width = rect.width() - pad * 2.0;

    // Map a frequency to a [0,1] position along the timeline axis.
    // Log: equal pitch-distance = equal visual distance (octave-correct).
    // Linear: proportional to raw Hz.
    let freq_to_t = |f: f32| -> f32 {
        match *timeline_scale {
            TimelineScale::Logarithmic => {
                (f / min_freq).log2() / (max_freq / min_freq).log2()
            }
            TimelineScale::Linear => {
                (f - min_freq) / (max_freq - min_freq)
            }
        }
    };

    for m in &markers {
        let t = freq_to_t(m.frequency);
        let x = draw_left + draw_width * t;

        // Edge anchors: align text to their respective edge so it stays fully visible.
        let text_align = if t <= 0.0 {
            egui::Align2::LEFT_TOP
        } else if t >= 1.0 {
            egui::Align2::RIGHT_TOP
        } else {
            egui::Align2::CENTER_TOP
        };

        painter.line_segment(
            [Pos2::new(x, line_top), Pos2::new(x, line_bottom)],
            Stroke::new(1.5, Color32::from_rgb(100, 100, 130)),
        );

        painter.text(
            Pos2::new(x, label_y),
            text_align,
            format!("{:.2} Hz", m.frequency),
            FontId::proportional(13.0),
            Color32::from_rgb(220, 220, 240),
        );

        painter.text(
            Pos2::new(x, ratio_y),
            text_align,
            &m.ratio_label,
            FontId::proportional(12.0),
            Color32::from_rgb(160, 200, 255),
        );
    }

    // --- Waveform display ---
    // Divider between marker area and wave area.
    painter.line_segment(
        [Pos2::new(rect.left(), wave_top), Pos2::new(rect.right(), wave_top)],
        Stroke::new(1.0, Color32::from_rgb(40, 40, 55)),
    );

    let wave_center_y = wave_top + wave_height * 0.5;
    let wave_amplitude = wave_height * 0.42;

    // Draw the 1:1 center line (fundamental axis).
    painter.line_segment(
        [Pos2::new(rect.left() + pad, wave_center_y), Pos2::new(rect.right() - pad, wave_center_y)],
        Stroke::new(1.0, Color32::from_rgb(60, 60, 80)),
    );

    // Build the combined waveform. We sample over two full periods of the fundamental.
    // Each active frequency contributes a sine wave at its ratio relative to fundamental.
    let num_points = 512usize;
    let wave_draw_left  = rect.left()  + pad;
    let wave_draw_width = rect.width() - pad * 2.0;

    // Use the held frequencies; fall back to just the current note if none held yet.
    let freqs_to_draw: Vec<f32> = if !active_freqs.is_empty() {
        active_freqs.to_vec()
    } else {
        vec![hz]
    };

    // Time window: two periods of the fundamental (440 Hz reference for display stability).
    // We use the fundamental hz for the window so the 1:1 wave always shows cleanly.
    let display_period = 1.0 / hz;
    let t_total = display_period * 2.0;

    let points: Vec<Pos2> = (0..num_points).map(|i| {
        let t = i as f32 / (num_points - 1) as f32 * t_total;
        let sample: f32 = freqs_to_draw.iter()
            .map(|&f| (2.0 * std::f32::consts::PI * f * t).sin())
            .sum::<f32>()
            / freqs_to_draw.len() as f32;
        let x = wave_draw_left + wave_draw_width * (i as f32 / (num_points - 1) as f32);
        let y = wave_center_y - sample * wave_amplitude;
        Pos2::new(x, y)
    }).collect();

    // Draw the waveform as a polyline.
    painter.add(Shape::line(
        points,
        Stroke::new(1.5, Color32::from_rgb(100, 200, 160)),
    ));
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
                    self.active_freqs.insert(id, freq);
                    self.pressed_key_id = Some(id);
                    self.current_freq = Some(freq);
                }
            }
        }

        if btn_released {
            if let Some(id) = self.pressed_key_id.take() {
                self.audio.stop_note(id);
                self.held_keys.remove(&id);
                self.active_freqs.remove(&id);
            }
        }

        if !btn_down && !self.held_keys.is_empty() {
            for id in self.held_keys.drain() {
                self.audio.stop_note(id);
                self.active_freqs.remove(&id);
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

        // Collect physical keyboard events for this frame.
        let kb_events: Vec<(egui::Key, bool)> = ctx.input(|i| {
            i.events.iter().filter_map(|e| {
                if let egui::Event::Key { key, pressed, .. } = e {
                    Some((*key, *pressed))
                } else {
                    None
                }
            }).collect()
        });

        // Stop all keyboard-held notes when the window loses focus to prevent stuck notes.
        let lost_focus = ctx.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false)))
        });
        if lost_focus {
            for id in self.kb_held_keys.drain() {
                self.audio.stop_note(id);
            }
        }

        if self.edit_mode {
            // In edit mode: clicking a Main key opens ratio editor,
            // clicking a Thumb key opens action editor.
            if btn_pressed && !pointer_over_ui {
                if let Some(pos) = mouse_pos {
                    if let Some(k) = self.lumatone.key_at(pos) {
                        match k.section {
                            Section::Main => {
                                self.ratio_input = k.ratio
                                    .map(|(n, d)| format!("{}:{}", n, d))
                                    .unwrap_or_default();
                                self.ratio_error = None;
                                self.selected_key = Some((k.hand, k.index));
                                self.selected_thumb = None;
                                self.awaiting_keyboard_bind = false;
                            }
                            Section::Thumb => {
                                self.thumb_action_selection = k.action
                                    .and_then(|a| ALL_THUMB_ACTIONS.iter().position(|&x| x == a));
                                self.selected_thumb = Some((k.hand, k.index));
                                self.selected_key = None;
                                self.ratio_input.clear();
                                self.ratio_error = None;
                                self.awaiting_keyboard_bind = false;
                            }
                        }
                    }
                }
            }

            // Bind-capture: intercept the next physical key press and assign it
            // to the currently selected hex key.
            if self.awaiting_keyboard_bind {
                for &(key, pressed) in &kb_events {
                    if !pressed { continue; }
                    match key {
                        egui::Key::Escape => {
                            self.awaiting_keyboard_bind = false;
                        }
                        egui::Key::Backspace | egui::Key::Delete => {
                            // Clear any binding that points to the selected key.
                            let sel = self.selected_key.map(|(h, i)| (h, i, Section::Main))
                                .or_else(|| self.selected_thumb.map(|(h, i)| (h, i, Section::Thumb)));
                            if let Some((sh, si, ss)) = sel {
                                self.lumatone.keyboard_map.retain(|_, &mut (h, i, s)| {
                                    !(h == sh && i == si && s == ss)
                                });
                                crate::config::save(&self.lumatone);
                            }
                            self.awaiting_keyboard_bind = false;
                        }
                        _ => {
                            let sel = self.selected_key.map(|(h, i)| (h, i, Section::Main))
                                .or_else(|| self.selected_thumb.map(|(h, i)| (h, i, Section::Thumb)));
                            if let Some((sh, si, ss)) = sel {
                                // A physical key maps to exactly one hex key — remove stale entries.
                                self.lumatone.keyboard_map.remove(&key);
                                self.lumatone.keyboard_map.retain(|_, &mut (h, i, s)| {
                                    !(h == sh && i == si && s == ss)
                                });
                                self.lumatone.keyboard_map.insert(key, (sh, si, ss));
                                crate::config::save(&self.lumatone);
                            }
                            self.awaiting_keyboard_bind = false;
                        }
                    }
                    break; // handle only the first key-down event
                }
            }
        } else {
            // Normal play mode — mouse input.
            if btn_pressed && !pointer_over_ui {
                if let Some(pos) = mouse_pos {
                    if let Some(k) = self.lumatone.key_at(pos) {
                        match k.section {
                            Section::Main => {
                                let freq = key_frequency(k.ring, k.ratio, self.fundamental_hz);
                                if let Some(freq) = freq {
                                    let id = lumatone_key_id(k.hand, k.index, k.section);
                                    self.audio.start_note(id, freq);
                                    self.held_keys.insert(id);
                                    self.active_freqs.insert(id, freq);
                                    self.pressed_key_id = Some(id);
                                    self.current_freq = Some(freq);
                                    // In melodic mode, the played frequency becomes the new fundamental.
                                    if self.melodic_mode {
                                        self.fundamental_hz = freq;
                                    }
                                }
                            }
                            Section::Thumb => {
                                if let Some(action) = k.action {
                                    match action {
                                        ThumbAction::MelodicModeToggle => {
                                            self.melodic_mode = !self.melodic_mode;
                                            if !self.melodic_mode {
                                                self.fundamental_hz = 440.0;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if btn_released {
                if let Some(id) = self.pressed_key_id.take() {
                    self.audio.stop_note(id);
                    self.held_keys.remove(&id);
                    self.active_freqs.remove(&id);
                }
            }

            if !btn_down && !self.held_keys.is_empty() {
                for id in self.held_keys.drain() {
                    self.audio.stop_note(id);
                    self.active_freqs.remove(&id);
                }
                self.pressed_key_id = None;
            }

            // Normal play mode — keyboard input.
            for &(key, pressed) in &kb_events {
                if let Some(&(hand, index, section)) = self.lumatone.keyboard_map.get(&key) {
                    let id = lumatone_key_id(hand, index, section);
                    if pressed {
                        match section {
                            Section::Main => {
                                if let Some(k) = self.lumatone.keys.iter()
                                    .find(|k| k.hand == hand && k.index == index && k.section == Section::Main)
                                {
                                    if let Some(freq) = key_frequency(k.ring, k.ratio, self.fundamental_hz) {
                                        self.audio.start_note(id, freq);
                                        self.kb_held_keys.insert(id);
                                        self.active_freqs.insert(id, freq);
                                        self.current_freq = Some(freq);
                                        if self.melodic_mode {
                                            self.fundamental_hz = freq;
                                        }
                                    }
                                }
                            }
                            Section::Thumb => {
                                if let Some(k) = self.lumatone.keys.iter()
                                    .find(|k| k.hand == hand && k.index == index && k.section == Section::Thumb)
                                {
                                    if let Some(action) = k.action {
                                        match action {
                                            ThumbAction::MelodicModeToggle => {
                                                self.melodic_mode = !self.melodic_mode;
                                                if !self.melodic_mode {
                                                    self.fundamental_hz = 440.0;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        self.audio.stop_note(id);
                        self.kb_held_keys.remove(&id);
                        self.active_freqs.remove(&id);
                    }
                }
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

        // Collect key data before borrowing self mutably for the popups.
        let key_data: Vec<(u8, u8, u8, Section, Pos2, Option<(u32, u32)>, Option<ThumbAction>)> = self.lumatone.keys.iter()
            .map(|k| (k.hand, k.index, k.ring, k.section, k.center, k.ratio, k.action))
            .collect();

        // --- Draw keys ---
        for &(hand, index, ring, section, center, ratio, action) in &key_data {
            let id = lumatone_key_id(hand, index, section);
            let is_held = self.held_keys.contains(&id) || self.kb_held_keys.contains(&id);
            let is_selected = self.edit_mode && match section {
                Section::Main  => self.selected_key   == Some((hand, index)),
                Section::Thumb => self.selected_thumb == Some((hand, index)),
            };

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

            // Label: ratio for main keys, action name for thumb keys, ring symbol if unassigned.
            let ring_symbol = match ring { 0 => "●", 1 => "○", _ => "·" };
            let (label, font_size) = match section {
                Section::Main => match ratio {
                    Some((n, d)) => (format!("{}:{}", n, d), r * 0.32),
                    None         => (ring_symbol.to_string(), r * 0.38),
                },
                Section::Thumb => match action {
                    Some(a) => (a.label().to_string(), r * 0.22),
                    None    => (ring_symbol.to_string(), r * 0.38),
                },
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
                    .find(|&&(h, i, _, s, _, _, _)| h == sel_hand && i == sel_index && s == Section::Main)
                    .map(|&(_, _, _, _, c, _, _)| c);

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
                        // Auto-focus the text field when popup first opens,
                        // but not while waiting for a key bind (would swallow events).
                        if !self.awaiting_keyboard_bind {
                            resp.request_focus();
                        }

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

                        ui.separator();

                        // Keyboard binding.
                        let bound_key = self.lumatone.bound_key(sel_hand, sel_index, Section::Main);
                        let binding_label = bound_key
                            .map(|k| format!("Key: {:?}", k))
                            .unwrap_or_else(|| "No key bound".to_string());
                        ui.label(binding_label);

                        if self.awaiting_keyboard_bind {
                            ui.colored_label(
                                Color32::from_rgb(255, 200, 60),
                                "Press a key…  (Esc = cancel,  Del = clear)",
                            );
                            ctx.request_repaint();
                        } else if ui.button("Bind key…").clicked() {
                            self.awaiting_keyboard_bind = true;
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

            // --- Thumb edit popup ---
            if let Some((sel_hand, sel_index)) = self.selected_thumb {
                let sel_center = key_data.iter()
                    .find(|&&(h, i, _, s, _, _, _)| h == sel_hand && i == sel_index && s == Section::Thumb)
                    .map(|&(_, _, _, _, c, _, _)| c);

                let hand_name = if sel_hand == 0 { "Left" } else { "Right" };
                let win_title = format!("Thumb — {} · #{}", hand_name, sel_index);

                let anchor_x = sel_center.map(|c| c.x + r * 2.0).unwrap_or(panel_rect.center().x + 40.0);
                let anchor_y = sel_center.map(|c| c.y).unwrap_or(panel_rect.center().y);

                let mut set_clicked = false;
                let mut clear_clicked = false;

                egui::Window::new(&win_title)
                    .id(egui::Id::new("thumb_edit_popup"))
                    .fixed_pos(egui::pos2(anchor_x, anchor_y))
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label("Assign action:");

                        let current_label = self.thumb_action_selection
                            .map(|i| ALL_THUMB_ACTIONS[i].label())
                            .unwrap_or("None (unassigned)");

                        egui::ComboBox::from_id_salt("thumb_action_combo")
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                if ui.selectable_value(
                                    &mut self.thumb_action_selection,
                                    None,
                                    "None (unassigned)",
                                ).clicked() {}

                                for (i, action) in ALL_THUMB_ACTIONS.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut self.thumb_action_selection,
                                        Some(i),
                                        action.label(),
                                    );
                                }
                            });

                        ui.horizontal(|ui| {
                            if ui.button("Set").clicked() {
                                set_clicked = true;
                            }
                            if ui.button("Clear").clicked() {
                                clear_clicked = true;
                            }
                        });

                        ui.separator();

                        // Keyboard binding.
                        let bound_key = self.lumatone.bound_key(sel_hand, sel_index, Section::Thumb);
                        let binding_label = bound_key
                            .map(|k| format!("Key: {:?}", k))
                            .unwrap_or_else(|| "No key bound".to_string());
                        ui.label(binding_label);

                        if self.awaiting_keyboard_bind {
                            ui.colored_label(
                                Color32::from_rgb(255, 200, 60),
                                "Press a key…  (Esc = cancel,  Del = clear)",
                            );
                            ctx.request_repaint();
                        } else if ui.button("Bind key…").clicked() {
                            self.awaiting_keyboard_bind = true;
                        }
                    });

                if set_clicked {
                    let new_action = self.thumb_action_selection
                        .map(|i| ALL_THUMB_ACTIONS[i]);
                    if let Some(k) = self.lumatone.keys.iter_mut()
                        .find(|k| k.section == Section::Thumb && k.hand == sel_hand && k.index == sel_index)
                    {
                        k.action = new_action;
                    }
                    crate::config::save(&self.lumatone);
                }

                if clear_clicked {
                    if let Some(k) = self.lumatone.keys.iter_mut()
                        .find(|k| k.section == Section::Thumb && k.hand == sel_hand && k.index == sel_index)
                    {
                        k.action = None;
                    }
                    self.thumb_action_selection = None;
                    crate::config::save(&self.lumatone);
                }
            }
        }

        if !self.held_keys.is_empty() || !self.kb_held_keys.is_empty() {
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

/// Compute the frequency for a Lumatone key relative to the current fundamental.
/// Center keys (ring 0) always play the fundamental.
/// Other keys play their assigned ratio × fundamental; unassigned keys are silent.
fn key_frequency(ring: u8, ratio: Option<(u32, u32)>, fundamental: f32) -> Option<f32> {
    if ring == 0 {
        return Some(fundamental);
    }
    ratio.map(|(n, d)| fundamental * n as f32 / d as f32)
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
