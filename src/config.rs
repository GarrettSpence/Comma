use std::path::PathBuf;

use crate::lumatone::{key_map_id, KeyMap, LumatoneLayout};

/// Path to the JSON file stored next to the executable.
fn map_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    Some(exe.parent()?.join("lumatone_map.json"))
}

/// Load the saved key map from disk and apply it to the layout.
/// Silently does nothing if the file is missing or unreadable.
pub fn load(layout: &mut LumatoneLayout) {
    let Some(path) = map_path() else { return };
    let Ok(bytes) = std::fs::read(&path) else { return };
    let Ok(map) = serde_json::from_slice::<KeyMap>(&bytes) else { return };

    for key in layout.keys.iter_mut() {
        let id = key_map_id(key.hand, key.index);
        key.ratio = map.get(&id).copied();
    }
}

/// Serialise the current ratios from the layout and write them to disk.
/// Silently does nothing if the path cannot be determined or the write fails.
pub fn save(layout: &LumatoneLayout) {
    let Some(path) = map_path() else { return };

    let map: KeyMap = layout
        .keys
        .iter()
        .filter_map(|k| {
            k.ratio.map(|r| (key_map_id(k.hand, k.index), r))
        })
        .collect();

    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(&path, json);
    }
}
