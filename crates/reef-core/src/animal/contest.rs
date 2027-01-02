//! What an animal does about a rival (design 2027-01-02-fighting-design.md): while it notices one it lets it be,
//! threatens, attacks or gives way, anew every step. It chooses by a small network of its own, one layer, that
//! starts with an inborn leaning and learns from what came of it: food, effort, pain and stress. To win earns nothing in
//! itself, and how many animals there are is no input. For any species with a `[fighter]` table. Pure functions: no `World`.

use serde::{Deserialize, Serialize};

/// What it can do about a rival.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stance {
    /// It goes on with what it was doing.
    #[default]
    LetBe = 0,
    /// It stays and shows its open mouth.
    Threaten = 1,
    /// It darts at the rival and bites.
    Attack = 2,
    /// It makes off, out of the rival's sight.
    GiveWay = 3,
}

impl Stance {
    pub const ALL: [Stance; 4] = [Stance::LetBe, Stance::Threaten, Stance::Attack, Stance::GiveWay];

    fn hostile(self) -> bool {
        matches!(self, Stance::Threaten | Stance::Attack)
    }
}

/// What a fighter's body can do and how it learns; the species file's `[fighter]`, units and sources there.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FighterDef {
    /// How far it notices a rival, and how far it bites, fine cells.
    pub notice_fine: f32,
    pub reach_fine: f32,
    /// The chance in a step that an attack lands a bite on one that stands up to it, and on one that does not.
    pub hit: f64,
    pub hit_chase: f64,
    /// How much a bite by one of its own weight hurts, as harm of that size would, and the share that is lasting harm.
    pub bite_pain: f64,
    pub bite_injury: f64,
    /// How many times its resting breathing it breathes while it threatens, and while it attacks or flees.
    pub threat_resp_mult: f64,
    pub chase_resp_mult: f64,
    /// How long a grown one can threaten, and attack or flee, until it is spent, s (in proportion to its length), and how long
    /// it rests until half of that is gone.
    pub spent_threat_s: f64,
    pub spent_chase_s: f64,
    pub rest_half_s: f64,
    /// How fast it learns from reward, and how much of a choice's credit is left at the next step.
    pub lr: f64,
    pub trace_decay: f64,
}

impl FighterDef {
    /// Every number with its name, for the species' check.
    pub fn numbers(&self) -> [(&'static str, f64); 13] {
        [
            ("fighter.notice_fine", f64::from(self.notice_fine)),
            ("fighter.reach_fine", f64::from(self.reach_fine)),
            ("fighter.hit", self.hit),
            ("fighter.hit_chase", self.hit_chase),
            ("fighter.bite_pain", self.bite_pain),
            ("fighter.bite_injury", self.bite_injury),
            ("fighter.threat_resp_mult", self.threat_resp_mult),
            ("fighter.chase_resp_mult", self.chase_resp_mult),
            ("fighter.spent_threat_s", self.spent_threat_s),
            ("fighter.spent_chase_s", self.spent_chase_s),
            ("fighter.rest_half_s", self.rest_half_s),
            ("fighter.lr", self.lr),
            ("fighter.trace_decay", self.trace_decay),
        ]
    }
}

/// A rival as an animal sees it now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rival {
    pub id: u64,
    /// How much heavier the animal is than it: the difference of their weights over the sum, -1 to 1.
    pub heavier: f32,
    /// How near it is: 0 at the edge of its notice, 1 beside it.
    pub near: f32,
    /// What it does about the animal; `None` if it is busy with another or with nobody.
    pub to_me: Option<Stance>,
    /// What it would take of the food in sight, days of the animal's upkeep (`loss`), and whether both want one hole.
    pub food: f32,
    pub hole: bool,
}

/// The carbon an animal with `room` in its gut gets less of `food` mol C because a rival with `its_room` eats too: both
/// take from it evenly by their room. Nothing where there is none or enough for both, most where there is enough for one.
pub fn loss(food: f64, room: f64, its_room: f64) -> f64 {
    let both = room + its_room;
    if both <= 0.0 { 0.0 } else { room.min(food) - room * (food / both).min(1.0) }
}

