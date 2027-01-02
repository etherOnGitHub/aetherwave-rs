use aetherwave_harmony::snapshot::HarmonicSnapshot;
use std::cell::Cell;

use js_sys::{Object, Reflect, Uint8Array, WebAssembly};

use wasm_bindgen::{JsCast, JsValue, closure::Closure};

use wasm_bindgen_futures::JsFuture;

use web_sys::{
    AudioContext, AudioWorkletNode, AudioWorkletNodeOptions, MessageEvent, MessagePort, Response,
};

use crate::harmonic_command::{HarmonicAcknowledgement, HarmonicMessage};
use crate::harmonic_telemetry::{TELEMETRY_FRAME_BYTES, decode_telemetry};

pub struct BrowserAudio {
    interactions: std::cell::RefCell<Option<crate::interactions::Listeners>>,
    spectrum: std::cell::RefCell<Option<crate::infrared::Display>>,
    pub(crate) seed: u64,
    pub(crate) context: AudioContext,
    error_listener: Option<Closure<dyn FnMut()>>,
    node: AudioWorkletNode,
    port: MessagePort,
    next_request_id: Cell<u32>,
    message_listener: Option<Closure<dyn FnMut(MessageEvent)>>,
}

impl BrowserAudio {
    pub async fn new(context: AudioContext) -> Result<Self, JsValue> {
        let seed = Self::generate_session_seed().inspect_err(|_| {
            let _ = context.close();
        })?;

        let result = Self::initialise(&context, seed).await.and_then(|node| {
            let port = node.port()?;
            Ok((node, port))
        });
        match result {
            Ok((node, port)) => Ok(Self {
                interactions: Default::default(),
                spectrum: Default::default(),
                seed,
                context,
                node,
                port,
                next_request_id: Cell::new(1),
                message_listener: None,
                error_listener: None,
            }),
            Err(error) => {
                if let Ok(promise) = context.close() {
                    let _ = JsFuture::from(promise).await;
                }
                Err(error)
            }
        }
    }

    async fn initialise(context: &AudioContext, seed: u64) -> Result<AudioWorkletNode, JsValue> {
        JsFuture::from(context.resume()?).await?;

        let window = web_sys::window().ok_or_else(|| JsValue::from_str("Window unavailable"))?;

        let response = JsFuture::from(window.fetch_with_str("/audio/pkg/aetherwave_audio_bg.wasm"))
            .await?
            .dyn_into::<Response>()?;

        if !response.ok() {
            return Err(JsValue::from_str("Audio WASM download failed"));
        }

        let bytes = JsFuture::from(response.array_buffer()?).await?;

        let module = JsFuture::from(WebAssembly::compile(&bytes)).await?;

        let worklet = context.audio_worklet()?;

        JsFuture::from(worklet.add_module("/audio/spectral-worklet.js")?).await?;

        web_sys::console::log_1(&"Audio worklet registered".into());

        let processor_options = Object::new();

        Self::set_message_field(&processor_options, "seed", JsValue::from(seed))?;

        Reflect::set(&processor_options, &JsValue::from_str("module"), &module)?;

        let options = AudioWorkletNodeOptions::new();

        options.set_number_of_inputs(0);
        options.set_number_of_outputs(1);

        let channel_counts = js_sys::Array::new();

        channel_counts.push(&JsValue::from_f64(2.0));

        options.set_output_channel_count(&channel_counts);

        options.set_processor_options(Some(&processor_options));

        let node = AudioWorkletNode::new_with_options(context, "aetherwave-spectral", &options)?;

        node.connect_with_audio_node(&context.destination())?;

        web_sys::console::log_1(&"Audio engine connected".into());

        Ok(node)
    }

    pub(crate) fn start_conductor(&self, seed: u64) -> Result<(), JsValue> {
        let message = Object::new();

        Self::set_message_field(&message, "type", JsValue::from_str("start-conductor"))?;

        Self::set_message_field(&message, "seed", JsValue::from(seed))?;

        self.port.post_message(&message)
    }

