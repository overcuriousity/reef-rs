//! What live running and fast forward do to the equipment.
//!
//! Live, nothing is fed and no water is changed unless the key holder does it or sets the
//! equipment to. Fast forward does the maintenance itself and then hands the equipment back
//! as the key holder left it.

use reef_core::equipment::{Feeder, WaterChanger};
use reef_core::{Command, World};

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
/// and feeding matched to the inhabitants, which in stage 1 means none. Returns what to put back.
pub fn fast_forward_rules(world: &mut World) -> Saved {
    let saved = Saved { changer: world.equip.changer.clone(), feeder: world.equip.feeder.clone() };
    let p = &world.params.equipment;
    // as `Equipment::sized_for` sets it
    world.equip.changer = WaterChanger { every_days: p.change_every_days, fraction: p.change_fraction };
    world.equip.feeder.times_s.clear();
    saved
}

/// Puts back the key holder's settings taken by `fast_forward_rules`.
pub fn restore(world: &mut World, saved: Saved) {
    world.equip.changer = saved.changer;
    world.equip.feeder = saved.feeder;
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::{Event, Params, WorldConfig};

    fn world() -> World {
        World::create(WorldConfig { length_cells: 150, depth_m: 0.3, seed: 3 }, Params::default_params(), 0).unwrap()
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
}
