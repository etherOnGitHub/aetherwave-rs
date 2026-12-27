#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use aetherwave_harmony::snapshot::HarmonicSnapshot;
use leptos::prelude::*;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use {
    crate::audio::BrowserAudio,
    crate::harmonic_command::{HarmonicCommand, HarmonyState},
    leptos::reactive::owner::LocalStorage,
    wasm_bindgen_futures::spawn_local,
};

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
const MASTER_GAIN: f32 = 0.2;

#[derive(Clone, Copy)]
pub(crate) struct AudioSession {
    enabled: RwSignal<bool>,
    loading: RwSignal<bool>,
    failed: RwSignal<bool>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    telemetry: RwSignal<Option<HarmonicSnapshot>>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    engine: StoredValue<Option<BrowserAudio>, LocalStorage>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pub(crate) harmony: RwSignal<HarmonyState>,
}

impl AudioSession {
    pub(crate) fn new() -> Self {
        Self {
            enabled: RwSignal::new(false),
            loading: RwSignal::new(false),
            failed: RwSignal::new(false),

            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            telemetry: RwSignal::new(None),

            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            engine: StoredValue::new_local(None),

            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            harmony: RwSignal::new(HarmonyState::default()),
        }
    }

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pub(crate) fn telemetry(self) -> Option<HarmonicSnapshot> {
        self.telemetry.get()
    }

    pub(crate) fn enabled(self) -> bool {
        self.enabled.get()
    }

    pub(crate) fn loading(self) -> bool {
        self.loading.get()
    }

    pub(crate) fn failed(self) -> bool {
        self.failed.get()
    }

    pub(crate) fn toggle(self) {
        #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
        {
            if self.loading.get_untracked() {
                return;
            }

            let next = !self.enabled.get_untracked();

            let result = self.engine.with_value(|engine| {
                engine.as_ref().map(|audio| {
                    audio.set_telemetry(next)?;

                    if next {
                        audio.start_random_conductor()?;
                    } else {
                        audio.stop_conductor()?;
                    }

                    audio.set_gain(if next { MASTER_GAIN } else { 0.0 })
                })
            });

            if let Some(result) = result {
                match result {
                    Ok(()) => {
                        self.harmony.set(HarmonyState::default());
                        self.telemetry.set(None);

                        self.enabled.set(next);
                        self.failed.set(false);
                    }
                    Err(error) => {
                        self.failed.set(true);
                        web_sys::console::error_1(&error);
                    }
                }
                return;
            }
            self.loading.set(true);
            self.failed.set(false);

            spawn_local(async move {
                let result = BrowserAudio::new().await.and_then(|mut audio| {
                    audio.set_message_handlers(
                        move |acknowledgement| {
                            let _ = self
                                .harmony
                                .try_update(|state| state.resolve(acknowledgement));
                        },
                        move |snapshot| {
                            let target = snapshot.target_context;

                            if self
                                .harmony
                                .try_get_untracked()
                                .is_some_and(|state| state.target != Some(target))
                            {
                                let _ = self.harmony.try_update(|state| {
                                    state.observe(target);
                                });
                            }

                            let _ = self.telemetry.try_set(Some(snapshot));
                        },
                    );

                    audio.set_telemetry(true)?;

                    let seed = audio.seed;
                    audio.start_conductor(seed)?;

                    web_sys::console::log_1(&format!("aetherwave conductor seed: {seed}").into());

                    audio.set_gain(MASTER_GAIN)?;

                    Ok(audio)
                });
                match result {
                    Ok(audio) => {
                        let stored = self.engine.try_update_value(|engine| {
                            *engine = Some(audio);
                        });

                        if stored.is_some() {
                            let _ = self.enabled.try_set(true);
                        }
                    }
                    Err(error) => {
                        let _ = self.failed.try_set(true);
                        web_sys::console::error_1(&error);
                    }
                }
                let _ = self.loading.try_set(false);
            });
        }
    }
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pub(crate) fn send(self, command: HarmonicCommand, seconds: f32) {
        if !self.enabled.get_untracked() || !self.harmony.get_untracked().ready() {
            return;
        }
        let Some(message) = command.encode(seconds) else {
            return;
        };
        let result = self.engine.with_value(|engine| {
            engine
                .as_ref()
                .map(|audio| audio.post_harmonic_command(message))
        });
        match result {
            Some(Ok(id)) => {
                self.harmony.update(|state| state.begin(id, message.kind));
                set_timeout(
                    move || {
                        let _ = self.harmony.try_update(|state| state.expire(id));
                    },
                    std::time::Duration::from_secs(3),
                );
            }
            _ => self
                .harmony
                .update(|state| state.error = Some("Could not send change.")),
        }
    }
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pub(crate) fn enabled_untracked(self) -> bool {
        self.enabled.try_get_untracked().unwrap_or(false)
    }
}