    pub(crate) fn set_message_handlers(
        &mut self,
        on_state: impl Fn(&str) + Copy + 'static,
        mut on_command: impl FnMut(HarmonicAcknowledgement) + 'static,
        mut on_telemetry: impl FnMut(HarmonicSnapshot, Option<crate::harmonic_telemetry::Instrument>)
        + 'static,
    ) {
        let failure = Closure::<dyn FnMut()>::new(move || on_state("processor-error"));
        self.node
            .set_onprocessorerror(Some(failure.as_ref().unchecked_ref()));
        self.error_listener = Some(failure);
        let listener = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let data = event.data();

            let Some(kind) = Reflect::get(&data, &JsValue::from_str("type"))
                .ok()
                .and_then(|value| value.as_string())
            else {
                return;
            };

            match kind.as_str() {
                "ready" | "paused" | "render-error" => on_state(&kind),
                "command-result" => {
                    if Reflect::get(&data, &"requestId".into()).is_ok_and(|id| id.is_null())
                        && Reflect::get(&data, &"status".into())
                            .ok()
                            .and_then(|v| v.as_f64())
                            != Some(0.0)
                    {
                        on_state("command-error");
                        return;
                    }
                    if let Some(ack) = Self::decode_acknowledgement(data) {
                        on_command(ack);
                    }
                }
                "harmonic-telemetry" => {
                    if let Some(snapshot) = Self::decode_telemetry_message(&data) {
                        let instrument = Reflect::get(&data, &"instrument".into())
                            .ok()
                            .and_then(|v| v.dyn_into::<Uint8Array>().ok())
                            .filter(|v| v.length() == 88)
                            .and_then(|v| {
                                let mut bytes = [0; 88];
                                v.copy_to(&mut bytes);
                                crate::harmonic_telemetry::Instrument::decode(&bytes)
                            });
                        on_telemetry(snapshot, instrument);
                    }
                }
                "output-configuration" => {
                    web_sys::console::log_2(&"aetherwave audio output configuration".into(), &data)
                }
                _ => {}
            }
        });

        self.port
            .set_onmessage(Some(listener.as_ref().unchecked_ref()));

        self.message_listener = Some(listener);
    }

    fn decode_acknowledgement(data: JsValue) -> Option<HarmonicAcknowledgement> {
        let command = Reflect::get(&data, &JsValue::from_str("command"))
            .ok()?
            .as_string()?;

        let request_id = Reflect::get(&data, &JsValue::from_str("requestId"))
            .ok()?
            .as_f64()?;

        let status = Reflect::get(&data, &JsValue::from_str("status"))
            .ok()?
            .as_f64()?;

        HarmonicAcknowledgement::decode(&command, request_id, status)
    }

    fn decode_telemetry_message(data: &JsValue) -> Option<HarmonicSnapshot> {
        let frame = Reflect::get(data, &JsValue::from_str("frame")).ok()?;
        let frame = frame.dyn_into::<Uint8Array>().ok()?;

        if frame.length() as usize != TELEMETRY_FRAME_BYTES {
            return None;
        }

        let mut bytes = [0_u8; TELEMETRY_FRAME_BYTES];

        frame.copy_to(&mut bytes);
        decode_telemetry(&bytes).ok()
    }

    pub fn set_gain(&self, gain: f32) -> Result<(), JsValue> {
        let message = Object::new();

        Self::set_message_field(&message, "type", JsValue::from_str("gain"))?;
        Self::set_message_field(&message, "value", JsValue::from_f64(f64::from(gain)))?;

        self.port.post_message(&message)?;
        // The input listeners and the visualiser share the opt-in audio lifetime.
        *self.interactions.borrow_mut() =
            (gain > 0.).then(|| crate::interactions::Listeners::new(self.port.clone()));
        *self.spectrum.borrow_mut() = if gain > 0. {
            crate::infrared::Display::start(&self.context, &self.node)
                .inspect_err(|e| web_sys::console::warn_2(&"Spectrum unavailable".into(), e))
                .ok()
        } else {
            None
        };
        Ok(())
    }

    pub(crate) fn set_telemetry(&self, enabled: bool) -> Result<(), JsValue> {
        let message = Object::new();

        Self::set_message_field(&message, "type", JsValue::from_str("telemetry"))?;
        Self::set_message_field(&message, "enabled", JsValue::from_bool(enabled))?;

        self.port.post_message(&message)
    }

    // Keep harmonic commands on the same validated transport path.
    pub(crate) fn post_harmonic_command(&self, payload: HarmonicMessage) -> Result<u32, JsValue> {
        let request_id = self.next_request_id.get();

        let message = Object::new();

        Self::set_message_field(&message, "type", JsValue::from_str(payload.kind))?;
        if payload.kind == "start-conductor" {
            Self::set_message_field(&message, "seed", JsValue::from(self.seed))?;
        }

        Self::set_message_field(
            &message,
            "seconds",
            JsValue::from_f64(f64::from(payload.seconds)),
        )?;

        Self::set_message_field(
            &message,
            "requestId",
            JsValue::from_f64(f64::from(request_id)),
        )?;

        if let Some(root) = payload.root {
            Self::set_message_field(&message, "root", JsValue::from_f64(f64::from(root)))?;
        }

        if let Some(mode) = payload.mode {
            Self::set_message_field(&message, "mode", JsValue::from_f64(f64::from(mode)))?;
        }

        self.port.post_message(&message)?;

        self.next_request_id.set(request_id.wrapping_add(1).max(1));

        Ok(request_id)
    }

    fn set_message_field(message: &Object, key: &str, value: JsValue) -> Result<(), JsValue> {
        let assigned = Reflect::set(message, &JsValue::from_str(key), &value)?;

        if assigned {
            Ok(())
        } else {
            Err(JsValue::from_str("Failed to assign message field"))
        }
    }

    fn generate_session_seed() -> Result<u64, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("Window unavailable"))?;
        let crypto = window.crypto()?;
        let mut bytes = [0_u8; 8];

        crypto.get_random_values_with_u8_array(&mut bytes)?;

        Ok(u64::from_le_bytes(bytes))
    }
}

impl Drop for BrowserAudio {
    fn drop(&mut self) {
        self.interactions.get_mut().take();
        self.spectrum.get_mut().take();
        self.node.set_onprocessorerror(None);
        self.port.set_onmessage(None);

        let message = Object::new();

        if Self::set_message_field(&message, "type", JsValue::from_str("destroy")).is_ok() {
            let _ = self.port.post_message(&message);
        }

        self.port.close();
        let _ = self.node.disconnect();

        let _ = self.context.close();
    }
}
