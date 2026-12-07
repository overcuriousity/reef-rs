//! The keeper's advice: how much to feed, whether a water change is due and how much of the
//! water it should replace. Computed from the tank as it stands and its measurement log; the
//! page only shows it.
//!
//! The limits are the server's own parameters (`params/advice.toml`, `{ value, unit, source }`
//! like the simulation's), built into the binary and not saved with tanks: the simulation never
//! reads them.

use std::sync::OnceLock;

use serde::Deserialize;

/// The advice's parameters. Concentrations in mol/m³, as the wire has them.
#[derive(Clone, Debug, PartialEq)]
pub struct AdviceParams {
    pub no3_limit: f64,
    pub po4_limit: f64,
    pub tan_limit: f64,
    pub no2_limit: f64,
    /// The share of its limit a suggested change brings the worst reading back to.
    pub target_share: f64,
    /// The least and the largest share of the open water a suggested change replaces.
    pub min_change: f64,
    pub max_change: f64,
    /// Tank days over which a reading's trend is taken.
    pub trend_days: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    limits: RawLimits,
    change: RawChange,
    trend: RawTrend,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLimits {
    no3: f64,
    po4: f64,
    tan: f64,
    no2: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChange {
    target_share: f64,
    min: f64,
    max: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrend {
    days: u64,
}

impl AdviceParams {
    /// The parameters built into the program.
    pub fn builtin() -> &'static AdviceParams {
        static BUILTIN: OnceLock<AdviceParams> = OnceLock::new();
        BUILTIN.get_or_init(|| {
            AdviceParams::from_toml(include_str!("../../params/advice.toml")).expect("the built-in advice file is valid")
        })
    }

    /// Parameters from the text of an advice file: every entry annotated, no key missing or
    /// unknown, and every value in its range.
    pub fn from_toml(s: &str) -> Result<AdviceParams, String> {
        let table: toml::Table = s.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let plain = reef_core::params::strip_annotations(&toml::Value::Table(table), "")?;
        let raw: Raw = plain.try_into().map_err(|e: toml::de::Error| e.to_string())?;
        let p = AdviceParams {
            no3_limit: raw.limits.no3,
            po4_limit: raw.limits.po4,
            tan_limit: raw.limits.tan,
            no2_limit: raw.limits.no2,
            target_share: raw.change.target_share,
            min_change: raw.change.min,
            max_change: raw.change.max,
            trend_days: raw.trend.days,
        };
        for (name, v) in [("limits.no3", p.no3_limit), ("limits.po4", p.po4_limit), ("limits.tan", p.tan_limit), ("limits.no2", p.no2_limit)] {
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("{name} must be above 0, not {v}"));
            }
        }
        if !(p.target_share > 0.0 && p.target_share < 1.0) {
            return Err(format!("change.target_share must lie between 0 and 1, not {}", p.target_share));
        }
        if !(p.min_change > 0.0 && p.min_change <= p.max_change && p.max_change <= 0.5) {
            return Err(format!("change.min ({}) and change.max ({}) must satisfy 0 < min <= max <= 0.5", p.min_change, p.max_change));
        }
        if p.trend_days == 0 {
            return Err("trend.days must be at least 1".into());
        }
        Ok(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = include_str!("../../params/advice.toml");

    #[test]
    fn builtin_parameters_load() {
        let p = AdviceParams::builtin();
        for v in [p.no3_limit, p.po4_limit, p.tan_limit, p.no2_limit] {
            assert!(v.is_finite() && v > 0.0, "{p:?}");
        }
        assert!(p.target_share > 0.0 && p.target_share < 1.0);
        assert!(p.min_change <= p.max_change && p.max_change <= 0.5);
        assert_eq!(p.trend_days, 3);
        assert_eq!((p.target_share, p.min_change, p.max_change), (0.8, 0.05, 0.25));
    }

    #[test]
    fn an_entry_without_a_source_is_refused() {
        let broken = FILE.replacen("source = \"decided in the keeper panels design, 2026-12-07 (author's call)\"", "x = 1", 1);
        assert_ne!(broken, FILE);
        let err = AdviceParams::from_toml(&broken).unwrap_err();
        assert!(err.contains("source") || err.contains("unexpected"), "{err}");
    }

    #[test]
    fn an_unknown_key_is_refused() {
        let extra = format!("{FILE}\n[more]\nthing = {{ value = 1.0, unit = \"u\", source = \"s\" }}\n");
        assert!(AdviceParams::from_toml(&extra).is_err());
    }

    #[test]
    fn a_limit_of_zero_is_refused() {
        let zero = FILE.replacen("no3 = { value = 0.16,", "no3 = { value = 0.0,", 1);
        assert_ne!(zero, FILE);
        assert!(AdviceParams::from_toml(&zero).unwrap_err().contains("limits.no3"));
    }
}
