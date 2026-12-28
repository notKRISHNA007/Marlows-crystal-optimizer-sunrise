//! Whether a hit breaks a crystal, a port of AttackDamage.java. The values are read in mixins/support.rs.

// The server ends an effect up to a round trip before the client hears about it.
const STRENGTH_ENDING_TICKS: i32 = 30;

#[derive(Clone, Copy, Debug)]
pub struct Effect {
    /// Ticks left, -1 when infinite.
    pub duration: i32,
    pub amplifier: i32,
}

/// `base` is the player's attack damage without modifiers, `weapon` the sum of the held item's main hand ones.
pub fn breaks_crystal(
    base: f64,
    weapon: f64,
    strength: Option<Effect>,
    weakness: Option<Effect>,
) -> bool {
    let mut damage = base + weapon;

    if let Some(strength) = strength
        && (strength.duration < 0 || strength.duration > STRENGTH_ENDING_TICKS)
    {
        damage += 3.0 * f64::from(strength.amplifier + 1);
    }

    if let Some(weakness) = weakness {
        damage -= 4.0 * f64::from(weakness.amplifier + 1);
    }

    damage > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effect(duration: i32, amplifier: i32) -> Option<Effect> {
        Some(Effect {
            duration,
            amplifier,
        })
    }

    #[test]
    fn a_bare_hand_breaks() {
        assert!(breaks_crystal(1.0, 0.0, None, None));
        assert!(!breaks_crystal(0.0, 0.0, None, None));
    }

    #[test]
    fn weakness_stops_a_hand_and_a_weak_tool() {
        assert!(!breaks_crystal(1.0, 0.0, None, effect(200, 0)));
        assert!(!breaks_crystal(1.0, 3.0, None, effect(200, 0)));
        assert!(breaks_crystal(1.0, 7.0, None, effect(200, 0)));
        assert!(!breaks_crystal(1.0, 7.0, None, effect(200, 1)));
    }

    #[test]
    fn strength_counts_only_while_it_will_last() {
        let weakness = effect(200, 0);
        assert!(breaks_crystal(1.0, 1.0, effect(31, 0), weakness));
        assert!(breaks_crystal(1.0, 1.0, effect(-1, 0), weakness));
        assert!(!breaks_crystal(1.0, 1.0, effect(30, 0), weakness));
        assert!(breaks_crystal(1.0, 0.0, effect(100, 1), weakness));
    }
}
