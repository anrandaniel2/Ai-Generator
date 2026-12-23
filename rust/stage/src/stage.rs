//! One Rustudio play session, stepped and drawn by us. The frame follows
//! Rustudio's own player (`player_app.rs`) and its offscreen host
//! (`offscreen.rs`), GPL-3.0; changed to draw into a texture we keep, onto an
//! Android window when there is one, and to talk to the film's script.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_wgpu::wgpu;
use reel_director::view::Line;
use rbx_dom_weak::{types::Variant, ustr};
use rustudio_core::doc::Document;
use rustudio_engine::runtime::{RunMode, Side};
use rustudio_player::game::Game;
use serde_json::Value;

/// Where frames are drawn before they go anywhere.
pub struct Target {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub size: [u32; 2],
}

struct Window {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    blit: wgpu::util::TextureBlitter,
}

pub struct Stage {
    ctx: egui::Context,
    instance: wgpu::Instance,
    rs: egui_wgpu::RenderState,
    pub game: Game,
    target: Target,
    window: Option<Window>,
    /// Drawn over the picture.
    pub lines: Vec<Line>,
    /// Frames are for us alone: the window keeps what it shows.
    pub private: bool,
    events: Vec<egui::Event>,
    started: Instant,
    last: Instant,
    /// Simulated seconds shown to egui while the step is fixed.
    clock: f64,
    log_seen: usize,
    /// Whether the film's particles can be aged; see `AGES`.
    ages: bool,
}

/// Only Roblox's own scripts may fast-forward particles, so the film's script
/// leaves what it wants aged in a list. It is done a frame later: particles
/// have to be there first.
const AGES: &str = "
shared.ReelAges = {}
local step = game:GetService('RunService').RenderStepped
local now = {}
while true do
    step:Wait()
    for _, a in now do
        if a[1].Parent then a[1]:FastForward(a[2]) end
    end
    now, shared.ReelAges = shared.ReelAges, {}
end";

fn device() -> Result<(wgpu::Instance, egui_wgpu::RenderState), String> {
    let make = |config: &egui_wgpu::WgpuConfiguration| {
        pollster::block_on(async {
            let instance = config.wgpu_setup.new_instance().await;
            let rs = egui_wgpu::RenderState::create(config, &instance, None, egui_wgpu::RendererOptions::default()).await.map_err(|e| e.to_string())?;
            Ok::<_, String>((instance, rs))
        })
    };
    let mut config = rustudio_player::offscreen::wgpu_options(false);
    make(&config).or_else(|first| {
        // Rustudio starts Android on Vulkan alone; GLES is the way out.
        if let egui_wgpu::WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
            setup.instance_descriptor.backends = wgpu::Backends::GL;
        }
        make(&config).map_err(|second| format!("no graphics device: {first}; {second}"))
    })
}

fn target(rs: &egui_wgpu::RenderState, size: [u32; 2]) -> Target {
    let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("reel frame"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: rs.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    Target { texture, view, size }
}

/// What Rustudio's own programs do before anything else.
fn process_init() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        rustudio_core::load_trace::init();
        let _ = rustudio_engine::runtime::process_start();
        rustudio_engine::runtime::luau_flags();
        rustudio_render::matpack::init_from_env();
        rustudio_core::rustudio_settings::init(false);
        rustudio_player::play::prefetch_for_play();
    });
}

/// The engine's simulated clock: with it on, a frame waits for the downloads
/// and jobs the last one started. A process has one step for it.
fn sim_clock(fixed: Option<f32>) -> Option<f32> {
    use rustudio_core::sim_clock;
    let Some(dt) = fixed else {
        sim_clock::set_active(false);
        return None;
    };
    sim_clock::set_active(true);
    if !sim_clock::on() {
        sim_clock::enable(dt as f64);
    }
    sim_clock::dt()
}

impl Stage {
    pub fn new(size: [u32; 2]) -> Result<Stage, String> {
        process_init();
        crate::register_sounds();
        let (instance, rs) = device()?;
        let ctx = egui::Context::default();
        rustudio_engine::ti::install(&ctx);
        rustudio_engine::theme::apply(&ctx);
        let mut game = Game::new(Some(rs.clone()));
        game.show_core_gui = false;
        game.allow_multi_window = false;
        game.keep_game_settings = false;
        let target = target(&rs, size);
        let now = Instant::now();
        Ok(Stage { ctx, instance, rs, game, target, window: None, lines: vec![], private: false, events: vec![egui::Event::WindowFocused(true)], started: now, last: now, clock: 0.0, log_seen: 0, ages: false })
    }

