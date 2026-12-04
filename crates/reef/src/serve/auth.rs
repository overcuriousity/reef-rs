//! The access key and the throttle on wrong keys.
//!
//! Controls need `Authorization: Bearer <key>`. The key is read once at start from a file; it
//! never appears in a log, an error or a response (its `Debug` shows nothing of it).
//!
//! Wrong (or missing) keys are counted for the whole server, not per address, since addresses
//! are cheap to change: after `MAX_WRONG` of them within `WINDOW_S` the throttle closes for
//! `BLOCK_S`. While it is closed, a request with a wrong or missing key is refused (429) and
//! not counted. A request with the right key always passes, closed or not: anyone can send
//! keyless requests, and a throttle that also refused the right key would let any stranger
//! lock the key holder out for as long as they kept sending five a minute.
//!
//! What protects the key from guessing is its length (at least `MIN_KEY_CHARS` characters),
//! not the throttle: a guesser still learns from every answer whether the guess was right.
//! The throttle marks a run of wrong keys with a different answer. The key is compared on
//! every request, in constant time, before the throttle decides, so the time of an answer
//! does not tell whether the throttle or the key refused it.
//!
//! The closure is measured on the simulation's clock. If that clock steps back, a closure
//! never lasts more than `BLOCK_S` from the first request seen after the step.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use subtle::ConstantTimeEq;

use super::sim::WallClock;

/// The shortest key accepted, in characters.
pub const MIN_KEY_CHARS: usize = 24;
/// Wrong keys within `WINDOW_S` that close the controls.
pub const MAX_WRONG: usize = 5;
pub const WINDOW_S: i64 = 60;
/// How long the controls stay closed, in seconds.
pub const BLOCK_S: i64 = 60;

/// The access key.
#[derive(Clone)]
pub struct Key(Arc<[u8]>);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(..)")
    }
}

impl Key {
    /// The key in `path`, trimmed of surrounding white space. It must be at least
    /// `MIN_KEY_CHARS` characters of visible ASCII, the characters a header can carry.
    pub fn from_file(path: &Path) -> Result<Key, String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("cannot read the key file {}: {e}", path.display()))?;
        Key::parse(&text).map_err(|why| format!("the key file {}: {why}", path.display()))
    }

    /// A key from its text, with the checks of `from_file`. The error never contains the key.
    pub fn parse(text: &str) -> Result<Key, String> {
        let key = text.trim();
        if !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("the key must be visible ASCII characters without spaces".into());
        }
        if key.len() < MIN_KEY_CHARS {
            return Err(format!("the key must be at least {MIN_KEY_CHARS} characters long"));
        }
        Ok(Key(key.as_bytes().into()))
    }

    /// Whether `presented` is the key. Takes the same time whatever `presented` holds: every
    /// byte of the key is compared, and a shorter or longer `presented` is no faster.
    pub fn matches(&self, presented: &str) -> bool {
        let key = &self.0;
        let presented = presented.as_bytes();
        let mut same = (key.len() as u64).ct_eq(&(presented.len() as u64));
        for (i, k) in key.iter().enumerate() {
            // Past the end of `presented`, a byte that differs from the key's, compared all
            // the same; the lengths already differ there.
            let p = presented.get(i).copied().unwrap_or(!*k);
            same &= k.ct_eq(&p);
        }
        same.into()
    }
}

/// The key from the key file, if one is given. No key file means controls are off; a key file
/// that cannot be read or holds a key that is too short is an error, so that the server does
/// not start with controls off by mistake.
pub fn load(key_file: Option<&Path>) -> Result<Option<Key>, String> {
    key_file.map(Key::from_file).transpose()
}

/// Counts wrong keys for the whole server and closes the controls when there are too many.
/// Its time is the simulation's clock.
pub struct Throttle {
    clock: Arc<dyn WallClock + Sync>,
    state: Mutex<Wrong>,
}

#[derive(Default)]
struct Wrong {
    /// When the wrong keys within the window came.
    times: VecDeque<i64>,
    /// The controls are closed before this moment.
    closed_until: Option<i64>,
}

