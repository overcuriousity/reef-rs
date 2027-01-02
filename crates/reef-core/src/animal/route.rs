//! A crawler's way over the surfaces of the tank. An animal that holds on moves in a straight
//! line and cannot turn round the edge of a step by itself (`motion::move_animal` takes it only
//! from surface to surface), so one that heads straight for a place behind a ledge of a single
//! cell stays before it. Here the way is looked for from fine cell to fine cell, by the rules of
//! `move_animal` and `crawl::glass_step`.

use std::collections::{HashSet, VecDeque};

use crate::animal::brain::{S_OUT, SOUT_CROSS, SOUT_DIR_X, SOUT_DIR_Y, SOUT_SPEED};
use crate::animal::crab::standing;
use crate::animal::crawl::glass_step;
use crate::animal::motion::move_animal;
use crate::animal::senses::{Spot, face_spot, fine_cell, glass_slot, where_is};
use crate::animal::{Animal, Layer3};
use crate::config::{DT_S, FINE_M};
use crate::world::World;

/// What of the tank a crawler is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Side {
    /// The rock layer's outline.
    Rock,
    /// The rock's front face.
    Face,
    /// The front layer's sand and rock.
    Front,
    /// The inside of the front pane.
    Glass,
}

/// A fine cell of a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Place {
    pub side: Side,
    pub x: u16,
    pub y: u16,
}

impl Place {
    /// Where `a` is; `None` in the back layer.
    pub(crate) fn of(w: &World, a: &Animal) -> Option<Place> {
        let side = match (a.layer, a.on_glass, a.on_face) {
            (_, true, _) => Side::Glass,
            (_, _, true) => Side::Face,
            (Layer3::Rock, ..) => Side::Rock,
            (Layer3::Front, ..) => Side::Front,
            (Layer3::Back, ..) => return None,
        };
        let (x, y) = fine_cell(w, a.x, a.y);
        Some(Place { side, x: x as u16, y: y as u16 })
    }

    pub(crate) fn layer(self) -> Layer3 {
        if matches!(self.side, Side::Rock | Side::Face) { Layer3::Rock } else { Layer3::Front }
    }

    /// Whether an animal can hold on here.
    fn holds(self, w: &World) -> bool {
        let (x, y) = (self.x as usize, self.y as usize);
        match self.side {
            Side::Rock => matches!(where_is(w, Layer3::Rock, x, y), Spot::Surface { .. }),
            Side::Front => matches!(where_is(w, Layer3::Front, x, y), Spot::Surface { .. }),
            Side::Face => matches!(face_spot(w, x, y), Spot::Surface { .. }),
            Side::Glass => glass_slot(w, x, y).is_some(),
        }
    }

    /// The surface slot an animal here feeds from.
    pub(crate) fn slot(self, w: &World) -> Option<u32> {
        let (x, y) = (self.x as usize, self.y as usize);
        let spot = match self.side {
            Side::Rock => where_is(w, Layer3::Rock, x, y),
            Side::Front => where_is(w, Layer3::Front, x, y),
            Side::Face => face_spot(w, x, y),
            Side::Glass => return None,
        };
        match spot {
            Spot::Surface { slot } => u32::try_from(slot).ok(),
            _ => None,
        }
    }

    /// The places next to this one. The pane is only ever left, as a crab does not climb it.
    fn next(self, w: &World) -> impl Iterator<Item = Place> + '_ {
        const ABOUT: [(i32, i32); 8] = [(0, 1), (1, 0), (-1, 0), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];
        // over an edge the outline goes on in the face and back
        let along: &[Side] = match self.side {
            Side::Rock | Side::Face => &[Side::Rock, Side::Face],
            Side::Front => &[Side::Front],
            Side::Glass => &[Side::Glass],
        };
        let across: &[Side] = match self.side {
            Side::Rock | Side::Face => &[Side::Front],
            Side::Front => &[Side::Rock, Side::Face],
            Side::Glass => &[Side::Front, Side::Rock, Side::Face],
        };
        let beside = ABOUT.iter().flat_map(move |&(dx, dy)| {
            let at = (u16::try_from(i32::from(self.x) + dx), u16::try_from(i32::from(self.y) + dy));
            along.iter().filter_map(move |&side| Some(Place { side, x: at.0.ok()?, y: at.1.ok()? }))
        });
        across.iter().map(move |&side| Place { side, ..self }).chain(beside).filter(|p| p.holds(w))
    }
}

