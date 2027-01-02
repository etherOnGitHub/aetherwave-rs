pub(super) struct DelayLine {
    buffer: Box<[f32]>,
    cursor: usize,
}

impl DelayLine {
    pub(super) fn clear(&mut self) {
        self.buffer.fill(0.);
    }

    pub(super) fn new(samples: usize) -> Self {
        assert!(samples > 0);

        Self {
            buffer: vec![0.0; samples].into_boxed_slice(),
            cursor: 0,
        }
    }

    #[inline]
    pub(super) fn read(&self) -> f32 {
        self.buffer[self.cursor]
    }

    #[inline]
    pub(super) fn read_offset(&self, offset: f32) -> f32 {
        // Interpolate forward from the oldest sample for a moving reverb tap.
        debug_assert!(offset >= 0.0 && offset <= (self.buffer.len() - 1) as f32);
        let whole = offset as usize;
        let fraction = offset - whole as f32;
        let len = self.buffer.len();
        let mut i = self.cursor + whole;
        if i >= len {
            i -= len;
        }
        let j = if i + 1 == len { 0 } else { i + 1 };
        self.buffer[i] + (self.buffer[j] - self.buffer[i]) * fraction
    }

    #[inline]
    pub(super) fn write(&mut self, sample: f32) {
        self.buffer[self.cursor] = sample;

        self.cursor += 1;

        if self.cursor == self.buffer.len() {
            self.cursor = 0;
        }
    }

    #[inline]
    pub(super) fn process(&mut self, input: f32) -> f32 {
        let output = self.read();

        self.write(input);

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_read_wraps_without_advancing() {
        let mut line = DelayLine::new(3);
        for x in [1., 2., 3., 4.] {
            line.write(x);
        }
        assert_eq!(line.read_offset(1.25), 3.25);
        assert_eq!(line.read(), 2.);
    }

    #[test]
    fn delay_starts_silent() {
        let delay = DelayLine::new(128);

        assert_eq!(delay.read(), 0.0);
    }

    #[test]
    fn impulse_arrives_after_exact_delay() {
        let mut delay = DelayLine::new(4);

        assert_eq!(delay.process(1.0), 0.0);
        assert_eq!(delay.process(0.0), 0.0);
        assert_eq!(delay.process(0.0), 0.0);
        assert_eq!(delay.process(0.0), 0.0);

        assert_eq!(delay.process(0.0), 1.0);
    }

    #[test]
    fn delay_preserves_sample_order() {
        let mut delay = DelayLine::new(3);

        for i in 0..10_000 {
            let output = delay.process(i as f32);

            let expected = if i < 3 { 0.0 } else { (i - 3) as f32 };

            assert_eq!(output, expected);
        }
    }

    #[test]
    fn single_sample_delay_works() {
        let mut delay = DelayLine::new(1);

        assert_eq!(delay.process(0.75), 0.0);
        assert_eq!(delay.process(-0.25), 0.75);
        assert_eq!(delay.process(0.0), -0.25);
    }

    #[test]
    #[should_panic]
    fn zero_length_delay_is_rejected() {
        let _ = DelayLine::new(0);
    }
}
