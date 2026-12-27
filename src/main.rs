#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod camera;
mod controls;
mod gpu;
mod inspection;
mod knot;
mod model;
mod paint;
mod pointer;
mod scene;
mod shell;
mod snap;
mod stl;
mod ui;
#[cfg(feature = "portable")]
mod updater;
mod windows;

use camera::Camera;
use eframe::{
    egui::*,
    glow::{self as gl, HasContext},
};
use model::{Model, Progress};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Instant,
};
use ui::{Dialog, Mode};

const MARK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mark.png"));

struct Job {
    path: PathBuf,
    progress: Arc<Progress>,
    result: mpsc::Receiver<model::Result<Model>>,
    start: Instant,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.progress.cancel()
    }
}
impl Job {
    fn new(path: PathBuf) -> Self {
        let start = Instant::now();
        let progress = Arc::new(Progress::default());
        let (tx, result) = mpsc::channel();
        let job = Self {
            path: path.clone(),
            progress: progress.clone(),
            result,
            start,
        };
        std::thread::spawn(move || {
            // Third-party decoders can reject malformed inputs by unwinding.
            let model = std::panic::catch_unwind(|| model::open(&path, &progress))
                .unwrap_or_else(|_| Err("Invalid model data.".into()));
            let _ = tx.send(model);
        });
        job
    }
}
struct Active {
    path: PathBuf,
    triangles: String,
    size: String,
    loaded: Instant,
    tools: inspection::Inspection,
    handles: ui::Handles,
}

struct App {
    pipeline: gpu::Pipeline,
    mark: TextureHandle,
    gpu: String,
    version: String,
    job: Option<Job>,
    picker: Option<mpsc::Receiver<model::Result<Option<PathBuf>>>>,
    model: Option<Active>,
    camera: Camera,
    welcome_tilt: glam::Vec2,
    mode: Mode,
    grid: bool,
    perspective: bool,
    default_unit: &'static str,
    reduced: bool,
    dialog: Option<Dialog>,
    #[cfg(feature = "portable")]
    selected: windows::Selection,
    defaults: windows::Selection,
    alert: Option<(String, f64)>,
    started: Instant,
    profile: Option<Vec<(f64, bool)>>,
    last: f64,

    #[cfg(feature = "portable")]
    updates: updater::Client,
    #[cfg(feature = "portable")]
    first_frame: bool,
    was_focused: bool,
}

