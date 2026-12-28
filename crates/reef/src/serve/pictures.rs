//! The pictures of the stream, one table keyed by tag.
//!
//! A picture is a byte vector the viewers hold until a newer one comes. A frame names, for
//! every tag, what viewers should hold (`held`: the same allocation from one frame carrying the
//! picture to the next) and, where it carries a new one, that picture (`sent`).

use std::sync::Arc;

pub const TAG_FILMS: u8 = 1;
pub const TAG_LIGHT: u8 = 2;
pub const TAG_SHAPES: u8 = 3;
pub const TAG_CORAL_STATE: u8 = 4;
pub const TAG_CURRENT: u8 = 5;
pub const TAG_KINDS: u8 = 6;
pub const TAG_ANIMALS: u8 = 7;
pub const TAG_GLASS: u8 = 8;
pub const TAG_POLYPS: u8 = 9;
pub const TAG_FOOD: u8 = 10;
/// How many tags there are; they run from 1 to this.
pub const N_TAGS: usize = 10;

/// The order pictures come in after a frame's text.
pub const WIRE_ORDER: [u8; N_TAGS] =
    [TAG_KINDS, TAG_FILMS, TAG_LIGHT, TAG_SHAPES, TAG_CORAL_STATE, TAG_CURRENT, TAG_ANIMALS, TAG_GLASS, TAG_POLYPS, TAG_FOOD];

/// The pictures part of a frame, indexed by `tag - 1`.
#[derive(Clone, Debug)]
pub struct Pictures {
    sent: [Option<Arc<Vec<u8>>>; N_TAGS],
    held: [Arc<Vec<u8>>; N_TAGS],
}

/// The place of a picture in a table indexed by `tag - 1`, as `Pictures` and the stream keep them.
pub fn index(tag: u8) -> usize {
    assert!((1..=N_TAGS as u8).contains(&tag), "no picture has tag {tag}");
    usize::from(tag) - 1
}

impl Pictures {
    /// Nothing sent, nothing held (every held picture empty).
    pub fn none() -> Pictures {
        Pictures { sent: Default::default(), held: std::array::from_fn(|_| Arc::new(Vec::new())) }
    }

    /// The picture this frame carries, if any.
    pub fn sent(&self, tag: u8) -> Option<&Arc<Vec<u8>>> {
        self.sent[index(tag)].as_ref()
    }

    /// What viewers hold of this picture after this frame.
    pub fn held(&self, tag: u8) -> &Arc<Vec<u8>> {
        &self.held[index(tag)]
    }

    /// This frame carries `bytes`, which viewers then hold.
    pub fn set(&mut self, tag: u8, bytes: Arc<Vec<u8>>) {
        let i = index(tag);
        self.held[i] = bytes.clone();
        self.sent[i] = Some(bytes);
    }

    /// Viewers keep what `from` says they hold of this picture; this frame carries none.
    pub fn keep(&mut self, tag: u8, from: &Pictures) {
        let i = index(tag);
        self.held[i] = from.held[i].clone();
        self.sent[i] = None;
    }

    /// Whether this frame carries any picture.
    pub fn any_sent(&self) -> bool {
        self.sent.iter().any(Option::is_some)
    }

    /// The tags of the pictures this frame carries, in wire order.
    pub fn sent_tags(&self) -> Vec<u8> {
        WIRE_ORDER.into_iter().filter(|t| self.sent(*t).is_some()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sent_tags_come_in_wire_order() {
        let mut p = Pictures::none();
        assert!(!p.any_sent());
        for tag in [TAG_CURRENT, TAG_FILMS, TAG_KINDS, TAG_SHAPES] {
            p.set(tag, Arc::new(vec![tag]));
        }
        assert!(p.any_sent());
        assert_eq!(p.sent_tags(), vec![TAG_KINDS, TAG_FILMS, TAG_SHAPES, TAG_CURRENT]);
        assert_eq!(**p.sent(TAG_CURRENT).unwrap(), vec![TAG_CURRENT]);
        assert!(p.sent(TAG_LIGHT).is_none());
    }

    #[test]
    fn keep_holds_without_sending() {
        let mut a = Pictures::none();
        a.set(TAG_LIGHT, Arc::new(vec![9, 9]));
        let mut b = Pictures::none();
        b.keep(TAG_LIGHT, &a);
        assert!(b.sent(TAG_LIGHT).is_none());
        assert!(Arc::ptr_eq(b.held(TAG_LIGHT), a.held(TAG_LIGHT)));
        assert!(!b.any_sent());
        assert!(b.sent_tags().is_empty());
        // keeping drops a picture set before
        b.set(TAG_FILMS, Arc::new(vec![1]));
        b.keep(TAG_FILMS, &a);
        assert!(b.sent(TAG_FILMS).is_none());
        assert!(b.held(TAG_FILMS).is_empty());
    }
}
