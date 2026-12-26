#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScheduledEvent {
    start: u64,
    duration: u64,
}

#[derive(Debug, Clone)]
pub struct MusicalClock {
    sample_rate: f64,
    event: Option<ScheduledEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockError {
    InvalidSampleRate,
    InvalidDuration,
    DurationOverflow,
}

impl MusicalClock {
    pub fn new(sample_rate: f32) -> Result<Self, ClockError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(ClockError::InvalidSampleRate);
        }

        Ok(Self {
            sample_rate: f64::from(sample_rate),
            event: None,
        })
    }

    fn duration_samples(&self, seconds: f64) -> Result<u64, ClockError> {
        if !seconds.is_finite() || seconds <= 0.0 {
            return Err(ClockError::InvalidDuration);
        }

        let samples = (seconds * self.sample_rate).round();

        if !samples.is_finite() || samples >= u64::MAX as f64 {
            return Err(ClockError::DurationOverflow);
        }

        Ok((samples as u64).max(1))
    }

    pub fn schedule(&mut self, sample_position: u64, seconds: f64) -> Result<(), ClockError> {
        let duration = self.duration_samples(seconds)?;

        self.event = Some(ScheduledEvent {
            start: sample_position,
            duration,
        });

        Ok(())
    }

    #[inline]
    pub fn is_due(&self, sample_position: u64) -> bool {
        let Some(event) = self.event else {
            return false;
        };

        let elapsed = sample_position.wrapping_sub(event.start);

        elapsed >= event.duration
    }

    #[inline]
    pub fn take_due(&mut self, sample_position: u64) -> bool {
        if !self.is_due(sample_position) {
            return false;
        }

        self.event = None;

        true
    }

    #[inline]
    pub const fn is_scheduled(&self) -> bool {
        self.event.is_some()
    }

    #[inline]
    pub fn remaining_samples(&self, sample_position: u64) -> Option<u64> {
        let event = self.event?;

        let elapsed = sample_position.wrapping_sub(event.start);

        Some(event.duration.saturating_sub(elapsed))
    }

    pub fn remaining_seconds(&self, sample_position: u64) -> Option<f64> {
        let remaining = self.remaining_samples(sample_position)?;

        Some(remaining as f64 / self.sample_rate)
    }

    pub fn progress(&self, sample_position: u64) -> Option<f64> {
        let event = self.event?;

        let elapsed = sample_position
            .wrapping_sub(event.start)
            .min(event.duration);

        Some(elapsed as f64 / event.duration as f64)
    }

    #[inline]
    pub fn cancel(&mut self) {
        self.event = None;
    }
}
