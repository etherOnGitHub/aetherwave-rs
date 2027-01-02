//! Sample the final Web Audio mix on a separate analysis branch.
use leptos::prelude::{IntervalHandle, document, set_interval_with_handle};
use std::time::Duration;
use wasm_bindgen::{Clamped, JsCast, JsValue};
use web_sys::{
    AnalyserNode, AudioContext, AudioWorkletNode, CanvasRenderingContext2d, HtmlCanvasElement,
    ImageData,
};

const ROWS: usize = 96;
const WIDTH: f64 = 640.;
const FFT: u32 = 4096;

// The site's five blues, pale highlights and two signal reds.
fn palette() -> [[u8; 4]; 256] {
    let stops = [
        [16, 30, 80],
        [25, 61, 181],
        [40, 103, 237],
        [71, 158, 255],
        [165, 223, 255],
        [166, 56, 50],
        [230, 92, 72],
    ];
    std::array::from_fn(|i| {
        let pos = i as f32 * 6. / 255.;
        let k = (pos as usize).min(5);
        let mut rgba = [0; 4];
        for c in 0..3 {
            let a = stops[k][c] as f32;
            rgba[c] = (a + (stops[k + 1][c] as f32 - a) * (pos - k as f32)) as u8;
        }
        rgba[3] = (i * 3).min(224) as u8;
        rgba
    })
}

pub struct Display {
    timer: IntervalHandle,
    analyser: AnalyserNode,
    source: AudioWorkletNode,
    ctx: CanvasRenderingContext2d,
}

impl Display {
    pub fn start(audio: &AudioContext, source: &AudioWorkletNode) -> Result<Self, JsValue> {
        let canvas = document()
            .query_selector(".infrared")?
            .ok_or(JsValue::NULL)?
            .dyn_into::<HtmlCanvasElement>()?;
        let ctx = canvas
            .get_context("2d")?
            .ok_or(JsValue::NULL)?
            .dyn_into::<CanvasRenderingContext2d>()?;
        let analyser = audio.create_analyser()?;
        analyser.set_fft_size(FFT);
        analyser.set_min_decibels(-105.);
        analyser.set_max_decibels(-38.);
        analyser.set_smoothing_time_constant(0.62);
        let bins = vec![0; analyser.frequency_bin_count() as usize];
        let low = (40. * FFT as f64 / audio.sample_rate() as f64).max(1.);
        // Log spacing. Each row uses the strongest FFT bin in its range.
        let edge = |i: usize| {
            (low * (bins.len() as f64 / low).powf(i as f64 / ROWS as f64)).round() as usize
        };
        let ranges: [_; ROWS] = std::array::from_fn(|i| {
            let start = edge(i).min(bins.len() - 1);
            start..edge(i + 1).max(start + 1).min(bins.len())
        });
        let colors = palette();
        let bins = std::cell::RefCell::new(bins);
        let reader = analyser.clone();
        let draw = ctx.clone();
        let timer = set_interval_with_handle(
            move || {
                if document().hidden() || canvas.get_bounding_client_rect().bottom() < 0. {
                    return;
                }
                let mut bins = bins.borrow_mut();
                let mut pixels = [0; ROWS * 4];
                reader.get_byte_frequency_data(&mut bins);
                for (pixel, range) in pixels
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(ranges.iter().rev())
                {
                    let peak = bins[range.clone()]
                        .iter()
                        .copied()
                        .max()
                        .unwrap_or_default();
                    pixel.copy_from_slice(&colors[peak as usize]);
                }
                // Copy in the canvas, only transferring one new column across WASM.
                if let Ok(column) =
                    ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), 1, ROWS as u32)
                {
                    draw.set_global_composite_operation("copy").ok();
                    let _ = draw.draw_image_with_html_canvas_element(&canvas, -1., 0.);
                    let _ = draw.put_image_data(&column, WIDTH - 1., 0.);
                }
            },
            Duration::from_millis(33),
        )?;
        let display = Self {
            timer,
            analyser,
            source: source.clone(),
            ctx,
        };
        source.connect_with_audio_node(&display.analyser)?;
        Ok(display)
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        self.timer.clear();
        let _ = self.source.disconnect_with_audio_node(&self.analyser);
        self.ctx.clear_rect(0., 0., WIDTH, ROWS as f64);
    }
}
