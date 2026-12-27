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
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    generation: RwSignal<u64>,
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    operation: RwSignal<u64>,
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pending: StoredValue<Option<web_sys::AudioContext>, LocalStorage>,
    enabled: RwSignal<bool>,
    loading: RwSignal<bool>,
    failed: RwSignal<bool>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pub(crate) instrument: RwSignal<Option<crate::harmonic_telemetry::Instrument>>,
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    telemetry: RwSignal<Option<HarmonicSnapshot>>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    engine: StoredValue<Option<BrowserAudio>, LocalStorage>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pub(crate) harmony: RwSignal<HarmonyState>,
}

impl AudioSession {
    pub(crate) fn new() -> Self {
        #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
        let pending = {
            let value = StoredValue::new_local(None::<web_sys::AudioContext>);
            on_cleanup(move || {
                value.try_update_value(|slot| {
                    if let Some(ctx) = slot.take() {
                        let _ = ctx.close();
                    }
                });
            });
            value
        };
        Self {
            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            generation: RwSignal::new(0),
            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            operation: RwSignal::new(0),
            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            pending,
            enabled: RwSignal::new(false),
            loading: RwSignal::new(false),
            failed: RwSignal::new(false),

            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            instrument: RwSignal::new(None),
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

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    fn fail(self, generation: u64, error: wasm_bindgen::JsValue) {
        if self.generation.try_get_untracked() != Some(generation) {
            return;
        }
        self.generation.update(|v| *v += 1);
        self.pending.update_value(|slot| {
            if let Some(ctx) = slot.take() {
                let _ = ctx.close();
            }
        });
        self.engine.set_value(None);
        self.enabled.set(false);
        self.loading.set(false);
        self.failed.set(true);
        self.harmony.set(HarmonyState::default());
        self.instrument.set(None);
        self.telemetry.set(None);
        web_sys::console::error_1(&error);
    }

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    fn transport(self, generation: u64, event: &str) {
        if self.generation.try_get_untracked() != Some(generation) {
            return;
        }
        match event {
            "ready" => {
                self.enabled.set(true);
                self.loading.set(false);
            }
            "paused" => {
                let promise = self
                    .engine
                    .with_value(|e| e.as_ref().map(|a| a.context.suspend()));
                spawn_local(async move {
                    if let Some(result) = promise {
                        let result = match result {
                            Ok(p) => wasm_bindgen_futures::JsFuture::from(p).await,
                            Err(e) => Err(e),
                        };
                        if let Err(e) = result {
                            self.fail(generation, e);
                        } else if self.generation.try_get_untracked() == Some(generation) {
                            self.loading.set(false);
                        }
                    }
                });
            }
            _ => {
                // Defer teardown until the current JS listener returns.
                let error = wasm_bindgen::JsValue::from_str(event);
                spawn_local(async move {
                    self.fail(generation, error);
                });
            }
        }
    }

    pub(crate) fn toggle(self) {
        #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
        {
            if self.loading.get_untracked() {
                return;
            }

            let next = !self.enabled.get_untracked();

            self.loading.set(true);
            self.failed.set(false);
            let generation = self.generation.get_untracked();
            self.operation.update(|v| *v += 1);
            let operation = self.operation.get_untracked();
            set_timeout(
                move || {
                    if self.operation.try_get_untracked() == Some(operation)
                        && self.loading.try_get_untracked() == Some(true)
                    {
                        self.fail(generation, "Audio operation timed out".into());
                    }
                },
                std::time::Duration::from_secs(10),
            );

            // Preserve the conductor, oscillator phases and seed across pauses.
            let result = self.engine.with_value(|engine| {
                engine.as_ref().map(|audio| {
                    let resume = if next {
                        Some(audio.context.resume()?)
                    } else {
                        None
                    };
                    audio.set_telemetry(next)?;
                    audio.set_gain(if next { MASTER_GAIN } else { 0.0 })?;
                    Ok(resume)
                })
            });
            if let Some(result) = result {
                match result {
                    Ok(Some(p)) => spawn_local(async move {
                        if let Err(error) = wasm_bindgen_futures::JsFuture::from(p).await {
                            self.fail(generation, error);
                        }
                    }),
                    Ok(None) => {
                        self.enabled.set(false);
                        self.instrument.set(None);
                        self.telemetry.set(None);
                    }
                    Err(error) => self.fail(generation, error),
                }
                return;
            }
            let context = match web_sys::AudioContext::new() {
                Ok(ctx) => ctx,
                Err(e) => return self.fail(generation, e),
            };
            self.pending.set_value(Some(context.clone()));
            spawn_local(async move {
                let result = BrowserAudio::new(context).await;
                if self.generation.try_get_untracked() != Some(generation) {
                    return;
                }
                self.pending.set_value(None);
                let result = result.and_then(|mut audio| {
                    audio.set_message_handlers(
                        move |event| self.transport(generation, event),
                        move |acknowledgement| {
                            let _ = self
                                .harmony
                                .try_update(|state| state.resolve(acknowledgement));
                        },
                        move |snapshot, instrument| {
                            let _ = self.instrument.try_set(instrument);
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
                    Ok(audio) => self.engine.set_value(Some(audio)),
                    Err(error) => self.fail(generation, error),
                }
            });
        }
    }
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    pub(crate) fn send(self, command: HarmonicCommand, seconds: f32) {
        if self.loading.get_untracked()
            || !self.enabled.get_untracked()
            || !self.harmony.get_untracked().ready()
        {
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
