//! Element accounting: what every field is made of, and what crossed the tank's boundary.
//!
//! Conventions: dissolved inorganic carbon counts as CO2 (1 C, 2 O); organic carbon as CH2O
//! (1 C, 1 O); organic nitrogen as NH3 (1 N); organic phosphorus as H3PO4 (1 P, 4 O).
//! Oxygen that moves into or out of water molecules is tracked in `Ledger::water_o`.

use serde::{Deserialize, Serialize};

use crate::fields::Field;

/// Moles of each conserved element.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Elements {
    pub c: f64,
    pub n: f64,
    pub p: f64,
    pub o: f64,
    pub ca: f64,
    pub si: f64,
}

impl Elements {
    pub fn scaled(self, k: f64) -> Elements {
        Elements { c: self.c * k, n: self.n * k, p: self.p * k, o: self.o * k, ca: self.ca * k, si: self.si * k }
    }

    pub fn add(&mut self, e: Elements) {
        self.c += e.c;
        self.n += e.n;
        self.p += e.p;
        self.o += e.o;
        self.ca += e.ca;
        self.si += e.si;
    }

    /// The largest relative difference over the six elements; 0 where both are zero.
    pub fn rel_diff(self, other: Elements) -> f64 {
        let pairs = [
            (self.c, other.c),
            (self.n, other.n),
            (self.p, other.p),
            (self.o, other.o),
            (self.ca, other.ca),
            (self.si, other.si),
        ];
        pairs
            .into_iter()
            .map(|(a, b)| {
                let scale = a.abs().max(b.abs());
                if scale == 0.0 { 0.0 } else { (a - b).abs() / scale }
            })
            .fold(0.0, f64::max)
    }
}

/// Elements in one mol of a field.
pub fn field_elements(f: Field) -> Elements {
    let z = Elements::default();
    match f {
        Field::O2 => Elements { o: 2.0, ..z },
        Field::Dic => Elements { c: 1.0, o: 2.0, ..z },
        Field::Alk | Field::Mg => z,
        Field::Ca => Elements { ca: 1.0, ..z },
        Field::Tan => Elements { n: 1.0, ..z },
        Field::No2 => Elements { n: 1.0, o: 2.0, ..z },
        Field::No3 => Elements { n: 1.0, o: 3.0, ..z },
        Field::Po4 => Elements { p: 1.0, o: 4.0, ..z },
        Field::N2 => Elements { n: 2.0, ..z },
        // silicate and shells both count as SiO2
        Field::Si | Field::Opal => Elements { si: 1.0, o: 2.0, ..z },
        Field::DomLC | Field::DomRC | Field::PomC => Elements { c: 1.0, o: 1.0, ..z },
        Field::DomLN | Field::DomRN | Field::PomN => Elements { n: 1.0, ..z },
        Field::DomLP | Field::DomRP | Field::PomP => Elements { p: 1.0, o: 4.0, ..z },
    }
}

/// All biomass has the Redfield composition C106 N16 P1.
pub const BIOMASS_N_PER_C: f64 = 16.0 / 106.0;
pub const BIOMASS_P_PER_C: f64 = 1.0 / 106.0;

/// Elements in biomass holding one mol of carbon.
pub fn biomass_elements() -> Elements {
    Elements { c: 1.0, n: BIOMASS_N_PER_C, p: BIOMASS_P_PER_C, o: 1.0 + 4.0 * BIOMASS_P_PER_C, ca: 0.0, si: 0.0 }
}

/// Elements held in a set of field amounts (mol).
pub fn amounts_elements(amounts: &[f64; crate::fields::N_FIELDS]) -> Elements {
    let mut total = Elements::default();
    for f in Field::ALL {
        total.add(field_elements(f).scaled(amounts[f as usize]));
    }
    total
}

/// Everything that crossed the tank's boundary since the world was created.
#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Ledger {
    /// Feeding, dosing, gas dissolving in, new water.
    pub imported: Elements,
    /// Skimming, gas escaping, water removed.
    pub exported: Elements,
    /// Net oxygen atoms that reactions moved into water molecules.
    pub water_o: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::Field;

    #[test]
    fn element_table() {
        assert_eq!(field_elements(Field::O2), Elements { o: 2.0, ..Default::default() });
        assert_eq!(field_elements(Field::No3), Elements { n: 1.0, o: 3.0, ..Default::default() });
        assert_eq!(field_elements(Field::Dic), Elements { c: 1.0, o: 2.0, ..Default::default() });
        assert_eq!(field_elements(Field::N2), Elements { n: 2.0, ..Default::default() });
        assert_eq!(field_elements(Field::Ca), Elements { ca: 1.0, ..Default::default() });
        assert_eq!(field_elements(Field::DomRC), Elements { c: 1.0, o: 1.0, ..Default::default() });
        assert_eq!(field_elements(Field::PomN), Elements { n: 1.0, ..Default::default() });
        assert_eq!(field_elements(Field::PomP), Elements { p: 1.0, o: 4.0, ..Default::default() });
        assert_eq!(field_elements(Field::Alk), Elements::default());
        assert_eq!(field_elements(Field::Mg), Elements::default());
        assert!((biomass_elements().o - (1.0 + 4.0 / 106.0)).abs() < 1e-15);
        assert!((biomass_elements().n - 16.0 / 106.0).abs() < 1e-15);
    }

    #[test]
    fn arithmetic() {
        let mut e = Elements { c: 1.0, n: 2.0, ..Default::default() };
        e.add(Elements { c: 0.5, o: 3.0, ..Default::default() }.scaled(2.0));
        assert_eq!(e, Elements { c: 2.0, n: 2.0, o: 6.0, ..Default::default() });
    }

    #[test]
    fn rel_diff_is_the_largest_relative_gap() {
        let a = Elements { c: 100.0, n: 10.0, ..Default::default() };
        let b = Elements { c: 101.0, n: 10.0, ..Default::default() };
        assert!((a.rel_diff(b) - 1.0 / 101.0).abs() < 1e-12);
        assert_eq!(a.rel_diff(a), 0.0);
        assert_eq!(Elements::default().rel_diff(Elements::default()), 0.0);
    }
}

#[cfg(test)]
mod amount_tests {
    use super::*;
    use crate::fields::{Field, N_FIELDS};

    #[test]
    fn amounts_add_up_by_element() {
        let mut a = [0.0; N_FIELDS];
        a[Field::No3 as usize] = 2.0;
        a[Field::Dic as usize] = 1.0;
        a[Field::PomP as usize] = 0.5;
        a[Field::Alk as usize] = 9.0;
        assert_eq!(amounts_elements(&a), Elements { c: 1.0, n: 2.0, p: 0.5, o: 6.0 + 2.0 + 2.0, ca: 0.0, si: 0.0 });
    }
}