    pub fn gpu(&self) -> String {
        let i = self.rs.adapter.get_info();
        format!("{} ({:?})", i.name, i.backend)
    }

    pub fn size(&self) -> [u32; 2] {
        self.target.size
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        let size = [size[0].clamp(16, 4096), size[1].clamp(16, 4096)];
        if size != self.target.size {
            self.target = target(&self.rs, size);
        }
    }

    /// Shows frames on a window from now on; None stops.
    pub fn attach(&mut self, handle: Option<(wgpu::SurfaceTarget<'static>, [u32; 2])>) -> Result<(), String> {
        self.window = None;
        let Some((to, size)) = handle else { return Ok(()) };
        // (wgpu panics when Android still holds the last surface of a window)
        let surface = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.instance.create_surface(to)))
            .map_err(|_| "the window isn't free yet".to_string())?
            .map_err(|e| e.to_string())?;
        let caps = surface.get_capabilities(&self.rs.adapter);
        let mut config = surface.get_default_config(&self.rs.adapter, size[0].max(1), size[1].max(1)).ok_or("this GPU can't draw to the window")?;
        // The frame is already gamma-encoded: an sRGB surface would do it twice.
        config.format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(config.format);
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&self.rs.device, &config);
        let blit = wgpu::util::TextureBlitter::new(&self.rs.device, config.format);
        self.window = Some(Window { surface, config, blit });
        Ok(())
    }

    pub fn windowed(&self) -> bool {
        self.window.is_some()
    }

    /// Opens a place and starts playing it. `fixed` steps time by that much
    /// a frame, however long a frame takes.
    pub fn open(&mut self, place: &[u8], scratch: &Path, fixed: Option<f32>) -> Result<(), String> {
        self.close();
        std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
        let file = scratch.join("film.rbxl");
        std::fs::write(&file, place).map_err(|e| format!("{}: {e}", file.display()))?;
        self.game.doc = Document::open(&file).map_err(|e| format!("the film's place didn't open: {e}"))?;
        self.game.use_saved_camera();
        self.game.fixed_dt = sim_clock(fixed);
        self.game.start_play(RunMode::Play, &mut (), true, None);
        self.ages = false;
        self.last = Instant::now();
        if self.game.is_playing() { Ok(()) } else { Err(self.errors().pop().unwrap_or_else(|| "the film didn't start".into())) }
    }

    pub fn close(&mut self) {
        if self.game.is_playing() {
            self.game.stop_play(&mut ());
        }
    }

    /// One step of the film, drawn.
    pub fn frame(&mut self) {
        rustudio_core::profiler::frame(rustudio_core::profiler::FrameKind::Render);
        rustudio_render::gpu_health::check();
        rustudio_core::sim_clock::advance();
        if let Some(dt) = rustudio_core::sim_clock::dt_f64() {
            rustudio_engine::runtime::advance_sim_clock_frame(dt);
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.25);
        self.last = now;
        self.clock += self.game.fixed_dt.unwrap_or(dt) as f64;
        if !self.ages && self.ready() {
            self.ages = true;
            if let Some(e) = self.game.run_luau_as(Side::Client, AGES, rustudio_engine::runtime::security::CORE) {
                eprintln!("particles can't be aged: {e}");
            }
        }
        if rustudio_engine::fallback::poll(&self.ctx) {
            rustudio_engine::ti::install(&self.ctx);
        }
        let size = self.target.size;
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0] as f32, size[1] as f32))),
            time: Some(self.clock),
            predicted_dt: self.game.fixed_dt.unwrap_or(1.0 / 60.0),
            max_texture_side: Some(self.rs.device.limits().max_texture_dimension_2d as usize),
            focused: true,
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        let v = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
        v.native_pixels_per_point = Some(1.0);
        v.focused = Some(true);
        v.inner_rect = raw.screen_rect;
        v.outer_rect = raw.screen_rect;

        let ctx = self.ctx.clone();
        let (game, started) = (&mut self.game, self.started);
        let lines = if self.private { &[][..] } else { &self.lines[..] };
        let mut out = ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            game.frame_no += 1;
            game.poll_assets();
            game.game_keys(&ctx, true);
            if game.is_playing() {
                let step = game.play_step(dt);
                game.pre_capture_focused_client_input(&ctx);
                game.play_tick(&ctx, step, &mut (), true, false);
                if game.is_playing() {
                    game.drain_play_clients_for_render(None);
                }
            }
            game.scene.sync(&mut game.doc);
            egui::CentralPanel::default().frame(egui::Frame::new().fill(egui::Color32::BLACK)).show(ui, |ui| {
                let r = ui.max_rect();
                game.player_viewport(ui, started);
                let at = |p: [f32; 2]| r.min + r.size() * egui::vec2(p[0], p[1]);
                for l in lines {
                    let [red, green, blue, alpha] = l.color;
                    ui.painter().line_segment([at(l.a), at(l.b)], egui::Stroke::new((l.width * r.height() / 1000.0).max(1.0), egui::Color32::from_rgba_unmultiplied(red, green, blue, alpha)));
                }
            });
        });

        let mut delta = std::mem::take(&mut out.textures_delta);
        let ppp = out.pixels_per_point;
        let jobs = ctx.tessellate(out.shapes, ppp);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: size, pixels_per_point: ppp };
        rustudio_render::render_thread::wait();
        let rs = &self.rs;
        let mut renderer = rs.renderer.write();
        for (id, deltas) in &delta.set {
            for d in deltas {
                renderer.update_texture(&rs.device, &rs.queue, *id, d);
            }
        }
        let mut enc = rs.device.create_command_encoder(&Default::default());
        let extra = renderer.update_buffers(&rs.device, &rs.queue, &mut enc, &jobs, &screen);
        let pass = wgpu::RenderPassDescriptor {
            label: Some("reel egui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.target.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        };
        renderer.render_to_texture(&rs.device, &mut enc, &self.target.texture, pass, &jobs, &screen);
        let shown = self.window.as_ref().filter(|_| !self.private).and_then(|w| match w.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                w.blit.copy(&rs.device, &mut enc, &self.target.view, &t.texture.create_view(&Default::default()));
                Some(t)
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                w.surface.configure(&rs.device, &w.config);
                None
            }
            _ => None,
        });
        rs.queue.submit(extra.into_iter().chain([enc.finish()]));
        for id in &delta.free {
            renderer.free_texture(id);
        }
        drop(renderer);
        delta.clear();
        match shown {
            Some(t) => {
                rs.queue.present(t);
                let _ = rs.device.poll(wgpu::PollType::Poll);
            }
            None => {
                let _ = rs.device.poll(wgpu::PollType::wait_indefinitely());
            }
        }
    }

    /// The last frame, RGBA rows without padding.
    pub fn pixels(&self) -> Result<Vec<u8>, String> {
        let [w, h] = self.target.size;
        let row = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.rs.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("reel readback"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.rs.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.target.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.rs.queue.submit([enc.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.rs.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        let data = slice.get_mapped_range().map_err(|e| e.to_string())?;
        let bgra = matches!(self.rs.target_format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            out.extend_from_slice(&data[y * row as usize..][..w as usize * 4]);
        }
        drop(data);
        buffer.unmap();
        for p in out.chunks_exact_mut(4) {
            if bgra {
                p.swap(0, 2);
            }
            p[3] = 255;
        }
        Ok(out)
    }

    pub fn png(&self) -> Result<Vec<u8>, String> {
        let [w, h] = self.target.size;
        let mut out = std::io::Cursor::new(Vec::new());
        let img = image::RgbaImage::from_raw(w, h, self.pixels()?).ok_or("bad frame")?;
        image::DynamicImage::from(img).to_rgb8().write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }

    // The film's script -----------------------------------------------------

    /// A Workspace attribute, as the film's client sees it.
    pub fn attribute(&self, name: &str) -> Option<Value> {
        let ws = self.game.doc.workspace()?;
        let i = self.game.doc.dom.get_by_ref(ws)?;
        let Some(Variant::Attributes(a)) = i.properties.get(&ustr("Attributes")) else { return None };
        Some(match a.get(name)? {
            Variant::Bool(b) => (*b).into(),
            Variant::Float64(v) => (*v).into(),
            Variant::Float32(v) => (*v).into(),
            Variant::Int32(v) => (*v).into(),
            Variant::String(s) => s.clone().into(),
            Variant::BinaryString(s) => String::from_utf8_lossy(s.as_ref()).into_owned().into(),
            _ => return None,
        })
    }

    pub fn number(&self, name: &str) -> f32 {
        self.attribute(name).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32
    }

    pub fn text(&self, name: &str) -> String {
        self.attribute(name).and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
    }

    /// `value` is a Luau literal.
    pub fn set(&mut self, name: &str, value: &str) {
        self.game.run_luau(Side::Client, &format!("workspace:SetAttribute(\"{name}\", {value})"));
    }

    /// Calls one of the film's own functions with a JSON text.
    pub fn send(&mut self, side: Side, function: &str, json: &str) -> Result<(), String> {
        let eq = "=".repeat((0..).find(|n| !json.contains(&format!("]{}", "=".repeat(*n)))).unwrap());
        match self.game.run_luau(side, &format!("shared.{function}([{eq}[{json}]{eq}])")) {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    pub fn ready(&self) -> bool {
        self.attribute("ReelReady") == Some(Value::Bool(true))
    }

    /// Runs a chunk on the client, stepping the film while it yields. As a
    /// function, since Roblox gives a client no `loadstring`.
    pub fn luau(&mut self, code: &str) -> Result<Value, String> {
        if !self.game.is_playing() {
            return Err("no film is open".into());
        }
        self.set("ReelResult", "nil");
        let wrapped = format!(
            "local function f(...) {code}\n\
             end\n\
             local ok, r = pcall(f)\n\
             if not ok then r = tostring(r) end\n\
             local done, j = pcall(function() return game:GetService('HttpService'):JSONEncode({{ ok = ok, value = r }}) end)\n\
             workspace:SetAttribute('ReelResult', done and j or '{{\"ok\":true,\"value\":\"(a value that has no JSON form)\"}}')"
        );
        if let Some(e) = self.game.run_luau(Side::Client, &wrapped) {
            return Err(e);
        }
        let limit = Instant::now() + Duration::from_secs(10);
        loop {
            let r = self.text("ReelResult");
            if !r.is_empty() {
                let v: Value = serde_json::from_str(&r).map_err(|e| e.to_string())?;
                return if v["ok"] == true { Ok(v["value"].clone()) } else { Err(v["value"].as_str().unwrap_or("error").to_string()) };
            }
            if Instant::now() > limit {
                return Err("the script took longer than 10 seconds".into());
            }
            self.frame();
        }
    }

    /// Steps until the film's script says everything has loaded.
    pub fn wait_ready(&mut self, limit: Duration, mut keep: impl FnMut(&Stage) -> bool) -> Result<(), String> {
        let until = Instant::now() + limit;
        while !self.ready() {
            if !self.game.is_playing() {
                return Err("the film stopped while loading".into());
            }
            if Instant::now() > until {
                return Err(format!("the film didn't finish loading; {}", self.errors().last().cloned().unwrap_or_else(|| "nothing was reported".into())));
            }
            if !keep(self) {
                return Err("stopped".into());
            }
            self.frame();
        }
        Ok(())
    }

    /// Shows a moment and steps until its textures and meshes are there.
    pub fn show(&mut self, time: f32, limit: Duration) {
        self.set("ReelPlaying", "false");
        self.set("ReelSeek", &format!("{time}"));
        let until = Instant::now() + limit;
        let mut calm = 0;
        while calm < 6 && Instant::now() < until {
            self.frame();
            calm = if self.game.assets.busy() || self.game.materials_busy() { 0 } else { calm + 1 };
        }
    }

    /// Errors and warnings since the last look.
    pub fn errors(&mut self) -> Vec<String> {
        use rustudio_core::log::Level;
        let from = self.log_seen.min(self.game.log.len());
        self.log_seen = self.game.log.len();
        self.game.log[from..].iter().filter(|l| matches!(l.level, Level::Error | Level::Warn)).map(|l| l.text.clone()).collect()
    }

    pub fn context(&self) -> Arc<wgpu::Device> {
        Arc::new(self.rs.device.clone())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.close();
        rustudio_render::render_thread::wait();
        // (a device dropped under a pipeline still compiling crashes some drivers)
        rustudio_render::render_thread::quiesce(Duration::from_secs(5));
    }
}
