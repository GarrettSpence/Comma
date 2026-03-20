use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::hexlander::{
    default_keyboard_map, hexlander_kb_str, key_from_str, key_map_id, parse_hexlander_kb_str,
    HexlanderLayout, PhysicalKey, Section, ThumbAction,
};

fn map_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("hexlander_map.json"))
}

// ---------------------------------------------------------------------------
// Serialisation types
// ---------------------------------------------------------------------------

/// Current on-disk format.
#[derive(Serialize, Deserialize, Default)]
struct SaveFile {
    ratios: HashMap<String, (u32, u32)>,
    thumb_actions: HashMap<String, String>,
    /// Physical-key → "hand:index:section" mappings. Missing = use defaults.
    #[serde(default)]
    keyboard_map: HashMap<String, String>,
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

pub fn load(layout: &mut HexlanderLayout) {
    let Some(path) = map_path() else { return };
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };

    // Try new format first.
    if let Ok(file) = serde_json::from_slice::<SaveFile>(&bytes) {
        apply_ratios(layout, &file.ratios);
        apply_actions(layout, &file.thumb_actions);
        if file.keyboard_map.is_empty() {
            layout.keyboard_map = default_keyboard_map();
        } else {
            apply_keyboard_map(layout, &file.keyboard_map);
        }
        return;
    }

    // Migration: old format was a flat HashMap<String, (u32, u32)>.
    if let Ok(old) = serde_json::from_slice::<HashMap<String, (u32, u32)>>(&bytes) {
        apply_ratios(layout, &old);
        // keyboard_map already set to defaults in HexlanderLayout::new
    }
}

pub fn save(layout: &HexlanderLayout) {
    let Some(path) = map_path() else { return };

    let ratios: HashMap<String, (u32, u32)> = layout
        .keys
        .iter()
        .filter(|k| k.section == Section::Main)
        .filter_map(|k| k.ratio.map(|r| (key_map_id(k.hand, k.index), r)))
        .collect();

    let thumb_actions: HashMap<String, String> = layout
        .keys
        .iter()
        .filter(|k| k.section == Section::Thumb)
        .filter_map(|k| {
            k.action
                .map(|a| (key_map_id(k.hand, k.index), a.to_str().to_owned()))
        })
        .collect();

    let keyboard_map: HashMap<String, String> = layout
        .keyboard_map
        .iter()
        .map(|(&k, &(hand, index, section))| (k.to_str(), hexlander_kb_str(hand, index, section)))
        .collect();

    let file = SaveFile {
        ratios,
        thumb_actions,
        keyboard_map,
    };
    if let Ok(json) = serde_json::to_string_pretty(&file) {
        let _ = std::fs::write(&path, json);
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn apply_ratios(layout: &mut HexlanderLayout, map: &HashMap<String, (u32, u32)>) {
    for key in layout
        .keys
        .iter_mut()
        .filter(|k| k.section == Section::Main)
    {
        key.ratio = map.get(&key_map_id(key.hand, key.index)).copied();
    }
}

fn apply_actions(layout: &mut HexlanderLayout, map: &HashMap<String, String>) {
    for key in layout
        .keys
        .iter_mut()
        .filter(|k| k.section == Section::Thumb)
    {
        key.action = map
            .get(&key_map_id(key.hand, key.index))
            .and_then(|s| ThumbAction::from_str(s));
    }
}

fn apply_keyboard_map(layout: &mut HexlanderLayout, map: &HashMap<String, String>) {
    layout.keyboard_map.clear();
    for (key_name, hexlander_str) in map {
        // Try new PhysicalKey format first (handles "Shift", "Ctrl", "Alt", and all egui keys).
        // key_from_str is kept for the old plain-egui-key migration path but PhysicalKey::from_str
        // is a superset, so we use that exclusively here.
        if let (Some(pk), Some(triple)) = (
            PhysicalKey::from_str(key_name),
            parse_hexlander_kb_str(hexlander_str),
        ) {
            layout.keyboard_map.insert(pk, triple);
        }
    }
}

// Suppress unused-import warning — key_from_str is still pub API used elsewhere.
#[allow(dead_code)]
fn _keep_key_from_str_alive() {
    let _ = key_from_str("A");
}