/// What the network reads.
pub const N_IN: usize = 19;
/// Food at stake that reads as half, days of upkeep (author's call: a thirtieth of a meal).
const FOOD_HALF: f32 = 0.03;
/// How a difference in weight reads as the chance to win, and the most that what it remembers of fights can shift that. In
/// swordtails whose sides differed by less than a tenth (in weight, a sixth) old fights decided, at 10 to 20 % they and size about
/// evened out, and from 20 % on (a third in weight) size alone told 77 % of the winners (Beaugrand et al. 1996). That these
/// numbers hold for other fish is an assumption; an earlier study of the same group found size weaker (1991).
const WEIGHT_TELLS: f32 = 3.3;
const MEMORY_TELLS: f32 = 0.35;
/// The share of a surprise it learns from one meeting: of the rival, and of itself (assumptions, as `prey_memory`; of itself
/// less, as winner and loser effects are weaker than size).
const RATE: f32 = 0.5;
const RATE_SELF: f32 = 0.2;
/// What it knows of a rival halves in so long, and what it has come to think of itself, s (damselfish knew an opponent for 5
/// to 10 days; winner and loser effects last hours in some fish and weeks in others).
const KNOWN_HALF_S: f64 = 5.0 * 86_400.0;
const SELF_HALF_S: f64 = 86_400.0;
/// How far a defeat or a bite at a place moves its expectation of trouble there toward sure, and how long it has to be there
/// in peace until that is halved, s (author's calls). Away from it, it forgets as it does a rival.
const PLACE_RATE: f32 = 0.5;
const PLACE_HALF_S: f64 = 3600.0;
/// Less than this it does not remember.
const LEAST: f32 = 1e-3;
/// A meeting is over when the rival has been out of its notice so long, s (author's call).
const OVER_S: f64 = 60.0;
/// A bite's pain is gone by half in so long, s (author's call).
const PAIN_HALF_S: f64 = 60.0;
/// Pain that reads as half.
const PAIN_HALF: f32 = 0.05;
/// What a reward an hour away is worth (author's call: a quarrel is over within the hour, and what life costs for the rest
/// of the day is none of its doing).
const DISCOUNT_PER_HOUR: f64 = 0.37;
/// The most one surprise counts, days of upkeep, and the largest weight.
const DELTA_MAX: f32 = 10.0;
const W_MAX: f32 = 12.0;

/// The inborn leaning: a row per thing read, a column per stance except `LetBe`, which is 0. It threatens where
/// something is at stake, bites where that did not help or the rival is weaker, and makes off from a stronger one that
/// threatens it. What an animal starts with, no more: it learns on from there. (Author's calls.)
#[rustfmt::skip]
const LEANING: [[f32; 3]; N_IN] = [
    // threaten, attack, give way
    [-6.0, -7.0, -6.0],  // always
    [ 0.0,  0.0,  0.0],  // likely to win
    [ 0.0,  0.0,  2.0],  // likely to lose
    [ 8.0,  6.0,  0.0],  // food at stake
    [ 8.0,  6.0,  0.0],  // a hole at stake
    [ 0.0,  5.0,  0.0],  // food, and likely to win
    [-8.0, -6.0,  2.0],  // food, and likely to lose
    [ 0.0,  5.0,  0.0],  // a hole, and likely to win
    [-8.0, -6.0,  2.0],  // a hole, and likely to lose
    [ 2.5,  3.0,  4.0],  // threatened (half) or attacked
    [ 0.0,  3.0, -4.0],  // that, and likely to win
    [-3.0, -4.0, 14.0],  // that, and likely to lose
    [-1.0, -1.5,  3.0],  // pain
    [-2.0, -3.0,  2.0],  // harm
    [ 0.0,  4.0,  0.0],  // it threatened, and the rival is still there
    [-8.0, -10.0, 0.0],  // the rival gives way
    [ 0.0,  0.0,  0.0],  // how near it is
    [-10.0, -14.0, 0.0], // tired
    [ 0.0,  0.0,  6.0],  // tired, and threatened or attacked
];

