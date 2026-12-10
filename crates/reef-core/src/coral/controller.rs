//! Persisted coral behaviour: an existing network or a species rule with inherited dials.

use serde::{Deserialize, Serialize};

use crate::behaviour::{DialDef, Dials, starting_dials};
use crate::coral::Corals;
use crate::coral::rule::CoralRule;
use crate::coral::species::Body;
use crate::dynamics::perturb_net;
use crate::net::{N_IN, N_OUT, Net};
use crate::params::Params;
use crate::rng::Rng;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CoralBehaviour {
    Network(Net),
    Rule(Dials),
}

impl CoralBehaviour {
    pub fn network(&self) -> Option<&Net> {
        match self {
            CoralBehaviour::Network(net) => Some(net),
            CoralBehaviour::Rule(_) => None,
        }
    }

    pub fn network_mut(&mut self) -> Option<&mut Net> {
        match self {
            CoralBehaviour::Network(net) => Some(net),
            CoralBehaviour::Rule(_) => None,
        }
    }

    pub fn answers(&self, rule: CoralRule, body: &Body, inputs: &[[f32; N_IN]]) -> Vec<[f32; N_OUT]> {
        match self {
            CoralBehaviour::Network(net) => crate::coral::brain::answers(net, inputs),
            CoralBehaviour::Rule(dials) => inputs.iter().map(|x| rule.decide(x, dials, body)).collect(),
        }
    }

    pub fn mutated(&self, defs: &[DialDef], seed: u64, step: u64, parent_id: u64, p: &Params) -> CoralBehaviour {
        match self {
            CoralBehaviour::Network(net) => {
                let mut child = net.clone();
                perturb_net(&mut child, seed, step, parent_id, p);
                CoralBehaviour::Network(child)
            }
            CoralBehaviour::Rule(dials) => CoralBehaviour::Rule(
                dials.mutated(defs, &mut Rng::new(seed, step, parent_id), p.microbe.mut_sigma as f32),
            ),
        }
    }

    pub fn is_valid(&self, defs: &[DialDef]) -> bool {
        match self {
            CoralBehaviour::Network(net) => net
                .w1
                .iter()
                .flatten()
                .chain(&net.b1)
                .chain(net.w2.iter().flatten())
                .chain(&net.b2)
                .all(|v| v.is_finite()),
            CoralBehaviour::Rule(dials) => {
                dials.is_finite() && dials.0.iter().zip(defs).all(|(v, d)| *v >= d.min && *v <= d.max)
            }
        }
    }
}

impl Corals {
    /// Switches a comparison copy to starting-dial rules, leaving every body and saved stock intact.
    pub fn use_rules(&mut self) {
        let Corals { species, colonies, adrift, .. } = self;
        for c in colonies.iter_mut() {
            c.behaviour = CoralBehaviour::Rule(starting_dials(&species[c.species as usize].dials));
        }
        for piece in adrift.iter_mut() {
            piece.behaviour = CoralBehaviour::Rule(starting_dials(&species[piece.species as usize].dials));
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::coral::brain::{answers, seeded_net};
    use crate::coral::drift::Piece;
    use crate::coral::species::built_in;
    use crate::dynamics::perturb_net;
    use crate::params::Params;

    #[test]
    fn network_controller_answers_exactly_as_the_existing_block() {
        let net = seeded_net(true);
        let inputs = vec![[0.0; N_IN], [0.3; N_IN], [1.0; N_IN]];
        let controller = CoralBehaviour::Network(net.clone());
        let body = built_in().remove(1).body;
        assert_eq!(controller.answers(CoralRule::Xenia, &body, &inputs), answers(&net, &inputs));
        assert_eq!(controller.answers(CoralRule::Xenia, &body, &inputs), controller.answers(CoralRule::Xenia, &body, &inputs));
    }

    #[test]
    fn controller_inheritance_preserves_kind_and_uses_the_existing_spread() {
        let defs = built_in();
        let p = Params::default_params();
        let net = seeded_net(false);
        let mut expected = net.clone();
        perturb_net(&mut expected, 7, 11, 3, &p);
        let child = CoralBehaviour::Network(net).mutated(&defs[0].dials, 7, 11, 3, &p);
        assert_eq!(child, CoralBehaviour::Network(expected));
        let parent = CoralBehaviour::Rule(starting_dials(&defs[0].dials));
        let a = parent.mutated(&defs[0].dials, 7, 11, 3, &p);
        let b = parent.mutated(&defs[0].dials, 7, 11, 3, &p);
        assert_eq!(a, b);
        assert_ne!(a, parent);
        let CoralBehaviour::Rule(d) = a else { panic!("rule child became a network") };
        for (v, def) in d.0.iter().zip(&defs[0].dials) {
            assert!(v.is_finite() && *v >= def.min && *v <= def.max);
        }
    }

    #[test]
    fn use_rules_changes_only_colony_and_drift_controllers() {
        let mut w = crate::testutil::coral_world(3);
        let id = w.corals.next_id;
        w.corals.next_id += 1;
        w.corals.adrift.push(Piece {
            id, species: 1, form: 0, parent: None,
            behaviour: CoralBehaviour::Network(seeded_net(true)),
            host_c: 3e-3, sym_c: 1e-4, reserve_c: 5e-4,
            x: 2.0, y: 3.0, depth: 0.5, since_step: 0,
        });
        let before = w.corals.clone();
        w.corals.use_rules();
        for (old, new) in before.colonies.iter().zip(&w.corals.colonies) {
            assert_eq!(new.cells, old.cells);
            assert_eq!((new.tissue_c(), new.reserve_c, new.skeleton_mol), (old.tissue_c(), old.reserve_c, old.skeleton_mol));
            assert_eq!(new.behaviour, CoralBehaviour::Rule(starting_dials(&w.corals.species[new.species as usize].dials)));
        }
        assert_eq!(w.corals.adrift[0].behaviour, CoralBehaviour::Rule(starting_dials(&w.corals.species[1].dials)));
        assert_eq!((w.corals.adrift[0].host_c, w.corals.adrift[0].sym_c, w.corals.adrift[0].reserve_c),
            (before.adrift[0].host_c, before.adrift[0].sym_c, before.adrift[0].reserve_c));
        assert_eq!(w.corals.species.iter().map(|s| &s.stock).collect::<Vec<_>>(), before.species.iter().map(|s| &s.stock).collect::<Vec<_>>());
    }
}
