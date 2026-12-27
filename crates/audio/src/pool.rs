use aetherwave_dsp::Ramp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceId {
    index: usize,
    generation: u64,
}

struct Slot<V> {
    voice: V,
    gain: Ramp,
    releasing: bool,
}

pub struct VoicePool<V, const N: usize> {
    slots: [Option<Slot<V>>; N],
    generations: [u64; N],
    active: u64,
}

impl<V, const N: usize> Default for VoicePool<V, N> {
    fn default() -> Self {
        assert!((1..=64).contains(&N));
        Self {
            slots: std::array::from_fn(|_| None),
            generations: [0; N],
            active: 0,
        }
    }
}

impl<V, const N: usize> VoicePool<V, N> {
    pub fn active_count(&self) -> usize {
        self.active.count_ones() as usize
    }

    pub fn start(&mut self, voice: V, attack_frames: u32) -> Option<VoiceId> {
        let index = self.active.trailing_ones() as usize;
        if index >= N {
            return None;
        }
        let mut gain = Ramp::default();
        gain.set(1., attack_frames);
        self.slots[index] = Some(Slot {
            voice,
            gain,
            releasing: false,
        });
        self.active |= 1 << index;
        self.generations[index] = self.generations[index].wrapping_add(1);
        Some(VoiceId {
            index,
            generation: self.generations[index],
        })
    }

    pub fn release(&mut self, id: VoiceId, frames: u32) -> bool {
        if self.generations.get(id.index) != Some(&id.generation) {
            return false;
        }
        let Some(slot) = &mut self.slots[id.index] else {
            return false;
        };
        if frames == 0 {
            self.remove(id.index);
        } else {
            slot.releasing = true;
            slot.gain.set(0., frames);
        }
        true
    }

    fn remove(&mut self, index: usize) {
        self.active &= !(1 << index);
        self.slots[index] = None;
    }

    #[inline]
    pub fn mix(&mut self, mut render: impl FnMut(&mut V) -> [f32; 2]) -> [f32; 2] {
        let mut output = [0.; 2];
        let mut bits = self.active;
        while bits != 0 {
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let slot = self.slots[i].as_mut().expect("occupied slot");
            let [l, r] = render(&mut slot.voice);
            let gain = slot.gain.value();
            output[0] += l * gain;
            output[1] += r * gain;
            slot.gain.advance();
            if slot.releasing && slot.gain.settled() {
                self.remove(i);
            }
        }
        output
    }

    pub fn for_each_active_mut(&mut self, mut visit: impl FnMut(&mut V)) {
        let mut bits = self.active;

        while bits != 0 {
            let index = bits.trailing_zeros() as usize;

            bits &= bits - 1;

            if let Some(slot) = self.slots[index].as_mut() {
                visit(&mut slot.voice);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_reuse_and_stale_handles() {
        let mut pool = VoicePool::<f32, 1>::default();
        let id = pool.start(1., 2).unwrap();
        assert!(pool.start(2., 0).is_none());
        let render = |v: &mut f32| [*v; 2];
        assert_eq!(pool.mix(render), [0.; 2]);
        assert_eq!(pool.mix(render), [0.5; 2]);
        assert!(pool.release(id, 2));
        assert_eq!(pool.mix(render), [1.; 2]);
        assert_eq!(pool.mix(render), [0.5; 2]);
        assert_eq!(pool.active_count(), 0);
        assert_eq!(pool.mix(|_| panic!("inactive voice")), [0.; 2]);
        let replacement = pool.start(2., 0).unwrap();
        assert!(!pool.release(id, 0));
        assert_eq!(pool.mix(render), [2.; 2]);
        assert!(pool.release(replacement, 0));
        assert_eq!(pool.active_count(), 0);
    }
}
