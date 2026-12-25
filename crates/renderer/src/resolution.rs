use web_sys::HtmlCanvasElement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderResolution {
    pub width: u32,
    pub height: u32,
}

impl RenderResolution {
    pub fn from_canvas(canvas: &HtmlCanvasElement, render_scale: f64, max_dimension: u32) -> Self {
        let pixel_ratio = web_sys::window()
            .map(|window| window.device_pixel_ratio())
            .unwrap_or(1.0)
            .clamp(1.0, 2.0);

        let scale = pixel_ratio * render_scale;

        let width = (canvas.client_width() as f64 * scale).round().max(1.0);

        let height = (canvas.client_height() as f64 * scale).round().max(1.0);

        let limit_scale = (max_dimension as f64 / width.max(height)).min(1.0);

        Self {
            width: (width * limit_scale).round().max(1.0) as u32,
            height: (height * limit_scale).round().max(1.0) as u32,
        }
    }

    pub fn apply(&self, canvas: &HtmlCanvasElement) {
        canvas.set_width(self.width);
        canvas.set_height(self.height);
    }

    pub fn aspect_ratio(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }
}
