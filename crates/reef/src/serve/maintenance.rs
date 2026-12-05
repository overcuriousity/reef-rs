//! What live running and fast forward do to the equipment.
//!
//! Live, nothing is fed and no water is changed unless the key holder does it or sets the
//! equipment to. Fast forward does the maintenance itself and then hands the equipment back
//! as the key holder left it. A run for evaluation (`reef run`) feeds a tank that holds living
//! coral and hands the feeder back likewise.

use reef_core::config::STEPS_PER_DAY;
use reef_core::equipment::{Feeder, WaterChanger};
use reef_core::{Command, World};

/// Fast forward gives its one meal of the day at noon.
const MEAL_AT_S: u32 = 12 * 3600;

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

/// Sets the equipment for fast forward: the water change a new tank of this size comes with,
/// and feeding matched to the inhabitants (`feed_for_the_day`; none in a tank without corals).
/// The dosers stay as the key holder set them. Returns what to put back.
pub fn fast_forward_rules(world: &mut World) -> Saved {
    let saved = Saved { changer: world.equip.changer.clone(), feeder: world.equip.feeder.clone() };
    let p = &world.params.equipment;
    // as `Equipment::sized_for` sets it
    world.equip.changer = WaterChanger { every_days: p.change_every_days, fraction: p.change_fraction };
    feed_for_the_day(world);
    saved
}

/// The food fast forward gives the corals for a tank day, g: the carbon they ate the day
/// before plus the carbon they burnt beyond what their symbionts fixed
/// (`Corals::yesterday`), as food of `equipment.food_c`; at most `feed_g_per_100l_day` for
/// the tank's litres, and none without a living colony.
pub fn coral_feed_g(world: &World) -> f64 {
    if !world.corals.colonies.iter().any(|c| c.alive) {
        return 0.0;
    }
    let p = &world.params.equipment;
    let day = &world.corals.yesterday;
    let wanted_c = day.eaten_c + (day.burnt_c - day.fixed_c).max(0.0);
    let limit = p.feed_g_per_100l_day * world.cfg.gross_litres() / 100.0;
    let grams = (wanted_c / p.food_c).min(limit);
    // anything that is no amount of food feeds nothing
    if grams.is_finite() && grams > 0.0 { grams } else { 0.0 }
}

/// Sets the feeder to one meal of `coral_feed_g` grams at noon, or to no meal when that is
/// nothing. Set directly, not through a command: the key holder took no action.
pub fn feed_for_the_day(world: &mut World) {
    let grams = coral_feed_g(world);
    let times_s = if grams > 0.0 { vec![MEAL_AT_S] } else { Vec::new() };
    world.equip.feeder = Feeder { times_s, grams };
}

/// What fast forward does before every step: at the first step of a tank day the day's meal
/// is set from the day before (`feed_for_the_day`).
pub fn before_step(world: &mut World) {
    if world.step.is_multiple_of(STEPS_PER_DAY) {
        feed_for_the_day(world);
    }
}

/// The meal of a run for evaluation or development (`reef run`): a tank that holds at least
/// one living colony and whose feeder has no meal times gets one meal a day at noon, of
/// `feed_g_per_100l_day` for the tank's gross litres. A feeder with meal times is the key
/// holder's setting and is left alone, and so is the feeder of a tank without living coral.
/// Set directly, not through a command: the key holder took no action.
pub fn evaluation_meal(world: &mut World) {
    if world.equip.feeder.times_s.is_empty() && world.corals.colonies.iter().any(|c| c.alive) {
        world.equip.feeder = Feeder { times_s: vec![MEAL_AT_S], grams: evaluation_grams(world) };
    }
}

fn evaluation_grams(world: &World) -> f64 {
    world.params.equipment.feed_g_per_100l_day * world.cfg.gross_litres() / 100.0
}

/// What `evaluation_meal` will do with this tank, as the line `reef run` prints at its start.
pub fn evaluation_line(world: &World) -> String {
    let feeder = &world.equip.feeder;
    match feeder.times_s.len() {
        0 if world.corals.colonies.iter().any(|c| c.alive) => {
            format!("feeding: {:.2} g a day at noon (the tank holds living coral)", evaluation_grams(world))
        }
        0 => "feeding: none (no living coral)".into(),
        n => format!(
            "feeding: as the tank's feeder is set, {n} meal{} of {:.2} g a day",
            if n == 1 { "" } else { "s" },
            feeder.grams
        ),
    }
}

