pub mod drone;
pub mod envelope;
mod fractional;
mod fx;
pub mod instrument;
pub mod octave;
mod pool;
mod processor;
mod texture;
mod unison;
mod voice;
pub use pool::{VoiceId, VoicePool};
#[cfg(any(target_arch = "wasm32", test))]
mod abi;
pub mod polyphony;
pub mod profile;

#[cfg(any(target_arch = "wasm32", test))]
mod telemetry;

pub use processor::AudioProcessor;
pub use texture::Texture;
pub use unison::UnisonVoice;
pub use voice::SpectralVoice;
