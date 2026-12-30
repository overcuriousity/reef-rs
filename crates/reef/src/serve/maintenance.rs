//! What live running and fast forward do to the equipment.
//!
//! Live, nothing is fed and no water is changed unless the key holder does it or sets the
//! equipment to. Fast forward does the maintenance itself and then hands the equipment back
//! as the key holder left it. A run for evaluation (`reef run`) feeds a tank that holds living
//! coral and hands the feeder back likewise.

use reef_core::config::STEPS_PER_DAY;
use reef_core::equipment::{Feeder, WaterChanger};
use reef_core::{Command, World};
use serde::Deserialize;

/// Fast forward gives its one meal of the day at noon, and a tank with a fish two (design
/// 2026-12-27-stage4-royal-gramma-design.md, section 7: a gramma holds half a day's food at once).
const MEAL_AT_S: u32 = 12 * 3600;
const FISH_MEALS_AT_S: [u32; 2] = [10 * 3600, 16 * 3600];

/// When the day's food is given by itself.
/// When automatic feeding feeds this tank, seconds of its day.
pub fn meal_times(world: &World) -> Vec<u32> {
    if world.animals.foragers.iter().any(|f| f.fish.is_some()) { FISH_MEALS_AT_S.to_vec() } else { vec![MEAL_AT_S] }
}

/// The key holder's water changer and feeder, kept while fast forward runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    changer: WaterChanger,
    feeder: Feeder,
}

/// Turns the automatic water changer off and takes the meal times from the feeder, through
/// `World::apply` so that each change is an `Event::Command`. Returns the commands applied;
/// none when the equipment is already set for live running.
pub fn adopt_for_live(world: &mut World) -> Vec<Command> {
    let equip = &world.equip;
    // Each change with a fallback that the checks always accept, for settings that were never
    // made through a command.
    let mut wanted = Vec::new();
    if equip.changer.every_days != 0.0 {
        let fraction = equip.changer.fraction;
        wanted.push((
            Command::SetWaterChanger { every_days: 0.0, fraction },
            Command::SetWaterChanger { every_days: 0.0, fraction: 0.0 },
        ));
    }
    if !equip.feeder.times_s.is_empty() {
        wanted.push((
            Command::SetFeeder { times_s: Vec::new(), grams: equip.feeder.grams },
            Command::SetFeeder { times_s: Vec::new(), grams: 0.0 },
        ));
    }
    let mut applied = Vec::new();
    for (cmd, fallback) in wanted {
        let cmd = match world.apply(cmd.clone()) {
            Ok(()) => cmd,
            Err(_) => {
                world.apply(fallback.clone()).expect("the fallback is always accepted");
                fallback
            }
        };
        applied.push(cmd);
    }
    applied
}

/// How a fast forward feeds.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FeedChoice {
    /// As much as the tank's inhabitants are suggested (`suggested_feed_g`), set anew daily.
    #[default]
    Livestock,
    /// The key holder's feeder as set.
    Feeder,
    /// Nothing.
    None,
}

/// A named way a fast forward changes water.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaterName {
    /// The key holder's automatic changer as set.
    Changer,
    /// When the advice says a change is due (`advice::suggested_fraction`), checked at the
    /// start of every tank day.
    Due,
    /// None.
    None,
}

/// How a fast forward changes water.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum WaterChoice {
    Named(WaterName),
    Custom { every_days: f64, fraction: f64 },
}

/// The keeper's choices for a fast forward. No water choice: the water change a new tank of
/// this size comes with, as before there were choices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FastForwardPlan {
    pub feeding: FeedChoice,
    pub water: Option<WaterChoice>,
}

impl FastForwardPlan {
    /// The text of the fast forward's command in the log: as before for the default plan.
    pub fn log_text(&self, days: u32) -> String {
        if *self == FastForwardPlan::default() {
            format!("FastForward {{ days: {days} }}")
        } else {
            let water = self.water.as_ref().map_or("Default".to_string(), |w| format!("{w:?}"));
            format!("FastForward {{ days: {days}, feeding: {:?}, water: {water} }}", self.feeding)
        }
    }

    /// The command a custom water change stands for, for the checks a key holder's would pass.
    pub fn custom_changer(&self) -> Option<Command> {
        match self.water {
            Some(WaterChoice::Custom { every_days, fraction }) => {
                Some(Command::SetWaterChanger { every_days, fraction })
            }
            _ => None,
        }
    }
}