/// Puts back the key holder's settings taken by `fast_forward_rules`.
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

    fn world() -> World {
        crate::test_world::small(3, 0)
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
        let saved = fast_forward_rules(&mut w);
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
        w
    }

    fn day(fixed_c: f64, burnt_c: f64, eaten_c: f64) -> DayTotals {
        DayTotals { fixed_c, burnt_c, eaten_c }
    }

    fn limit_g(w: &World) -> f64 {
        w.params.equipment.feed_g_per_100l_day * w.cfg.gross_litres() / 100.0
    }

    #[test]
    fn corals_are_fed_what_they_ate_and_lacked() {
        let mut w = reef();
        let food_c = w.params.equipment.food_c;
        w.corals.yesterday = day(1e-3, 3e-3, 0.5e-3);
        let grams = coral_feed_g(&w);
        assert!((grams / (2.5e-3 / food_c) - 1.0).abs() < 1e-12, "{grams}");
        assert!(grams < limit_g(&w));
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams });
        assert!(w.drain_events().iter().all(|e| !matches!(e, Event::Command { .. })), "set, not commanded");
        // a day with carbon to spare: what they ate, no more
        w.corals.yesterday = day(3e-3, 1e-3, 0.5e-3);
        assert!((coral_feed_g(&w) / (0.5e-3 / food_c) - 1.0).abs() < 1e-12);
        // a day on which they ate nothing and lacked nothing: no meal
        w.corals.yesterday = day(3e-3, 1e-3, 0.0);
        assert_eq!(coral_feed_g(&w), 0.0);
        feed_for_the_day(&mut w);
        assert!(w.equip.feeder.times_s.is_empty());
    }

    #[test]
    fn a_hungry_tank_is_fed_up_to_the_limit() {
        let mut w = reef();
        w.corals.yesterday = day(0.0, 1.0, 0.0); // a mole short: far more than any feeder gives
        assert!(1.0 / w.params.equipment.food_c > limit_g(&w));
        assert_eq!(coral_feed_g(&w), limit_g(&w));
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams: limit_g(&w) });
        // numbers that are no numbers feed nothing
        w.corals.yesterday = day(0.0, f64::NAN, 0.0);
        assert_eq!(coral_feed_g(&w), 0.0);
    }

    #[test]
    fn no_corals_no_food() {
        let mut w = world();
        w.corals.yesterday = day(1e-3, 3e-3, 0.5e-3);
        w.equip.feeder.times_s = vec![600];
        assert_eq!(coral_feed_g(&w), 0.0);
        feed_for_the_day(&mut w);
        assert!(w.equip.feeder.times_s.is_empty());
        // nor for the dead
        let mut w = reef();
        w.corals.yesterday = day(1e-3, 3e-3, 0.5e-3);
        assert!(coral_feed_g(&w) > 0.0);
        w.corals.colonies[0].alive = false;
        assert_eq!(coral_feed_g(&w), 0.0);
    }

    #[test]
    fn the_key_holders_feeder_comes_back() {
        let mut w = reef();
        w.corals.yesterday = day(1e-3, 3e-3, 0.5e-3);
        w.apply(Command::SetFeeder { times_s: vec![600, 7200], grams: 0.2 }).unwrap();
        let before = w.to_bytes();
        let saved = fast_forward_rules(&mut w);
        // fast forward feeds from its first step
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams: coral_feed_g(&w) });
        feed_for_the_day(&mut w);
        restore(&mut w, saved);
        assert!(w.to_bytes() == before);
    }

    #[test]
    fn the_meal_is_set_anew_at_the_first_step_of_a_tank_day() {
        let mut w = reef();
        w.corals.yesterday = day(1e-3, 3e-3, 0.5e-3);
        let saved = fast_forward_rules(&mut w);
        let first = w.equip.feeder.clone();
        w.corals.yesterday = day(1e-3, 2e-3, 0.0);
        w.step = STEPS_PER_DAY - 1;
        before_step(&mut w);
        assert_eq!(w.equip.feeder, first, "not within a day");
        w.step = STEPS_PER_DAY;
        before_step(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams: 1e-3 / w.params.equipment.food_c });
        restore(&mut w, saved);
    }

    #[test]
    fn an_evaluation_run_feeds_a_tank_with_coral() {
        let mut w = reef();
        assert!(w.equip.feeder.times_s.is_empty());
        let grams = limit_g(&w);
        assert!(grams > 0.0);
        assert_eq!(evaluation_line(&w), format!("feeding: {grams:.2} g a day at noon (the tank holds living coral)"));
        evaluation_meal(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams });
        assert!(w.drain_events().iter().all(|e| !matches!(e, Event::Command { .. })), "set, not commanded");
        // the next day's call finds the meal set and leaves it
        evaluation_meal(&mut w);
        assert_eq!(w.equip.feeder, Feeder { times_s: vec![12 * 3600], grams });
    }

    #[test]
    fn no_coral_no_evaluation_meal() {
        let mut w = world();
        let before = w.equip.feeder.clone();
        assert_eq!(evaluation_line(&w), "feeding: none (no living coral)");
        evaluation_meal(&mut w);
        assert_eq!(w.equip.feeder, before);
        // nor for the dead
        let mut w = reef();
        w.corals.colonies[0].alive = false;
        let before = w.equip.feeder.clone();
        assert_eq!(evaluation_line(&w), "feeding: none (no living coral)");
        evaluation_meal(&mut w);
        assert_eq!(w.equip.feeder, before);
    }

    #[test]
    fn a_key_holders_meal_times_are_left_alone() {
        for mut w in [reef(), world()] {
            w.equip.feeder = Feeder { times_s: vec![3600], grams: 0.1 };
            assert_eq!(evaluation_line(&w), "feeding: as the tank's feeder is set, 1 meal of 0.10 g a day");
            evaluation_meal(&mut w);
            assert_eq!(w.equip.feeder, Feeder { times_s: vec![3600], grams: 0.1 });
        }
        let mut w = reef();
        w.equip.feeder = Feeder { times_s: vec![3600, 7200], grams: 0.1 };
        assert_eq!(evaluation_line(&w), "feeding: as the tank's feeder is set, 2 meals of 0.10 g a day");
    }

    #[test]
    fn fast_forward_leaves_the_dosers() {
        let mut w = reef();
        w.corals.yesterday = day(1e-3, 3e-3, 0.5e-3);
        let doser = w.equip.doser.clone();
        assert!(doser.alk_target > 0.0 && doser.ca_target > 0.0, "the tank doses");
        let saved = fast_forward_rules(&mut w);
        feed_for_the_day(&mut w);
        assert_eq!(w.equip.doser, doser);
        restore(&mut w, saved);
        assert_eq!(w.equip.doser, doser);
    }
}
