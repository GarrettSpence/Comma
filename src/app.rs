use std::collections::{HashMap, HashSet};
use std::time::Duration;

use eframe::egui;
use eframe::egui::{Color32, FontId, Pos2, Shape, Stroke};

use crate::audio::AudioEngine;
use crate::hexlander::{HexlanderLayout, PhysicalKey, Section, ThumbAction, ALL_THUMB_ACTIONS};
use crate::keyboard::KeyboardLayout;

/// Which keyboard layout is displayed in the bottom panel.
#[derive(Clone, Copy, PartialEq)]
pub enum LayoutMode {
    Bosanquet,
    Hexlander,
}

/// How the frequency axis is scaled in the timeline panel.
#[derive(Clone, Copy, PartialEq)]
pub enum TimelineScale {
    Linear,
    Logarithmic,
}

/// Which EDO grid to overlay on the timeline marker area.
#[derive(Clone, Copy, PartialEq)]
pub enum EdoOverlay {
    None,
    Edo12,
    Edo31,
}

/// The frequency range shown by the piano/EDO overlay on the timeline.
#[derive(Clone, Copy, PartialEq)]
pub enum PianoRange {
    /// One octave below and above the current fundamental (default).
    OneOctave,
    /// Full 88-key piano range: A0 (27.5 Hz) through C8 (4186.0 Hz).
    FullPiano,
    /// From the lowest to the highest assigned ratio, relative to the current fundamental.
    RatioRange,
    /// From the lowest to the highest ratio across all currently held notes.
    HeldRange,
}

/// Which polyphonic relationship display is active in the wave area / timeline.
#[derive(Clone, Copy, PartialEq)]
pub enum HarmonyDisplay {
    None,
    ActiveMarkers, // Option 1: orange ticks for held notes on the frequency axis
    OvertonePanel, // Option 2: harmonic partial bars per voice (replaces waveform)
    IntervalHud,   // Option 3: pairwise interval ratios in a HUD
    Lattice,       // Option 4: prime lattice (stub — coming soon)
    BeatFrequency, // Option 5: beat Hz + consonance score HUD
}

pub struct CommaApp {
    pub layout: KeyboardLayout,
    pub hexlander: HexlanderLayout,
    pub audio: AudioEngine,
    pub mode: LayoutMode,
    /// IDs of keys currently held down.
    held_keys: HashSet<u64>,
    /// ID of the key the pointer was pressing last frame (for release detection).
    pressed_key_id: Option<u64>,
    /// Frequency of the most recently pressed key, shown in the timeline panel.
    current_freq: Option<f32>,
    /// Whether the Hexlander layout is in key-mapping edit mode.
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
    /// Which EDO grid to overlay on the timeline marker area.
    edo_overlay: EdoOverlay,
    /// The frequency range shown by the piano/EDO overlay.
    piano_range: PianoRange,
    /// Which polyphonic relationship display is active.
    harmony_display: HarmonyDisplay,
    /// True while waiting for the user to press a physical key to bind to the
    /// currently selected hex key in edit mode.
    awaiting_keyboard_bind: bool,
    /// IDs of Hexlander keys currently held via physical keyboard (separate from
    /// mouse-held keys so the two input paths don't interfere).
    kb_held_keys: HashSet<u64>,
    /// Map of note id → frequency for all currently held notes (used for waveform display).
    active_freqs: HashMap<u64, f32>,
    /// True while a FundamentalLock thumb key is held. Inverts the effective melodic/harmonic
    /// behaviour for as long as it is held: in melodic mode the fundamental is frozen; in
    /// harmonic mode the fundamental tracks played notes.
    fundamental_lock_held: bool,
    /// Modifier state from the previous frame, used to detect press/release edges for
    /// Shift/Ctrl/Alt which egui does not expose as Key events.
    prev_modifiers: egui::Modifiers,
}

impl CommaApp {
    pub fn new(layout: KeyboardLayout, audio: AudioEngine) -> Self {
        let hex_radius = layout.hex_radius;
        let mut hexlander = HexlanderLayout::new(hex_radius);
        crate::config::load(&mut hexlander);
        CommaApp {
            layout,
            hexlander,
            audio,
            mode: LayoutMode::Hexlander,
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
            edo_overlay: EdoOverlay::None,
            piano_range: PianoRange::OneOctave,
            awaiting_keyboard_bind: false,
            kb_held_keys: HashSet::new(),
            active_freqs: HashMap::new(),
            harmony_display: HarmonyDisplay::None,
            fundamental_lock_held: false,
            prev_modifiers: egui::Modifiers::default(),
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
        let fundamental_lock_held = self.fundamental_lock_held;
        let timeline_scale = &mut self.timeline_scale;
        let edo_overlay = &mut self.edo_overlay;
        let piano_range = &mut self.piano_range;
        let harmony_display = &mut self.harmony_display;
        // Collect unique user-assigned ratios from all Main keys.
        let mut assigned_ratios: Vec<(u32, u32)> = self
            .hexlander
            .keys
            .iter()
            .filter(|k| k.section == crate::hexlander::Section::Main)
            .filter_map(|k| k.ratio)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        assigned_ratios.sort_by(|a, b| {
            let fa = a.0 as f32 / a.1 as f32;
            let fb = b.0 as f32 / b.1 as f32;
            fa.partial_cmp(&fb).unwrap()
        });
        // Collect the active frequencies with hand info for the timeline display.
        // Hand is encoded in the note ID: bits 8-15 hold the hand index (0=left, 1=right).
        // IDs >= 0x8000_0000 are Hexlander keys; lower IDs are Bosanquet (hand=2=unknown).
        let active_freq_list: Vec<(f32, u8)> = self
            .active_freqs
            .iter()
            .map(|(&id, &freq)| {
                let hand = if id >= 0x8000_0000 {
                    ((id >> 8) & 0xFF) as u8 // 0 = left, 1 = right
                } else {
                    2 // Bosanquet — no hand distinction
                };
                (freq, hand)
            })
            .collect();
        egui::TopBottomPanel::top("timeline_panel")
            .exact_height(half_height)
            .show(ctx, |ui| {
                render_timeline(
                    ui,
                    current_freq,
                    &assigned_ratios,
                    &active_freq_list,
                    timeline_scale,
                    edo_overlay,
                    piano_range,
                    harmony_display,
                    mode,
                    edit_mode,
                    selected_key,
                    ratio_input,
                    ratio_error,
                    selected_thumb,
                    melodic_mode,
                    fundamental_lock_held,
                );
            });

        // Bottom half — the active keyboard layout.
        egui::CentralPanel::default().show(ctx, |ui| match self.mode {
            LayoutMode::Bosanquet => self.render_bosanquet(ui, ctx),
            LayoutMode::Hexlander => self.render_hexlander(ui, ctx),
        });
    }
}

/// Find the simplest rational approximation `(p, q)` for `target` such that
/// `|p/q - target| / target < rel_tolerance`.  Uses the mediants (binary search
/// on the Stern-Brocot tree) algorithm with a denominator cap so it terminates quickly.
fn best_rational(target: f32, rel_tolerance: f32, max_denom: u32) -> (u32, u32) {
    // Bracket with [lo_p/lo_q, hi_p/hi_q] and bisect via mediants.
    let (mut lo_p, mut lo_q) = (target.floor() as u32, 1u32);
    let (mut hi_p, mut hi_q) = (lo_p + 1, 1u32);
    loop {
        let med_p = lo_p + hi_p;
        let med_q = lo_q + hi_q;
        if med_q > max_denom {
            // Can't refine further; pick whichever bound is closer.
            let lo_err = (lo_p as f32 / lo_q as f32 - target).abs();
            let hi_err = (hi_p as f32 / hi_q as f32 - target).abs();
            return if lo_err <= hi_err {
                (lo_p, lo_q)
            } else {
                (hi_p, hi_q)
            };
        }
        let med_val = med_p as f32 / med_q as f32;
        if (med_val - target).abs() / target < rel_tolerance {
            return (med_p, med_q);
        }
        if med_val < target {
            lo_p = med_p;
            lo_q = med_q;
        } else {
            hi_p = med_p;
            hi_q = med_q;
        }
    }
}

/// Draw the hz/ratio visualizer in the top panel, plus layout and edit toggles.
#[allow(clippy::too_many_arguments)]
fn render_timeline(
    ui: &mut egui::Ui,
    freq: Option<f32>,
    assigned_ratios: &[(u32, u32)],
    active_freqs: &[(f32, u8)], // (frequency, hand): 0=left, 1=right, 2=Bosanquet
    timeline_scale: &mut TimelineScale,
    edo_overlay: &mut EdoOverlay,
    piano_range: &mut PianoRange,
    harmony_display: &mut HarmonyDisplay,
    mode: &mut LayoutMode,
    edit_mode: &mut bool,
    selected_key: &mut Option<(u8, u8)>,
    ratio_input: &mut String,
    ratio_error: &mut Option<String>,
    selected_thumb: &mut Option<(u8, u8)>,
    melodic_mode: bool,
    fundamental_lock_held: bool,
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
        LayoutMode::Bosanquet => "Hexlander layout",
        LayoutMode::Hexlander => "Bosanquet layout",
    };