/// The shortest way from `from` to a place that `goal` takes, `from` itself first, at most `most`
/// fine cells long; `None` where none leads there.
pub(crate) fn way(w: &World, from: Place, most: usize, goal: impl Fn(Place) -> bool) -> Option<Vec<Place>> {
    let mut found: Vec<(Place, usize)> = vec![(from, 0)]; // (a place, where it was come from)
    let mut seen = HashSet::from([from]);
    let mut open = VecDeque::from([(0, 0)]); // (index in `found`, the way so far)
    while let Some((i, far)) = open.pop_front() {
        let at = found[i].0;
        if goal(at) {
            let mut back = vec![at];
            let mut k = i;
            while k != 0 {
                k = found[k].1;
                back.push(found[k].0);
            }
            back.reverse();
            return Some(back);
        }
        if far == most {
            continue;
        }
        for p in at.next(w) {
            if seen.insert(p) {
                found.push((p, i));
                open.push_back((found.len() - 1, far + 1));
            }
        }
    }
    None
}

/// The outputs of an animal that has nothing to hold on to: it takes hold of the rock behind it
/// if there is any, else it sinks to the first surface below. `None` for one that holds on.
pub(crate) fn landing(w: &World, a: &Animal) -> Option<[f32; S_OUT]> {
    let at = Place::of(w, a)?;
    if at.holds(w) {
        return None;
    }
    let mut o = standing();
    if at.side == Side::Front && [Side::Rock, Side::Face].iter().any(|&side| Place { side, ..at }.holds(w)) {
        o[SOUT_CROSS] = 0.0;
    }
    Some(o)
}

/// The outputs that take the crawler `a` on along `way` in a step: across to another side where
/// the way leads there next, else straight for that place of it from which it will be farthest
/// along, tried out by the move itself.
pub(crate) fn follow(w: &World, a: &Animal, way: &[Place]) -> [f32; S_OUT] {
    let (mut hold, most) = (standing(), a_step(w, a));
    let Some(&next) = way.get(1) else { return hold };
    if (next.x, next.y) == (way[0].x, way[0].y) {
        hold[SOUT_CROSS] = if next.side == Side::Front && way[0].side != Side::Glass { 1.0 } else { 0.0 };
        return hold;
    }
    let towards = |p: Place| {
        let (dx, dy) = (f32::from(p.x) + 0.5 - a.x, f32::from(p.y) + 0.5 - a.y);
        let d = (dx * dx + dy * dy).sqrt();
        let mut o = hold;
        if d > 0.0 {
            (o[SOUT_DIR_X], o[SOUT_DIR_Y]) = (0.5 + 0.5 * dx / d, 0.5 + 0.5 * dy / d);
            o[SOUT_SPEED] = (d / most.max(f32::MIN_POSITIVE)).min(1.0);
        }
        o
    };
    // (its own cell's middle too: from there it can turn round the edge beside it)
    let in_reach = (most.ceil() as usize + 1).min(way.len() - 1);
    let tries = (0..=in_reach).rev().map(|k| {
        let o = towards(way[k]);
        let mut there = a.clone();
        if glass_step(w, &mut there, &o, DT_S).is_none() {
            move_animal(w, &mut there, &o, DT_S);
        }
        let at = Place::of(w, &there);
        let got = way.iter().take(in_reach + 1).rposition(|p| Some(*p) == at);
        (got, k, o)
    });
    let mut best: Option<(usize, usize, [f32; S_OUT])> = None;
    for (got, k, o) in tries {
        let Some(got) = got else { continue };
        // where none gets it off its cell, to the cell's middle, or on to the next when it is there
        if got > 0 && best.as_ref().is_none_or(|b| got > b.0) {
            best = Some((got, k, o));
        }
    }
    best.map_or_else(
        || {
            let middle = (f32::from(way[0].x) + 0.5 - a.x).hypot(f32::from(way[0].y) + 0.5 - a.y) < 0.05;
            towards(way[usize::from(middle)])
        },
        |b| b.2,
    )
}

/// How far the crawler `a` gets in a step at full speed, fine cells.
fn a_step(w: &World, a: &Animal) -> f32 {
    w.animals.defs.get(a.species as usize).map_or(0.0, |def| {
        (crate::animal::body::speed_scale(a.c, def.body.c_adult) * def.body.speed_crawl * DT_S / FINE_M) as f32
    })
}
