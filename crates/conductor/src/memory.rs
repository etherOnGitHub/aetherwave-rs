use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};

pub const MEMORY_CAPACITY: usize = 8;

#[derive(Debug, Clone)]
pub struct MusicalMemory {
    history: [Option<HarmonicContext>; MEMORY_CAPACITY],
    cursor: usize,
    len: usize,
}

impl MusicalMemory {
    pub const fn new() -> Self {
        Self {
            history: [None; MEMORY_CAPACITY],
            cursor: 0,
            len: 0,
        }
    }

    pub fn record(&mut self, context: HarmonicContext) {
        self.history[self.cursor] = Some(context);
        self.cursor = (self.cursor + 1) % MEMORY_CAPACITY;
        self.len = (self.len + 1).min(MEMORY_CAPACITY);
    }

    pub fn recent(&self, age: usize) -> Option<HarmonicContext> {
        if age >= self.len {
            return None;
        }

        let index = (self.cursor + MEMORY_CAPACITY - 1 - age) % MEMORY_CAPACITY;

        self.history[index]
    }

    pub fn iter(&self) -> impl Iterator<Item = HarmonicContext> + '_ {
        (0..self.len).filter_map(|age| self.recent(age))
    }

    pub fn context_age(&self, context: HarmonicContext) -> Option<usize> {
        self.iter().position(|previous| previous == context)
    }

    pub fn root_age(&self, root: PitchClass) -> Option<usize> {
        self.iter().position(|context| context.root == root)
    }

    pub fn mode_count(&self, mode: Mode) -> usize {
        self.iter().filter(|context| context.mode == mode).count()
    }

    pub fn scale_age(&self, context: HarmonicContext) -> Option<usize> {
        let scale = context.scale();
        self.iter().position(|previous| previous.scale() == scale)
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub const fn is_full(&self) -> bool {
        self.len == MEMORY_CAPACITY
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

impl Default for MusicalMemory {
    fn default() -> Self {
        Self::new()
    }
}
