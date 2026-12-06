//! The fixed stoichiometry of everything a strain can do.
//!
//! Each reaction lists what one unit of it adds to (positive) or takes from (negative) the
//! water, the water molecules it forms, and the biomass it builds. Every one balances carbon,
//! nitrogen, phosphorus and oxygen exactly; a test checks that. Networks choose how much of a
//! reaction to run, never what it does.
//!
//! Building biomass is written formally with oxygen released (`FIX_C`, `N_FROM_NO3`,
//! `N_FROM_NO2`, `N_FROM_N2`). The organism pays for that with energy from its own respiration, which
//! consumes oxygen, so the net of the two is the real overall chemistry.

use crate::fields::Field;
use crate::inventory::{Elements, field_elements};

pub struct Reaction {
    pub name: &'static str,
    /// Change of each field per unit of reaction, in mol (alkalinity in equivalents).
    pub fields: &'static [(Field, f64)],
    /// Water molecules formed (positive) or split (negative).
    pub h2o: f64,
    /// Biomass built, as carbon, nitrogen and phosphorus.
    pub biomass_c: f64,
    pub biomass_n: f64,
    pub biomass_p: f64,
    /// A coral's stored carbohydrate formed, mol C (CH2O).
    pub reserve_c: f64,
    /// A coral's skeleton formed, mol CaCO3.
    pub skeleton: f64,
    /// Energy released (positive) or needed (negative), kJ. Zero where the cost depends on
    /// the organism and is applied by the budget.
    pub energy_kj: f64,
}

impl Reaction {
    /// The change of one field per unit of reaction; 0 if the reaction does not touch it.
    pub fn coefficient(&self, f: Field) -> f64 {
        self.fields.iter().find(|(field, _)| *field == f).map_or(0.0, |(_, c)| *c)
    }
}

const fn reaction(name: &'static str, fields: &'static [(Field, f64)], h2o: f64, energy_kj: f64) -> Reaction {
    Reaction {
        name,
        fields,
        h2o,
        biomass_c: 0.0,
        biomass_n: 0.0,
        biomass_p: 0.0,
        reserve_c: 0.0,
        skeleton: 0.0,
        energy_kj,
    }
}

use Field::*;

/// Organic carbon burnt with oxygen: CH2O + O2 -> CO2 + H2O.
pub const RESP: Reaction = reaction("resp", &[(DomLC, -1.0), (O2, -1.0), (Dic, 1.0)], 1.0, 479.0);

/// Organic carbon burnt with nitrate: CH2O + 0.8 HNO3 -> CO2 + 0.4 N2 + 1.4 H2O.
pub const DENIT: Reaction =
    reaction("denit", &[(DomLC, -1.0), (No3, -0.8), (Dic, 1.0), (N2, 0.4), (Alk, 0.8)], 1.4, 453.0);

/// Ammonia to nitrite: NH3 + 1.5 O2 -> HNO2 + H2O.
pub const AMM_OX: Reaction = reaction("amm_ox", &[(Tan, -1.0), (O2, -1.5), (No2, 1.0), (Alk, -2.0)], 1.0, 275.0);

/// Nitrite to nitrate: HNO2 + 0.5 O2 -> HNO3.
pub const NIT_OX: Reaction = reaction("nit_ox", &[(No2, -1.0), (O2, -0.5), (No3, 1.0)], 0.0, 74.0);

/// Carbon dioxide built into biomass: CO2 + H2O -> CH2O + O2.
pub const FIX_C: Reaction = Reaction { biomass_c: 1.0, ..reaction("fix_c", &[(Dic, -1.0), (O2, 1.0)], -1.0, 0.0) };

/// Dissolved organic carbon built into biomass.
pub const TAKE_C: Reaction = Reaction { biomass_c: 1.0, ..reaction("take_c", &[(DomLC, -1.0)], 0.0, 0.0) };

/// Fixed carbon released as dissolved organic matter: CO2 + H2O -> CH2O + O2.
pub const EXUDE: Reaction = reaction("exude", &[(Dic, -1.0), (O2, 1.0), (DomLC, 1.0)], -1.0, 0.0);

/// Ammonia built into biomass.
pub const N_FROM_TAN: Reaction =
    Reaction { biomass_n: 1.0, ..reaction("n_from_tan", &[(Tan, -1.0), (Alk, -1.0)], 0.0, 0.0) };