/// What an animal knows of its rivals, what it does about one now, and its network. Format 30.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contest {
    /// Its network, a column per stance after another, and the credit its recent choices still hold; empty while it is as
    /// inborn and no choice has been made.
    weights: Vec<f32>,
    credit: Vec<f32>,
    /// The same of the value: what it expects to come.
    value: Vec<f32>,
    value_credit: Vec<f32>,
    last_v: f32,
    /// Reward since the last step it learned, in days of upkeep.
    pub reward: f32,
    /// The rival of the meeting it is in, what it does about it, and how long since it noticed it, s.
    pub with: Option<u64>,
    pub stance: Stance,
    since_s: f64,
    /// Whether one of the two threatened or attacked in this meeting, and whether it has been decided.
    hostile: bool,
    decided: bool,
    /// How much the bites it took still hurt.
    pub pain: f32,
    /// How spent it is by threats, attacks and flights, 0 to 1; rest brings it back.
    pub tired: f32,
    /// Breathing for threats and chases since the last body step, resting breathing times s.
    pub effort_s: f64,
    /// How much better (above 0) or worse it thinks it does than its weight says: in general, and against each rival it
    /// remembers.
    pub of_itself: f32,
    pub known: Vec<(u64, f32)>,
    /// How much it expects to be beaten at each place, 0 to 1; the places are its species' own.
    pub beaten: Vec<(u16, f32)>,
}

impl Default for Contest {
    fn default() -> Self {
        Contest {
            weights: Vec::new(),
            credit: Vec::new(),
            value: Vec::new(),
            value_credit: Vec::new(),
            last_v: 0.0,
            reward: 0.0,
            with: None,
            stance: Stance::LetBe,
            since_s: 0.0,
            hostile: false,
            decided: false,
            pain: 0.0,
            tired: 0.0,
            effort_s: 0.0,
            of_itself: 0.0,
            known: Vec::new(),
            beaten: Vec::new(),
        }
    }
}

impl Contest {
    /// How sure it is to win against the rival `id`, -1 to 1: by weight, and by what it has learned.
    pub fn belief(&self, id: u64, heavier: f32) -> f32 {
        let known = self.known.iter().find(|(k, _)| *k == id).map_or(0.0, |k| k.1);
        let remembered = (known + self.of_itself).clamp(-MEMORY_TELLS, MEMORY_TELLS);
        (WEIGHT_TELLS * heavier + remembered).clamp(-1.0, 1.0)
    }

    /// How much it expects to be beaten at `place`, 0 to 1.
    pub fn dreads(&self, place: usize) -> f32 {
        self.beaten.iter().find(|b| usize::from(b.0) == place).map_or(0.0, |b| b.1)
    }

    /// It was beaten or bitten at `place`.
    pub fn beaten_at(&mut self, place: usize) {
        match self.beaten.iter_mut().find(|b| usize::from(b.0) == place) {
            Some(b) => b.1 += PLACE_RATE * (1.0 - b.1),
            None => self.beaten.push((place as u16, PLACE_RATE)),
        }
    }

    /// It is at `place` for `dt_s` and nobody threatens it: what it expects there fades.
    pub fn in_peace_at(&mut self, place: usize, dt_s: f64) {
        if let Some(b) = self.beaten.iter_mut().find(|b| usize::from(b.0) == place) {
            b.1 *= (-std::f64::consts::LN_2 * dt_s / PLACE_HALF_S).exp() as f32;
        }
    }

    /// Whether its meeting with `id` has been decided.
    pub fn decided_with(&self, id: u64) -> bool {
        self.with == Some(id) && self.decided
    }

    /// What its network reads of `r`, an animal with the harm `harm`.
    fn read(&self, r: &Rival, harm: f32) -> [f32; N_IN] {
        let b = self.belief(r.id, r.heavier);
        let (win, lose) = (b.max(0.0), (-b).max(0.0));
        let food = r.food.max(0.0) / (r.food.max(0.0) + FOOD_HALF);
        let hole = f32::from(u8::from(r.hole));
        let threat = match r.to_me {
            Some(Stance::Threaten) => 0.5,
            Some(Stance::Attack) => 1.0,
            _ => 0.0,
        };
        let yields = r.to_me == Some(Stance::GiveWay);
        let stays = self.with == Some(r.id) && self.stance.hostile() && !yields;
        [
            1.0, win, lose, food, hole, food * win, food * lose, hole * win, hole * lose, threat, threat * win, threat * lose,
            self.pain / (self.pain + PAIN_HALF), harm, f32::from(u8::from(stays)), f32::from(u8::from(yields)), r.near, self.tired,
            self.tired * threat,
        ]
    }

