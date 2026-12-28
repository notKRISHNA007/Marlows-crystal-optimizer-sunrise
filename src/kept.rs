//! Which crystals are hidden, a port of KeptCrystals.java. Pure, so it can be tested.

// Only reached when no block action followed the hit, so no acknowledgement can tell a rejected hit apart. Counted
// in client ticks rather than time, so a stalled client or another tick rate shows the crystal on the same tick.
const HIDDEN_TICKS: i64 = 30;

/// A crystal as the client holds it. The join number is unique in the process, so a reused id or a new level never
/// matches an old record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrystalId {
    pub id: u32,
    pub join: u64,
}

struct Kept {
    crystal: CrystalId,
    kept_at: i64,
    sequence: i32,
}

pub struct KeptCrystals {
    kept: Vec<Kept>,
    last_kept_at: i64,
    ticks: i64,
}

impl KeptCrystals {
    pub const fn new() -> Self {
        Self {
            kept: Vec::new(),
            last_kept_at: 0,
            ticks: 0,
        }
    }

    pub fn is_hidden(&self, crystal: CrystalId) -> bool {
        let kept_since = self.ticks - HIDDEN_TICKS;
        self.kept
            .iter()
            .any(|kept| kept.crystal == crystal && kept.kept_at - kept_since > 0)
    }

    pub fn keep(&mut self, crystal: CrystalId, sequence: i32) {
        self.forget_settled();
        // Striking a hidden crystal again does not hide it for longer.
        if self.is_hidden(crystal) {
            return;
        }

        self.kept.push(Kept {
            crystal,
            kept_at: self.ticks,
            sequence,
        });
        self.last_kept_at = self.ticks;
    }

    // Each tick of a level, at the head of the tick, so a crystal kept during a tick stays hidden for that tick and
    // the 29 after it.
    pub fn ticked(&mut self) {
        self.ticks += 1;
    }

    // The server sends a removal while it handles the hit, and an acknowledgement only after every packet before it.
    pub fn acknowledged(&mut self, sequence: i32) {
        self.forget_settled();
        self.kept.retain(|kept| kept.sequence >= sequence);
    }

    pub fn sequences(&self) -> Vec<i32> {
        self.kept.iter().map(|kept| kept.sequence).collect()
    }

    /// Cleared once everything has timed out.
    pub fn nothing_kept(&mut self) -> bool {
        if self.kept.is_empty() {
            return true;
        }

        if self.last_kept_at - (self.ticks - HIDDEN_TICKS) <= 0 {
            self.kept.clear();
            return true;
        }

        false
    }

    // A crystal the server removed is not told apart here: its record can never match again and simply expires.
    fn forget_settled(&mut self) {
        let kept_since = self.ticks - HIDDEN_TICKS;
        self.kept.retain(|kept| kept.kept_at - kept_since > 0);
    }
}

/// The crosshair a click replaced, and for a use the block an end crystal is placed on.
#[derive(Clone, Copy)]
pub struct Swap<P, T> {
    original: P,
    pub crystal_base: Option<T>,
    // The game's pick count when the original was read.
    picks: u64,
    published: bool,
}

impl<P: Copy, T> Swap<P, T> {
    pub fn new(original: P, crystal_base: Option<T>, picks: u64) -> Self {
        Self {
            original,
            crystal_base,
            picks,
            published: false,
        }
    }

    /// A newer pick replaced what this was read from.
    pub fn is_stale(&self, picks: u64) -> bool {
        self.picks != picks
    }

    pub fn published(&mut self) {
        self.published = true;
    }

    /// The crosshair to write back, if the swapped one is still in place.
    pub fn put_back(&mut self, picks: u64) -> Option<P> {
        let published = std::mem::take(&mut self.published);
        (published && !self.is_stale(picks)).then_some(self.original)
    }
}