/// Sets the equipment for fast forward by the keeper's `plan`: the feeder (feeding matched to
/// the inhabitants by default) and the water changer (the one a new tank of this size comes
/// with by default). The dosers stay as the key holder set them. Returns what to put back.
pub fn fast_forward_rules(world: &mut World, plan: &FastForwardPlan) -> Saved {
    let saved = Saved { changer: world.equip.changer.clone(), feeder: world.equip.feeder.clone() };
    let fraction = world.equip.changer.fraction;
    let p = &world.params.equipment;
    world.equip.changer = match plan.water {
        // as `Equipment::sized_for` sets it
        None => WaterChanger { every_days: p.change_every_days, fraction: p.change_fraction },
        Some(WaterChoice::Named(WaterName::Changer)) => world.equip.changer.clone(),
        Some(WaterChoice::Named(WaterName::Due | WaterName::None)) => WaterChanger { every_days: 0.0, fraction },
        Some(WaterChoice::Custom { every_days, fraction }) => WaterChanger { every_days, fraction },
    };
    match plan.feeding {
        FeedChoice::Livestock => feed_for_the_day(world),
        FeedChoice::Feeder => {}
        FeedChoice::None => world.equip.feeder.times_s = Vec::new(),
    }
    saved
}

/// One group of organisms that eats added food, and its share of the day's food.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupRation {
    /// `corals`, or an animal species' name.
    pub group: String,
    /// Living members of the group.
    pub count: usize,
    /// Its own share of a tank day's food, g, before the tank's cap.
    pub suggested_g_day: f64,
    /// What it ate of the food the day before, g.
    pub eaten_yesterday_g: f64,
}

/// Every group of organisms that eats added food, with its share of the day's food. Each kind
/// of organism that eats added food (from stage 3 on: copepods, snails, the animals that come
/// with live rock, fish) adds its entry here.
///
/// Corals: `feed_share_per_day` of the carbon in the living colonies' tissue, as food of
/// `equipment.food_c`; what they ate is the corals' `yesterday.eaten_c` in the same food.
/// Then each animal species of the tank, in the tank's order: its `feed_share` of its animals'
/// carbon (structure and reserve), and what they ate (of every food, as for the corals); its
/// count is of real animals.
pub fn feeding_groups(world: &World) -> Vec<GroupRation> {
    let p = &world.params.equipment;
    let grams = |c: f64| {
        let g = c / p.food_c;
        if g.is_finite() && g > 0.0 { g } else { 0.0 }
    };
    let living = world.corals.colonies.iter().filter(|c| c.alive);
    let count = living.clone().count();
    let tissue_c: f64 = living.map(|c| c.tissue_c()).sum();
    let mut groups = vec![GroupRation {
        group: "corals".into(),
        count,
        suggested_g_day: grams(p.feed_share_per_day * tissue_c),
        eaten_yesterday_g: world.corals.yesterday.eaten_c / p.food_c,
    }];
    let animals = &world.animals;
    // only the kinds that eat what the keeper adds (framework design, section 9): a film
    // grazer such as the trochus gets no share
    let eats_food = |def: &&reef_core::animal::species::AnimalDef| {
        def.diet.foods.iter().any(|(f, _)| matches!(f, reef_core::animal::species::Food::KeeperFood))
    };
    for (k, def) in animals.defs.iter().enumerate().filter(|(_, d)| eats_food(d)) {
        // the single animals (swarm and foragers) and those hidden in pools
        let of = animals
            .list
            .iter()
            .chain(animals.foragers.iter().map(|f| &f.a))
            .filter(|a| usize::from(a.species) == k);
        let hidden = animals.pools.iter().filter(|p| usize::from(p.species) == k);
        let carbon: f64 = of.map(|a| a.carbon()).sum::<f64>() + hidden.map(|p| p.carbon()).sum::<f64>();
        groups.push(GroupRation {
            group: def.name.clone(),
            count: animals.heads_of(k as u16).round() as usize,
            suggested_g_day: grams(def.body.feed_share * carbon),
            eaten_yesterday_g: animals.yesterday.eaten_c_of(k as u16) / p.food_c,
        });
    }
    groups
}

/// The most food automatic feeding gives in a tank day, g: `feed_g_per_100l_day` for the
/// tank's litres.
pub fn feed_cap_g(world: &World) -> f64 {
    world.params.equipment.feed_g_per_100l_day * world.cfg.gross_litres() / 100.0
}