    fn weight(&self, i: usize, s: usize) -> f32 {
        self.weights.get((s - 1) * N_IN + i).copied().unwrap_or(LEANING[i][s - 1])
    }

    /// The chance of each stance at `x`.
    fn chances(&self, x: &[f32; N_IN]) -> [f32; 4] {
        let logit = |s: usize| if s == 0 { 0.0 } else { (0..N_IN).map(|i| x[i] * self.weight(i, s)).sum::<f32>() };
        let l: [f32; 4] = std::array::from_fn(logit);
        let top = l.iter().copied().fold(f32::MIN, f32::max);
        let e = l.map(|v| (v - top).exp());
        let sum: f32 = e.iter().sum();
        e.map(|v| v / sum)
    }

    /// Learns from what came since the last step (an actor-critic with traces, as the crab's network); `x` is what it reads
    /// now, `None` with no rival near.
    fn learn(&mut self, d: &FighterDef, x: Option<&[f32; N_IN]>, dt_s: f64, on: bool) {
        let reward = std::mem::take(&mut self.reward);
        if self.credit.is_empty() {
            return;
        }
        let keep = DISCOUNT_PER_HOUR.powf(dt_s / 3600.0) as f32;
        let v = x.map_or(0.0, |x| x.iter().zip(&self.value).map(|(a, b)| a * b).sum::<f32>());
        let delta = (reward + keep * v - self.last_v).clamp(-DELTA_MAX, DELTA_MAX);
        self.last_v = v;
        if on && delta.is_finite() {
            // a step that would overshoot its own surprise is cut, as in `crab_net::learn`
            let step = |credit: &[f32], kappa: f32| {
                let (lr, size) = (d.lr as f32, credit.iter().map(|c| c.abs()).sum::<f32>());
                delta * lr / (kappa * lr * delta.abs().max(1.0) * size).max(1.0)
            };
            let (by, by_value) = (step(&self.credit, 3.0), step(&self.value_credit, 2.0));
            self.weights.iter_mut().zip(&self.credit).for_each(|(w, c)| *w = (*w + by * c).clamp(-W_MAX, W_MAX));
            self.value.iter_mut().zip(&self.value_credit).for_each(|(w, c)| *w = (*w + by_value * c).clamp(-W_MAX, W_MAX));
        }
        let keep = keep * d.trace_decay as f32;
        let mut most = 0.0f32;
        for c in self.credit.iter_mut().chain(&mut self.value_credit) {
            *c *= keep;
            most = most.max(c.abs());
        }
        if x.is_none() && most < LEAST {
            // nothing is owed to any choice any more
            (self.credit, self.value_credit, self.last_v) = (Vec::new(), Vec::new(), 0.0);
        }
    }

    fn note(&mut self, x: &[f32; N_IN], p: &[f32; 4], s: Stance) {
        if self.weights.is_empty() {
            self.weights = (1..4).flat_map(|s| (0..N_IN).map(move |i| LEANING[i][s - 1])).collect();
            self.value = vec![0.0; N_IN];
        }
        if self.credit.is_empty() {
            (self.credit, self.value_credit) = (vec![0.0; 3 * N_IN], vec![0.0; N_IN]);
        }
        for k in 1..4 {
            let d = f32::from(u8::from(k == s as usize)) - p[k];
            for i in 0..N_IN {
                self.credit[(k - 1) * N_IN + i] += d * x[i];
            }
        }
        for i in 0..N_IN {
            self.value_credit[i] += x[i];
        }
    }

    /// The meeting ended for it: won or lost, against what it expected.
    fn decide(&mut self, id: u64, heavier: f32, won: bool) {
        let miss = if won { 1.0 } else { -1.0 } - self.belief(id, heavier);
        self.decided = true;
        self.of_itself = (self.of_itself + RATE_SELF * miss).clamp(-MEMORY_TELLS, MEMORY_TELLS);
        let known = self.known.iter().find(|(k, _)| *k == id).map_or(0.0, |k| k.1);
        self.known.retain(|(k, _)| *k != id);
        self.known.push((id, (known + RATE * miss).clamp(-MEMORY_TELLS, MEMORY_TELLS)));
    }