/// EndCrystalItem.useOn without the hidden crystals: whether the two blocks above `base` hold some of those and nothing
/// else. Boxes are (min, max, hidden). An empty room is false, as the game's own check answers that one.
pub fn only_hidden_in_the_way(
    base: [i32; 3],
    boxes: impl IntoIterator<Item = ([f64; 3], [f64; 3], bool)>,
) -> bool {
    let [x, y, z] = base.map(f64::from);
    let (min, max) = ([x, y + 1.0, z], [x + 1.0, y + 3.0, z + 1.0]);
    let mut any = false;
    for (lo, hi, hidden) in boxes {
        if (0..3).all(|axis| lo[axis] < max[axis] && hi[axis] > min[axis]) {
            if !hidden {
                return false;
            }
            any = true;
        }
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: CrystalId = CrystalId { id: 7, join: 1 };
    const B: CrystalId = CrystalId { id: 8, join: 2 };

    fn tick(kept: &mut KeptCrystals, ticks: u32) {
        for _ in 0..ticks {
            kept.ticked();
        }
    }

    #[test]
    fn hidden_for_the_tick_it_was_kept_and_29_after() {
        let mut kept = KeptCrystals::new();
        assert!(!kept.is_hidden(A));
        kept.keep(A, 0);
        assert!(kept.is_hidden(A));
        assert!(!kept.is_hidden(B));
        tick(&mut kept, 29);
        assert!(kept.is_hidden(A));
        tick(&mut kept, 1);
        assert!(!kept.is_hidden(A));
    }

    #[test]
    fn striking_again_does_not_extend() {
        let mut kept = KeptCrystals::new();
        kept.keep(A, 0);
        tick(&mut kept, 20);
        kept.keep(A, 5);
        tick(&mut kept, 10);
        assert!(!kept.is_hidden(A));
    }

    #[test]
    fn can_be_hidden_again_once_it_came_back() {
        let mut kept = KeptCrystals::new();
        kept.keep(A, 0);
        tick(&mut kept, 30);
        kept.keep(A, 0);
        assert!(kept.is_hidden(A));
    }

    #[test]
    fn only_a_later_acknowledgement_releases() {
        let mut kept = KeptCrystals::new();
        kept.keep(A, 3);
        kept.keep(B, 4);
        // The acknowledgement of the block action sent before the hit says nothing about the hit.
        kept.acknowledged(3);
        assert!(kept.is_hidden(A) && kept.is_hidden(B));
        kept.acknowledged(4);
        assert!(!kept.is_hidden(A));
        assert!(kept.is_hidden(B));
        kept.acknowledged(5);
        assert!(!kept.is_hidden(B));
        assert!(kept.nothing_kept());
    }

    #[test]
    fn a_reused_id_is_another_crystal() {
        let mut kept = KeptCrystals::new();
        kept.keep(A, 0);
        assert!(!kept.is_hidden(CrystalId { id: A.id, join: 9 }));
    }

    #[test]
    fn nothing_kept_once_all_timed_out() {
        let mut kept = KeptCrystals::new();
        assert!(kept.nothing_kept());
        kept.keep(A, 0);
        tick(&mut kept, 10);
        kept.keep(B, 0);
        tick(&mut kept, 29);
        assert!(!kept.nothing_kept());
        tick(&mut kept, 1);
        assert!(kept.nothing_kept());
    }

    #[test]
    fn put_back_only_once_and_only_over_the_same_pick() {
        let mut swap = Swap::<u8, ()>::new(7, None, 3);
        assert_eq!(swap.put_back(3), None);
        swap.published();
        assert_eq!(swap.put_back(3), Some(7));
        assert_eq!(swap.put_back(3), None);
        swap.published();
        assert_eq!(swap.put_back(4), None);
    }

    // The box of a crystal standing on the block at the origin, moved along x.
    fn above(x: f64, hidden: bool) -> ([f64; 3], [f64; 3], bool) {
        ([x - 0.5, 1.0, -0.5], [x + 1.5, 3.0, 1.5], hidden)
    }

    #[test]
    fn a_hidden_crystal_alone_is_no_obstacle_to_the_swing() {
        assert!(only_hidden_in_the_way([0, 0, 0], [above(0.0, true)]));
    }

    #[test]
    fn anything_else_above_still_blocks() {
        assert!(!only_hidden_in_the_way(
            [0, 0, 0],
            [above(0.0, true), above(0.0, false)]
        ));
    }

    #[test]
    fn an_empty_room_is_left_to_the_game() {
        assert!(!only_hidden_in_the_way([0, 0, 0], []));
        assert!(!only_hidden_in_the_way([0, 0, 0], [above(5.0, true)]));
    }
}
