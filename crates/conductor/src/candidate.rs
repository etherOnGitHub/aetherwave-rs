use aetherwave_harmony::{assignment::assign_pitches, context::HarmonicContext, mode::Mode};

pub(crate) const MAX_CANDIDATES: usize = 8;
const MAX_DEPARTING_PITCHES: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonicCandidate {
    pub context: HarmonicContext,
    pub shared_pitches: u8,
    pub moving_pitches: u8,
    pub movement_cost: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavigationPreference {
    #[default]
    Fifths,
    Modes,
}

impl HarmonicCandidate {
    pub fn evaluate(current: HarmonicContext, target: HarmonicContext) -> Option<Self> {
        let transition = current.transition_to(target);

        let moving = transition.leaving.len();

        if moving == 0 || moving > MAX_DEPARTING_PITCHES {
            return None;
        }

        let assignment = assign_pitches(transition).ok()?;

        Some(Self {
            context: target,
            shared_pitches: transition.shared.len() as u8,
            moving_pitches: moving as u8,
            movement_cost: assignment.total_cost(),
        })
    }
}

pub fn candidates_with_preference(
    current: HarmonicContext,
    preference: NavigationPreference,
) -> impl Iterator<Item = HarmonicCandidate> {
    let mut seen = [0_u16; MAX_CANDIDATES];
    let mut count = 0;
    let mut options = [current; 2 + Mode::ALL.len()];

    options[0] = current.fifth();
    options[1] = current.fourth();

    for (slot, mode) in options[2..].iter_mut().zip(Mode::ALL) {
        *slot = current.with_mode(mode);
    }

    if preference == NavigationPreference::Modes {
        options.rotate_left(2);
    }

    options.into_iter().filter_map(move |target| {
        let mask = target.scale().bits();

        if seen[..count].contains(&mask) {
            return None;
        }

        let candidate = HarmonicCandidate::evaluate(current, target)?;

        seen[count] = mask;
        count += 1;

        Some(candidate)
    })
}