    /// The rival of its meeting, if it gave way to it, whether it still sees it or not, and how much heavier it is than that one:
    /// it has won, if the meeting was hostile.
    pub fn it_gave_way(&mut self, heavier: f32) {
        if let Some(id) = self.with.filter(|_| self.hostile && !self.decided && self.stance != Stance::GiveWay) {
            self.decide(id, heavier, true);
        }
    }

    /// A step of `dt_s`: what it does about the rival `r` it notices, an animal with the harm `harm`; `u` is a draw from 0 to
    /// 1. With nobody there it does nothing, and `u` is not used.
    pub fn meet(&mut self, d: &FighterDef, r: Option<&Rival>, harm: f32, u: f64, dt_s: f64, learns: bool) -> Stance {
        self.fade(dt_s);
        let Some(r) = r else {
            self.learn(d, None, dt_s, learns);
            self.stance = Stance::LetBe;
            self.since_s += dt_s;
            if self.since_s > OVER_S {
                (self.with, self.hostile, self.decided, self.since_s) = (None, false, false, 0.0);
            }
            return Stance::LetBe;
        };
        if self.with != Some(r.id) || self.since_s > OVER_S {
            (self.with, self.hostile, self.decided, self.stance) = (Some(r.id), false, false, Stance::LetBe);
        }
        self.since_s = 0.0;
        let x = self.read(r, harm);
        self.learn(d, Some(&x), dt_s, learns);
        let p = self.chances(&x);
        let mut sum = 0.0;
        let s = Stance::ALL.into_iter().find(|s| {
            sum += f64::from(p[*s as usize]);
            u < sum
        });
        let s = s.unwrap_or(Stance::LetBe);
        self.note(&x, &p, s);
        self.hostile |= s.hostile() || r.to_me.is_some_and(Stance::hostile);
        if s == Stance::GiveWay && self.hostile && !self.decided {
            self.decide(r.id, r.heavier, false);
        }
        self.stance = s;
        s
    }

    /// What its stance costs its body in `dt_s`: breathing above the `active` times its rest it breathes anyway, and strength;
    /// it is as long as `length` grown ones. Letting be, it rests.
    pub fn strain(&mut self, d: &FighterDef, active: f64, length: f64, dt_s: f64) {
        let (mult, lasts_s) = match self.stance {
            Stance::LetBe => {
                if self.tired > 0.0 {
                    let left = self.tired * (-std::f64::consts::LN_2 * dt_s / d.rest_half_s).exp() as f32;
                    self.tired = if left < LEAST { 0.0 } else { left };
                }
                return;
            }
            Stance::Threaten => (d.threat_resp_mult, d.spent_threat_s),
            Stance::Attack | Stance::GiveWay => (d.chase_resp_mult, d.spent_chase_s),
        };
        self.tired = (self.tired + (dt_s / (lasts_s * length.max(0.1))) as f32).min(1.0);
        self.effort_s += (mult - active).max(0.0) * dt_s;
    }

    /// It is bitten: `pain` hurts, by `w_harm` days of upkeep a unit.
    pub fn bitten(&mut self, pain: f32, w_harm: f32) {
        self.pain = (self.pain + pain).min(1.0);
        self.reward -= w_harm * pain;
    }

    fn fade(&mut self, dt_s: f64) {
        let left = |half: f64| (-std::f64::consts::LN_2 * dt_s / half).exp() as f32;
        let drop = |v: f32| if v.abs() < LEAST { 0.0 } else { v };
        if self.pain > 0.0 {
            self.pain = drop(self.pain * left(PAIN_HALF_S));
        }
        if self.of_itself != 0.0 {
            self.of_itself = drop(self.of_itself * left(SELF_HALF_S));
        }
        if !self.known.is_empty() {
            let by = left(KNOWN_HALF_S);
            self.known.iter_mut().for_each(|k| k.1 *= by);
            self.known.retain(|k| k.1.abs() >= LEAST);
        }
        if !self.beaten.is_empty() {
            let by = left(KNOWN_HALF_S);
            self.beaten.iter_mut().for_each(|b| b.1 *= by);
            self.beaten.retain(|b| b.1 >= LEAST);
        }
    }

