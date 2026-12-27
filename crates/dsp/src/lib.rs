//! Sample-domain primitives. Frequencies are Hz, phases are cycles.
#![forbid(unsafe_code)]

mod control;
mod phase;
pub use control::{ControlClock, OnePole, Ramp};
mod ratio;
mod spectral;
mod table;
mod wavetable;
pub use phase::Phase;
pub use ratio::RatioOscillator;
pub use spectral::{Modulation, Partial, Spectrum, band_gain};
pub use table::{Table, shared_sine};
pub use wavetable::{Normalisation, Wavetable};
