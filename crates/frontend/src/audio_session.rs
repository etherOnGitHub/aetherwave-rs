use leptos::prelude::*;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
use {
    crate::audio::BrowserAudio, crate::harmonic_command::HarmonicAcknowledgement,
    leptos::reactive::owner::LocalStorage, wasm_bindgen_futures::spawn_local,
};

#[derive(Clone, Copy)]
pub(crate) struct AudioSession {
    enabled: RwSignal<bool>,
    loading: RwSignal<bool>,
    failed: RwSignal<bool>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    engine: StoredValue<Option<BrowserAudio>, LocalStorage>,

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    last_harmonic_ack: RwSignal<Option<HarmonicAcknowledgement>>,
}

impl AudioSession {
    pub(crate) fn new() -> Self {
        Self {
            enabled: RwSignal::new(false),
            loading: RwSignal::new(false),
            failed: RwSignal::new(false),

            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            engine: StoredValue::new_local(None),

            #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
            last_harmonic_ack: RwSignal::new(None),
        }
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
                engine
                    .as_ref()
                    .map(|audio| audio.set_gain(if next { 0.1 } else { 0.0 }))
            });

            if let Some(result) = result {
                match result {
                    Ok(()) => {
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
                    audio.set_command_result_handler(move |acknowledgement| {
                        let _ = self.last_harmonic_ack.try_set(Some(acknowledgement));
                    });

                    audio.set_gain(0.1)?;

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
    pub(crate) fn last_harmonic_ack(self) -> Option<HarmonicAcknowledgement> {
        self.last_harmonic_ack.get()
    }
}