    /// Whether its numbers are whole and in their range.
    pub fn check(&self) -> Result<(), String> {
        let long = |v: &Vec<f32>, n: usize| v.is_empty() || v.len() == n;
        let all = self.weights.iter().chain(&self.credit).chain(&self.value).chain(&self.value_credit);
        let one = [self.last_v, self.reward, self.pain, self.tired, self.of_itself];
        let fine = all.chain(&one).chain(self.known.iter().map(|k| &k.1)).chain(self.beaten.iter().map(|b| &b.1)).all(|v| v.is_finite());
        let sized = long(&self.weights, 3 * N_IN) && long(&self.credit, 3 * N_IN) && long(&self.value, N_IN) && long(&self.value_credit, N_IN);
        let times = [self.since_s, self.effort_s].iter().all(|v| v.is_finite() && *v >= 0.0);
        let paired = self.weights.is_empty() == self.value.is_empty() && self.credit.is_empty() == self.value_credit.is_empty();
        if fine && sized && times && paired && (self.credit.is_empty() || !self.weights.is_empty()) {
            Ok(())
        } else {
            Err("what an animal knows of its rivals holds a number that is none, or too few".into())
        }
    }
}

/// How much a bite of an animal of `by` mol C hurts one of `of` mol C, as harm of that size would.
pub fn bite_pain(d: &FighterDef, by: f64, of: f64) -> f32 {
    (d.bite_pain * (by / of).max(0.0).powf(2.0 / 3.0)).min(1.0) as f32
}