impl Throttle {
    pub fn new(clock: Arc<dyn WallClock + Sync>) -> Throttle {
        Throttle { clock, state: Mutex::new(Wrong::default()) }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Wrong> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Seconds until the throttle opens again, or `None` when it is open.
    pub fn closed_for(&self) -> Option<i64> {
        let now = self.clock.now_unix_s();
        closed_for(&mut self.state(), now)
    }

    /// Takes a wrong (or missing) key. While the throttle is closed, returns the seconds it
    /// stays closed and counts nothing. Otherwise counts the key, closing the throttle for
    /// `BLOCK_S` at the `MAX_WRONG`th within `WINDOW_S`, and returns `None`.
    pub fn wrong_key(&self) -> Option<i64> {
        let now = self.clock.now_unix_s();
        let mut state = self.state();
        if let Some(left) = closed_for(&mut state, now) {
            return Some(left);
        }
        while state.times.front().is_some_and(|&t| t <= now - WINDOW_S) {
            state.times.pop_front();
        }
        state.times.push_back(now);
        if state.times.len() >= MAX_WRONG {
            state.times.clear();
            state.closed_until = Some(now + BLOCK_S);
        }
        None
    }
}

/// Seconds the throttle stays closed at `now`. A closure is cut to `BLOCK_S` from `now`, so
/// that a clock stepping back cannot stretch it.
fn closed_for(state: &mut Wrong, now: i64) -> Option<i64> {
    let until = state.closed_until?.min(now + BLOCK_S);
    if until > now {
        state.closed_until = Some(until);
        Some(until - now)
    } else {
        state.closed_until = None;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::sim::TestClock;

    const KEY: &str = "abcdefghijklmnopqrstuvwxyz012345";

    #[test]
    fn keys_match_only_themselves() {
        let key = Key::parse(KEY).unwrap();
        assert!(key.matches(KEY));
        assert!(!key.matches(""));
        assert!(!key.matches(&KEY[..KEY.len() - 1]));
        assert!(!key.matches(&format!("{KEY}6")));
        assert!(!key.matches(&KEY.replace('a', "b")));
        assert!(!key.matches(&KEY.replace('5', "6")));
    }

    #[test]
    fn keys_are_trimmed_and_must_be_long_enough() {
        assert!(Key::parse(&format!("  {KEY}\n")).unwrap().matches(KEY));
        let short = &KEY[..MIN_KEY_CHARS - 1];
        let e = Key::parse(&format!("{short}\n")).unwrap_err();
        assert!(e.contains("at least 24 characters"), "{e}");
        assert!(!e.contains(short));
        assert!(Key::parse(&KEY[..MIN_KEY_CHARS]).is_ok());
        let e = Key::parse("abcdefghijkl mnopqrstuvwxyz").unwrap_err();
        assert!(e.contains("visible ASCII"), "{e}");
        assert!(Key::parse("ééééééééééééééééééééééééé").is_err());
    }

    #[test]
    fn a_key_never_shows_in_debug() {
        let key = Key::parse(KEY).unwrap();
        assert_eq!(format!("{key:?}"), "Key(..)");
    }

    #[test]
    fn the_throttle_closes_after_five_wrong_keys_for_sixty_seconds() {
        let clock = TestClock::new(1000);
        let throttle = Throttle::new(Arc::new(clock.clone()));
        for _ in 0..MAX_WRONG {
            assert_eq!(throttle.closed_for(), None);
            assert_eq!(throttle.wrong_key(), None);
        }
        assert_eq!(throttle.closed_for(), Some(60));
        // refused while closed, and not counted: it does not keep the throttle closed
        clock.advance(59);
        for _ in 0..20 {
            assert_eq!(throttle.wrong_key(), Some(1));
        }
        clock.advance(1);
        assert_eq!(throttle.closed_for(), None);
        for _ in 0..MAX_WRONG - 1 {
            assert_eq!(throttle.wrong_key(), None);
        }
        assert_eq!(throttle.closed_for(), None);
    }

    #[test]
    fn wrong_keys_older_than_the_window_are_forgotten() {
        let clock = TestClock::new(0);
        let throttle = Throttle::new(Arc::new(clock.clone()));
        for _ in 0..MAX_WRONG - 1 {
            throttle.wrong_key();
        }
        clock.advance(WINDOW_S);
        throttle.wrong_key();
        assert_eq!(throttle.closed_for(), None);
        for _ in 0..MAX_WRONG - 2 {
            throttle.wrong_key();
        }
        assert_eq!(throttle.closed_for(), None);
        throttle.wrong_key();
        assert!(throttle.closed_for().is_some());
    }

    #[test]
    fn a_clock_stepping_back_does_not_stretch_a_closure() {
        let clock = TestClock::new(100_000);
        let throttle = Throttle::new(Arc::new(clock.clone()));
        for _ in 0..MAX_WRONG {
            throttle.wrong_key();
        }
        assert_eq!(throttle.closed_for(), Some(BLOCK_S));
        clock.advance(-50_000);
        clock.advance(30);
        // first look after the step: at most a full closure from now, then it runs out
        assert_eq!(throttle.wrong_key(), Some(BLOCK_S));
        clock.advance(BLOCK_S - 1);
        assert_eq!(throttle.closed_for(), Some(1));
        clock.advance(1);
        assert_eq!(throttle.closed_for(), None);
    }
}
