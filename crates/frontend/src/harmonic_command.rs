use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

const MAX_TRANSITION_SECONDS: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HarmonicCommand {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Full context remains supported by the protocol; current controls edit one field at a time"
        )
    )]
    SetContext(HarmonicContext),
    SetRoot(PitchClass),
    SetMode(Mode),
    NextFifth,
    PreviousFifth,
    Automatic,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HarmonicMessage {
    pub kind: &'static str,
    pub root: Option<u8>,
    pub mode: Option<u8>,
    pub seconds: f32,
}

impl HarmonicCommand {
    pub(crate) fn encode(self, seconds: f32) -> Option<HarmonicMessage> {
        if !(0.0..=MAX_TRANSITION_SECONDS).contains(&seconds) {
            return None;
        }

        let (kind, root, mode) = match self {
            Self::SetContext(context) => (
                "set-context",
                Some(context.root as u8),
                Some(context.mode as u8),
            ),

            // The processor supplies the mode when it handles the request.
            Self::SetRoot(root) => ("set-root", Some(root as u8), None),
            Self::SetMode(mode) => ("set-mode", None, Some(mode as u8)),

            Self::NextFifth => ("next-fifth", None, None),

            Self::PreviousFifth => ("previous-fifth", None, None),
            Self::Automatic => ("start-conductor", None, None),
            Self::Manual => ("stop-conductor", None, None),
        };

        Some(HarmonicMessage {
            kind,
            root,
            mode,
            seconds,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum CommandStatus {
    Ok = 0,
    NullProcessor = 1,
    InvalidPitch = 2,
    InvalidMode = 3,
    InvalidDuration = 4,
    TransitionFailed = 5,
    UnknownCommand = 6,
    InvalidMessage = 7,
}

impl CommandStatus {
    pub(crate) const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Ok),
            1 => Some(Self::NullProcessor),
            2 => Some(Self::InvalidPitch),
            3 => Some(Self::InvalidMode),
            4 => Some(Self::InvalidDuration),
            5 => Some(Self::TransitionFailed),
            6 => Some(Self::UnknownCommand),
            7 => Some(Self::InvalidMessage),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HarmonicAcknowledgement {
    pub request_id: u32,
    pub command: &'static str,
    pub status: CommandStatus,
}

impl HarmonicAcknowledgement {
    pub(crate) fn decode(command: &str, request_id: f64, status: f64) -> Option<Self> {
        let command = match command {
            "set-context" => "set-context",
            "set-root" => "set-root",
            "set-mode" => "set-mode",
            "next-fifth" => "next-fifth",
            "previous-fifth" => "previous-fifth",
            "start-conductor" => "start-conductor",
            "stop-conductor" => "stop-conductor",
            _ => return None,
        };
        if !(1.0..=f64::from(u32::MAX)).contains(&request_id) || request_id.fract() != 0.0 {
            return None;
        }

        if !(0.0..=7.0).contains(&status) || status.fract() != 0.0 {
            return None;
        }

        Some(Self {
            request_id: request_id as u32,
            command,
            status: CommandStatus::from_code(status as u8)?,
        })
    }
    pub(crate) const fn is_accepted(self) -> bool {
        matches!(self.status, CommandStatus::Ok)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct HarmonyState {
    pub manual: bool,
    pub target: Option<HarmonicContext>,

    pending: Option<(u32, &'static str)>,

    pub error: Option<&'static str>,
}

impl HarmonyState {
    pub const fn pending(self) -> bool {
        self.pending.is_some()
    }

    pub const fn ready(self) -> bool {
        self.target.is_some() && self.pending.is_none()
    }

    pub fn observe(&mut self, target: HarmonicContext) {
        if self.target.is_none() && !self.pending() {
            self.error = None;
        }
        self.target = Some(target);
    }

    pub fn begin(&mut self, id: u32, kind: &'static str) {
        self.pending = Some((id, kind));
        self.error = None;
    }

    pub fn resolve(&mut self, ack: HarmonicAcknowledgement) {
        let Some((id, kind)) = self.pending else {
            return;
        };
        if (id, kind) != (ack.request_id, ack.command) {
            return;
        }

        self.pending = None;

        if ack.is_accepted() {
            // Each accepted pitch edit stops the conductor in the processor.
            self.manual = kind != "start-conductor";
            if !matches!(kind, "start-conductor" | "stop-conductor") {
                self.target = None;
            }
        } else {
            self.error = Some("Audio engine rejected the change.");
        }
    }

    pub fn expire(&mut self, id: u32) {
        if self.pending.is_some_and(|request| request.0 == id) {
            self.pending = None;
            self.target = None;
            self.error = Some("No reply from audio engine.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aetherwave_harmony::pitch::PitchClass;

    #[test]
    fn conductor_switches_only_on_matching_success() {
        let mut state = HarmonyState::default();
        for (id, command, manual) in [
            (1, HarmonicCommand::Manual, true),
            (2, HarmonicCommand::Automatic, false),
            (3, HarmonicCommand::NextFifth, true),
        ] {
            let kind = command.encode(0.).unwrap().kind;
            state.begin(id, kind);
            state.resolve(HarmonicAcknowledgement::decode(kind, f64::from(id), 0.).unwrap());
            assert_eq!(state.manual, manual);
        }
    }

    #[test]
    fn context_command_encodes_correctly() {
        let context = HarmonicContext::new(PitchClass::D, Mode::Aeolian);

        let message = HarmonicCommand::SetContext(context).encode(4.0).unwrap();

        assert_eq!(
            message,
            HarmonicMessage {
                kind: "set-context",
                root: Some(2),
                mode: Some(9),
                seconds: 4.0,
            }
        );
    }

    #[test]
    fn root_command_omits_mode() {
        for root in PitchClass::ALL {
            let message = HarmonicCommand::SetRoot(root).encode(4.0).unwrap();
            assert_eq!(message.kind, "set-root");
            assert_eq!(message.root, Some(root as u8));
            assert_eq!(message.mode, None);
        }
    }

    #[test]
    fn mode_command_omits_root() {
        let message = HarmonicCommand::SetMode(Mode::Dorian).encode(2.0).unwrap();

        assert_eq!(
            message,
            HarmonicMessage {
                kind: "set-mode",
                root: None,
                mode: Some(2),
                seconds: 2.0,
            }
        );
    }

    #[test]
    fn next_fifth_encodes_correctly() {
        let message = HarmonicCommand::NextFifth.encode(4.0).unwrap();

        assert_eq!(
            message,
            HarmonicMessage {
                kind: "next-fifth",
                root: None,
                mode: None,
                seconds: 4.0,
            }
        );
    }

    #[test]
    fn previous_fifth_encodes_correctly() {
        let message = HarmonicCommand::PreviousFifth.encode(4.0).unwrap();

        assert_eq!(
            message,
            HarmonicMessage {
                kind: "previous-fifth",
                root: None,
                mode: None,
                seconds: 4.0,
            }
        );
    }

    #[test]
    fn all_harmonic_contexts_match_abi_discriminants() {
        let mode_values = [0, 2, 4, 5, 7, 9, 11];

        for (root_index, root) in PitchClass::ALL.into_iter().enumerate() {
            for (mode, expected) in Mode::ALL.into_iter().zip(mode_values) {
                let context = HarmonicContext::new(root, mode);

                let message = HarmonicCommand::SetContext(context).encode(4.0).unwrap();

                assert_eq!(message.root, Some(root_index as u8));
                assert_eq!(message.mode, Some(expected));
            }
        }
    }

    #[test]
    fn duration_boundaries_are_accepted() {
        for seconds in [0.0, 0.001, 4.0, 60.0] {
            assert!(HarmonicCommand::NextFifth.encode(seconds).is_some());
        }
    }

    #[test]
    fn invalid_durations_are_rejected_for_all_commands() {
        let commands = [
            HarmonicCommand::SetContext(HarmonicContext::new(PitchClass::C, Mode::Ionian)),
            HarmonicCommand::SetMode(Mode::Dorian),
            HarmonicCommand::NextFifth,
            HarmonicCommand::PreviousFifth,
        ];

        for command in commands {
            for seconds in [-1.0, 60.001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                assert!(command.encode(seconds).is_none());
            }
        }
    }
    mod encoding_tests {
        use super::*;
        use aetherwave_harmony::pitch::PitchClass;

        #[test]
        fn set_context_encodes_correctly() {
            let context = HarmonicContext::new(PitchClass::D, Mode::Aeolian);

            let message = HarmonicCommand::SetContext(context).encode(4.0).unwrap();

            assert_eq!(message.kind, "set-context");
            assert_eq!(message.root, Some(2));
            assert_eq!(message.mode, Some(9));
            assert_eq!(message.seconds, 4.0);
        }

        #[test]
        fn set_mode_encodes_correctly() {
            let message = HarmonicCommand::SetMode(Mode::Dorian).encode(4.0).unwrap();

            assert_eq!(message.kind, "set-mode");
            assert_eq!(message.root, None);
            assert_eq!(message.mode, Some(2));
        }

        #[test]
        fn next_fifth_encodes_correctly() {
            let message = HarmonicCommand::NextFifth.encode(4.0).unwrap();

            assert_eq!(message.kind, "next-fifth");
            assert_eq!(message.root, None);
            assert_eq!(message.mode, None);
        }

        #[test]
        fn previous_fifth_encodes_correctly() {
            let message = HarmonicCommand::PreviousFifth.encode(4.0).unwrap();

            assert_eq!(message.kind, "previous-fifth");
            assert_eq!(message.root, None);
            assert_eq!(message.mode, None);
        }

        #[test]
        fn all_contexts_encode_correctly() {
            let expected_modes = [0, 2, 4, 5, 7, 9, 11];

            for (root_index, root) in PitchClass::ALL.into_iter().enumerate() {
                for (mode, expected) in Mode::ALL.into_iter().zip(expected_modes) {
                    let context = HarmonicContext::new(root, mode);

                    let message = HarmonicCommand::SetContext(context).encode(4.0).unwrap();

                    assert_eq!(message.root, Some(root_index as u8));
                    assert_eq!(message.mode, Some(expected));
                }
            }
        }

        #[test]
        fn valid_duration_boundaries_are_accepted() {
            for seconds in [0.0, 4.0, MAX_TRANSITION_SECONDS] {
                assert!(HarmonicCommand::NextFifth.encode(seconds).is_some());
            }
        }

        #[test]
        fn invalid_durations_are_rejected() {
            let commands = [
                HarmonicCommand::SetContext(HarmonicContext::new(PitchClass::C, Mode::Ionian)),
                HarmonicCommand::SetMode(Mode::Dorian),
                HarmonicCommand::NextFifth,
                HarmonicCommand::PreviousFifth,
            ];

            for command in commands {
                for seconds in [
                    -1.0,
                    MAX_TRANSITION_SECONDS + 1.0,
                    f32::NAN,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                ] {
                    assert!(command.encode(seconds).is_none());
                }
            }
        }
    }
    mod acknowledgement_tests {
        use super::*;

        #[test]
        fn all_status_codes_decode_correctly() {
            for code in 0..=7 {
                let status = CommandStatus::from_code(code).unwrap();

                assert_eq!(status as u8, code);
            }

            assert!(CommandStatus::from_code(8).is_none());
            assert!(CommandStatus::from_code(255).is_none());
        }

        #[test]
        fn successful_command_is_accepted() {
            let ack = HarmonicAcknowledgement::decode("next-fifth", 42.0, 0.0).unwrap();

            assert_eq!(ack.request_id, 42);
            assert_eq!(ack.command, "next-fifth");
            assert_eq!(ack.status, CommandStatus::Ok);
            assert!(ack.is_accepted());
        }

        #[test]
        fn failed_commands_are_not_accepted() {
            for status in 1..=7 {
                let ack =
                    HarmonicAcknowledgement::decode("next-fifth", 1.0, f64::from(status)).unwrap();

                assert!(!ack.is_accepted());
            }
        }

        #[test]
        fn invalid_request_ids_are_rejected() {
            for id in [
                0.0,
                -1.0,
                1.5,
                f64::NAN,
                f64::INFINITY,
                f64::from(u32::MAX) + 1.0,
            ] {
                assert!(HarmonicAcknowledgement::decode("next-fifth", id, 0.0,).is_none());
            }
        }

        #[test]
        fn invalid_status_codes_are_rejected() {
            for status in [-1.0, 0.5, 8.0, f64::NAN, f64::INFINITY] {
                assert!(HarmonicAcknowledgement::decode("next-fifth", 1.0, status,).is_none());
            }
        }

        #[test]
        fn unrelated_commands_are_ignored() {
            for command in ["gain", "destroy", "unknown"] {
                assert!(HarmonicAcknowledgement::decode(command, 1.0, 0.0,).is_none());
            }
        }

        #[test]
        fn all_harmonic_commands_are_recognised() {
            for command in [
                "set-context",
                "set-root",
                "set-mode",
                "next-fifth",
                "previous-fifth",
            ] {
                assert!(HarmonicAcknowledgement::decode(command, 1.0, 0.0,).is_some());
            }
        }

        #[test]
        fn maximum_request_id_is_valid() {
            let ack =
                HarmonicAcknowledgement::decode("next-fifth", f64::from(u32::MAX), 0.0).unwrap();

            assert_eq!(ack.request_id, u32::MAX);
        }
    }
}

#[cfg(test)]
mod state_tests {
    use super::*;
    use aetherwave_harmony::pitch::PitchClass;

    #[test]
    fn initial_state_has_no_assumed_context() {
        let state = HarmonyState::default();

        assert!(state.target.is_none());
        assert!(!state.ready());
        assert!(!state.pending());
    }

    #[test]
    fn seeded_context_is_observed_correctly() {
        let mut state = HarmonyState::default();

        let context = HarmonicContext::new(PitchClass::E, Mode::Aeolian);

        state.observe(context);

        assert_eq!(state.target, Some(context));
        assert!(state.ready());
    }

    #[test]
    fn autonomous_changes_update_the_target() {
        let mut state = HarmonyState::default();

        let opening = HarmonicContext::new(PitchClass::E, Mode::Aeolian);

        let destination = opening.fifth();

        state.observe(opening);
        state.observe(destination);

        assert_eq!(state.target, Some(destination));
    }

    #[test]
    fn acknowledgement_does_not_predict_destination() {
        let mut state = HarmonyState::default();

        let opening = HarmonicContext::new(PitchClass::E, Mode::Aeolian);

        state.observe(opening);
        state.begin(1, "next-fifth");

        let ack = HarmonicAcknowledgement::decode("next-fifth", 1.0, 0.0).unwrap();

        state.resolve(ack);

        // Wait for confirmation from the engine.
        assert!(!state.pending());
        assert!(state.target.is_none());
        assert!(!state.ready());

        state.observe(opening.fifth());

        assert!(state.ready());
        assert_eq!(state.target, Some(opening.fifth()));
    }

    #[test]
    fn stale_acknowledgement_is_ignored() {
        let mut state = HarmonyState::default();

        state.begin(2, "next-fifth");

        let stale = HarmonicAcknowledgement::decode("next-fifth", 1.0, 0.0).unwrap();

        state.resolve(stale);

        assert!(state.pending());
    }

    #[test]
    fn rejected_command_preserves_confirmed_context() {
        let mut state = HarmonyState::default();

        let context = HarmonicContext::new(PitchClass::D, Mode::Dorian);

        state.observe(context);
        state.begin(1, "set-mode");

        state.resolve(HarmonicAcknowledgement::decode("set-mode", 1.0, 5.0).unwrap());

        assert_eq!(state.target, Some(context));
        assert!(state.error.is_some());
        assert!(!state.pending());
    }

    #[test]
    fn timeout_recovers_from_fresh_telemetry() {
        let mut state = HarmonyState::default();

        state.begin(1, "previous-fifth");
        state.expire(1);

        assert!(!state.pending());
        assert!(!state.ready());

        let confirmed = HarmonicContext::new(PitchClass::A, Mode::Dorian);

        state.observe(confirmed);

        assert!(state.ready());
        assert_eq!(state.target, Some(confirmed));
        assert!(state.error.is_none());
    }
}
