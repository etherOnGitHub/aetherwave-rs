use crate::{register::RegisterPolicy, registry::LANE_COUNT};

const VALID_MASK: u8 = ((1u16 << LANE_COUNT) - 1) as u8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct VoicingScore {
    collisions: u8,
    changed_voices: u32,
    root_displaced: bool,
    displaced_voices: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Voicing {
    mask: u8,
    collisions: u8,
}

impl Voicing {
    pub const fn mask(self) -> u8 {
        self.mask
    }

    pub fn offsets(self) -> [i8; LANE_COUNT] {
        std::array::from_fn(|index| ((self.mask >> index) & 1) as i8)
    }

    pub const fn collisions(self) -> u8 {
        self.collisions
    }

    pub const fn is_clear(self) -> bool {
        self.collisions == 0
    }
}

type CollisionTable = [[u8; LANE_COUNT]; LANE_COUNT];

fn build_collision_table(
    frequencies: &[f64; LANE_COUNT],
    policy: &RegisterPolicy,
    active_mask: u8,
) -> CollisionTable {
    let mut table = [[0u8; LANE_COUNT]; LANE_COUNT];

    for a in 0..LANE_COUNT {
        if active_mask & (1 << a) == 0 {
            continue;
        }
        for b in (a + 1)..LANE_COUNT {
            if active_mask & (1 << b) == 0 {
                continue;
            }

            let mut conflicts = 0u8;

            for combination in 0..4u8 {
                let a_hz = frequencies[a] * if combination & 1 != 0 { 2.0 } else { 1.0 };
                let b_hz = frequencies[b] * if combination & 2 != 0 { 2.0 } else { 1.0 };

                if policy.conflicts(a_hz, b_hz) {
                    conflicts |= 1 << combination;
                }
            }

            table[a][b] = conflicts;
        }
    }
    table
}

fn score_candidate(mask: u8, table: &CollisionTable, previous_mask: Option<u8>) -> VoicingScore {
    let mut collisions = 0u8;

    for (a, row) in table.iter().enumerate() {
        let a_bit = (mask >> a) & 1;

        for (b, &conflicts) in row.iter().enumerate().skip(a + 1) {
            let b_bit = (mask >> b) & 1;
            let combination = a_bit | (b_bit << 1);

            collisions += (conflicts >> combination) & 1;
        }
    }

    VoicingScore {
        collisions,
        changed_voices: previous_mask.map_or(0, |previous| (mask ^ previous).count_ones()),
        root_displaced: mask & 1 != 0,
        displaced_voices: mask.count_ones(),
    }
}

pub fn solve_voicing(
    frequencies: &[f64; LANE_COUNT],
    policy: &RegisterPolicy,
    active_mask: u8,
) -> Voicing {
    solve_voicing_from(frequencies, policy, active_mask, None)
}

pub fn solve_voicing_from(
    frequencies: &[f64; LANE_COUNT],
    policy: &RegisterPolicy,
    active_mask: u8,
    previous: Option<Voicing>,
) -> Voicing {
    let active_mask = active_mask & VALID_MASK;
    let previous_mask = previous.map(|v| v.mask() & active_mask);
    let table = build_collision_table(frequencies, policy, active_mask);
    let initial_mask = previous_mask.unwrap_or(0);
    let mut best_mask = initial_mask;
    let mut best_score = score_candidate(initial_mask, &table, previous_mask);
    if best_score.collisions == 0 {
        return Voicing {
            mask: best_mask,
            collisions: 0,
        };
    }

    let mut candidate = 0u8;
    loop {
        let score = score_candidate(candidate, &table, previous_mask);
        if score < best_score {
            best_mask = candidate;
            best_score = score;
        }

        candidate = candidate.wrapping_sub(active_mask) & active_mask;

        if candidate == 0 {
            break;
        }
    }
    Voicing {
        mask: best_mask,
        collisions: best_score.collisions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREQUENCIES: [f64; LANE_COUNT] = [65.0, 73.0, 220.0, 330.0, 440.0, 660.0, 880.0];

    #[test]
    fn resolves_active_collision() {
        let result = solve_voicing(&FREQUENCIES, &RegisterPolicy::DRONE, VALID_MASK);

        assert!(result.is_clear());

        // Preserve the bass root and raise the second voice.
        assert_eq!(result.offsets()[0], 0);
        assert_eq!(result.offsets()[1], 1);
    }

    #[test]
    fn ignores_inactive_collisions() {
        // Disable the conflicting second voice.
        let active_mask = VALID_MASK & !(1 << 1);

        let result = solve_voicing(&FREQUENCIES, &RegisterPolicy::DRONE, active_mask);

        assert!(result.is_clear());
        assert_eq!(result.offsets(), [0; LANE_COUNT]);
    }

    #[test]
    fn empty_mask_requires_no_displacement() {
        let result = solve_voicing(&FREQUENCIES, &RegisterPolicy::DRONE, 0);

        assert!(result.is_clear());
        assert_eq!(result.offsets(), [0; LANE_COUNT]);
    }

    #[test]
    fn inactive_voices_are_never_displaced() {
        // Check every possible seven-bit active mask.
        for active_mask in 0..=VALID_MASK {
            let result = solve_voicing(&FREQUENCIES, &RegisterPolicy::DRONE, active_mask);

            assert_eq!(result.mask & !active_mask, 0);
        }
    }

    #[test]
    fn invalid_mask_bits_are_ignored() {
        let valid = solve_voicing(&FREQUENCIES, &RegisterPolicy::DRONE, VALID_MASK);

        let invalid = solve_voicing(&FREQUENCIES, &RegisterPolicy::DRONE, u8::MAX);

        assert_eq!(valid, invalid);
    }

    #[test]
    fn reports_unavoidable_collisions() {
        // Seven identical fundamentals can occupy only two octaves.
        let frequencies = [110.0; LANE_COUNT];

        let result = solve_voicing(&frequencies, &RegisterPolicy::DRONE, VALID_MASK);

        // Optimal distribution divides the voices 3:4.
        assert_eq!(result.collisions(), 9);
    }

    #[test]
    fn submask_enumeration_visits_every_candidate_once() {
        for active_mask in 0..=VALID_MASK {
            let mut visited = [false; 128];
            let mut candidate = 0u8;
            let mut count = 0usize;

            loop {
                // Every candidate must be unique.
                assert!(!visited[candidate as usize]);

                // Every candidate must be a valid submask.
                assert_eq!(candidate & !active_mask, 0);

                visited[candidate as usize] = true;
                count += 1;

                candidate = candidate.wrapping_sub(active_mask) & active_mask;

                if candidate == 0 {
                    break;
                }
            }

            assert_eq!(count, 1usize << active_mask.count_ones());
        }
    }
    #[test]
    fn preserves_existing_clear_voicing() {
        let frequencies = [65.0, 98.0, 147.0, 220.0, 330.0, 440.0, 660.0];

        // The highest voice is already displaced.
        let previous = Voicing {
            mask: 0b100_0000,
            collisions: 0,
        };

        let result = solve_voicing_from(
            &frequencies,
            &RegisterPolicy::DRONE,
            VALID_MASK,
            Some(previous),
        );

        assert!(result.is_clear());
        assert_eq!(result.mask(), previous.mask());
    }

    #[test]
    fn resolves_collisions_despite_movement_penalty() {
        let previous = Voicing {
            mask: 0,
            collisions: 0,
        };

        let result = solve_voicing_from(
            &FREQUENCIES,
            &RegisterPolicy::DRONE,
            VALID_MASK,
            Some(previous),
        );

        assert!(result.is_clear());
        assert_ne!(result.mask(), previous.mask());
    }

    #[test]
    fn previous_inactive_displacements_are_removed() {
        let previous = Voicing {
            mask: VALID_MASK,
            collisions: 0,
        };

        let active_mask = 0b001_0101;

        let result = solve_voicing_from(
            &FREQUENCIES,
            &RegisterPolicy::DRONE,
            active_mask,
            Some(previous),
        );

        assert_eq!(result.mask() & !active_mask, 0);
    }

    #[test]
    fn movement_cost_counts_changed_voices() {
        let table = [[0u8; LANE_COUNT]; LANE_COUNT];

        let score = score_candidate(0b001_1100, &table, Some(0b001_0101));

        assert_eq!(score.changed_voices, 2);
    }
}
