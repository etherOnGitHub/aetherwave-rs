use std::cell::Cell;

use aetherwave_harmony::{context::HarmonicContext, mode::Mode};

use js_sys::{Object, Reflect, WebAssembly};

use wasm_bindgen::{JsCast, JsValue, closure::Closure};

use wasm_bindgen_futures::JsFuture;

use web_sys::{
    AudioContext, AudioWorkletNode, AudioWorkletNodeOptions, MessageEvent, MessagePort, Response,
};

use crate::harmonic_command::{HarmonicAcknowledgement, HarmonicCommand};

pub struct BrowserAudio {
    context: AudioContext,
    node: AudioWorkletNode,
    port: MessagePort,
    next_request_id: Cell<u32>,
    command_listener: Option<Closure<dyn FnMut(MessageEvent)>>,
}

impl BrowserAudio {
    pub async fn new() -> Result<Self, JsValue> {
        let context = AudioContext::new()?;

        let result = Self::initialise(&context).await.and_then(|node| {
            let port = node.port()?;
            Ok((node, port))
        });
        match result {
            Ok((node, port)) => Ok(Self {
                context,
                node,
                port,
                next_request_id: Cell::new(1),
                command_listener: None,
            }),
            Err(error) => {
                if let Ok(promise) = context.close() {
                    let _ = JsFuture::from(promise).await;
                }
                Err(error)
            }
        }
    }

    async fn initialise(context: &AudioContext) -> Result<AudioWorkletNode, JsValue> {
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

        Reflect::set(&processor_options, &JsValue::from_str("module"), &module)?;

        let options = AudioWorkletNodeOptions::new();

        options.set_number_of_inputs(0);
        options.set_number_of_outputs(1);

        let channel_counts = js_sys::Array::new();

        channel_counts.push(&JsValue::from_f64(2.0));

        options.set_processor_options(Some(&processor_options));

        let node = AudioWorkletNode::new_with_options(context, "aetherwave-spectral", &options)?;

        node.connect_with_audio_node(&context.destination())?;

        web_sys::console::log_1(&"Audio engine connected".into());

        Ok(node)
    }

    pub(crate) fn set_command_result_handler(
        &mut self,
        mut handler: impl FnMut(HarmonicAcknowledgement) + 'static,
    ) {
        let listener = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            if let Some(ackknowledgement) = Self::decode_acknowledgement(event.data()) {
                handler(ackknowledgement);
            }
        });

        self.port
            .set_onmessage(Some(listener.as_ref().unchecked_ref()));

        self.command_listener = Some(listener);
    }

    fn decode_acknowledgement(data: JsValue) -> Option<HarmonicAcknowledgement> {
        let kind = Reflect::get(&data, &JsValue::from_str("type"))
            .ok()?
            .as_string()?;

        if kind != "command-result" {
            return None;
        }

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

    pub fn set_gain(&self, gain: f32) -> Result<(), JsValue> {
        let message = Object::new();

        Self::set_message_field(&message, "type", JsValue::from_str("gain"))?;
        Self::set_message_field(&message, "value", JsValue::from_f64(f64::from(gain)))?;

        self.port.post_message(&message)
    }

    pub fn set_context(&self, context: HarmonicContext, seconds: f32) -> Result<u32, JsValue> {
        self.post_harmonic_command(HarmonicCommand::SetContext(context), seconds)
    }

    pub fn set_mode(&self, mode: Mode, seconds: f32) -> Result<u32, JsValue> {
        self.post_harmonic_command(HarmonicCommand::SetMode(mode), seconds)
    }

    pub fn next_fifth(&self, seconds: f32) -> Result<u32, JsValue> {
        self.post_harmonic_command(HarmonicCommand::NextFifth, seconds)
    }

    pub fn previous_fifth(&self, seconds: f32) -> Result<u32, JsValue> {
        self.post_harmonic_command(HarmonicCommand::PreviousFifth, seconds)
    }

    fn post_harmonic_command(
        &self,
        command: HarmonicCommand,
        seconds: f32,
    ) -> Result<u32, JsValue> {
        let payload = command.encode(seconds).ok_or_else(|| {
            JsValue::from_str("Transition duration must be between 0 and 60 seconds")
        })?;

        let request_id = self.next_request_id.get();

        let message = Object::new();

        Self::set_message_field(&message, "type", JsValue::from_str(payload.kind))?;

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
}

impl Drop for BrowserAudio {
    fn drop(&mut self) {
        self.port.set_onmessage(None);

        let message = Object::new();

        if Self::set_message_field(&message, "type", JsValue::from_str("destroy")).is_ok() {
            let _ = self.port.post_message(&message);
        }

        let _ = self.node.disconnect();

        let _ = self.context.close();
    }
}