/// The day's food the program suggests and gives when it feeds by itself, g: the sum of every
/// group's share (`feeding_groups`), at most `feed_cap_g`; none when that is no amount. Scaled
/// to what lives in the tank, so that a few frags cannot be overfed.
pub fn suggested_feed_g(world: &World) -> f64 {
    let sum: f64 = feeding_groups(world).iter().map(|g| g.suggested_g_day).sum();
    let cap = feed_cap_g(world);
    // anything that is no amount of food feeds nothing
    if sum.is_finite() && sum > 0.0 && cap > 0.0 { sum.min(cap) } else { 0.0 }
}

/// Sets the feeder to `suggested_feed_g` grams a day, in one meal at noon or, for a fish, two; or to no
/// meal when that is nothing. Set directly, not through a command: the key holder took no action.
pub fn feed_for_the_day(world: &mut World) {
    let grams = suggested_feed_g(world);
    let times_s = if grams > 0.0 { meal_times(world) } else { Vec::new() };
    world.equip.feeder = Feeder { grams: grams / times_s.len().max(1) as f64, times_s };
}

/// What fast forward (and a run-in, with the default plan) does before every step: at the
/// first step of a tank day, the day's meal is set anew when it feeds by the inhabitants, and
/// the water is changed when it changes water when due and the advice says so.
pub fn before_step(world: &mut World, plan: &FastForwardPlan) {
    if !world.step.is_multiple_of(STEPS_PER_DAY) {
        return;
    }
    if plan.feeding == FeedChoice::Livestock {
        feed_for_the_day(world);
    }
    if plan.water == Some(WaterChoice::Named(WaterName::Due)) {
        let p = crate::serve::advice::AdviceParams::builtin();
        let readings = crate::serve::advice::readings_now(world, p);
        if let Some(fraction) = crate::serve::advice::suggested_fraction(&readings, p) {
            world.automatic_water_change(fraction);
        }
    }
}

/// The meal of a run for evaluation or development (`reef run`), set before its first step
/// and at the first step of every tank day: as fast forward's (`feed_for_the_day`), unless
/// the tank's own feeder `own` has meal times. Those are the key holder's setting, and the
/// feeder is then left alone.
pub fn evaluation_meal(world: &mut World, own: &Feeder) {
    if own.times_s.is_empty() {
        feed_for_the_day(world);
    }
}

/// What `evaluation_meal` will do with this tank, as the line `reef run` prints at its start.
pub fn evaluation_line(world: &World) -> String {
    let feeder = &world.equip.feeder;
    let grams = suggested_feed_g(world);
    match feeder.times_s.len() {
        0 if grams > 0.0 => {
            // the share each group that lives asks, as a share of its carbon a day; a group that
            // eats the food but is not fed for itself (the bristle worm) asks none and is left out
            let shares: Vec<String> = feeding_groups(world)
                .iter()
                .filter(|g| g.count > 0)
                .filter_map(|g| {
                    let share = if g.group == "corals" {
                        world.params.equipment.feed_share_per_day
                    } else {
                        world.animals.defs.iter().find(|d| d.name == g.group).map_or(0.0, |d| d.body.feed_share)
                    };
                    (share > 0.0).then(|| format!("{} {} %", g.group, (share * 1.0e8).round() / 1.0e6))
                })
                .collect();
            format!(
                "feeding: {:.2} mg today {}, by the living ({} of their carbon a day)",
                grams * 1e3,
                if meal_times(world).len() == 2 { "in two meals" } else { "at noon" },
                shares.join(", ")
            )
        }
        0 => "feeding: none (nothing living that is fed)".into(),
        n => format!(
            "feeding: as the tank's feeder is set, {n} meal{} of {:.2} g a day",
            if n == 1 { "" } else { "s" },
            feeder.grams
        ),
    }
}

/// The share of the feeder's daily amount (`feed_cap_g`) a run-in feeds the empty tank: ghost
/// feeding, a pinch of food a day, as keepers do to keep the nitrifiers fed once the rock's
/// die-off is spent. A quarter gives 0.125 g per 100 L a day. Unfed, the nitrifiers shrink
/// through the weeks the run-in waits for the diatom bloom, and the tank goes live with less
/// capacity than its first meals need (probes of 2026-12-08, docs/params-changelog.md).
pub const GHOST_SHARE: f64 = 0.25;