/// How much heavier `me` is than `other`: the difference over the sum.
pub fn heavier(me: f64, other: f64) -> f32 {
    ((me - other) / (me + other)) as f32
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn fighter() -> FighterDef {
        let defs = crate::animal::species::built_in_animals();
        defs.into_iter().find_map(|d| d.fighter).expect("a fighter")
    }

    fn rival(heavier: f32) -> Rival {
        Rival { id: 7, heavier, near: 0.5, to_me: None, food: 0.0, hole: false }
    }

    /// The likeliest stance of a new animal toward `r`.
    fn likeliest(c: &Contest, r: &Rival) -> Stance {
        let p = c.chances(&c.read(r, 0.0));
        Stance::ALL.into_iter().max_by(|a, b| p[*a as usize].total_cmp(&p[*b as usize])).unwrap()
    }

    #[test]
    fn a_rival_costs_most_where_there_is_food_for_one() {
        let l: Vec<f64> = [0.0, 0.5, 1.0, 1.5, 2.0, 9.0].iter().map(|f| loss(*f, 1.0, 1.0)).collect();
        assert_eq!(l, [0.0, 0.25, 0.5, 0.25, 0.0, 0.0]);
        assert_eq!(loss(1.0, 0.0, 1.0), 0.0, "a full one loses nothing");
        assert!(loss(1.0, 0.0, 0.0) == 0.0 && loss(1.0, 1.0, 0.2) < loss(1.0, 1.0, 1.0));
    }

    #[test]
    fn with_nothing_at_stake_it_lets_even_a_weaker_rival_be() {
        let c = Contest::default();
        for h in [-0.6, 0.0, 0.6] {
            assert_eq!(likeliest(&c, &rival(h)), Stance::LetBe);
        }
    }

    #[test]
    fn at_stake_it_bites_the_weaker_threatens_its_equal_and_makes_off_from_the_stronger() {
        let c = Contest::default();
        for (food, hole) in [(1.0, false), (0.0, true)] {
            let r = |h| Rival { food, hole, ..rival(h) };
            assert_eq!(likeliest(&c, &r(0.6)), Stance::Attack);
            assert_eq!(likeliest(&c, &r(0.0)), Stance::Threaten);
            assert_eq!(likeliest(&c, &r(-0.6)), Stance::LetBe, "it goes on while nobody minds");
            assert_eq!(likeliest(&c, &Rival { to_me: Some(Stance::Threaten), ..r(-0.6) }), Stance::GiveWay);
            assert_eq!(likeliest(&c, &Rival { to_me: Some(Stance::GiveWay), ..r(0.6) }), Stance::LetBe, "no need to chase on");
        }
    }

    #[test]
    fn a_threat_that_did_not_help_is_followed_by_a_bite() {
        let d = fighter();
        let mut c = Contest::default();
        let r = Rival { hole: true, ..rival(0.0) };
        assert_eq!(c.meet(&d, Some(&r), 0.0, 0.5, 10.0, true), Stance::Threaten);
        assert_eq!(likeliest(&c, &r), Stance::Attack);
    }

    #[test]
    fn who_lost_gives_way_sooner_and_who_won_is_bolder_until_it_is_forgotten() {
        let d = fighter();
        let attacked = Rival { to_me: Some(Stance::Attack), ..rival(0.0) };
        let mut c = Contest::default();
        // (a draw of 1 - is the last stance, to give way)
        assert_eq!(c.meet(&d, Some(&attacked), 0.0, 0.999, 10.0, true), Stance::GiveWay);
        assert!((c.belief(7, 0.0) + 0.35).abs() < 1e-6 && (c.belief(8, 0.0) + 0.2).abs() < 1e-6, "most against that one");
        c.meet(&d, Some(&attacked), 0.0, 0.999, 10.0, true);
        assert!((c.belief(7, 0.0) + 0.35).abs() < 1e-3, "one meeting counts once");
        let mut won = Contest::default();
        won.meet(&d, Some(&Rival { hole: true, ..rival(0.0) }), 0.0, 0.5, 10.0, true);
        won.it_gave_way(0.0);
        won.it_gave_way(0.0);
        assert!((won.belief(7, 0.0) - 0.35).abs() < 1e-3);
        for _ in 0..40 {
            won.meet(&d, None, 0.0, 0.0, 86_400.0, true);
        }
        assert!(won.belief(7, 0.0).abs() < 0.01 && won.with.is_none());
    }

    #[test]
    fn old_fights_tell_between_equals_and_size_between_unequals() {
        let d = fighter();
        let mut c = Contest::default();
        let by = |ratio: f64| heavier(ratio, 1.0);
        for _ in 0..20 {
            c.meet(&d, Some(&Rival { to_me: Some(Stance::Attack), ..rival(by(1.1)) }), 0.0, 0.999, 10.0, true);
            (0..9).for_each(|_| {
                c.meet(&d, None, 0.0, 0.0, 10.0, true);
            });
        }
        assert!(c.belief(7, by(1.1)) < -0.1, "beaten by one a tenth lighter, it does not trust its weight");
        assert!(c.belief(7, by(1.43)) > 0.2, "against one a third lighter it does");
    }

    #[test]
    fn it_expects_trouble_where_it_was_beaten_until_it_finds_peace_there() {
        let mut c = Contest::default();
        c.beaten_at(3);
        c.beaten_at(3);
        assert!(c.dreads(3) == 0.75 && c.dreads(4) == 0.0);
        c.in_peace_at(3, 3600.0);
        assert!((c.dreads(3) - 0.375).abs() < 1e-6);
        c.meet(&fighter(), None, 0.0, 0.0, 30.0 * 86_400.0, true);
        assert!(c.dreads(3) < 0.01);
        c.beaten_at(1);
        c.beaten[0].1 = f32::NAN;
        assert!(c.check().is_err());
    }

    #[test]
    fn what_was_expected_teaches_nothing_and_peace_decides_nothing() {
        let d = fighter();
        let mut c = Contest::default();
        c.meet(&d, Some(&Rival { to_me: Some(Stance::Attack), ..rival(-0.9) }), 0.0, 0.999, 10.0, true);
        assert_eq!(c.belief(8, 0.0), 0.0, "it lost to one twice its weight");
        let mut c = Contest::default();
        c.meet(&d, Some(&rival(0.0)), 0.0, 0.0, 10.0, true);
        c.it_gave_way(0.0);
        assert!(c.known.is_empty() && c.of_itself == 0.0);
    }

    #[test]
    fn it_unlearns_what_only_hurts_and_keeps_what_pays() {
        let d = fighter();
        let r = Rival { food: 1.0, ..rival(0.0) };
        let after = |reward: f32| {
            let mut c = Contest::default();
            let mut rng = crate::rng::Rng::new(1, 2, 3);
            for _ in 0..400 {
                let s = c.meet(&d, Some(&r), 0.0, rng.unit(), 10.0, true);
                if s.hostile() {
                    c.reward += reward;
                }
                for _ in 0..30 {
                    c.meet(&d, None, 0.0, 0.0, 60.0, true);
                }
            }
            c.check().unwrap();
            let p = c.chances(&c.read(&r, 0.0));
            p[1] + p[2]
        };
        let new = Contest::default().chances(&Contest::default().read(&r, 0.0));
        let (hurt, paid, were) = (after(-0.25), after(0.25), new[1] + new[2]);
        assert!(hurt < 0.6 * were && paid > 0.95 * were, "{hurt} {paid} of {were}");
    }

    #[test]
    fn a_long_standoff_that_costs_little_does_not_upset_what_it_learned() {
        let d = fighter();
        let mut c = Contest::default();
        let mut rng = crate::rng::Rng::new(7, 8, 9);
        let r = Rival { food: 1.0, hole: true, to_me: Some(Stance::Threaten), ..rival(0.0) };
        for k in 0..20_000 {
            c.meet(&d, Some(&r), 0.0, rng.unit(), 10.0, true);
            c.strain(&d, 2.5, 0.6, 10.0);
            // (a body step a minute: what it burns)
            c.reward -= if k % 6 == 0 { 0.003 } else { 0.0 };
        }
        // it expects no more than what comes: 0.18 of a day's upkeep in the hour
        let v: f32 = c.read(&r, 0.0).iter().zip(&c.value).map(|(x, v)| x * v).sum();
        assert!((-0.4..0.0).contains(&v), "{:?}", c.value);
        let most = |s: usize| (0..N_IN).map(|i| (c.weight(i, s) - LEANING[i][s - 1]).abs()).fold(0.0, f32::max);
        assert!((1..4).all(|s| most(s) < 3.0), "{} {} {}", most(1), most(2), most(3));
    }

    #[test]
    fn two_equals_at_one_hole_end_it_before_long_and_rest() {
        let d = fighter();
        let mut rng = crate::rng::Rng::new(4, 5, 6);
        let mut long = 0;
        for _ in 0..50 {
            let mut both = [Contest::default(), Contest::default()];
            let mut last = [None, None];
            let steps = (1..=360).find(|_| {
                let now = [0, 1].map(|k: usize| {
                    let r = Rival { id: 1 - k as u64, hole: true, to_me: last[1 - k], ..rival(0.0) };
                    let s = both[k].meet(&d, Some(&r), 0.0, rng.unit(), 10.0, true);
                    both[k].strain(&d, 2.5, 0.6, 10.0);
                    Some(s)
                });
                last = now;
                now.contains(&Some(Stance::GiveWay))
            });
            long += u32::from(steps.is_none_or(|n| n > 90));
            both[0].stance = Stance::LetBe;
            (0..2000).for_each(|_| both[0].strain(&d, 2.5, 0.6, 10.0));
            assert_eq!(both[0].tired, 0.0);
        }
        assert!(long <= 5, "{long} of 50 over a quarter of an hour");
    }

    #[test]
    fn alone_nothing_of_it_changes() {
        let mut c = Contest::default();
        for _ in 0..5 {
            assert_eq!(c.meet(&fighter(), None, 0.3, 0.0, 10.0, true), Stance::LetBe);
        }
        c.since_s = 0.0;
        assert_eq!(c, Contest::default());
    }

    #[test]
    fn a_larger_animal_bites_harder_and_effort_adds_up() {
        let d = fighter();
        assert!((f64::from(bite_pain(&d, 1.0, 1.0)) - d.bite_pain).abs() < 1e-9);
        assert!(bite_pain(&d, 2.0, 1.0) > bite_pain(&d, 1.0, 1.0) && bite_pain(&d, 1e9, 1.0) == 1.0);
        let mut c = Contest { stance: Stance::Attack, ..Contest::default() };
        c.strain(&d, 2.5, 1.0, 10.0);
        assert!((c.effort_s - (d.chase_resp_mult - 2.5) * 10.0).abs() < 1e-9);
        c.bitten(0.05, 5.0);
        assert!((c.reward + 0.25).abs() < 1e-6 && c.pain == 0.05);
        c.pain = f32::NAN;
        assert!(c.check().is_err());
    }
}