/// Nitrate reduced and built into biomass: HNO3 + H2O -> NH3 + 2 O2.
pub const N_FROM_NO3: Reaction =
    Reaction { biomass_n: 1.0, ..reaction("n_from_no3", &[(No3, -1.0), (O2, 2.0), (Alk, 1.0)], -1.0, -400.0) };

/// Nitrite reduced and built into biomass: HNO2 + H2O -> NH3 + 1.5 O2.
pub const N_FROM_NO2: Reaction =
    Reaction { biomass_n: 1.0, ..reaction("n_from_no2", &[(No2, -1.0), (O2, 1.5), (Alk, 1.0)], -1.0, -300.0) };

/// Dissolved nitrogen gas fixed into biomass: 0.5 N2 + 1.5 H2O -> NH3 + 0.75 O2.
pub const N_FROM_N2: Reaction =
    Reaction { biomass_n: 1.0, ..reaction("n_from_n2", &[(N2, -0.5), (O2, 0.75)], -1.5, -720.0) };

/// Organic nitrogen built into biomass as it is.
pub const N_FROM_DOM: Reaction = Reaction { biomass_n: 1.0, ..reaction("n_from_dom", &[(DomLN, -1.0)], 0.0, 0.0) };

/// Phosphate built into biomass.
pub const P_FROM_PO4: Reaction =
    Reaction { biomass_p: 1.0, ..reaction("p_from_po4", &[(Po4, -1.0), (Alk, 1.0)], 0.0, 0.0) };

/// Organic phosphorus built into biomass as it is.
pub const P_FROM_DOM: Reaction = Reaction { biomass_p: 1.0, ..reaction("p_from_dom", &[(DomLP, -1.0)], 0.0, 0.0) };

/// Organic nitrogen released as ammonia.
pub const MINERALISE_N: Reaction = reaction("mineralise_n", &[(DomLN, -1.0), (Tan, 1.0), (Alk, 1.0)], 0.0, 0.0);

/// Organic phosphorus released as phosphate.
pub const MINERALISE_P: Reaction = reaction("mineralise_p", &[(DomLP, -1.0), (Po4, 1.0), (Alk, -1.0)], 0.0, 0.0);

/// A coral stores the carbon its symbionts fix: CO2 + H2O -> CH2O + O2.
pub const STORE_C: Reaction = Reaction { reserve_c: 1.0, ..reaction("store_c", &[(Dic, -1.0), (O2, 1.0)], -1.0, 0.0) };

/// A coral burns its reserve: CH2O + O2 -> CO2 + H2O. As `RESP`.
pub const BURN_RESERVE: Reaction =
    Reaction { reserve_c: -1.0, ..reaction("burn_reserve", &[(O2, -1.0), (Dic, 1.0)], 1.0, 479.0) };

/// A coral's reserve built into tissue. The cost is the species' and is paid by `BURN_RESERVE`.
pub const BUILD_TISSUE: Reaction =
    Reaction { reserve_c: -1.0, biomass_c: 1.0, ..reaction("build_tissue", &[], 0.0, 0.0) };

/// A coral's reserve given off as mucus.
pub const MUCUS: Reaction = Reaction { reserve_c: -1.0, ..reaction("mucus", &[(DomLC, 1.0)], 0.0, 0.0) };

/// Dissolved organic carbon a coral took up through its tissue, into its reserve.
pub const ABSORB_C: Reaction = Reaction { reserve_c: 1.0, ..reaction("absorb_c", &[(DomLC, -1.0)], 0.0, 0.0) };

/// Particles a coral caught, digested into its reserve.
pub const DIGEST_C: Reaction = Reaction { reserve_c: 1.0, ..reaction("digest_c", &[(PomC, -1.0)], 0.0, 0.0) };

/// The nitrogen of digested particles, released as ammonia.
pub const DIGEST_N: Reaction = reaction("digest_n", &[(PomN, -1.0), (Tan, 1.0), (Alk, 1.0)], 0.0, 0.0);

/// The phosphorus of digested particles, released as phosphate.
pub const DIGEST_P: Reaction = reaction("digest_p", &[(PomP, -1.0), (Po4, 1.0), (Alk, -1.0)], 0.0, 0.0);

/// Skeleton laid down: Ca2+ + CO2 + H2O -> CaCO3 + 2 H+. The cost is the species'.
pub const CALCIFY: Reaction =
    Reaction { skeleton: 1.0, ..reaction("calcify", &[(Ca, -1.0), (Dic, -1.0), (Alk, -2.0)], -1.0, 0.0) };