    if ui
        .put(
            btn_rect,
            egui::Button::new(egui::RichText::new(layout_label).size(12.0))
                .fill(Color32::from_rgb(40, 40, 55))
                .stroke(Stroke::new(1.0, Color32::from_rgb(100, 100, 160))),
        )
        .clicked()
    {
        *mode = match *mode {
            LayoutMode::Bosanquet => LayoutMode::Hexlander,
            LayoutMode::Hexlander => LayoutMode::Bosanquet,
        };
        // Leave edit mode when switching layouts.
        *edit_mode = false;
        *selected_key = None;
        ratio_input.clear();
        *ratio_error = None;
        *selected_thumb = None;
    }

    // --- Timeline scale cycle button (always visible, left of layout button) ---
    let scale_right = btn_pos.x;
    {
        let scale_label = match *timeline_scale {
            TimelineScale::Linear => "Scale: Linear",
            TimelineScale::Logarithmic => "Scale: Log",
        };
        let scale_size = egui::vec2(90.0, 26.0);
        let scale_pos = egui::pos2(scale_right - scale_size.x - 8.0, rect.top() + 10.0);
        let scale_rect = egui::Rect::from_min_size(scale_pos, scale_size);
        if ui
            .put(
                scale_rect,
                egui::Button::new(egui::RichText::new(scale_label).size(12.0))
                    .fill(Color32::from_rgb(30, 45, 40))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(80, 160, 120))),
            )
            .clicked()
        {
            *timeline_scale = match *timeline_scale {
                TimelineScale::Linear => TimelineScale::Logarithmic,
                TimelineScale::Logarithmic => TimelineScale::Linear,
            };
        }
    }

    // --- Piano range cycle button (left of EDO button) ---
    let range_right = scale_right - 90.0 - 8.0;
    {
        let range_label = match *piano_range {
            PianoRange::OneOctave => "Range: Oct",
            PianoRange::FullPiano => "Range: 88",
            PianoRange::RatioRange => "Range: Ratios",
            PianoRange::HeldRange => "Range: Held",
        };
        let range_active = *piano_range != PianoRange::OneOctave;
        let range_size = egui::vec2(100.0, 26.0);
        let range_pos = egui::pos2(range_right - range_size.x, rect.top() + 10.0);
        let range_rect = egui::Rect::from_min_size(range_pos, range_size);
        if ui
            .put(
                range_rect,
                egui::Button::new(egui::RichText::new(range_label).size(12.0))
                    .fill(if range_active {
                        Color32::from_rgb(35, 35, 55)
                    } else {
                        Color32::from_rgb(25, 25, 35)
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if range_active {
                            Color32::from_rgb(140, 140, 200)
                        } else {
                            Color32::from_rgb(70, 70, 100)
                        },
                    )),
            )
            .clicked()
        {
            *piano_range = match *piano_range {
                PianoRange::OneOctave => PianoRange::FullPiano,
                PianoRange::FullPiano => PianoRange::RatioRange,
                PianoRange::RatioRange => PianoRange::HeldRange,
                PianoRange::HeldRange => PianoRange::OneOctave,
            };
        }
    }

    // --- EDO overlay cycle button (left of range button) ---
    // In Hexlander mode the Edit button sits further left; EDO stays in its fixed slot.
    let edo_right = range_right - 100.0 - 8.0;
    {
        let edo_label = match *edo_overlay {
            EdoOverlay::None => "EDO: Off",
            EdoOverlay::Edo12 => "EDO: 12",
            EdoOverlay::Edo31 => "EDO: 31",
        };
        let edo_size = egui::vec2(80.0, 26.0);
        let edo_pos = egui::pos2(edo_right - edo_size.x, rect.top() + 10.0);
        let edo_rect = egui::Rect::from_min_size(edo_pos, edo_size);
        let edo_active = *edo_overlay != EdoOverlay::None;
        if ui
            .put(
                edo_rect,
                egui::Button::new(egui::RichText::new(edo_label).size(12.0))
                    .fill(if edo_active {
                        Color32::from_rgb(35, 35, 55)
                    } else {
                        Color32::from_rgb(25, 25, 35)
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if edo_active {
                            Color32::from_rgb(140, 140, 200)
                        } else {
                            Color32::from_rgb(70, 70, 100)
                        },
                    )),
            )
            .clicked()
        {
            *edo_overlay = match *edo_overlay {
                EdoOverlay::None => EdoOverlay::Edo12,
                EdoOverlay::Edo12 => EdoOverlay::Edo31,
                EdoOverlay::Edo31 => EdoOverlay::None,
            };
        }
    }

    // --- Harmony display cycle button (left of EDO button) ---
    let harmony_right = edo_right - 80.0 - 8.0;
    {
        let harmony_label = match *harmony_display {
            HarmonyDisplay::None => "Harmony: Off",
            HarmonyDisplay::ActiveMarkers => "Harmony: Marks",
            HarmonyDisplay::OvertonePanel => "Harmony: Parts",
            HarmonyDisplay::IntervalHud => "Harmony: Intv",
            HarmonyDisplay::Lattice => "Harmony: Latt",
            HarmonyDisplay::BeatFrequency => "Harmony: Beat",
        };
        let harm_size = egui::vec2(115.0, 26.0);
        let harm_pos = egui::pos2(harmony_right - harm_size.x, rect.top() + 10.0);
        let harm_rect = egui::Rect::from_min_size(harm_pos, harm_size);
        let harm_active = *harmony_display != HarmonyDisplay::None;
        if ui
            .put(
                harm_rect,
                egui::Button::new(egui::RichText::new(harmony_label).size(12.0))
                    .fill(if harm_active {
                        Color32::from_rgb(30, 45, 35)
                    } else {
                        Color32::from_rgb(22, 30, 25)
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if harm_active {
                            Color32::from_rgb(80, 200, 120)
                        } else {
                            Color32::from_rgb(50, 100, 70)
                        },
                    )),
            )
            .clicked()
        {
            *harmony_display = match *harmony_display {
                HarmonyDisplay::None => HarmonyDisplay::ActiveMarkers,
                HarmonyDisplay::ActiveMarkers => HarmonyDisplay::OvertonePanel,
                HarmonyDisplay::OvertonePanel => HarmonyDisplay::IntervalHud,
                HarmonyDisplay::IntervalHud => HarmonyDisplay::Lattice,
                HarmonyDisplay::Lattice => HarmonyDisplay::BeatFrequency,
                HarmonyDisplay::BeatFrequency => HarmonyDisplay::None,
            };
        }
    }

    // --- Edit keys button (only shown in Hexlander mode, left of Harmony button) ---
    if *mode == LayoutMode::Hexlander {
        let edit_size = egui::vec2(100.0, 26.0);
        let edit_pos = egui::pos2(harmony_right - 115.0 - 8.0 - edit_size.x, rect.top() + 10.0);
        let edit_rect = egui::Rect::from_min_size(edit_pos, edit_size);

        let edit_label = if *edit_mode {
            "Done editing"
        } else {
            "Edit keys"
        };
        let edit_fill = if *edit_mode {
            Color32::from_rgb(80, 50, 20)
        } else {
            Color32::from_rgb(40, 40, 55)
        };

        if ui
            .put(
                edit_rect,
                egui::Button::new(egui::RichText::new(edit_label).size(12.0))
                    .fill(edit_fill)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(180, 130, 60))),
            )
            .clicked()
        {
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
    if *mode == LayoutMode::Hexlander {
        // effective_melodic = melodic_mode XOR fundamental_lock_held
        let effective_melodic = melodic_mode ^ fundamental_lock_held;
        let (indicator, color) = if effective_melodic {
            if fundamental_lock_held {
                ("● Melodic [lock]", Color32::from_rgb(180, 255, 120))
            } else {
                ("● Melodic", Color32::from_rgb(255, 180, 60))
            }
        } else if fundamental_lock_held {
            ("◌ Harmonic [lock]", Color32::from_rgb(160, 200, 255))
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
            [
                Pos2::new(rect.left(), wave_top),
                Pos2::new(rect.right(), wave_top),
            ],
            Stroke::new(1.0, Color32::from_rgb(40, 40, 55)),
        );
        return;
    };

    // Minimum span of a perfect fifth (3:2) to prevent the piano from collapsing
    // to a sliver when the ratio range or held range is very narrow.
    let min_span_ratio = 3.0_f32 / 2.0_f32;

    let (min_freq, max_freq) = match *piano_range {
        PianoRange::OneOctave => (hz / 2.0, hz * 2.0),

        PianoRange::FullPiano => (27.5_f32, 4186.0_f32),

        PianoRange::RatioRange => {
            if assigned_ratios.is_empty() {
                (hz / 2.0, hz * 2.0)
            } else {
                let lo_ratio = assigned_ratios
                    .first()
                    .map(|&(n, d)| n as f32 / d as f32)
                    .unwrap_or(0.5);
                let hi_ratio = assigned_ratios
                    .last()
                    .map(|&(n, d)| n as f32 / d as f32)
                    .unwrap_or(2.0);
                let lo = hz * lo_ratio;
                let hi = hz * hi_ratio;
                // Ensure minimum span centered on hz.
                if hi / lo < min_span_ratio {
                    let center = (lo * hi).sqrt();
                    (
                        center / min_span_ratio.sqrt(),
                        center * min_span_ratio.sqrt(),
                    )
                } else {
                    (lo, hi)
                }
            }
        }

        PianoRange::HeldRange => {
            if active_freqs.is_empty() {
                (hz / 2.0, hz * 2.0)
            } else {
                // Find the lowest and highest frequency across all held notes,
                // then extend by the full ratio range from each endpoint.
                let lo_ratio = assigned_ratios
                    .first()
                    .map(|&(n, d)| n as f32 / d as f32)
                    .unwrap_or(0.5);
                let hi_ratio = assigned_ratios
                    .last()
                    .map(|&(n, d)| n as f32 / d as f32)
                    .unwrap_or(2.0);
                let min_held = active_freqs
                    .iter()
                    .map(|&(f, _)| f)
                    .fold(f32::INFINITY, f32::min);
                let max_held = active_freqs
                    .iter()
                    .map(|&(f, _)| f)
                    .fold(f32::NEG_INFINITY, f32::max);
                let lo = min_held * lo_ratio;
                let hi = max_held * hi_ratio;
                if hi / lo < min_span_ratio {
                    let center = (lo * hi).sqrt();
                    (
                        center / min_span_ratio.sqrt(),
                        center * min_span_ratio.sqrt(),
                    )
                } else {
                    (lo, hi)
                }
            }
        }
    };

    // Build markers from user-assigned ratios. Always include 1:1, 1:2, 2:1 as anchors.
    struct Marker {
        ratio_label: String,
        frequency: f32,
    }

    let mut markers: Vec<Marker> = vec![
        Marker {
            ratio_label: "1:2".into(),
            frequency: hz / 2.0,
        },
        Marker {
            ratio_label: "1:1".into(),
            frequency: hz,
        },
        Marker {
            ratio_label: "2:1".into(),
            frequency: hz * 2.0,
        },
    ];
    for &(n, d) in assigned_ratios {
        let frequency = hz * n as f32 / d as f32;
        // Only show if within the visible 1:2 – 2:1 range and not already an anchor.
        if frequency >= min_freq && frequency <= max_freq {
            let label = format!("{}:{}", n, d);
            if !matches!(label.as_str(), "1:1" | "1:2" | "2:1") {
                markers.push(Marker {
                    ratio_label: label,
                    frequency,
                });
            }
        }
    }

    // Inset the usable drawing area so the edge labels stay readable.
    let pad = 36.0_f32;
    let draw_left = rect.left() + pad;
    let draw_width = rect.width() - pad * 2.0;

    // Map a frequency to a [0,1] position along the timeline axis.
    // Log: equal pitch-distance = equal visual distance (octave-correct).
    // Linear: proportional to raw Hz.
    let freq_to_t = |f: f32| -> f32 {
        match *timeline_scale {
            TimelineScale::Logarithmic => (f / min_freq).log2() / (max_freq / min_freq).log2(),
            TimelineScale::Linear => (f - min_freq) / (max_freq - min_freq),
        }
    };

    // --- Vertical layout of marker area ---
    // Piano keys sit at the bottom of the marker area; labels stagger above.
    // In 12-EDO mode we reserve extra space below the piano for per-key ratio/hz labels.
    let piano_height = 58.0_f32;
    let edo12_label_height = if *edo_overlay == EdoOverlay::Edo12 {
        42.0_f32
    } else {
        0.0_f32
    };
    let piano_bottom = marker_bottom - 4.0 - edo12_label_height;
    let piano_top = piano_bottom - piano_height;
    // Two label rows above the piano, each row = ratio (13px) + hz (11px) + gap.
    let row_height = 30.0_f32;
    let row_a_y = piano_top - row_height * 2.0 - 4.0; // higher row
    let row_b_y = piano_top - row_height - 4.0; // lower row

    // --- EDO piano background ---
    // Note names in chromatic order starting from C (semitone 0 = C).
    // A4 = 440 Hz = MIDI note 69, which is semitone offset 9 from C in its octave.
    // We compute each key's absolute frequency from A=440: f = 440 * 2^((n - 69) / 12)
    // where n is the MIDI note number. This anchors the piano to real pitch space so
    // the displayed note names are always correct regardless of what note is playing.
    const NOTE_NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    // semitone_in_octave: 0=C, 1=C#, 2=D, ..., 11=B
    // White key semitones within an octave.
    const WHITE_SEMITONES: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    // Black key semitones within an octave.
    const BLACK_SEMITONES: [i32; 5] = [1, 3, 6, 8, 10];

    // Helper: absolute frequency for MIDI note number n (A4=69 → 440 Hz).
    let midi_to_freq = |n: i32| -> f32 { 440.0 * 2.0_f32.powf((n - 69) as f32 / 12.0) };

    // Find the MIDI note number of the note closest to hz (the played fundamental).
    // This centers the display so the played note is always at 1:1.
    let center_midi = (69.0 + 12.0 * (hz / 440.0_f32).log2()).round() as i32;

    match *edo_overlay {
        EdoOverlay::None => {}

        EdoOverlay::Edo12 => {
            // Each key (white or black) is centered on its own frequency.
            // Its left edge is the log-midpoint between it and the semitone below (n-0.5),
            // its right edge is the log-midpoint between it and the semitone above (n+0.5).
            // On the log scale, the midpoint between note n and n+1 is at offset +0.5,
            // i.e. f = 440 * 2^((n - 69 + 0.5) / 12).  This means every semitone owns
            // an equal-width band centered on its frequency — white and black alike.
            // White keys are drawn full height, black keys shorter on top.
            //
            // Derive scan bounds from min_freq/max_freq so all range modes show the
            // correct keys. OneOctave stays centered on the played note (±14 semitones).
            let (scan_lo, scan_hi) = if *piano_range == PianoRange::OneOctave {
                (center_midi - 14, center_midi + 14)
            } else {
                let lo = (69.0 + 12.0 * (min_freq / 440.0_f32).log2()).floor() as i32 - 1;
                let hi = (69.0 + 12.0 * (max_freq / 440.0_f32).log2()).ceil() as i32 + 1;
                (lo, hi)
            };

            // x position of the center of any semitone, and the ±0.5-semitone boundaries
            // used by black keys.
            let key_center_x = |n: i32| draw_left + draw_width * freq_to_t(midi_to_freq(n));
            let black_left_x = |n: i32| {
                draw_left + draw_width * freq_to_t(midi_to_freq(n) * 2.0_f32.powf(-0.5 / 12.0))
            };
            let black_right_x = |n: i32| {
                draw_left + draw_width * freq_to_t(midi_to_freq(n) * 2.0_f32.powf(0.5 / 12.0))
            };

            // White key boundaries extend to the midpoint between the white note and its
            // neighboring *white* notes (skipping any accidental in between).
            // e.g. A (midi n): lower white neighbor is G (n-2), upper is B (n+2)
            //      E (midi n): lower white neighbor is D (n-2), upper is F (n+1)
            // The midpoint on the log scale between note n and note m is at offset (m-n)/2
            // semitones from n, i.e. f_n * 2^((m-n)/2 / 12).
            let prev_white = |n: i32| -> i32 {
                let mut m = n - 1;
                while !WHITE_SEMITONES.contains(&(m.rem_euclid(12) as i32)) {
                    m -= 1;
                }
                m
            };
            let next_white = |n: i32| -> i32 {
                let mut m = n + 1;
                while !WHITE_SEMITONES.contains(&(m.rem_euclid(12) as i32)) {
                    m += 1;
                }
                m
            };
            let white_left_x = |n: i32| -> f32 {
                let pw = prev_white(n);
                // midpoint between prev white and this white
                let offset = (n - pw) as f32 / 2.0;
                draw_left + draw_width * freq_to_t(midi_to_freq(n) * 2.0_f32.powf(-offset / 12.0))
            };
            let white_right_x = |n: i32| -> f32 {
                let nw = next_white(n);
                let offset = (nw - n) as f32 / 2.0;
                draw_left + draw_width * freq_to_t(midi_to_freq(n) * 2.0_f32.powf(offset / 12.0))
            };

            // --- White keys first (full height) ---
            for n in scan_lo..=scan_hi {
                let semitone = n.rem_euclid(12) as usize;
                if !WHITE_SEMITONES.contains(&(semitone as i32)) {
                    continue;
                }
                let f_key = midi_to_freq(n);
                if f_key < min_freq || f_key > max_freq {
                    continue;
                }
                let x_left = white_left_x(n).max(draw_left);
                let x_right = white_right_x(n).min(draw_left + draw_width);
                let key_rect = egui::Rect::from_min_max(
                    Pos2::new(x_left, piano_top),
                    Pos2::new(x_right - 1.0, piano_bottom),
                );
                painter.rect_filled(key_rect, 1.0, Color32::from_rgb(210, 210, 200));
                painter.rect_stroke(
                    key_rect,
                    1.0,
                    Stroke::new(0.5, Color32::from_rgb(140, 140, 130)),
                );
                // Note name label centered on the key's frequency (not the band midpoint).
                let label_x = key_center_x(n).clamp(x_left + 2.0, x_right - 2.0);
                painter.text(
                    Pos2::new(label_x, piano_bottom - 5.0),
                    egui::Align2::CENTER_BOTTOM,
                    NOTE_NAMES[semitone],
                    FontId::proportional(9.0),
                    Color32::from_rgb(60, 60, 60),
                );
            }

            // --- Black keys on top (62% height) ---
            let black_h = piano_height * 0.62;
            for n in scan_lo..=scan_hi {
                let semitone = n.rem_euclid(12) as usize;
                if !BLACK_SEMITONES.contains(&(semitone as i32)) {
                    continue;
                }
                let f_key = midi_to_freq(n);
                if f_key < min_freq || f_key > max_freq {
                    continue;
                }
                let x_left = black_left_x(n).max(draw_left);
                let x_right = black_right_x(n).min(draw_left + draw_width);
                let x_center = key_center_x(n);
                let key_rect = egui::Rect::from_min_max(
                    Pos2::new(x_left, piano_top),
                    Pos2::new(x_right, piano_top + black_h),
                );
                painter.rect_filled(key_rect, 1.0, Color32::from_rgb(28, 28, 28));
                painter.rect_stroke(
                    key_rect,
                    1.0,
                    Stroke::new(0.5, Color32::from_rgb(60, 60, 60)),
                );
                // Note name centered on the key's frequency.
                painter.text(
                    Pos2::new(x_center, piano_top + black_h - 4.0),
                    egui::Align2::CENTER_BOTTOM,
                    NOTE_NAMES[semitone],
                    FontId::proportional(7.0),
                    Color32::from_rgb(180, 180, 180),
                );
            }

            // --- Per-key ratio and Hz labels below the piano ---
            // Show ratio (as decimal multiplier relative to current fundamental) and
            // frequency in Hz for each visible key.
            let label_area_top = piano_bottom + 5.0;
            for n in scan_lo..=scan_hi {
                let f_key = midi_to_freq(n);
                if f_key < min_freq || f_key > max_freq {
                    continue;
                }
                let x_center = key_center_x(n);
                let semitone = n.rem_euclid(12) as usize;
                let ratio_val = f_key / hz;
                let (ratio_color, hz_color) = if BLACK_SEMITONES.contains(&(semitone as i32)) {
                    (
                        Color32::from_rgb(160, 160, 190),
                        Color32::from_rgb(120, 120, 140),
                    )
                } else {
                    (
                        Color32::from_rgb(160, 200, 255),
                        Color32::from_rgb(140, 140, 160),
                    )
                };
                // Ratio as integer fraction x:y (best rational approximation).
                let (p, q) = best_rational(ratio_val, 0.001, 999);
                painter.text(
                    Pos2::new(x_center, label_area_top),
                    egui::Align2::CENTER_TOP,
                    format!("{}:{}", p, q),
                    FontId::proportional(8.0),
                    ratio_color,
                );
                // Hz rounded to 2 decimal places.
                painter.text(
                    Pos2::new(x_center, label_area_top + 14.0),
                    egui::Align2::CENTER_TOP,
                    format!("{:.2}Hz", f_key),
                    FontId::proportional(8.0),
                    hz_color,
                );
            }
        }

        EdoOverlay::Edo31 => {
            // 31 equal steps per octave. Anchor so that the played note (hz) falls on a
            // step boundary. Step size in cents = 1200/31 ≈ 38.7 cents.
            // Find the step number of hz relative to A=440 at the center of the display.
            let steps_per_octave = 31.0_f32;
            // Step number of hz relative to A=440: n = 31 * log2(hz/440)
            let center_step_f = steps_per_octave * (hz / 440.0_f32).log2();
            let center_step = center_step_f.round() as i32;
            // Derive step bounds from min_freq/max_freq so all range modes show the
            // correct steps. OneOctave stays centered on the played note (±31 steps).
            let (lo_step, hi_step) = if *piano_range == PianoRange::OneOctave {
                (center_step - 31, center_step + 31)
            } else {
                let lo = (steps_per_octave * (min_freq / 440.0_f32).log2()).floor() as i32 - 1;
                let hi = (steps_per_octave * (max_freq / 440.0_f32).log2()).ceil() as i32 + 1;
                (lo, hi)
            };

            for s in lo_step..hi_step {
                let f_left = 440.0 * 2.0_f32.powf(s as f32 / steps_per_octave);
                let f_right = 440.0 * 2.0_f32.powf((s + 1) as f32 / steps_per_octave);
                if f_right < min_freq || f_left > max_freq {
                    continue;
                }
                let x_left = draw_left + draw_width * freq_to_t(f_left.max(min_freq));
                let x_right = draw_left + draw_width * freq_to_t(f_right.min(max_freq));
                // Alternate shading; use absolute step index so shading is stable.
                let fill = if s.rem_euclid(2) == 0 {
                    Color32::from_rgb(50, 50, 65)
                } else {
                    Color32::from_rgb(38, 38, 50)
                };
                let key_rect = egui::Rect::from_min_max(
                    Pos2::new(x_left, piano_top),
                    Pos2::new(x_right - 0.5, piano_bottom),
                );
                painter.rect_filled(key_rect, 0.0, fill);
                // Step number label at every 5th step relative to the center note.
                let rel = s - center_step;
                if rel % 5 == 0 {
                    painter.text(
                        Pos2::new((x_left + x_right) * 0.5, piano_top + piano_height * 0.5),
                        egui::Align2::CENTER_CENTER,
                        format!("{:+}", rel),
                        FontId::proportional(9.0),
                        Color32::from_rgb(140, 140, 170),
                    );
                }
            }
            // Top border line.
            painter.line_segment(
                [
                    Pos2::new(draw_left, piano_top),
                    Pos2::new(draw_left + draw_width, piano_top),
                ],
                Stroke::new(0.5, Color32::from_rgb(80, 80, 100)),
            );
        }
    }

    // --- Ratio markers: short ticks + staggered labels ---
    // Sort markers by x position for collision assignment.
    let mut marker_xs: Vec<(usize, f32)> = markers
        .iter()
        .enumerate()
        .map(|(i, m)| {
            (
                i,
                draw_left + draw_width * freq_to_t(m.frequency).clamp(0.0, 1.0),
            )
        })
        .collect();
    marker_xs.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());

    // Assign each marker to row A or B, alternating and avoiding overlap.
    let label_min_gap = 55.0_f32;
    let mut row_assignments: Vec<u8> = vec![0; markers.len()];
    let mut last_x_row = [f32::NEG_INFINITY, f32::NEG_INFINITY]; // [row_a, row_b]
    for &(idx, x) in &marker_xs {
        // Try preferred row (alternating), fall back to other if too close.
        let preferred: u8 = if last_x_row[0] <= last_x_row[1] { 0 } else { 1 };
        let other: u8 = 1 - preferred;
        let row = if x - last_x_row[preferred as usize] >= label_min_gap {
            preferred
        } else if x - last_x_row[other as usize] >= label_min_gap {
            other
        } else {
            preferred // overlap unavoidable, place anyway
        };
        row_assignments[idx] = row;
        last_x_row[row as usize] = x;
    }

    for (i, m) in markers.iter().enumerate() {
        let t = freq_to_t(m.frequency);
        let x = draw_left + draw_width * t.clamp(0.0, 1.0);

        let text_align = if t <= 0.02 {
            egui::Align2::LEFT_TOP
        } else if t >= 0.98 {
            egui::Align2::RIGHT_TOP
        } else {
            egui::Align2::CENTER_TOP
        };

        // Short tick at the top of the piano area.
        let tick_top = piano_top - 10.0;
        painter.line_segment(
            [Pos2::new(x, tick_top), Pos2::new(x, piano_top)],
            Stroke::new(1.5, Color32::from_rgb(160, 160, 200)),
        );

        // Connector line from tick up to label row.
        let label_row_y = if row_assignments[i] == 0 {
            row_a_y
        } else {
            row_b_y
        };
        painter.line_segment(
            [Pos2::new(x, tick_top), Pos2::new(x, label_row_y + 26.0)],
            Stroke::new(0.5, Color32::from_rgb(80, 80, 110)),
        );

        // Ratio label.
        painter.text(
            Pos2::new(x, label_row_y),
            text_align,
            &m.ratio_label,
            FontId::proportional(13.0),
            Color32::from_rgb(160, 200, 255),
        );
        // Hz label just below ratio.
        painter.text(
            Pos2::new(x, label_row_y + 15.0),
            text_align,
            format!("{:.1}Hz", m.frequency),
            FontId::proportional(10.0),
            Color32::from_rgb(140, 140, 160),
        );
    }

    // --- Option 1: Active Markers — color-coded ticks + ratio labels for held notes ---
    if *harmony_display == HarmonyDisplay::ActiveMarkers && !active_freqs.is_empty() {
        // Count notes per hand to assign gradient offsets within each hand's scheme.
        // Sort by frequency so lower notes get the "brighter" shade of each scheme.
        let mut held_markers: Vec<(f32, String, f32, u8)> = active_freqs
            .iter()
            .map(|&(f, hand)| {
                let t = freq_to_t(f).clamp(0.0, 1.0);
                let x = draw_left + draw_width * t;
                let ratio_val = f / hz;
                let label = if (ratio_val - 1.0).abs() < 0.001 {
                    "1:1".to_string()
                } else {
                    let (p, q) = best_rational(ratio_val, 0.01, 64);
                    format!("{}:{}", p, q)
                };
                (x, label, f, hand)
            })
            .collect();
        held_markers.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

        // Assign per-hand note indices so each note gets a slightly different shade.
        let mut hand_counts = [0usize; 3];
        let mut hand_note_idx: Vec<usize> = vec![0; held_markers.len()];
        for (i, (_, _, _, hand)) in held_markers.iter().enumerate() {
            hand_note_idx[i] = hand_counts[*hand as usize];
            hand_counts[*hand as usize] += 1;
        }

        // Color palette per hand. Each entry is (r, g, b) for the base tone.
        // Left hand: blue family. Right hand: teal/green family. Bosanquet: orange.
        let note_color = |hand: u8, note_idx: usize, total: usize| -> Color32 {
            let t = if total <= 1 {
                0.0_f32
            } else {
                note_idx as f32 / (total - 1) as f32
            };
            match hand {
                0 => {
                    // Left hand: vivid blue (bright) → muted violet-blue (darker)
                    let r = (80.0 + t * 40.0) as u8;
                    let g = (150.0 - t * 60.0) as u8;
                    let b = (255.0 - t * 40.0) as u8;
                    Color32::from_rgb(r, g, b)
                }
                1 => {
                    // Right hand: vivid teal (bright) → muted sage-green (darker)
                    let r = (60.0 + t * 20.0) as u8;
                    let g = (220.0 - t * 60.0) as u8;
                    let b = (180.0 - t * 80.0) as u8;
                    Color32::from_rgb(r, g, b)
                }
                _ => {
                    // Bosanquet / unknown: amber-orange gradient
                    let r = (255.0 - t * 20.0) as u8;
                    let g = (160.0 - t * 40.0) as u8;
                    let b = (60.0 + t * 20.0) as u8;
                    Color32::from_rgb(r, g, b)
                }
            }
        };

        // Stagger labels into two rows to avoid overlap.
        let label_min_gap = 50.0_f32;
        let mut last_x_row = [f32::NEG_INFINITY, f32::NEG_INFINITY];
        let mut row_assign: Vec<u8> = vec![0; held_markers.len()];
        for (i, (x, _, _, _)) in held_markers.iter().enumerate() {
            let preferred: u8 = if last_x_row[0] <= last_x_row[1] { 0 } else { 1 };
            let other: u8 = 1 - preferred;
            let row = if x - last_x_row[preferred as usize] >= label_min_gap {
                preferred
            } else if x - last_x_row[other as usize] >= label_min_gap {
                other
            } else {
                preferred
            };
            row_assign[i] = row;
            last_x_row[row as usize] = *x;
        }

        for (i, (x, label, f_held, hand)) in held_markers.iter().enumerate() {
            let total_for_hand = hand_counts[*hand as usize];
            let tick_color = note_color(*hand, hand_note_idx[i], total_for_hand);
            let hz_color = Color32::from_rgba_premultiplied(
                (tick_color.r() as f32 * 0.75) as u8,
                (tick_color.g() as f32 * 0.75) as u8,
                (tick_color.b() as f32 * 0.75) as u8,
                255,
            );
            // Tall tick spanning both label rows down to piano top.
            painter.line_segment(
                [Pos2::new(*x, row_a_y - 4.0), Pos2::new(*x, piano_top)],
                Stroke::new(1.5, tick_color),
            );
            // Small triangle pointer at piano top.
            let tri_pts = vec![
                Pos2::new(*x - 5.0, piano_top - 8.0),
                Pos2::new(*x + 5.0, piano_top - 8.0),
                Pos2::new(*x, piano_top),
            ];
            painter.add(Shape::convex_polygon(tri_pts, tick_color, Stroke::NONE));

            let label_row_y = if row_assign[i] == 0 { row_a_y } else { row_b_y };
            let text_align = egui::Align2::CENTER_TOP;
            painter.text(
                Pos2::new(*x, label_row_y),
                text_align,
                label,
                FontId::proportional(12.0),
                tick_color,
            );
            painter.text(
                Pos2::new(*x, label_row_y + 14.0),
                text_align,
                format!("{:.1}Hz", f_held),
                FontId::proportional(9.0),
                hz_color,
            );
        }

        // --- Gold fundamental bar: vertical line at the 1:1 position for each active note ---
        // Each held note contributes a gold bar at its own fundamental (hz at time of press).
        // In harmonic mode all notes share the same fundamental; in melodic mode they may differ,
        // but we represent the current fundamental (hz) which is what the app tracks.
        // We draw one bar per unique fundamental frequency across all active notes.
        // Since active_freqs stores frequencies (not fundamentals), we approximate: the
        // fundamental for a note is the current `hz` value — all markers are relative to it.
        // So a single gold bar at `hz` covers the 1:1 position for all active notes.
        let fund_t = freq_to_t(hz).clamp(0.0, 1.0);
        let fund_x = draw_left + draw_width * fund_t;
        painter.line_segment(
            [
                Pos2::new(fund_x, piano_top),
                Pos2::new(fund_x, piano_bottom),
            ],
            Stroke::new(2.0, Color32::from_rgb(212, 175, 55)),
        );
        // Small label above the bar.
        painter.text(
            Pos2::new(fund_x, piano_top - 2.0),
            egui::Align2::CENTER_BOTTOM,
            "1:1",
            FontId::proportional(9.0),
            Color32::from_rgb(212, 175, 55),
        );
    }

    // --- Waveform display ---
    // Divider between marker area and wave area.
    painter.line_segment(
        [
            Pos2::new(rect.left(), wave_top),
            Pos2::new(rect.right(), wave_top),
        ],
        Stroke::new(1.0, Color32::from_rgb(40, 40, 55)),
    );

    let wave_center_y = wave_top + wave_height * 0.5;
    let wave_amplitude = wave_height * 0.42;
    let wave_draw_left = rect.left() + pad;
    let wave_draw_width = rect.width() - pad * 2.0;

    match harmony_display {
        // ----------------------------------------------------------------
        // Option 2: Overtone Panel — harmonic partial bars per voice
        // ----------------------------------------------------------------
        HarmonyDisplay::OvertonePanel => {
            // Voice colours: orange, cyan, green, magenta, yellow.
            const VOICE_COLORS: [Color32; 5] = [
                Color32::from_rgb(255, 160, 60),
                Color32::from_rgb(60, 220, 220),
                Color32::from_rgb(80, 220, 100),
                Color32::from_rgb(200, 80, 220),
                Color32::from_rgb(220, 220, 60),
            ];
            const NUM_PARTIALS: u32 = 8;
            let bar_h = wave_height * 0.55;
            let bar_top = wave_top + (wave_height - bar_h) * 0.5;
            let bar_bottom = bar_top + bar_h;
            let voices: Vec<f32> = if !active_freqs.is_empty() {
                active_freqs.iter().map(|&(f, _)| f).collect()
            } else {
                vec![hz]
            };

            // Collect all (x, partial_idx, voice_idx) within view.
            let mut all_bars: Vec<(f32, u32, usize)> = Vec::new();
            for (vi, &f) in voices.iter().enumerate() {
                for k in 1..=NUM_PARTIALS {
                    let pf = f * k as f32;
                    if pf >= min_freq && pf <= max_freq {
                        let x = draw_left + draw_width * freq_to_t(pf).clamp(0.0, 1.0);
                        all_bars.push((x, k, vi));
                    }
                }
            }

            // Find coincident partials (within 2% in frequency).
            let mut coincident_xs: Vec<f32> = Vec::new();
            if voices.len() >= 2 {
                for (vi_a, &fa) in voices.iter().enumerate() {
                    for (vi_b, &fb) in voices.iter().enumerate() {
                        if vi_b <= vi_a {
                            continue;
                        }
                        for ka in 1..=NUM_PARTIALS {
                            for kb in 1..=NUM_PARTIALS {
                                let pa = fa * ka as f32;
                                let pb = fb * kb as f32;
                                if (pa - pb).abs() / pa < 0.02 && pa >= min_freq && pa <= max_freq {
                                    let x = draw_left + draw_width * freq_to_t(pa).clamp(0.0, 1.0);
                                    coincident_xs.push(x);
                                }
                            }
                        }
                    }
                }
            }

            // Draw bars.
            for (x, k, vi) in &all_bars {
                let color = VOICE_COLORS[vi % VOICE_COLORS.len()];
                let w = if *k == 1 { 3.0_f32 } else { 2.0_f32 };
                painter.line_segment(
                    [Pos2::new(*x, bar_bottom), Pos2::new(*x, bar_top)],
                    Stroke::new(w, color),
                );
                // Partial index label above bar.
                painter.text(
                    Pos2::new(*x, bar_top - 3.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("{}", k),
                    FontId::proportional(9.0),
                    color,
                );
            }

            // Highlight coincident partials.
            for x in &coincident_xs {
                let cx = *x;
                let cy = bar_top + bar_h * 0.5;
                painter.circle(
                    Pos2::new(cx, cy),
                    8.0,
                    Color32::from_rgba_premultiplied(255, 255, 100, 60),
                    Stroke::new(1.5, Color32::from_rgb(255, 240, 80)),
                );
                painter.text(
                    Pos2::new(cx, bar_top - 14.0),
                    egui::Align2::CENTER_BOTTOM,
                    "=",
                    FontId::proportional(10.0),
                    Color32::from_rgb(255, 240, 80),
                );
            }

            // Legend: one dot + label per voice.
            for (vi, &f) in voices.iter().enumerate() {
                let color = VOICE_COLORS[vi % VOICE_COLORS.len()];
                let lx = wave_draw_left + 8.0 + vi as f32 * 90.0;
                let ly = bar_bottom + 6.0;
                painter.circle_filled(Pos2::new(lx, ly + 5.0), 4.0, color);
                painter.text(
                    Pos2::new(lx + 8.0, ly),
                    egui::Align2::LEFT_TOP,
                    format!("{:.1}Hz", f),
                    FontId::proportional(10.0),
                    color,
                );
            }
        }

        // ----------------------------------------------------------------
        // Option 3: Interval HUD — pairwise ratio labels
        // ----------------------------------------------------------------
        HarmonyDisplay::IntervalHud => {
            let hud_x = wave_draw_left + 8.0;
            let mut hud_y = wave_top + 8.0;
            let line_h = 16.0_f32;

            if active_freqs.len() < 2 {
                painter.text(
                    Pos2::new(hud_x, hud_y),
                    egui::Align2::LEFT_TOP,
                    "hold 2+ notes for interval",
                    FontId::proportional(11.0),
                    Color32::from_rgb(90, 90, 110),
                );
            } else {
                // Sort frequencies so pairs are always low:high.
                let mut sorted: Vec<f32> = active_freqs.iter().map(|&(f, _)| f).collect();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let mut pair_count = 0;
                'outer: for i in 0..sorted.len() {
                    for j in (i + 1)..sorted.len() {
                        if pair_count >= 4 {
                            break 'outer;
                        }
                        let fa = sorted[i];
                        let fb = sorted[j];
                        let ratio = fb / fa;
                        let (p, q) = best_rational(ratio, 0.02, 64);
                        let line = format!("{:.1}Hz : {:.1}Hz  =  {}:{}", fa, fb, p, q);
                        painter.text(
                            Pos2::new(hud_x, hud_y),
                            egui::Align2::LEFT_TOP,
                            &line,
                            FontId::proportional(11.0),
                            Color32::from_rgb(200, 230, 255),
                        );
                        hud_y += line_h;
                        pair_count += 1;
                    }
                }
            }

            // Also draw the center line and waveform underneath the HUD.
            painter.line_segment(
                [
                    Pos2::new(wave_draw_left, wave_center_y),
                    Pos2::new(wave_draw_left + wave_draw_width, wave_center_y),
                ],
                Stroke::new(1.0, Color32::from_rgb(60, 60, 80)),
            );
            let freqs_to_draw: Vec<f32> = if !active_freqs.is_empty() {
                active_freqs.iter().map(|&(f, _)| f).collect()
            } else {
                vec![hz]
            };
            let t_total = 0.020_f32;
            let points: Vec<Pos2> = (0..512usize)
                .map(|i| {
                    let t = i as f32 / 511.0 * t_total;
                    let sample = freqs_to_draw
                        .iter()
                        .map(|&f| (2.0 * std::f32::consts::PI * f * t).sin())
                        .sum::<f32>()
                        / freqs_to_draw.len() as f32;
                    Pos2::new(
                        wave_draw_left + wave_draw_width * (i as f32 / 511.0),
                        wave_center_y - sample * wave_amplitude,
                    )
                })
                .collect();
            painter.add(Shape::line(
                points,
                Stroke::new(1.5, Color32::from_rgb(100, 200, 160)),
            ));
        }

        // ----------------------------------------------------------------
        // Option 4: Lattice — stub placeholder
        // ----------------------------------------------------------------
        HarmonyDisplay::Lattice => {
            painter.text(
                Pos2::new(rect.center().x, wave_center_y - 10.0),
                egui::Align2::CENTER_CENTER,
                "Lattice view",
                FontId::proportional(16.0),
                Color32::from_rgb(120, 140, 180),
            );
            painter.text(
                Pos2::new(rect.center().x, wave_center_y + 12.0),
                egui::Align2::CENTER_CENTER,
                "coming soon",
                FontId::proportional(11.0),
                Color32::from_rgb(70, 80, 100),
            );
        }

        // ----------------------------------------------------------------
        // Option 5: Beat Frequency HUD — beat Hz + consonance score
        // ----------------------------------------------------------------
        HarmonyDisplay::BeatFrequency => {
            let hud_x = wave_draw_left + 8.0;
            let mut hud_y = wave_top + 8.0;
            let line_h = 16.0_f32;

            if active_freqs.len() < 2 {
                painter.text(
                    Pos2::new(hud_x, hud_y),
                    egui::Align2::LEFT_TOP,
                    "hold 2+ notes for beat frequency",
                    FontId::proportional(11.0),
                    Color32::from_rgb(90, 90, 110),
                );
            } else {
                let mut sorted: Vec<f32> = active_freqs.iter().map(|&(f, _)| f).collect();
                sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let mut pair_count = 0;
                'outer2: for i in 0..sorted.len() {
                    for j in (i + 1)..sorted.len() {
                        if pair_count >= 4 {
                            break 'outer2;
                        }
                        let fa = sorted[i];
                        let fb = sorted[j];
                        let beat = (fb - fa).abs();
                        let ratio = fb / fa;
                        let (p, q) = best_rational(ratio, 0.02, 64);
                        let score = 1.0_f32 / (p * q) as f32;
                        let score_color = if score > 0.1 {
                            Color32::from_rgb(80, 220, 120) // simple ratio — green
                        } else if score > 0.02 {
                            Color32::from_rgb(220, 200, 60) // moderate — yellow
                        } else {
                            Color32::from_rgb(220, 80, 80) // complex — red
                        };
                        let line = format!(
                            "{:.1}Hz : {:.1}Hz  beat {:.2}Hz  {}:{} (score {:.3})",
                            fa, fb, beat, p, q, score
                        );
                        painter.text(
                            Pos2::new(hud_x, hud_y),
                            egui::Align2::LEFT_TOP,
                            &line,
                            FontId::proportional(11.0),
                            score_color,
                        );
                        hud_y += line_h;
                        pair_count += 1;
                    }
                }
            }

            // Waveform underneath.
            painter.line_segment(
                [
                    Pos2::new(wave_draw_left, wave_center_y),
                    Pos2::new(wave_draw_left + wave_draw_width, wave_center_y),
                ],
                Stroke::new(1.0, Color32::from_rgb(60, 60, 80)),
            );
            let freqs_to_draw: Vec<f32> = if !active_freqs.is_empty() {
                active_freqs.iter().map(|&(f, _)| f).collect()
            } else {
                vec![hz]
            };
            let t_total = 0.020_f32;
            let points: Vec<Pos2> = (0..512usize)
                .map(|i| {
                    let t = i as f32 / 511.0 * t_total;
                    let sample = freqs_to_draw
                        .iter()
                        .map(|&f| (2.0 * std::f32::consts::PI * f * t).sin())
                        .sum::<f32>()
                        / freqs_to_draw.len() as f32;
                    Pos2::new(
                        wave_draw_left + wave_draw_width * (i as f32 / 511.0),
                        wave_center_y - sample * wave_amplitude,
                    )
                })
                .collect();
            painter.add(Shape::line(
                points,
                Stroke::new(1.5, Color32::from_rgb(100, 200, 160)),
            ));
        }

        // ----------------------------------------------------------------
        // Default (None or ActiveMarkers): original waveform display
        // ActiveMarkers draws its overlays above; waveform still shows here.
        // ----------------------------------------------------------------
        HarmonyDisplay::None | HarmonyDisplay::ActiveMarkers => {
            // Draw the 1:1 center line (fundamental axis).
            painter.line_segment(
                [
                    Pos2::new(wave_draw_left, wave_center_y),
                    Pos2::new(wave_draw_left + wave_draw_width, wave_center_y),
                ],
                Stroke::new(1.0, Color32::from_rgb(60, 60, 80)),
            );

            // Use the held frequencies; fall back to just the current note if none held yet.
            let freqs_to_draw: Vec<f32> = if !active_freqs.is_empty() {
                active_freqs.iter().map(|&(f, _)| f).collect()
            } else {
                vec![hz]
            };

            // Fixed time window of ~20ms — an oscilloscope-style time base.
            let t_total = 0.020_f32;

            let points: Vec<Pos2> = (0..512usize)
                .map(|i| {
                    let t = i as f32 / 511.0 * t_total;
                    let sample: f32 = freqs_to_draw
                        .iter()
                        .map(|&f| (2.0 * std::f32::consts::PI * f * t).sin())
                        .sum::<f32>()
                        / freqs_to_draw.len() as f32;
                    let x = wave_draw_left + wave_draw_width * (i as f32 / 511.0);
                    let y = wave_center_y - sample * wave_amplitude;
                    Pos2::new(x, y)
                })
                .collect();

            painter.add(Shape::line(
                points,
                Stroke::new(1.5, Color32::from_rgb(100, 200, 160)),
            ));
        }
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
        let btn_down = ctx.input(|i| i.pointer.primary_down());
        let btn_pressed = ctx.input(|i| i.pointer.primary_pressed());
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
    // Hexlander dual-hand rendering
    // -----------------------------------------------------------------------

    fn render_hexlander(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let panel_rect = ui.available_rect_before_wrap();
        let r = self.hexlander.hex_radius;

        self.hexlander.update_centers(panel_rect);

        let mouse_pos: Option<Pos2> = ctx.input(|i| i.pointer.latest_pos());
        let btn_down = ctx.input(|i| i.pointer.primary_down());
        let btn_pressed = ctx.input(|i| i.pointer.primary_pressed());
        let btn_released = ctx.input(|i| i.pointer.primary_released());
        // Don't process key clicks when the pointer is over a UI widget (e.g. the edit popup).
        let pointer_over_ui = ctx.is_pointer_over_area();

        // Collect physical keyboard events for this frame.
        let kb_events: Vec<(egui::Key, bool)> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| {
                    if let egui::Event::Key { key, pressed, .. } = e {
                        Some((*key, *pressed))
                    } else {
                        None
                    }
                })
                .collect()
        });

        // Detect modifier press/release edges (Shift, Ctrl, Alt) by diffing the
        // current modifiers against the previous frame. egui does not emit Key events
        // for these, so we synthesise PhysicalKey press/release pairs here.
        let cur_modifiers = ctx.input(|i| i.modifiers);
        let prev_mod = self.prev_modifiers;
        // Build a list of (PhysicalKey, pressed) edges for modifiers that changed.
        let mut modifier_events: Vec<(PhysicalKey, bool)> = Vec::new();
        for (flag, pk) in [
            (cur_modifiers.shift != prev_mod.shift, PhysicalKey::Shift),
            (cur_modifiers.ctrl != prev_mod.ctrl, PhysicalKey::Ctrl),
            (cur_modifiers.alt != prev_mod.alt, PhysicalKey::Alt),
        ] {
            if flag {
                let pressed = match pk {
                    PhysicalKey::Shift => cur_modifiers.shift,
                    PhysicalKey::Ctrl => cur_modifiers.ctrl,
                    PhysicalKey::Alt => cur_modifiers.alt,
                    _ => false,
                };
                modifier_events.push((pk, pressed));
            }
        }
        self.prev_modifiers = cur_modifiers;

        // Stop all keyboard-held notes when the window loses focus to prevent stuck notes.
        let lost_focus = ctx.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(false)))
        });
        if lost_focus {
            for id in self.kb_held_keys.drain() {
                self.audio.stop_note(id);
            }
            self.fundamental_lock_held = false;
        }

        if self.edit_mode {
            // In edit mode: clicking a Main key opens ratio editor,
            // clicking a Thumb key opens action editor.
            if btn_pressed && !pointer_over_ui {
                if let Some(pos) = mouse_pos {
                    if let Some(k) = self.hexlander.key_at(pos) {
                        match k.section {
                            Section::Main => {
                                self.ratio_input = k
                                    .ratio
                                    .map(|(n, d)| format!("{}:{}", n, d))
                                    .unwrap_or_default();
                                self.ratio_error = None;
                                self.selected_key = Some((k.hand, k.index));
                                self.selected_thumb = None;
                                self.awaiting_keyboard_bind = false;
                            }
                            Section::Thumb => {
                                self.thumb_action_selection = k
                                    .action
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
            // to the currently selected hex key. Modifier keys (Shift/Ctrl/Alt) are
            // detected via modifier_events; regular keys via kb_events.
            if self.awaiting_keyboard_bind {
                // Build a single prioritised list: modifier presses first, then regular keys.
                // Each entry is Some(PhysicalKey) to bind, or None for cancel/clear.
                let mut captured: Option<Option<PhysicalKey>> = None; // outer=found, inner=key or clear

                // Check modifier press edges first.
                for &(pk, pressed) in &modifier_events {
                    if pressed {
                        captured = Some(Some(pk));
                        break;
                    }
                }

                // Then regular key presses.
                if captured.is_none() {
                    for &(key, pressed) in &kb_events {
                        if !pressed {
                            continue;
                        }
                        captured = Some(match key {
                            egui::Key::Escape => None,                        // signal cancel
                            egui::Key::Backspace | egui::Key::Delete => None, // signal clear
                            _ => Some(PhysicalKey::Key(key)),
                        });
                        // For Backspace/Delete we want "clear" not "cancel" — distinguish by key.
                        if matches!(key, egui::Key::Backspace | egui::Key::Delete) {
                            captured = Some(None); // clear binding
                        } else if key == egui::Key::Escape {
                            captured = Some(None); // also None but we break out differently
                                                   // Re-use the same None path; we detect cancel vs clear below.
                        }
                        break;
                    }
                }

                // Interpret captured result.
                if let Some(maybe_pk) = captured {
                    // Check if the original event was Escape (cancel without clearing).
                    let is_escape = kb_events.iter().any(|&(k, p)| p && k == egui::Key::Escape);
                    let is_clear = kb_events
                        .iter()
                        .any(|&(k, p)| p && matches!(k, egui::Key::Backspace | egui::Key::Delete));

                    if is_escape {
                        self.awaiting_keyboard_bind = false;
                    } else if is_clear {
                        let sel = self
                            .selected_key
                            .map(|(h, i)| (h, i, Section::Main))
                            .or_else(|| self.selected_thumb.map(|(h, i)| (h, i, Section::Thumb)));
                        if let Some((sh, si, ss)) = sel {
                            self.hexlander
                                .keyboard_map
                                .retain(|_, &mut (h, i, s)| !(h == sh && i == si && s == ss));
                            crate::config::save(&self.hexlander);
                        }
                        self.awaiting_keyboard_bind = false;
                    } else if let Some(pk) = maybe_pk {
                        let sel = self
                            .selected_key
                            .map(|(h, i)| (h, i, Section::Main))
                            .or_else(|| self.selected_thumb.map(|(h, i)| (h, i, Section::Thumb)));
                        if let Some((sh, si, ss)) = sel {
                            // A physical key maps to exactly one hex key — remove stale entries.
                            self.hexlander.keyboard_map.remove(&pk);
                            self.hexlander
                                .keyboard_map
                                .retain(|_, &mut (h, i, s)| !(h == sh && i == si && s == ss));
                            self.hexlander.keyboard_map.insert(pk, (sh, si, ss));
                            crate::config::save(&self.hexlander);
                        }
                        self.awaiting_keyboard_bind = false;
                    }
                }
            }
        } else {
            // Normal play mode — mouse input.
            if btn_pressed && !pointer_over_ui {
                if let Some(pos) = mouse_pos {
                    if let Some(k) = self.hexlander.key_at(pos) {
                        match k.section {
                            Section::Main => {
                                let freq = key_frequency(k.ring, k.ratio, self.fundamental_hz);
                                if let Some(freq) = freq {
                                    let id = hexlander_key_id(k.hand, k.index, k.section);
                                    self.audio.start_note(id, freq);
                                    self.held_keys.insert(id);
                                    self.active_freqs.insert(id, freq);
                                    self.pressed_key_id = Some(id);
                                    self.current_freq = Some(freq);
                                    // Update fundamental when effective mode is melodic.
                                    // FundamentalLock inverts the current mode while held.
                                    if self.melodic_mode ^ self.fundamental_lock_held {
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
                                        ThumbAction::FundamentalLock => {
                                            self.fundamental_lock_held = true;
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
                // Release FundamentalLock if the mouse button was holding a lock thumb key.
                self.fundamental_lock_held = false;
            }

            if !btn_down && !self.held_keys.is_empty() {
                for id in self.held_keys.drain() {
                    self.audio.stop_note(id);
                    self.active_freqs.remove(&id);
                }
                self.pressed_key_id = None;
                self.fundamental_lock_held = false;
            }

            // Normal play mode — keyboard input (regular keys + modifier keys).
            // Combine regular key events and modifier edge events into one PhysicalKey stream.
            let all_kb_events: Vec<(PhysicalKey, bool)> = kb_events
                .iter()
                .map(|&(k, p)| (PhysicalKey::Key(k), p))
                .chain(modifier_events.iter().copied())
                .collect();

            for (key, pressed) in all_kb_events {
                if let Some(&(hand, index, section)) = self.hexlander.keyboard_map.get(&key) {
                    let id = hexlander_key_id(hand, index, section);
                    if pressed {
                        match section {
                            Section::Main => {
                                // Skip key-repeat events for already-held keys.
                                if !self.kb_held_keys.contains(&id) {
                                    if let Some(k) = self.hexlander.keys.iter().find(|k| {
                                        k.hand == hand
                                            && k.index == index
                                            && k.section == Section::Main
                                    }) {
                                        if let Some(freq) =
                                            key_frequency(k.ring, k.ratio, self.fundamental_hz)
                                        {
                                            self.audio.start_note(id, freq);
                                            self.kb_held_keys.insert(id);
                                            self.active_freqs.insert(id, freq);
                                            self.current_freq = Some(freq);
                                            if self.melodic_mode ^ self.fundamental_lock_held {
                                                self.fundamental_hz = freq;
                                            }
                                        }
                                    }
                                }
                            }
                            Section::Thumb => {
                                if let Some(k) = self.hexlander.keys.iter().find(|k| {
                                    k.hand == hand
                                        && k.index == index
                                        && k.section == Section::Thumb
                                }) {
                                    if let Some(action) = k.action {
                                        match action {
                                            ThumbAction::MelodicModeToggle => {
                                                self.melodic_mode = !self.melodic_mode;
                                                if !self.melodic_mode {
                                                    self.fundamental_hz = 440.0;
                                                }
                                            }
                                            ThumbAction::FundamentalLock => {
                                                self.fundamental_lock_held = true;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        // Key released — stop notes and clear lock if applicable.
                        if section == Section::Thumb {
                            if let Some(k) = self.hexlander.keys.iter().find(|k| {
                                k.hand == hand && k.index == index && k.section == Section::Thumb
                            }) {
                                if k.action == Some(ThumbAction::FundamentalLock) {
                                    self.fundamental_lock_held = false;
                                }
                            }
                        }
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
        let key_data: Vec<(
            u8,
            u8,
            u8,
            Section,
            Pos2,
            Option<(u32, u32)>,
            Option<ThumbAction>,
        )> = self
            .hexlander
            .keys
            .iter()
            .map(|k| {
                (
                    k.hand, k.index, k.ring, k.section, k.center, k.ratio, k.action,
                )
            })
            .collect();

        // --- Draw keys ---
        for &(hand, index, ring, section, center, ratio, action) in &key_data {
            let id = hexlander_key_id(hand, index, section);
            let is_held = self.held_keys.contains(&id) || self.kb_held_keys.contains(&id);
            let is_selected = self.edit_mode
                && match section {
                    Section::Main => self.selected_key == Some((hand, index)),
                    Section::Thumb => self.selected_thumb == Some((hand, index)),
                };

            let fill = if is_selected {
                Color32::from_rgb(200, 150, 40)
            } else if is_held {
                Color32::from_rgb(255, 180, 60)
            } else {
                match (hand, ring, section) {
                    // Left main — blue palette
                    (0, 0, Section::Main) => Color32::from_rgb(80, 130, 200),
                    (0, 1, Section::Main) => Color32::from_rgb(55, 90, 150),
                    (0, _, Section::Main) => Color32::from_rgb(35, 55, 100),
                    // Right main — teal palette
                    (1, 0, Section::Main) => Color32::from_rgb(60, 180, 150),
                    (1, 1, Section::Main) => Color32::from_rgb(40, 130, 110),
                    (1, _, Section::Main) => Color32::from_rgb(25, 80, 70),
                    // Left thumb — muted purple
                    (0, 0, Section::Thumb) => Color32::from_rgb(100, 70, 140),
                    (0, _, Section::Thumb) => Color32::from_rgb(70, 50, 100),
                    // Right thumb — muted amber
                    (1, 0, Section::Thumb) => Color32::from_rgb(140, 100, 50),
                    (1, _, Section::Thumb) => Color32::from_rgb(100, 70, 35),
                    _ => Color32::from_rgb(60, 60, 60),
                }
            };

            let stroke_color = if is_selected {
                Color32::from_rgb(255, 200, 80)
            } else {
                Color32::from_rgb(0, 0, 0)
            };

            let verts = HexlanderLayout::hex_vertices(center, r);
            painter.add(Shape::convex_polygon(
                verts.to_vec(),
                fill,
                Stroke::new(if is_selected { 2.5 } else { 1.5 }, stroke_color),
            ));

            // Label: ratio for main keys, action name for thumb keys, ring symbol if unassigned.
            let ring_symbol = match ring {
                0 => "●",
                1 => "○",
                _ => "·",
            };
            let (label, font_size) = match section {
                Section::Main => match ratio {
                    Some((n, d)) => (format!("{}:{}", n, d), r * 0.32),
                    None => (ring_symbol.to_string(), r * 0.38),
                },
                Section::Thumb => match action {
                    Some(a) => (a.label().to_string(), r * 0.22),
                    None => (ring_symbol.to_string(), r * 0.38),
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
                let sel_center = key_data
                    .iter()
                    .find(|&&(h, i, _, s, _, _, _)| {
                        h == sel_hand && i == sel_index && s == Section::Main
                    })
                    .map(|&(_, _, _, _, c, _, _)| c);

                let hand_name = if sel_hand == 0 { "Left" } else { "Right" };
                let win_title = format!("Key — {} Hand · #{}", hand_name, sel_index);

                // Position the popup to the right of center; fall back to a fixed spot.
                let anchor_x = sel_center
                    .map(|c| c.x + r * 2.0)
                    .unwrap_or(panel_rect.center().x + 40.0);
                let anchor_y = sel_center.map(|c| c.y).unwrap_or(panel_rect.center().y);

                let mut set_clicked = false;
                let mut clear_clicked = false;
                let mut reset_kb_clicked = false;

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
                        let bound_key =
                            self.hexlander.bound_key(sel_hand, sel_index, Section::Main);
                        let binding_label = bound_key
                            .map(|k| format!("Key: {}", k.display_name()))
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

                        ui.separator();

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Reset all key bindings to defaults")
                                        .size(11.0)
                                        .color(Color32::from_rgb(220, 140, 60)),
                                )
                                .fill(Color32::from_rgb(40, 25, 10))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(160, 90, 30))),
                            )
                            .clicked()
                        {
                            reset_kb_clicked = true;
                        }
                    });

                if set_clicked {
                    match parse_ratio(&self.ratio_input) {
                        Ok((n, d)) => {
                            if let Some(k) = self.hexlander.keys.iter_mut().find(|k| {
                                k.section == Section::Main
                                    && k.hand == sel_hand
                                    && k.index == sel_index
                            }) {
                                k.ratio = Some((n, d));
                            }
                            self.ratio_error = None;
                            crate::config::save(&self.hexlander);
                        }
                        Err(msg) => {
                            self.ratio_error = Some(msg);
                        }
                    }
                }

                if clear_clicked {
                    if let Some(k) = self.hexlander.keys.iter_mut().find(|k| {
                        k.section == Section::Main && k.hand == sel_hand && k.index == sel_index
                    }) {
                        k.ratio = None;
                    }
                    self.ratio_input.clear();
                    self.ratio_error = None;
                    crate::config::save(&self.hexlander);
                }

                if reset_kb_clicked {
                    self.hexlander.keyboard_map = crate::hexlander::default_keyboard_map();
                    self.awaiting_keyboard_bind = false;
                    crate::config::save(&self.hexlander);
                }
            }

            // --- Thumb edit popup ---
            if let Some((sel_hand, sel_index)) = self.selected_thumb {
                let sel_center = key_data
                    .iter()
                    .find(|&&(h, i, _, s, _, _, _)| {
                        h == sel_hand && i == sel_index && s == Section::Thumb
                    })
                    .map(|&(_, _, _, _, c, _, _)| c);

                let hand_name = if sel_hand == 0 { "Left" } else { "Right" };
                let win_title = format!("Thumb — {} · #{}", hand_name, sel_index);

                let anchor_x = sel_center
                    .map(|c| c.x + r * 2.0)
                    .unwrap_or(panel_rect.center().x + 40.0);
                let anchor_y = sel_center.map(|c| c.y).unwrap_or(panel_rect.center().y);

                let mut set_clicked = false;
                let mut clear_clicked = false;
                let mut reset_kb_clicked = false;

                egui::Window::new(&win_title)
                    .id(egui::Id::new("thumb_edit_popup"))
                    .fixed_pos(egui::pos2(anchor_x, anchor_y))
                    .collapsible(false)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.label("Assign action:");

                        let current_label = self
                            .thumb_action_selection
                            .map(|i| ALL_THUMB_ACTIONS[i].label())
                            .unwrap_or("None (unassigned)");

                        egui::ComboBox::from_id_salt("thumb_action_combo")
                            .selected_text(current_label)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_value(
                                        &mut self.thumb_action_selection,
                                        None,
                                        "None (unassigned)",
                                    )
                                    .clicked()
                                {}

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
                        let bound_key =
                            self.hexlander
                                .bound_key(sel_hand, sel_index, Section::Thumb);
                        let binding_label = bound_key
                            .map(|k| format!("Key: {}", k.display_name()))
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

                        ui.separator();

                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Reset all key bindings to defaults")
                                        .size(11.0)
                                        .color(Color32::from_rgb(220, 140, 60)),
                                )
                                .fill(Color32::from_rgb(40, 25, 10))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(160, 90, 30))),
                            )
                            .clicked()
                        {
                            reset_kb_clicked = true;
                        }
                    });

                if set_clicked {
                    let new_action = self.thumb_action_selection.map(|i| ALL_THUMB_ACTIONS[i]);
                    if let Some(k) = self.hexlander.keys.iter_mut().find(|k| {
                        k.section == Section::Thumb && k.hand == sel_hand && k.index == sel_index
                    }) {
                        k.action = new_action;
                    }
                    crate::config::save(&self.hexlander);
                }

                if clear_clicked {
                    if let Some(k) = self.hexlander.keys.iter_mut().find(|k| {
                        k.section == Section::Thumb && k.hand == sel_hand && k.index == sel_index
                    }) {
                        k.action = None;
                    }
                    self.thumb_action_selection = None;
                    crate::config::save(&self.hexlander);
                }

                if reset_kb_clicked {
                    self.hexlander.keyboard_map = crate::hexlander::default_keyboard_map();
                    self.awaiting_keyboard_bind = false;
                    crate::config::save(&self.hexlander);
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

/// Encode a Hexlander key's (hand, index, section) as a unique u64 id.
fn hexlander_key_id(hand: u8, index: u8, section: Section) -> u64 {
    let section_bit: u64 = if section == Section::Thumb {
        1 << 16
    } else {
        0
    };
    0x8000_0000_u64 | section_bit | ((hand as u64) << 8) | index as u64
}

/// Compute the frequency for a Hexlander key relative to the current fundamental.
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
    let n = parts[0]
        .trim()
        .parse::<u32>()
        .map_err(|_| "Numerator must be a positive integer".to_string())?;
    let d = parts[1]
        .trim()
        .parse::<u32>()
        .map_err(|_| "Denominator must be a positive integer".to_string())?;
    if n == 0 {
        return Err("Numerator must be > 0".into());
    }
    if d == 0 {
        return Err("Denominator must be > 0".into());
    }
    Ok((n, d))
}
