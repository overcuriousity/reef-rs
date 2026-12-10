//! The experiments of stage 1: each reads a world (or a log) and writes one JSON result.

pub mod coral_rule;
pub mod log;
pub mod strata;
pub mod succession;
pub mod swing;

use std::path::Path;

use reef_core::strain::{Ability, N_ABILITIES};
use serde::Serialize;

/// Names of the abilities, in the order of `Ability::ALL` (the names the web protocol documents).
const ABILITY_NAMES: [&str; N_ABILITIES] = [
    "aerobic heterotroph",
    "ammonia oxidiser",
    "nitrite oxidiser",
    "denitrifier",
    "phototroph",
    "nitrogen fixer",
    "grazer",
    "silica shell",
];

/// The name of the group of strains that carry exactly these abilities: the names of the
/// abilities joined with "+". This is the one place that builds it.
pub fn group_name(abilities: u8) -> String {
    let names: Vec<&str> =
        Ability::ALL.iter().zip(ABILITY_NAMES).filter(|(a, _)| abilities & a.bit() != 0).map(|(_, n)| n).collect();
    if names.is_empty() { "no ability".to_string() } else { names.join("+") }
}

/// Writes a result as pretty JSON with a final newline.
pub fn write_result<T: Serialize>(result: &T, path: &Path) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(result).map_err(|e| e.to_string())?;
    text.push('\n');
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_are_named_by_their_abilities() {
        assert_eq!(group_name(Ability::AmmOx.bit()), "ammonia oxidiser");
        assert_eq!(group_name(Ability::Photo.bit() | Ability::Shell.bit()), "phototroph+silica shell");
        assert_eq!(group_name(0), "no ability");
        for (a, name) in Ability::ALL.iter().zip([
            "aerobic heterotroph",
            "ammonia oxidiser",
            "nitrite oxidiser",
            "denitrifier",
            "phototroph",
            "nitrogen fixer",
            "grazer",
            "silica shell",
        ]) {
            assert_eq!(group_name(a.bit()), name);
        }
        assert_eq!(ABILITY_NAMES.len(), Ability::ALL.len());
    }
}
