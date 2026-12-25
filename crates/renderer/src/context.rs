use crate::resolution::RenderResolution;
use web_sys::HtmlCanvasElement;

pub struct GpuContext {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    canvas: HtmlCanvasElement,
    resolution: RenderResolution,
    render_scale: f64,
}

impl GpuContext {
    pub async fn new(canvas: HtmlCanvasElement) -> Result<Self, String> {
        let pixel_ratio = web_sys::window()
            .map(|window| window.device_pixel_ratio())
            .unwrap_or(1.0);

        let render_scale = pixel_ratio.clamp(1.0, 2.0);

        let width = (canvas.client_width() as f64 * render_scale)
            .round()
            .max(1.0) as u32;

        let height = (canvas.client_height() as f64 * render_scale)
            .round()
            .max(1.0) as u32;

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..Default::default()
        });

        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|error| error.to_string())?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .map_err(|error| error.to_string())?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("aetherwave GPU Device"),
                ..Default::default()
            })
            .await
            .map_err(|error| error.to_string())?;

        let max_dimension = device.limits().max_texture_dimension_2d;

        let scale = (max_dimension as f64 / width.max(height) as f64).min(1.0);

        let width = (width as f64 * scale).round().max(1.0) as u32;
        let height = (height as f64 * scale).round().max(1.0) as u32;

        canvas.set_width(width);
        canvas.set_height(height);

        let render_scale = 1.0;

        let resolution = RenderResolution::from_canvas(
            &canvas,
            render_scale,
            device.limits().max_texture_dimension_2d,
        );

        resolution.apply(&canvas);

        let mut config = surface
            .get_default_config(&adapter, resolution.width, resolution.height)
            .ok_or("No compatible surface configuration")?;

        config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
        surface.configure(&device, &config);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            canvas,
            resolution,
            render_scale,
        })
    }
    pub fn resize(&mut self) -> bool {
        let resolution = RenderResolution::from_canvas(
            &self.canvas,
            self.render_scale,
            self.device.limits().max_texture_dimension_2d,
        );

        if resolution == self.resolution {
            return false;
        }

        resolution.apply(&self.canvas);

        self.config.width = resolution.width;
        self.config.height = resolution.height;

        self.resolution = resolution;

        true
    }

    pub fn aspect_ratio(&self) -> f32 {
        self.resolution.aspect_ratio()
    }
}
