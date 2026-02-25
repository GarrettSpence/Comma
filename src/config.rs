use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::lumatone::{key_map_id, LumatoneLayout, Section, ThumbAction};

fn map_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("lumatone_map.json"))
}

// ---------------------------------------------------------------------------
// Serialisation types
// ---------------------------------------------------------------------------

/// Current on-disk format.
#[derive(Serialize, Deserialize, Default)]
struct SaveFile {
    ratios: HashMap<String, (u32, u32)>,
    thumb_actions: HashMap<String, String>,
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

pub fn load(layout: &mut LumatoneLayout) {
    let Some(path) = map_path() else { return };
    let Ok(bytes) = std::fs::read(&path) else { return };

    // Try new format first.
    if let Ok(file) = serde_json::from_slice::<SaveFile>(&bytes) {
        apply_ratios(layout, &file.ratios);
        apply_actions(layout, &file.thumb_actions);
        return;
    }

    // Migration: old format was a flat HashMap<String, (u32, u32)>.
    if let Ok(old) = serde_json::from_slice::<HashMap<String, (u32, u32)>>(&bytes) {
        apply_ratios(layout, &old);
    }
}

pub fn save(layout: &LumatoneLayout) {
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
        .filter_map(|k| k.action.map(|a| (key_map_id(k.hand, k.index), a.to_str().to_owned())))
        .collect();

    let file = SaveFile { ratios, thumb_actions };
    if let Ok(json) = serde_json::to_string_pretty(&file) {
        let _ = std::fs::write(&path, json);
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn apply_ratios(layout: &mut LumatoneLayout, map: &HashMap<String, (u32, u32)>) {
    for key in layout.keys.iter_mut().filter(|k| k.section == Section::Main) {
        key.ratio = map.get(&key_map_id(key.hand, key.index)).copied();
    }
}

fn apply_actions(layout: &mut LumatoneLayout, map: &HashMap<String, String>) {
    for key in layout.keys.iter_mut().filter(|k| k.section == Section::Thumb) {
        key.action = map
            .get(&key_map_id(key.hand, key.index))
            .and_then(|s| ThumbAction::from_str(s));
    }
}
