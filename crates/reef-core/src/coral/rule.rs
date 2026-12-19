//! Detailed coral behaviour over the existing patch senses and outputs. All branches and dials
//! are author's calls frozen before the network/rule comparison.

use serde::{Deserialize, Serialize};

use crate::behaviour::Dials;
use crate::coral::brain::*;
use crate::coral::species::Body;
use crate::net::{N_IN, N_OUT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoralRule {
    Pocillopora,
    Xenia,
    /// The plating Montipora: Pocillopora's rule without attack and without brooding
    /// (design 2026-12-12-montipora-design.md).
    Montipora,
    /// The glass anemone: no dials and no decisions here. Its colony's behaviour is
    /// `CoralBehaviour::Polyp`, the outputs its polyp's rule wrote, so `decide` is never asked.
    Anemone,
}

impl CoralRule {
    pub fn dial_names(self) -> &'static [&'static str] {
        match self {
            CoralRule::Pocillopora => &["ext_lit", "ext_dark", "touch_ext", "feed_gain"],
            CoralRule::Xenia => &["ext_lit", "ext_dark", "touch_ext", "feed_gain", "pulse_lit", "pulse_dark"],
            CoralRule::Montipora => &["ext_lit", "ext_dark", "touch_ext", "feed_gain"],
            CoralRule::Anemone => &[],
        }
    }

    /// `touch_close_at` is `coral.touch_close_at` (`touched`).
    pub fn decide(self, x: &[f32; N_IN], d: &Dials, body: &Body, touch_close_at: f32) -> [f32; N_OUT] {
        const EXT_LIT: usize = 0;
        const EXT_DARK: usize = 1;
        const TOUCH_EXT: usize = 2;
        const FEED_GAIN: usize = 3;
        const PULSE_LIT: usize = 4;
        const PULSE_DARK: usize = 5;
        let d = &d.0;
        let mut o = [0.0; N_OUT];
        if self == CoralRule::Anemone {
            return o;
        }
        let lit = x[CIN_LIGHT] >= 0.05;
        let mut extend = if lit { d[EXT_LIT] } else { d[EXT_DARK] };
        extend *= 0.5 + 0.5 * (1.0 - (-x[CIN_FLOW]).exp());
        // A stressed Montipora keeps its polyps out and feeds at full gain: bleached M. capitata
        // raise their feeding (Levas et al. 2013, PLoS ONE 8:e63267, read 2026-12-12, citing
        // Grottoli, Rodrigues & Palardy 2006). Other corals draw in under stress.
        let stressed = x[CIN_STRESS] >= 0.5;
        let feeds_harder = self == CoralRule::Montipora && stressed;
        let retracted = touched(x[CIN_TOUCH], touch_close_at) || (stressed && !feeds_harder);
        if retracted {
            extend = d[TOUCH_EXT];
        }
        o[COUT_EXTEND] = extend;
        let gain = if feeds_harder { 1.0 } else { d[FEED_GAIN] };
        o[COUT_FEED] = gain * extend * (1.0 - (-x[CIN_FOOD]).exp());
        if self == CoralRule::Pocillopora && x[CIN_FOREIGN] > 0.5 {
            o[COUT_ATTACK] = 0.5;
        }
        o[COUT_MUCUS] = mucus(x[CIN_RESERVE], x[CIN_STRESS]);
        o[COUT_EXPEL] = expel(x[CIN_STRESS], body);
        if self == CoralRule::Pocillopora
            && x[CIN_RESERVE] >= (1.0 + body.reserve_keep / 0.1).ln() as f32
        {
            o[COUT_SPAWN] = 1.0;
        }
        if self == CoralRule::Xenia {
            o[COUT_PULSE] = if retracted {
                0.0
            } else if lit {
                d[PULSE_LIT]
            } else {
                d[PULSE_DARK]
            };
        }
        o
    }
}

/// Whether a touch `touch` keeps a coral's (or an anemone's) polyps drawn in: while it is above
/// `close_at` (`coral.touch_close_at`). A touch fades exponentially (`coral.touch_fade_s`), so
/// it ends at this threshold, not when it reaches 0 (owner, 2026-12-19).
pub fn touched(touch: f32, close_at: f32) -> bool {
    touch > close_at
}