/// Sets the equipment for a run-in: ghost feeding (`GHOST_SHARE` of the feeder's daily amount
/// in two meals, at 9:00 and 18:00), and a tenth of the water changed every week. The dosers
/// of alkalinity and calcium stay as a new tank has them (the run-in doses no ammonia; there is
/// no such doser). Returns what to put back.
pub fn run_in_rules(world: &mut World) -> Saved {
    let saved = Saved { changer: world.equip.changer.clone(), feeder: world.equip.feeder.clone() };
    world.equip.changer = WaterChanger { every_days: 7.0, fraction: 0.1 };
    world.equip.feeder = Feeder { times_s: vec![9 * 3600, 18 * 3600], grams: GHOST_SHARE * feed_cap_g(world) / 2.0 };
    saved
}

/// Puts back the key holder's settings taken by `fast_forward_rules` or `run_in_rules`.
pub fn restore(world: &mut World, saved: Saved) {
    world.equip.changer = saved.changer;
    world.equip.feeder = saved.feeder;
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::Event;
    use reef_core::config::STEPS_PER_DAY;
    use reef_core::coral::DayTotals;

    #[test]
    fn a_run_in_ghost_feeds_and_changes_water_weekly() {
        let mut w = world();
        w.equip.feeder = Feeder { times_s: vec![3600], grams: 0.5 };
        w.equip.changer = WaterChanger { every_days: 3.0, fraction: 0.25 };
        let before = (w.equip.changer.clone(), w.equip.feeder.clone(), w.equip.doser.clone());
        let saved = run_in_rules(&mut w);
        assert_eq!(w.equip.feeder.times_s, vec![9 * 3600, 18 * 3600]);
        assert!((2.0 * w.equip.feeder.grams - 0.25 * feed_cap_g(&w)).abs() < 1e-12, "a quarter of the day's amount");
        assert_eq!(w.equip.changer, WaterChanger { every_days: 7.0, fraction: 0.1 });
        assert_eq!(w.equip.doser, before.2, "the dosers stay");
        restore(&mut w, saved);
        assert_eq!((w.equip.changer.clone(), w.equip.feeder.clone()), (before.0, before.1));
    }

    /// The small tank without its copepods, so that only corals ask for food.
    fn world() -> World {
        let mut w = crate::test_world::small(3, 0);
        w.animals.list.clear();
        w.animals.pools.clear();
        w
    }

    #[test]
    fn adoption_turns_the_changer_and_the_meals_off_once() {
        let mut w = world();
        assert!(w.equip.changer.every_days > 0.0);
        w.equip.feeder.times_s = vec![3600, 7200];
        let fraction = w.equip.changer.fraction;
        let grams = w.equip.feeder.grams;
        let applied = adopt_for_live(&mut w);
        assert_eq!(
            applied,
            vec![
                Command::SetWaterChanger { every_days: 0.0, fraction },
                Command::SetFeeder { times_s: Vec::new(), grams },
            ]
        );
        assert_eq!(w.equip.changer, WaterChanger { every_days: 0.0, fraction });
        assert!(w.equip.feeder.times_s.is_empty());
        let events = w.drain_events();
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| matches!(e, Event::Command { step: 0, .. })));
        // already set for live: nothing to do
        assert!(adopt_for_live(&mut w).is_empty());
        assert!(w.drain_events().is_empty());
    }

    #[test]
    fn adoption_copes_with_settings_the_commands_would_refuse() {
        let mut w = world();
        w.equip.changer.fraction = f64::NAN;
        w.equip.feeder = Feeder { times_s: vec![60], grams: 1e9 };
        let applied = adopt_for_live(&mut w);
        assert_eq!(applied.len(), 2);
        assert_eq!(w.equip.changer.every_days, 0.0);
        assert!(w.equip.feeder.times_s.is_empty());
        assert_eq!(w.drain_events().len(), 2);
    }

    #[test]
    fn fast_forward_uses_the_default_water_change_and_restore_puts_everything_back() {
        let mut w = world();
        let fresh = w.equip.changer.clone();
        w.apply(Command::SetWaterChanger { every_days: 0.0, fraction: 0.3 }).unwrap();
        w.apply(Command::SetFeeder { times_s: vec![600], grams: 0.2 }).unwrap();
        let before = w.to_bytes();
        let saved = fast_forward_rules(&mut w, &FastForwardPlan::default());
        assert_eq!(w.equip.changer, fresh);
        assert_eq!(
            w.equip.changer,
            WaterChanger {
                every_days: w.params.equipment.change_every_days,
                fraction: w.params.equipment.change_fraction
            }
        );
        assert!(w.equip.feeder.times_s.is_empty());
        restore(&mut w, saved);
        assert_eq!(w.to_bytes(), before);
    }

    /// The small tank with a living Pocillopora frag.
    fn reef() -> World {
        let mut w = world();
        let net = reef_core::coral::brain::naive_net();
        crate::hatch::side_world::place(&mut w, 0, &net).unwrap();
        // a thin piece of tissue, so that its ration stays far below the feeder's limit
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c *= 0.02;
            cell.sym_c *= 0.02;
        }
        w
    }

    fn limit_g(w: &World) -> f64 {
        w.params.equipment.feed_g_per_100l_day * w.cfg.gross_litres() / 100.0
    }

    /// The day's food for the tissue the living colonies of `w` hold, g, by the rule.
    fn ration_g(w: &World) -> f64 {
        let tissue: f64 = w.corals.colonies.iter().filter(|c| c.alive).map(|c| c.tissue_c()).sum();
        w.params.equipment.feed_share_per_day * tissue / w.params.equipment.food_c
    }

    #[test]
    fn corals_are_fed_a_share_of_their_tissue() {
        let mut w = reef();
        assert_eq!(w.params.equipment.feed_share_per_day, 0.02);
        let grams = suggested_feed_g(&w);
        assert!(grams > 0.0 && grams == ration_g(&w), "{grams}");
        assert!(grams < 0.15 * limit_g(&w), "a frag's ration is far below the feeder's daily amount");
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams });
        assert!(w.drain_events().iter().all(|e| !matches!(e, Event::Command { .. })), "set, not commanded");
        // what the corals did the day before does not count: the ration follows the tissue
        w.corals.yesterday = DayTotals { fixed_c: 1e-3, burnt_c: 3.0, eaten_c: 0.5 };
        assert_eq!(suggested_feed_g(&w), grams);
        // twice the tissue, twice the food
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c *= 2.0;
            cell.sym_c *= 2.0;
        }
        assert!((suggested_feed_g(&w) / grams - 2.0).abs() < 1e-12);
        // a second colony adds its own
        let before = suggested_feed_g(&w);
        crate::hatch::side_world::place(&mut w, 1, &reef_core::coral::brain::naive_net()).unwrap();
        // (a whole 5 cm frag in the smallest tank: its ration comes up against the feeder's limit)
        assert!(suggested_feed_g(&w) > before && suggested_feed_g(&w) == ration_g(&w).min(limit_g(&w)));
    }

    #[test]
    fn the_ration_never_exceeds_the_feeders_daily_amount() {
        let mut w = reef();
        w.params.equipment.feed_share_per_day = 1.0e9;
        assert_eq!(suggested_feed_g(&w), limit_g(&w));
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams: limit_g(&w) });
        // numbers that are no numbers feed nothing
        w.params.equipment.feed_share_per_day = f64::NAN;
        assert_eq!(suggested_feed_g(&w), 0.0);
        w.params.equipment.feed_share_per_day = 0.0;
        feed_for_the_day(&mut w);
        assert!(w.equip.feeder.times_s.is_empty());
    }

    #[test]
    fn the_suggestion_is_the_sum_of_the_groups_under_the_cap() {
        let mut w = reef();
        let groups = feeding_groups(&w);
        assert_eq!(groups.len(), 6, "the trochus eats no keeper food and gets no share");
        assert_eq!((groups[0].group.as_str(), groups[0].count), ("corals", 1));
        assert_eq!((groups[1].group.as_str(), groups[1].count, groups[1].suggested_g_day), ("tisbe", 0, 0.0));
        // the worm eats what settles of the food but is never fed for itself (feed_share 0)
        assert_eq!((groups[2].group.as_str(), groups[2].suggested_g_day), ("capitella", 0.0));
        assert_eq!((groups[3].group.as_str(), groups[3].count, groups[3].suggested_g_day), ("elasmopus", 0, 0.0));
        assert_eq!((groups[4].group.as_str(), groups[4].count, groups[4].suggested_g_day), ("crab", 0, 0.0));
        assert_eq!((groups[5].group.as_str(), groups[5].count, groups[5].suggested_g_day), ("gramma", 0, 0.0));
        assert_eq!(groups[0].suggested_g_day, ration_g(&w));
        assert_eq!(suggested_feed_g(&w), groups.iter().map(|g| g.suggested_g_day).sum::<f64>());
        assert_eq!(feed_cap_g(&w), limit_g(&w));
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c *= 1.0e6;
        }
        assert!(feeding_groups(&w)[0].suggested_g_day > feed_cap_g(&w), "the group's own share is not capped");
        assert_eq!(suggested_feed_g(&w), feed_cap_g(&w));
    }

    #[test]
    fn a_tank_with_a_fish_is_fed_twice() {
        let mut w = crate::test_world::small(3, 0);
        let hole = reef_core::animal::gramma::holes(&w)[0].0;
        let before = suggested_feed_g(&w);
        reef_core::animal::gramma::add(&mut w, hole).unwrap();
        let grams = suggested_feed_g(&w);
        assert!(grams > before, "it has its share");
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![10 * 3600, 16 * 3600], grams: grams / 2.0 });
    }

    #[test]
    fn automatic_feeding_adds_the_copepods_share() {
        let mut w = crate::test_world::small(3, 0);
        // most copepods hide in pools, some are out
        let n = w.animals.heads_of(0).round() as usize;
        assert!(n > w.animals.list.len() && !w.animals.list.is_empty());
        let p = &w.params.equipment;
        let share = w.animals.defs[0].body.feed_share;
        let carbon: f64 = w.animals.list.iter().filter(|a| a.species == 0).map(|a| a.carbon()).sum::<f64>()
            + w.animals.pools.iter().filter(|p| p.species == 0).map(|p| p.carbon()).sum::<f64>();
        let groups = feeding_groups(&w);
        assert_eq!((groups[1].group.as_str(), groups[1].count), ("tisbe", n), "real copepods, hidden ones too");
        assert!((groups[1].suggested_g_day - share * carbon / p.food_c).abs() <= 1e-12 * groups[1].suggested_g_day);
        assert!(groups[1].suggested_g_day > 0.0);
        // without corals, the copepods and the amphipods the rock brought are fed (the worms
        // have no share of their own)
        assert_eq!(groups[3].group.as_str(), "elasmopus");
        assert!(groups[3].suggested_g_day > 0.0);
        let both = groups[1].suggested_g_day + groups[2].suggested_g_day + groups[3].suggested_g_day;
        assert_eq!(groups[2].suggested_g_day, 0.0);
        assert_eq!(suggested_feed_g(&w), both.min(feed_cap_g(&w)));
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.feeder.times_s, vec![12 * 3600]);
        // what they ate the day before, in grams of food, per species
        w.animals.yesterday.ate(0, 0.25);
        assert_eq!(feeding_groups(&w)[1].eaten_yesterday_g, 0.25 / w.params.equipment.food_c);
    }

    #[test]
    fn eaten_yesterday_is_in_grams_of_food() {
        let mut w = reef();
        w.corals.yesterday = DayTotals { fixed_c: 0.0, burnt_c: 0.0, eaten_c: 0.5 };
        assert_eq!(feeding_groups(&w)[0].eaten_yesterday_g, 0.5 / w.params.equipment.food_c);
    }

    #[test]
    fn no_living_coral_suggests_nothing() {
        let mut w = reef();
        w.corals.colonies[0].alive = false;
        let groups = feeding_groups(&w);
        assert_eq!((groups[0].count, groups[0].suggested_g_day), (0, 0.0));
        assert_eq!(suggested_feed_g(&w), 0.0);
    }

    #[test]
    fn no_corals_no_food() {
        let mut w = world();
        w.equip.feeder.times_s = vec![600];
        assert_eq!(suggested_feed_g(&w), 0.0);
        feed_for_the_day(&mut w);
        assert!(w.equip.feeder.times_s.is_empty());
        // nor for the dead
        let mut w = reef();
        assert!(suggested_feed_g(&w) > 0.0);
        w.corals.colonies[0].alive = false;
        assert_eq!(suggested_feed_g(&w), 0.0);
    }

    #[test]
    fn feeding_groups_includes_fed_foragers() {
        let mut w = world();
        w.animals.list.clear();
        w.animals.pools.clear();
        w.animals.foragers.clear();
        w.animals.defs[1].diet.foods.push((reef_core::animal::species::Food::KeeperFood, 1.0));
        w.animals.defs[1].body.feed_share = 0.05;
        let def = w.animals.defs[1].clone();
        w.animals.foragers.push(reef_core::animal::Forager::of(&def, 1, 77));
        let groups = feeding_groups(&w);
        let tr = groups.iter().find(|g| g.group == "trochus").expect("fed forager in feeding_groups");
        assert!(tr.suggested_g_day > 0.0, "forager carbon must contribute to suggested_g_day");
    }

    #[test]
    fn the_key_holders_feeder_comes_back() {
        let mut w = reef();
        w.apply(Command::SetFeeder { times_s: vec![600, 7200], grams: 0.2 }).unwrap();
        let before = w.to_bytes();
        let saved = fast_forward_rules(&mut w, &FastForwardPlan::default());
        // fast forward feeds from its first step
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams: suggested_feed_g(&w) });
        feed_for_the_day(&mut w);
        restore(&mut w, saved);
        assert!(w.to_bytes() == before);
    }

    #[test]
    fn the_meal_is_set_anew_at_the_first_step_of_a_tank_day() {
        let mut w = reef();
        let saved = fast_forward_rules(&mut w, &FastForwardPlan::default());
        let first = w.equip.feeder.clone();
        // the colony grew since
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c *= 3.0;
        }
        w.step = STEPS_PER_DAY - 1;
        before_step(&mut w, &FastForwardPlan::default());
        assert_eq!(w.equip.feeder, first, "not within a day");
        w.step = STEPS_PER_DAY;
        before_step(&mut w, &FastForwardPlan::default());
        assert!(w.equip.feeder.grams > first.grams);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams: ration_g(&w) });
        restore(&mut w, saved);
    }

    #[test]
    fn an_evaluation_run_feeds_a_tank_with_coral() {
        let mut w = reef();
        let own = w.equip.feeder.clone();
        assert!(own.times_s.is_empty());
        let grams = ration_g(&w);
        assert_eq!(
            evaluation_line(&w),
            format!("feeding: {:.2} mg today at noon, by the living (corals 2 % of their carbon a day)", grams * 1e3)
        );
        evaluation_meal(&mut w, &own);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams });
        assert!(w.drain_events().iter().all(|e| !matches!(e, Event::Command { .. })), "set, not commanded");
        // the next day's call follows the tissue, and stops when nothing lives
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c *= 2.0;
        }
        evaluation_meal(&mut w, &own);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams: ration_g(&w) });
        assert!(ration_g(&w) > grams);
        w.corals.colonies[0].alive = false;
        evaluation_meal(&mut w, &own);
        assert!(w.equip.feeder.times_s.is_empty());
        // copepods are fed by their own share
        let w = crate::test_world::corals(3);
        let line = evaluation_line(&w);
        assert!(line.ends_with("by the living (corals 2 %, tisbe 10 %, elasmopus 5 % of their carbon a day)"), "{line}");
        assert!(w.animals.heads_of(2) > 0.0, "the worms live and are left out of the line");
    }

    #[test]
    fn no_coral_no_evaluation_meal() {
        let mut w = world();
        let own = w.equip.feeder.clone();
        assert_eq!(evaluation_line(&w), "feeding: none (nothing living that is fed)");
        evaluation_meal(&mut w, &own);
        assert!(w.equip.feeder.times_s.is_empty());
        // nor for the dead
        let mut w = reef();
        w.corals.colonies[0].alive = false;
        assert_eq!(evaluation_line(&w), "feeding: none (nothing living that is fed)");
        evaluation_meal(&mut w, &own);
        assert!(w.equip.feeder.times_s.is_empty());
    }

    #[test]
    fn a_key_holders_meal_times_are_left_alone() {
        for mut w in [reef(), world()] {
            w.equip.feeder = Feeder { times_s: vec![3600], grams: 0.1 };
            let own = w.equip.feeder.clone();
            assert_eq!(evaluation_line(&w), "feeding: as the tank's feeder is set, 1 meal of 0.10 g a day");
            evaluation_meal(&mut w, &own);
            assert_eq!(w.equip.feeder, own);
        }
        let mut w = reef();
        w.equip.feeder = Feeder { times_s: vec![3600, 7200], grams: 0.1 };
        assert_eq!(evaluation_line(&w), "feeding: as the tank's feeder is set, 2 meals of 0.10 g a day");
    }

    #[test]
    fn fast_forward_leaves_the_dosers() {
        let mut w = reef();
        let doser = w.equip.doser.clone();
        assert!(doser.alk_target > 0.0 && doser.ca_target > 0.0, "the tank doses");
        let saved = fast_forward_rules(&mut w, &FastForwardPlan::default());
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.doser, doser);
        restore(&mut w, saved);
        assert_eq!(w.equip.doser, doser);
    }

    fn plan(feeding: FeedChoice, water: Option<WaterChoice>) -> FastForwardPlan {
        FastForwardPlan { feeding, water }
    }

    #[test]
    fn my_feeder_is_kept() {
        let mut w = reef();
        w.apply(Command::SetFeeder { times_s: vec![600, 7200], grams: 0.2 }).unwrap();
        let mine = w.equip.feeder.clone();
        let p = plan(FeedChoice::Feeder, None);
        let saved = fast_forward_rules(&mut w, &p);
        before_step(&mut w, &p);
        assert_eq!(w.equip.feeder, mine);
        restore(&mut w, saved);
    }

    #[test]
    fn no_feeding_sets_no_meals() {
        let mut w = reef();
        w.apply(Command::SetFeeder { times_s: vec![600], grams: 0.2 }).unwrap();
        let p = plan(FeedChoice::None, None);
        let _saved = fast_forward_rules(&mut w, &p);
        before_step(&mut w, &p);
        assert!(w.equip.feeder.times_s.is_empty());
    }

    #[test]
    fn the_water_choices_set_the_changer() {
        let mut w = reef();
        w.apply(Command::SetWaterChanger { every_days: 3.0, fraction: 0.2 }).unwrap();
        let mine = w.equip.changer.clone();
        let named = |n: WaterName| Some(WaterChoice::Named(n));
        let cases = [
            (named(WaterName::Changer), mine.clone()),
            (named(WaterName::Due), WaterChanger { every_days: 0.0, fraction: mine.fraction }),
            (named(WaterName::None), WaterChanger { every_days: 0.0, fraction: mine.fraction }),
            (
                Some(WaterChoice::Custom { every_days: 5.0, fraction: 0.15 }),
                WaterChanger { every_days: 5.0, fraction: 0.15 },
            ),
        ];
        for (water, want) in cases {
            let saved = fast_forward_rules(&mut w, &plan(FeedChoice::Livestock, water.clone()));
            assert_eq!(w.equip.changer, want, "{water:?}");
            restore(&mut w, saved);
            assert_eq!(w.equip.changer, mine);
        }
    }

    #[test]
    fn due_changes_water_only_when_over() {
        let mut w = reef();
        let p = plan(FeedChoice::Livestock, Some(WaterChoice::Named(WaterName::Due)));
        let _saved = fast_forward_rules(&mut w, &p);
        w.drain_events();
        let f = reef_core::fields::Field::No3 as usize;
        let limit = crate::serve::advice::AdviceParams::builtin().no3_limit;
        w.step = STEPS_PER_DAY;
        w.pool[f] *= 0.5 * limit / w.conc_pool()[f];
        let below = w.pool[f];
        before_step(&mut w, &p);
        assert_eq!(w.pool[f], below, "nothing over its limit: no change");
        w.pool[f] *= 4.0;
        let over = w.pool[f];
        // not at a day's first step: no change
        w.step = STEPS_PER_DAY + 1;
        before_step(&mut w, &p);
        assert_eq!(w.pool[f], over);
        w.step = 2 * STEPS_PER_DAY;
        before_step(&mut w, &p);
        assert!(w.pool[f] < over * 0.8, "{} of {over}", w.pool[f]);
        assert!(w.drain_events().iter().all(|e| !matches!(e, Event::Command { .. })), "automatic, not a command");
    }

    #[test]
    fn restore_after_any_plan() {
        let feedings = [FeedChoice::Livestock, FeedChoice::Feeder, FeedChoice::None];
        let waters = [
            None,
            Some(WaterChoice::Named(WaterName::Changer)),
            Some(WaterChoice::Named(WaterName::Due)),
            Some(WaterChoice::Named(WaterName::None)),
            Some(WaterChoice::Custom { every_days: 2.0, fraction: 0.3 }),
        ];
        for feeding in feedings {
            for water in waters.clone() {
                let mut w = reef();
                w.apply(Command::SetFeeder { times_s: vec![600, 7200], grams: 0.2 }).unwrap();
                w.apply(Command::SetWaterChanger { every_days: 3.0, fraction: 0.2 }).unwrap();
                let before = (w.equip.feeder.clone(), w.equip.changer.clone());
                let p = plan(feeding.clone(), water);
                let saved = fast_forward_rules(&mut w, &p);
                w.step = STEPS_PER_DAY;
                before_step(&mut w, &p);
                restore(&mut w, saved);
                assert_eq!((w.equip.feeder.clone(), w.equip.changer.clone()), before, "{p:?}");
            }
        }
    }

    #[test]
    fn a_default_plan_is_written_as_before() {
        assert_eq!(FastForwardPlan::default().log_text(5), "FastForward { days: 5 }");
        let p = plan(FeedChoice::Feeder, Some(WaterChoice::Named(WaterName::Due)));
        assert_eq!(p.log_text(2), "FastForward { days: 2, feeding: Feeder, water: Named(Due) }");
    }
}
