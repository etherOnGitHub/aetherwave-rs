mod about;
mod audio_control;
mod contact;
mod footer;
mod gpu_canvas;
mod header;
mod hero;
mod projects;
mod spectrum;

pub use about::About;
pub use audio_control::AudioControl;
pub use contact::Contact;
pub use footer::Footer;
pub use gpu_canvas::GpuCanvas;
pub use header::Header;
pub use hero::Hero;
pub use projects::Projects;
pub use spectrum::Spectrum;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
mod harmony;