fn grouped(n: usize) -> String {
    let mut s = n.to_string();
    for i in (1..=(s.len() - 1) / 3).rev() {
        s.insert(s.len() - 3 * i, ',')
    }
    s
}
impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        job: Option<Job>,
        started: Instant,
        trace: bool,
    ) -> model::Result<Self> {
        shell::attach(cc)?;
        let ctx = &cc.egui_ctx;
        let reduced = windows::reduced_motion();
        controls::setup(ctx, reduced);
        let icon = eframe::icon_data::from_png_bytes(MARK).map_err(|e| e.to_string())?;
        let mark = ctx.load_texture(
            "Facet mark",
            ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            TextureOptions::LINEAR,
        );
        let gl = cc.gl.as_ref().ok_or("OpenGL is unavailable.")?;
        // eframe creates this app while its OpenGL context is current.
        let (gpu, version) = unsafe {
            (
                gl.get_parameter_string(gl::RENDERER),
                gl.get_parameter_string(gl::VERSION),
            )
        };
        if trace {
            eprintln!("Adapter {gpu} / OpenGL {version}");
        }
        let pipeline = gpu::Render::new(gl)?;
        Ok(Self {
            pipeline,
            mark,
            gpu,
            version,
            job,
            picker: None,
            model: None,
            camera: Camera::default(),
            welcome_tilt: glam::Vec2::ZERO,
            mode: Mode::Shaded,
            grid: true,
            perspective: false,
            default_unit: inspection::load_unit(),
            reduced,
            dialog: None,
            #[cfg(feature = "portable")]
            selected: windows::Selection::default(),
            defaults: windows::Selection::default(),
            alert: None,
            started,
            profile: trace.then(Vec::new),
            last: 0.,

            #[cfg(feature = "portable")]
            updates: updater::Client::new(ctx),
            #[cfg(feature = "portable")]
            first_frame: true,
            was_focused: false,
        })
    }
    fn error(&mut self, ctx: &Context, error: String) {
        self.alert = Some((error, ctx.input(|i| i.time)));
        ctx.request_repaint();
    }
    fn load(&mut self, ctx: &Context, path: PathBuf) {
        self.alert = None;
        self.job = Some(Job::new(path));
        ctx.request_repaint();
    }
    fn browse(&mut self, ctx: &Context) {
        if self.picker.is_some() {
            return;
        }
        let open = windows::picker();
        let (tx, rx) = mpsc::sync_channel(1);
        let wake = ctx.clone();
        match std::thread::Builder::new()
            .name("file picker".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(open))
                    .unwrap_or_else(|_| Err("The file picker stopped.".into()));
                if tx.send(result).is_ok() {
                    wake.request_repaint();
                }
            }) {
            Ok(_) => self.picker = Some(rx),
            Err(e) => self.error(ctx, e.to_string()),
        }
    }
    fn finish(&mut self, ctx: &Context, gl: &gl::Context, job: Job, m: Model) -> model::Result<()> {
        let size = m.max - m.min;
        let path = job.path.clone();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let n = m.vertices.len() / 3;
        let unit = match path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase()
            .as_str()
        {
            "glb" | "gltf" => "m",
            "3mf" => "mm",
            _ => "",
        };
        let mut tools = inspection::Inspection::new(size, m.radius, unit);
        tools.set_default_unit(self.default_unit);
        let size = tools.dimensions();
        self.pipeline
            .lock()
            .map_err(|_| "Renderer unavailable.")?
            .replace(gl, Some(m))?;
        if self.profile.is_some() {
            eprintln!(
                "Uploaded {n} triangles after {:.2} ms",
                job.start.elapsed().as_secs_f64() * 1000.
            );
        }
        self.model = Some(Active {
            path,
            triangles: if n == 1 {
                "1 triangle".into()
            } else {
                format!("{} triangles", grouped(n))
            },
            size,
            loaded: Instant::now(),
            tools,
            handles: Default::default(),
        });
        self.camera = Camera::default();
        self.welcome_tilt = glam::Vec2::ZERO;
        self.mode = Mode::Shaded;
        ctx.send_viewport_cmd(ViewportCommand::Title(format!("Facet  ·  {name}")));
        Ok(())
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        #[cfg(feature = "portable")]
        self.updates.poll(
            ctx,
            self.job.is_none() && self.picker.is_none(),
            self.model.as_ref().map(|m| m.path.as_path()),
        );
        if let Some(rx) = &self.picker
            && let Ok(result) = rx.try_recv()
        {
            self.picker = None;
            match result {
                Ok(Some(path)) => self.load(ctx, path),
                Err(e) => self.error(ctx, e),
                Ok(None) => ctx.request_repaint(),
            }
        }
        if let Some(task) = self.job.as_ref() {
            let result = match task.result.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(12));
                    return;
                }
                Err(_) => Err("Model import stopped.".into()),
            };
            let task = self.job.take().unwrap();
            let name = task
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if let Err(e) = result
                .and_then(|m| self.finish(ctx, frame.gl().ok_or("GPU unavailable.")?, task, m))
            {
                self.error(ctx, format!("{e}   ·   {name}"));
            }
            ctx.request_repaint();
        }
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if let Some(trace) = &mut self.profile {
            trace.push((
                self.started.elapsed().as_secs_f64() * 1000.,
                self.camera.spin,
            ));
        }
        CentralPanel::no_frame().show(ui, |root| self.show(root, frame));
        #[cfg(feature = "portable")]
        if std::mem::take(&mut self.first_frame) {
            updater::handoff::startup_ready();
        }
    }
    fn on_exit(&mut self, gl: Option<&gl::Context>) {
        if let Some(gl) = gl
            && let Ok(mut r) = self.pipeline.lock()
        {
            if self.profile.is_some() {
                eprintln!("Scene draws {} cached frames {}", r.rendered, r.reused);
            }
            r.destroy(gl);
        }
        if let Some(trace) = &self.profile {
            for (ms, spin) in trace {
                eprintln!("frame {ms:.3} {}", if *spin { "spin" } else { "still" });
            }
        }
    }
}

fn main() {
    let started = Instant::now();
    let mut args = std::env::args_os().skip(1).peekable();
    #[cfg(feature = "portable")]
    if args.peek().is_some_and(|s| s == "--install-update") {
        if updater::handoff::helper(&std::env::args().collect::<Vec<_>>()).is_err() {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(feature = "portable")]
    args.next_if(|s| s == "--update-start" || s == "--update-rollback");
    let trace = args.next_if(|s| s == "--profile").is_some();
    let job = args.next().map(|file| Job::new(file.into()));
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1120., 754.])
            .with_min_inner_size([570., 508.])
            .with_drag_and_drop(true)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(true)
            .with_icon(eframe::icon_data::from_png_bytes(MARK).expect("embedded icon")),
        centered: true,
        depth_buffer: 24,
        multisampling: 4,
        glow_options: eframe::egui_glow::GlowConfiguration {
            hardware_acceleration: eframe::egui_glow::HardwareAcceleration::Required,
            ..Default::default()
        },
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "Facet",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, job, started, trace)?))),
    ) {
        windows::message(&format!("Facet needs hardware OpenGL 3.3 or newer.\n\n{e}"));
    }
}

#[test]
fn triangle_counts() {
    assert_eq!(grouped(1_234_567), "1,234,567");
    assert_eq!(grouped(12), "12");
}
