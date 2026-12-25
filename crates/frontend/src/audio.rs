use js_sys::{Object, Reflect, WebAssembly};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AudioContext, AudioWorkletNode, AudioWorkletNodeOptions, Response};

pub struct BrowserAudio {
    context: AudioContext,
    node: AudioWorkletNode,
}

impl BrowserAudio {
    pub async fn new() -> Result<Self, JsValue> {
        let context = AudioContext::new()?;
        let result = Self::initialise(&context).await;

        match result {
            Ok(node) => Ok(Self { context, node }),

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

        web_sys::console::log_1(&"Audio worklet registered".into());

        let worklet = context.audio_worklet()?;

        JsFuture::from(worklet.add_module("/audio/spectral-worklet.js")?).await?;

        let processor_options = Object::new();

        Reflect::set(&processor_options, &JsValue::from_str("module"), &module)?;

        let options = AudioWorkletNodeOptions::new();

        options.set_number_of_inputs(0);
        options.set_number_of_outputs(1);

        let channel_counts = js_sys::Array::new();

        channel_counts.push(&JsValue::from_f64(2.0));

        options.set_output_channel_count(channel_counts.as_ref());

        options.set_processor_options(Some(&processor_options));

        let node = AudioWorkletNode::new_with_options(context, "aetherwave-spectral", &options)?;

        node.connect_with_audio_node(&context.destination())?;

        web_sys::console::log_1(&"Audio engine connected".into());

        Ok(node)
    }

    pub fn set_gain(&self, gain: f32) -> Result<(), JsValue> {
        let message = Object::new();

        Reflect::set(
            &message,
            &JsValue::from_str("type"),
            &JsValue::from_str("gain"),
        )?;
        Reflect::set(
            &message,
            &JsValue::from_str("value"),
            &JsValue::from_f64(gain as f64),
        )?;

        self.node.port()?.post_message(&message)
    }
}

impl Drop for BrowserAudio {
    fn drop(&mut self) {
        if let Ok(port) = self.node.port() {
            let message = Object::new();

            if Reflect::set(
                &message,
                &JsValue::from_str("type"),
                &JsValue::from_str("destroy"),
            )
            .is_ok()
            {
                let _ = port.post_message(&message);
            }
        }

        let _ = self.node.disconnect();

        let _ = self.context.close();
    }
}