pub const ALL: &[&Reaction] = &[
    &RESP,
    &DENIT,
    &AMM_OX,
    &NIT_OX,
    &FIX_C,
    &TAKE_C,
    &EXUDE,
    &N_FROM_TAN,
    &N_FROM_NO3,
    &N_FROM_NO2,
    &N_FROM_N2,
    &N_FROM_DOM,
    &P_FROM_PO4,
    &P_FROM_DOM,
    &MINERALISE_N,
    &MINERALISE_P,
    &STORE_C,
    &BURN_RESERVE,
    &BUILD_TISSUE,
    &MUCUS,
    &DIGEST_C,
    &DIGEST_N,
    &DIGEST_P,
    &CALCIFY,
];

/// The net change of each element per unit of reaction, counting water and biomass.
/// Zero for a balanced reaction.
pub fn reaction_elements(r: &Reaction) -> Elements {
    let mut e = Elements::default();
    for (f, coefficient) in r.fields {
        e.add(field_elements(*f).scaled(*coefficient));
    }
    e.o += r.h2o; // one oxygen per water molecule
    e.c += r.biomass_c; // biomass carbon is CH2O
    e.o += r.biomass_c;
    e.n += r.biomass_n; // biomass nitrogen is NH3
    e.p += r.biomass_p; // biomass phosphorus is H3PO4
    e.o += 4.0 * r.biomass_p;
    e.c += r.reserve_c; // a coral's reserve is CH2O
    e.o += r.reserve_c;
    e.c += r.skeleton; // skeleton is CaCO3
    e.o += 3.0 * r.skeleton;
    e.ca += r.skeleton;
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Params;

    #[test]
    fn every_reaction_balances_c_n_p_o_ca() {
        for r in ALL {
            let e = reaction_elements(r);
            for (name, v) in [("C", e.c), ("N", e.n), ("P", e.p), ("O", e.o), ("Ca", e.ca)] {
                assert!(v.abs() < 1e-12, "{} does not balance {name}: {v}", r.name);
            }
        }
    }

    #[test]
    fn table_has_all_reactions_and_matches_params() {
        assert_eq!(ALL.len(), 24, "sixteen of the microbes and eight of the corals");
        let p = Params::default_params();
        assert_eq!(N_FROM_NO3.energy_kj, -p.microbe.cost_no3);
        assert_eq!(N_FROM_NO2.energy_kj, -p.microbe.cost_no2);
        assert_eq!(N_FROM_N2.energy_kj, -p.microbe.cost_nfix);
        let mut names: Vec<&str> = ALL.iter().map(|r| r.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 24, "reaction names are unique");
    }

    #[test]
    fn calcification_takes_two_alkalinity_per_calcium() {
        assert_eq!(CALCIFY.coefficient(Field::Alk) / CALCIFY.coefficient(Field::Ca), 2.0);
        assert_eq!(CALCIFY.coefficient(Field::Ca), -1.0);
        assert_eq!(CALCIFY.coefficient(Field::Dic), -1.0);
        assert_eq!(CALCIFY.skeleton, 1.0);
        // a coral's reserve burns as dissolved organic carbon does
        assert_eq!(BURN_RESERVE.energy_kj, RESP.energy_kj);
        assert_eq!(STORE_C.reserve_c, 1.0);
        assert_eq!(STORE_C.coefficient(Field::O2), 1.0);
    }

    #[test]
    fn energy_yielding_reactions() {
        assert_eq!(RESP.energy_kj, 479.0);
        assert_eq!(DENIT.energy_kj, 453.0);
        assert_eq!(AMM_OX.energy_kj, 275.0);
        assert_eq!(NIT_OX.energy_kj, 74.0);
    }

    #[test]
    fn alkalinity_follows_the_textbook() {
        // nitrification consumes two equivalents per nitrogen, denitrification returns one
        assert_eq!(AMM_OX.coefficient(Field::Alk), -2.0);
        assert_eq!(NIT_OX.coefficient(Field::Alk), 0.0);
        assert_eq!(DENIT.coefficient(Field::Alk) / -DENIT.coefficient(Field::No3), 1.0);
        // taking up ammonium acidifies, taking up nitrate does the opposite
        assert_eq!(N_FROM_TAN.coefficient(Field::Alk), -1.0);
        assert_eq!(N_FROM_NO3.coefficient(Field::Alk), 1.0);
        assert_eq!(MINERALISE_N.coefficient(Field::Alk), 1.0);
    }
}
