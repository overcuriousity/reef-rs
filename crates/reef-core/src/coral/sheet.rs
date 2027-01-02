//! A species sheet: the prose a keeper reads about a species, beside its definition
//! (`species/<name>/sheet.toml`). The program's own text, never saved with a tank: a tank's
//! species of a known name carry the program's sheet, a stranger none.

use serde::{Deserialize, Serialize};

/// What a keeper reads about a species.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    /// One or two short lines: what it is and how it looks.
    pub summary: String,
    /// Where it comes from.
    pub origin: String,
    /// What it wants, one statement each.
    pub care: Vec<Statement>,
}

/// One statement of a sheet and where it comes from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub text: String,
    /// What it rests on: a publication, or a note for whoever works on the program. Kept in the
    /// file only: the page is never sent it.
    #[serde(skip_serializing)]
    pub source: String,
}

impl Sheet {
    /// A sheet from the text of its file. Every part must be there and say something, and
    /// every statement must name its source: a publication, so one with a year in it.
    pub fn from_toml(s: &str) -> Result<Sheet, String> {
        let sheet: Sheet = toml::from_str(s).map_err(|e| e.to_string())?;
        if sheet.summary.trim().is_empty() || sheet.origin.trim().is_empty() || sheet.care.is_empty() {
            return Err("a sheet needs a summary, an origin and at least one care statement".into());
        }
        if let Some(i) = sheet.care.iter().position(|c| c.text.trim().is_empty() || c.source.trim().is_empty()) {
            return Err(format!("care statement {i} has no text or no source"));
        }
        if let Some(i) = sheet.care.iter().position(|c| !names_a_year(&c.source)) {
            return Err(format!("care statement {i}: its source names no publication (no year in it)"));
        }
        Ok(sheet)
    }
}

/// Whether `s` holds a year of publication: four digits from 1700 to 2099, standing alone.
fn names_a_year(s: &str) -> bool {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(3)).any(|i| {
        let four = &b[i..i + 4];
        four.iter().all(u8::is_ascii_digit)
            && (four[0] == b'1' && four[1] >= b'7' || four[0] == b'2' && four[1] == b'0')
            && (i == 0 || !b[i - 1].is_ascii_digit())
            && b.get(i + 4).is_none_or(|c| !c.is_ascii_digit())
    })
}

/// The sheet of the built-in species `name`, or `None` for a species the program does not
/// know. A sheet file that does not read stops the program here, named.
pub fn built_in(name: &str) -> Option<Sheet> {
    let text = match name {
        "pocillopora_damicornis" => include_str!("../../species/pocillopora_damicornis/sheet.toml"),
        "pulsing_xenia" => include_str!("../../species/pulsing_xenia/sheet.toml"),
        "montipora_capricornis" => include_str!("../../species/montipora_capricornis/sheet.toml"),
        "exaiptasia_diaphana" => include_str!("../../species/exaiptasia_diaphana/sheet.toml"),
        _ => return None,
    };
    Some(Sheet::from_toml(text).unwrap_or_else(|e| panic!("{name}: sheet.toml: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_species_has_a_sheet() {
        for sp in crate::coral::species::built_in() {
            let sheet = &sp.sheet;
            assert!(!sheet.summary.trim().is_empty(), "{}", sp.name);
            assert!(!sheet.origin.trim().is_empty(), "{}", sp.name);
            assert!((3..=6).contains(&sheet.care.len()), "{}: {} statements", sp.name, sheet.care.len());
            for c in &sheet.care {
                assert!(!c.text.trim().is_empty() && !c.source.trim().is_empty(), "{}: {c:?}", sp.name);
            }
            assert_eq!(Some(sheet.clone()), built_in(&sp.name));
        }
        assert_eq!(built_in("a_stranger"), None);
    }

    /// A keeper reads labels and facts, not prose, and never where a statement comes from.
    #[test]
    fn what_a_keeper_reads_is_short() {
        let words = |s: &str| s.split_whitespace().count();
        let corals = crate::coral::species::built_in().into_iter().map(|s| (s.name, s.sheet));
        let animals = crate::animal::species::built_in_animals().into_iter().map(|d| (d.name, d.sheet));
        for (name, sheet) in corals.chain(animals) {
            assert!(words(&sheet.summary) <= 16, "{name}: {}", sheet.summary);
            assert!(words(&sheet.origin) <= 8, "{name}: {}", sheet.origin);
            for c in &sheet.care {
                assert!(words(&c.text) <= 12, "{name}: {}", c.text);
            }
            let sent = serde_json::to_string(&sheet).unwrap();
            assert!(!sent.contains("source") && !sent.contains("owner"), "{name}: {sent}");
        }
    }

    #[test]
    fn a_statement_without_a_source_is_refused() {
        let text = "summary = \"s\"\norigin = \"o\"\n[[care]]\ntext = \"t\"\nsource = \" \"\n";
        assert!(Sheet::from_toml(text).unwrap_err().contains("no source"));
        assert!(Sheet::from_toml("summary = \"s\"\norigin = \"o\"\ncare = []\n").is_err());
        let recalled = "summary = \"s\"\norigin = \"o\"\n[[care]]\ntext = \"t\"\nsource = \"recalled\"\n";
        assert!(Sheet::from_toml(recalled).unwrap_err().contains("no publication"));
        let cited = "summary = \"s\"\norigin = \"o\"\n[[care]]\ntext = \"t\"\nsource = \"Smith 1990, J. 1:2\"\n";
        assert!(Sheet::from_toml(cited).is_ok());
    }
}