/// The mucus output of a coral's rule (and an anemone's polyp's, `animal::polyp::decide`) for a
/// reserve input `reserve` (`CIN_RESERVE`) and a stress `stress`: none while the reserve is
/// nearly spent, else the stress, at least 0.1.
pub fn mucus(reserve: f32, stress: f32) -> f32 {
    if reserve < 0.05 { 0.0 } else { stress.max(0.1).clamp(0.0, 1.0) }
}

/// The expel output of a coral's rule (and an anemone's polyp's) for a stress `stress`: the
/// stress from the species' `bleach_at` up, else none.
pub fn expel(stress: f32, body: &Body) -> f32 {
    if stress >= body.bleach_at as f32 { stress.clamp(0.0, 1.0) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behaviour::starting_dials;
    use crate::coral::species::built_in;

    /// The default `coral.touch_close_at`.
    const CLOSE_AT: f32 = 0.05;

    fn decide(rule: CoralRule, x: &[f32; N_IN]) -> [f32; N_OUT] {
        let def = built_in().into_iter().find(|d| d.rule == rule).unwrap();
        rule.decide(x, &starting_dials(&def.dials), &def.body, CLOSE_AT)
    }

    #[test]
    fn extension_follows_light_flow_touch_and_stress() {
        let mut x = [0.0; N_IN];
        x[CIN_LIGHT] = 1.0;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_EXTEND], 0.475);
        x[CIN_FLOW] = 2.0f32.ln();
        assert!((decide(CoralRule::Pocillopora, &x)[COUT_EXTEND] - 0.7125).abs() < 1e-6);
        x[CIN_LIGHT] = 0.049;
        assert!((decide(CoralRule::Pocillopora, &x)[COUT_EXTEND] - 0.7125).abs() < 1e-6);
        x[CIN_TOUCH] = CLOSE_AT + 0.001;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_EXTEND], 0.05);
        x[CIN_TOUCH] = 0.0;
        x[CIN_STRESS] = 0.5;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_EXTEND], 0.05);
    }

    #[test]
    fn a_touch_ends_at_the_threshold() {
        assert_eq!(CLOSE_AT, crate::params::Params::default_params().coral.touch_close_at as f32);
        let mut x = [0.0; N_IN];
        x[CIN_LIGHT] = 1.0;
        let open = decide(CoralRule::Pocillopora, &x)[COUT_EXTEND];
        assert!(open > 0.05);
        for rule in [CoralRule::Pocillopora, CoralRule::Xenia, CoralRule::Montipora] {
            let def = built_in().into_iter().find(|d| d.rule == rule).unwrap();
            let touch_ext = def.dials[2].start;
            x[CIN_TOUCH] = CLOSE_AT + 1e-4;
            assert_eq!(decide(rule, &x)[COUT_EXTEND], touch_ext, "{rule:?} just above");
            x[CIN_TOUCH] = CLOSE_AT - 1e-4;
            assert!(decide(rule, &x)[COUT_EXTEND] > touch_ext, "{rule:?} just below: open again");
            x[CIN_TOUCH] = 0.0;
        }
        // a full touch fading at `touch_fade_s` ends after ln(1 / close_at) fade times
        let fade_s = crate::params::Params::default_params().coral.touch_fade_s;
        let ends_s = (1.0 / CLOSE_AT as f64).ln() * fade_s;
        assert!((850.0..950.0).contains(&ends_s), "about a quarter hour: {ends_s} s");
    }

    #[test]
    fn feeding_follows_extended_area_and_saturates_with_food() {
        let mut x = [0.0; N_IN];
        x[CIN_LIGHT] = 1.0;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_FEED], 0.0);
        x[CIN_FOOD] = 2.0f32.ln();
        assert!((decide(CoralRule::Pocillopora, &x)[COUT_FEED] - 0.11875).abs() < 1e-6);
    }

    #[test]
    fn attack_mucus_and_expulsion_are_explicit() {
        let mut x = [0.0; N_IN];
        x[CIN_RESERVE] = 0.5;
        x[CIN_FOREIGN] = 1.0;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_ATTACK], 0.5);
        assert_eq!(decide(CoralRule::Xenia, &x)[COUT_ATTACK], 0.0);
        x[CIN_FOREIGN] = 0.5;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_ATTACK], 0.0);
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_MUCUS], 0.1);
        x[CIN_STRESS] = 1.4;
        let o = decide(CoralRule::Pocillopora, &x);
        assert_eq!((o[COUT_MUCUS], o[COUT_EXPEL]), (1.0, 1.0));
    }

    #[test]
    fn spawning_uses_reserve_threshold_and_only_pocillopora_broods() {
        let def = built_in().remove(0);
        let mut x = [0.0; N_IN];
        x[CIN_RESERVE] = (1.0 + def.body.reserve_keep / 0.1).ln() as f32;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_SPAWN], 1.0);
        assert_eq!(decide(CoralRule::Xenia, &x)[COUT_SPAWN], 0.0);
        x[CIN_RESERVE] -= 0.001;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_SPAWN], 0.0);
    }

    #[test]
    fn montipora_neither_attacks_nor_broods_nor_pulses() {
        let def = built_in().into_iter().find(|d| d.rule == CoralRule::Montipora).unwrap();
        let mut x = [0.0; N_IN];
        x[CIN_LIGHT] = 1.0;
        x[CIN_FOREIGN] = 1.0;
        x[CIN_RESERVE] = (1.0 + def.body.reserve_keep / 0.1).ln() as f32 + 1.0;
        let o = decide(CoralRule::Montipora, &x);
        assert_eq!((o[COUT_ATTACK], o[COUT_SPAWN], o[COUT_PULSE]), (0.0, 0.0, 0.0));
        assert!(o[COUT_EXTEND] > 0.0);
        x[CIN_TOUCH] = 1.0;
        assert_eq!(decide(CoralRule::Montipora, &x)[COUT_EXTEND], def.dials[2].start);
    }

    #[test]
    fn a_stressed_montipora_stays_out_and_feeds_harder_where_pocillopora_draws_in() {
        let mut x = [0.0; N_IN];
        x[CIN_LIGHT] = 1.0;
        x[CIN_FOOD] = 2.0f32.ln();
        let calm = decide(CoralRule::Montipora, &x);
        x[CIN_STRESS] = 0.6;
        let stressed = decide(CoralRule::Montipora, &x);
        assert_eq!(stressed[COUT_EXTEND], calm[COUT_EXTEND]);
        assert!(stressed[COUT_FEED] > calm[COUT_FEED]);
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_EXTEND], 0.05);
        x[CIN_TOUCH] = 0.5;
        assert_eq!(decide(CoralRule::Montipora, &x)[COUT_FEED], 0.05 * 0.5);
    }

    #[test]
    fn xenia_pulses_lit_and_dark_and_unused_outputs_are_zero() {
        let mut x = [0.0; N_IN];
        x[CIN_LIGHT] = 0.05;
        assert_eq!(decide(CoralRule::Xenia, &x)[COUT_PULSE], 0.95);
        x[CIN_LIGHT] = 0.049;
        assert_eq!(decide(CoralRule::Xenia, &x)[COUT_PULSE], 0.05);
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_PULSE], 0.0);
        for rule in [CoralRule::Pocillopora, CoralRule::Xenia] {
            assert!(decide(rule, &x)[7..].iter().all(|&v| v == 0.0));
        }
    }

    #[test]
    fn xenia_rule_stops_pulsing_when_retracted_and_mucus_and_expel_are_guarded() {
        let mut x = [0.0; N_IN];
        x[CIN_LIGHT] = 1.0;
        x[CIN_RESERVE] = 0.5;
        // Touched Xenia stops pulsing.
        x[CIN_TOUCH] = 0.5;
        assert_eq!(decide(CoralRule::Xenia, &x)[COUT_PULSE], 0.0);
        // Stressed Xenia stops pulsing.
        x[CIN_TOUCH] = 0.0;
        x[CIN_STRESS] = 0.5;
        assert_eq!(decide(CoralRule::Xenia, &x)[COUT_PULSE], 0.0);
        // Dark Xenia uses pulse_dark (0.05) when calm.
        x[CIN_STRESS] = 0.0;
        x[CIN_LIGHT] = 0.0;
        assert_eq!(decide(CoralRule::Xenia, &x)[COUT_PULSE], 0.05);
        // Mucus is clamped to <= 1.0 and zero when starving.
        x[CIN_STRESS] = 1.4;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_MUCUS], 1.0);
        x[CIN_RESERVE] = 0.01;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_MUCUS], 0.0);
        // Expel is 0 below bleach_at and positive at or above bleach_at.
        x[CIN_STRESS] = 0.2;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_EXPEL], 0.0);
        x[CIN_STRESS] = 0.5;
        assert_eq!(decide(CoralRule::Pocillopora, &x)[COUT_EXPEL], 0.5);
    }
}
