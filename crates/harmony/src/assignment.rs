use crate::{pitch::PitchClass, transition::ScaleTransition};

pub const MAX_MOVING_PITCHES: usize = 5;

const STATE_COUNT: usize = 1 << MAX_MOVING_PITCHES;

const UNREACHABLE: u8 = u8::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchMovement {
    pub source: PitchClass,
    pub target: PitchClass,
    pub semitones: i8,
}

impl PitchMovement {
    pub const fn new(source: PitchClass, target: PitchClass) -> Self {
        Self {
            source,
            target,
            semitones: source.signed_distance(target),
        }
    }

    pub const fn cents(self) -> i16 {
        self.semitones as i16 * 100
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentError {
    UnequalPitchCounts,
    CapacityExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchAssignment {
    movements: [PitchMovement; MAX_MOVING_PITCHES],
    len: usize,
    total_cost: u8,
}

impl PitchAssignment {
    pub fn movements(&self) -> &[PitchMovement] {
        &self.movements[..self.len]
    }

    pub const fn total_cost(&self) -> u8 {
        self.total_cost
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

pub fn assign_pitches(transition: ScaleTransition) -> Result<PitchAssignment, AssignmentError> {
    let count = transition.leaving.len() as usize;

    if count != transition.arriving.len() as usize {
        return Err(AssignmentError::UnequalPitchCounts);
    }

    if count > MAX_MOVING_PITCHES {
        return Err(AssignmentError::CapacityExceeded);
    }

    let mut sources = [PitchClass::C; MAX_MOVING_PITCHES];
    let mut targets = [PitchClass::C; MAX_MOVING_PITCHES];

    collect_pitches(transition.leaving.bits(), &mut sources);
    collect_pitches(transition.arriving.bits(), &mut targets);

    let mut costs = [UNREACHABLE; STATE_COUNT];
    let mut choices = [0u8; STATE_COUNT];
    costs[0] = 0;

    let full_mask = (1usize << count) - 1;

    for mask in 0..full_mask {
        let current_cost = costs[mask];

        if current_cost == UNREACHABLE {
            continue;
        }

        let source_index = mask.count_ones() as usize;
        let mut available = full_mask & !mask;

        while available != 0 {
            let target_index = available.trailing_zeros() as usize;

            let target_bit = 1usize << target_index;

            let next_mask = mask | target_bit;

            let movement_cost = sources[source_index].distance(targets[target_index]);

            let candidate_cost = current_cost + movement_cost;

            if candidate_cost < costs[next_mask] {
                costs[next_mask] = candidate_cost;
                choices[next_mask] = target_index as u8;
            }

            available &= available - 1;
        }
    }

    let mut movements = [PitchMovement::new(PitchClass::C, PitchClass::C); MAX_MOVING_PITCHES];

    let mut mask = full_mask;

    for source_index in (0..count).rev() {
        let target_index = choices[mask] as usize;

        movements[source_index] = PitchMovement::new(sources[source_index], targets[target_index]);

        mask &= !(1usize << target_index);
    }

    Ok(PitchAssignment {
        movements,
        len: count,
        total_cost: costs[full_mask],
    })
}

fn collect_pitches(mut bits: u16, output: &mut [PitchClass; MAX_MOVING_PITCHES]) {
    let mut index = 0;

    while bits != 0 {
        let pitch_index = bits.trailing_zeros() as u8;

        output[index] = PitchClass::from_index(pitch_index);

        bits &= bits - 1;

        index += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{context::HarmonicContext, mode::Mode, scale::Scale};

    #[test]
    fn chromatic_distance_wraps_correctly() {
        assert_eq!(PitchClass::B.signed_distance(PitchClass::C), 1);

        assert_eq!(PitchClass::C.signed_distance(PitchClass::B), -1);
    }

    #[test]
    fn identical_scales_produce_empty_assignment() {
        let transition = ScaleTransition::new(Scale::MAJOR, Scale::MAJOR);

        let result = assign_pitches(transition).unwrap();

        assert!(result.is_empty());
        assert_eq!(result.total_cost(), 0);
    }

    #[test]
    fn c_major_to_g_major() {
        let transition = ScaleTransition::new(Scale::MAJOR, Scale::MAJOR.transpose(7));

        let result = assign_pitches(transition).unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result.total_cost(), 1);

        assert_eq!(
            result.movements()[0],
            PitchMovement::new(PitchClass::F, PitchClass::Fs,)
        );
    }

    #[test]
    fn c_major_to_d_major() {
        let transition = ScaleTransition::new(Scale::MAJOR, Scale::MAJOR.transpose(2));

        let result = assign_pitches(transition).unwrap();

        assert_eq!(result.len(), 2);
        assert_eq!(result.total_cost(), 2);

        assert_eq!(
            result.movements(),
            &[
                PitchMovement::new(PitchClass::C, PitchClass::Cs,),
                PitchMovement::new(PitchClass::F, PitchClass::Fs,),
            ]
        );
    }

    #[test]
    fn ionian_to_locrian() {
        let transition = ScaleTransition::new(Mode::Ionian.scale(), Mode::Locrian.scale());

        let result = assign_pitches(transition).unwrap();

        assert_eq!(result.len(), 5);
        assert_eq!(result.total_cost(), 5);

        for movement in result.movements() {
            assert_eq!(movement.semitones, -1);
        }
    }

    #[test]
    fn unequal_scale_sizes_are_rejected() {
        let transition = ScaleTransition::new(Scale::MAJOR, Scale::new(PitchClass::C.mask()));

        assert_eq!(
            assign_pitches(transition),
            Err(AssignmentError::UnequalPitchCounts)
        );
    }

    #[test]
    fn excessive_pitch_counts_are_rejected() {
        let transition = ScaleTransition::new(Scale::new(0x03F), Scale::new(0xFC0));

        assert_eq!(
            assign_pitches(transition),
            Err(AssignmentError::CapacityExceeded)
        );
    }

    #[test]
    fn all_harmonic_contexts_produce_valid_assignments() {
        for source_root in PitchClass::ALL {
            for source_mode in Mode::ALL {
                let source = HarmonicContext::new(source_root, source_mode);

                for target_root in PitchClass::ALL {
                    for target_mode in Mode::ALL {
                        let target = HarmonicContext::new(target_root, target_mode);

                        let transition = source.transition_to(target);

                        let assignment = assign_pitches(transition).unwrap();

                        let mut used_sources = 0u16;
                        let mut used_targets = 0u16;

                        for movement in assignment.movements() {
                            // No duplicate source pitches.
                            assert_eq!(used_sources & movement.source.mask(), 0);

                            // No duplicate destination pitches.
                            assert_eq!(used_targets & movement.target.mask(), 0);

                            used_sources |= movement.source.mask();
                            used_targets |= movement.target.mask();
                        }

                        // Every departing pitch was assigned.
                        assert_eq!(used_sources, transition.leaving.bits());

                        // Every arriving pitch was assigned.
                        assert_eq!(used_targets, transition.arriving.bits());
                    }
                }
            }
        }
    }
    // NEW: Independent brute-force reference solver.
    fn brute_force_cost(sources: &[PitchClass], targets: &mut [PitchClass], index: usize) -> u16 {
        // Base case: every source has been assigned.
        if index == sources.len() {
            return 0;
        }

        let mut best = u16::MAX;

        // Enumerate every remaining target permutation.
        for candidate in index..targets.len() {
            targets.swap(index, candidate);

            // Calculate distance independently of our production
            // signed_distance() implementation.
            let direct = (sources[index] as u8).abs_diff(targets[index] as u8);

            let distance = u16::from(direct.min(12 - direct));

            // Recursively calculate the remaining assignment cost.
            let cost = distance + brute_force_cost(sources, targets, index + 1);

            best = best.min(cost);

            // Restore the permutation before the next iteration.
            targets.swap(index, candidate);
        }

        best
    }

    // NEW: Exhaustively verify the optimised assignment solver.
    #[test]
    fn assignment_matches_brute_force_reference() {
        use crate::{context::HarmonicContext, mode::Mode};

        for source_root in PitchClass::ALL {
            for source_mode in Mode::ALL {
                let source = HarmonicContext::new(source_root, source_mode);

                for target_root in PitchClass::ALL {
                    for target_mode in Mode::ALL {
                        let target = HarmonicContext::new(target_root, target_mode);

                        let transition = source.transition_to(target);

                        let assignment = assign_pitches(transition).unwrap();

                        // Independently extract departing pitches.
                        let sources: Vec<PitchClass> = PitchClass::ALL
                            .into_iter()
                            .filter(|&pitch| transition.leaving.contains(pitch))
                            .collect();

                        // Independently extract arriving pitches.
                        let mut targets: Vec<PitchClass> = PitchClass::ALL
                            .into_iter()
                            .filter(|&pitch| transition.arriving.contains(pitch))
                            .collect();

                        let expected = brute_force_cost(&sources, &mut targets, 0);

                        assert_eq!(
                            u16::from(assignment.total_cost()),
                            expected,
                            "Non-optimal assignment: \
                         {source:?} -> {target:?}"
                        );
                    }
                }
            }
        }
    }
}
