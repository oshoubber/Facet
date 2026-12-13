//! OpenGL resources only live on the thread owning eframe's context.
//! No mesh data is retained on the CPU after a successful upload.
use crate::{
    camera::Pose,
    model::{Batch, Model, Result},
};
use eframe::{
    egui,
    egui_glow::CallbackFn,
    glow::{self as gl, HasContext},
};
use glam::{Vec2, Vec3};
use std::sync::{Arc, Mutex};

const SCREEN: &str = r#"#version 330 core
out vec2 uv;
void main(){
    uv=vec2(gl_VertexID==1?2.:0.,gl_VertexID==2?2.:0.);
    gl_Position=vec4(uv*2.-1.,0.,1.);
}"#;

fn program(gl: &gl::Context, vs: &str, fs: &str) -> Result<gl::Program> {
    // Shader objects are deleted after attachment. GL retains them through linking.
    unsafe {
        let p = gl.create_program()?;
        for (kind, source) in [(gl::VERTEX_SHADER, vs), (gl::FRAGMENT_SHADER, fs)] {
            let shader = gl
                .create_shader(kind)
                .inspect_err(|_| gl.delete_program(p))?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                let err = gl.get_shader_info_log(shader);
                gl.delete_shader(shader);
                gl.delete_program(p);
                return Err(err);
            }
            gl.attach_shader(p, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(p);
        if !gl.get_program_link_status(p) {
            let err = gl.get_program_info_log(p);
            gl.delete_program(p);
            return Err(err);
        }
        Ok(p)
    }
}

struct Mesh {
    vao: gl::VertexArray,
    position: gl::Buffer,
    paint: Option<gl::Buffer>,
    images: Vec<gl::Texture>,
    batches: Vec<Batch>,
    center: Vec3,
    radius: f32,
    bottom: f32,
}
impl Mesh {
    fn upload(gl: &gl::Context, m: Model) -> Result<Self> {
        let extent = m.max - m.min;
        let radius = m.radius;
        // Arrays of f32 are contiguous. Byte attributes share the final word
        // of each row. All batches are triangle-aligned ranges in this VAO.
        unsafe {
            let vao = gl.create_vertex_array()?;
            let position = gl
                .create_buffer()
                .inspect_err(|_| gl.delete_vertex_array(vao))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(gl::ARRAY_BUFFER, Some(position));
            gl.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                bytemuck::cast_slice(&m.vertices),
                gl::STATIC_DRAW,
            );
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, gl::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, gl::BYTE, true, 16, 12);
            let mut mesh = Self {
                vao,
                position,
                paint: None,
                images: vec![],
                batches: m.batches,
                center: m.min + extent * 0.5,
                radius,
                bottom: -extent.z * 0.5 / radius,
            };
            let result = (|| -> Result<()> {
                if !m.paint.is_empty() {
                    let paint = gl.create_buffer()?;
                    mesh.paint = Some(paint);
                    gl.bind_buffer(gl::ARRAY_BUFFER, Some(paint));
                    gl.buffer_data_u8_slice(
                        gl::ARRAY_BUFFER,
                        bytemuck::cast_slice(&m.paint),
                        gl::STATIC_DRAW,
                    );
                    gl.enable_vertex_attrib_array(2);
                    gl.vertex_attrib_pointer_f32(2, 2, gl::FLOAT, false, 12, 0);
                    gl.enable_vertex_attrib_array(3);
                    gl.vertex_attrib_pointer_f32(3, 4, gl::UNSIGNED_BYTE, true, 12, 8);
                }
                gl.active_texture(gl::TEXTURE0);
                for img in m.images {
                    let t = gl.create_texture()?;
                    mesh.images.push(t);
                    gl.bind_texture(gl::TEXTURE_2D, Some(t));
                    gl.tex_image_2d(
                        gl::TEXTURE_2D,
                        0,
                        gl::RGBA8 as i32,
                        img.width() as i32,
                        img.height() as i32,
                        0,
                        gl::RGBA,
                        gl::UNSIGNED_BYTE,
                        gl::PixelUnpackData::Slice(Some(img.as_raw())),
                    );
                    gl.generate_mipmap(gl::TEXTURE_2D);
                    gl.tex_parameter_i32(
                        gl::TEXTURE_2D,
                        gl::TEXTURE_MIN_FILTER,
                        gl::LINEAR_MIPMAP_LINEAR as i32,
                    );
                }
                if gl.get_error() != gl::NO_ERROR {
                    return Err("The GPU could not allocate this model.".into());
                }
                Ok(())
            })();
            gl.bind_buffer(gl::ARRAY_BUFFER, None);
            gl.bind_vertex_array(None);
            gl.bind_texture(gl::TEXTURE_2D, None);
            if let Err(e) = result {
                mesh.free(gl);
                return Err(e);
            }
            Ok(mesh)
        }
    }
    fn free(&self, gl: &gl::Context) {
        // Called once on replacement or final exit, with the creating context current.
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.position);
            if let Some(v) = self.paint {
                gl.delete_buffer(v)
            }
            for &t in &self.images {
                gl.delete_texture(t)
            }
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct View {
    pub camera: Pose,
    pub grid: f32,
    pub perspective: f32,
    pub wire: f32,
    pub normals: f32,
    pub hero: bool,
    pub tilt: Vec2,
    pub span: f32,
}
// Hold the settled viewport in a single GPU texture. A toolbar hover, tooltip,
// focus ring or dialog then costs a screen quad instead of a full mesh draw.
// The window framebuffer is multisampled. Copying it resolves the color once.
const REPLAY: &str = r#"#version 330 core
in vec2 uv;
out vec4 frag;
uniform sampler2D snapshot;
void main(){ frag=texture(snapshot,uv); }
"#;
struct Snapshot {
    program: gl::Program,
    texture: Option<gl::Texture>,
    dimensions: [i32; 2],
    key: Option<(View, Vec2)>,
}
impl Snapshot {
    fn new(gl: &gl::Context) -> Result<Self> {
        Ok(Self {
            program: program(gl, SCREEN, REPLAY)?,
            texture: None,
            dimensions: [0; 2],
            key: None,
        })
    }
    fn capture(&mut self, gl: &gl::Context, area: [i32; 4], key: (View, Vec2)) {
        let [x, y, w, h] = area;
        if w <= 0 || h <= 0 {
            return;
        }
        // The painter provides a physical viewport inside the current default
        // framebuffer. GPU-only copy, before egui draws text and controls.
        unsafe {
            if self.texture.is_none() {
                self.texture = gl.create_texture().ok();
            }
            let Some(t) = self.texture else { return };
            gl.active_texture(gl::TEXTURE0);
            gl.bind_texture(gl::TEXTURE_2D, Some(t));
            if self.dimensions != [w, h] {
                gl.tex_parameter_i32(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
                gl.tex_parameter_i32(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
                gl.copy_tex_image_2d(gl::TEXTURE_2D, 0, gl::RGBA8, x, y, w, h, 0);
            } else {
                gl.copy_tex_sub_image_2d(gl::TEXTURE_2D, 0, 0, 0, x, y, w, h);
            }
            gl.bind_texture(gl::TEXTURE_2D, None);
            if gl.get_error() == gl::NO_ERROR {
                self.key = Some(key);
                self.dimensions = [w, h];
            } else {
                // An unsupported framebuffer copy must never replay old pixels.
                self.dimensions = [0; 2];
                self.key = None;
            }
        }
    }
    fn free(&mut self, gl: &gl::Context) {
        // Called once at shutdown on the owning context.
        unsafe {
            if let Some(t) = self.texture.take() {
                gl.delete_texture(t)
            }
            gl.delete_program(self.program);
        }
    }
}
// Resolve uniform locations once per link. Each program uses a subset of the
// same inputs, and an unused input has no location in that program.
macro_rules! shader_inputs {
    ($($name:ident),*) => {
        struct Shader {
            id: gl::Program,
            $($name: Option<gl::UniformLocation>,)*
        }
        impl Shader {
            fn new(gl:&gl::Context,vs:&str,fs:&str)->Result<Self>{
                let id=program(gl,vs,fs)?;
                // The program was linked on this context and remains live
                // through Render::destroy.
                unsafe {Ok(Self{id, $($name:gl.get_uniform_location(id,stringify!($name)),)*})}
            }
        }
    }
}
shader_inputs!(
    view,
    pan,
    scale,
    hero,
    perspective,
    size,
    bottom,
    grid,
    center,
    radius,
    mesh,
    normals,
    material,
    textured,
    alpha_cutoff
);
pub struct Render {
    stage: Shader,
    solid: Shader,
    knot: Mesh,
    current: Option<Mesh>,
    snapshot: Snapshot,
    pub rendered: u64,
    pub reused: u64,
}
pub type Pipeline = Arc<Mutex<Render>>;
impl Render {
    pub fn new(gl: &gl::Context) -> Result<Pipeline> {
        Ok(Arc::new(Mutex::new(Self {
            stage: Shader::new(gl, SCREEN, include_str!("stage.frag"))?,
            solid: Shader::new(gl, include_str!("model.vert"), include_str!("model.frag"))?,
            knot: Mesh::upload(gl, crate::knot::knot())?,
            current: None,
            snapshot: Snapshot::new(gl)?,
            rendered: 0,
            reused: 0,
        })))
    }
    pub fn replace(&mut self, gl: &gl::Context, model: Option<Model>) -> Result<()> {
        self.snapshot.key = None;
        let next = model.map(|m| Mesh::upload(gl, m)).transpose()?;
        if let Some(old) = std::mem::replace(&mut self.current, next) {
            old.free(gl);
        }
        Ok(())
    }
    pub fn destroy(&mut self, gl: &gl::Context) {
        if let Some(m) = self.current.take() {
            m.free(gl);
        }
        self.knot.free(gl);
        self.snapshot.free(gl);
        // No callbacks are scheduled after App::on_exit.
        unsafe {
            gl.delete_program(self.stage.id);
            gl.delete_program(self.solid.id);
        }
    }
    fn draw(&mut self, gl: &gl::Context, v: View, size: Vec2, area: [i32; 4], settled: bool) {
        if self.snapshot.key == Some((v, size)) && self.snapshot.dimensions == [area[2], area[3]] {
            // The full-screen shader needs only gl_VertexID. Core GL requires a VAO bound.
            unsafe {
                gl.disable(gl::BLEND);
                gl.disable(gl::DEPTH_TEST);
                gl.bind_vertex_array(Some(self.knot.vao));
                gl.active_texture(gl::TEXTURE0);
                gl.bind_texture(gl::TEXTURE_2D, self.snapshot.texture);
                gl.use_program(Some(self.snapshot.program));
                gl.draw_arrays(gl::TRIANGLES, 0, 3);
                gl.bind_texture(gl::TEXTURE_2D, None);
                gl.bind_vertex_array(None);
                gl.use_program(None);
            }
            self.reused += 1;
            return;
        }
        self.rendered += 1;
        self.scene(gl, v, size);
        if settled {
            self.snapshot.capture(gl, area, (v, size));
        }
    }
    fn scene(&self, gl: &gl::Context, v: View, size: Vec2) {
        let m = if v.hero {
            &self.knot
        } else {
            self.current.as_ref().unwrap_or(&self.knot)
        };
        let cam = v.camera;
        let mut rotation = cam.matrix();
        if v.hero && v.tilt != Vec2::ZERO {
            rotation = glam::Mat3::from_rotation_y(v.tilt.x)
                * glam::Mat3::from_rotation_x(v.tilt.y)
                * rotation;
        }
        let rotation = rotation.to_cols_array();
        let scale = cam.zoom * v.span * 2. / size;
        let pan = cam.pan * Vec2::new(2., -2.) / size;
        // eframe owns the framebuffer and sets viewport and scissor. We draw a
        // fullscreen background and clear depth only within the stage. Its painter
        // reinstates UI blending, vertex state, viewport and scissor on return.
        unsafe {
            gl.disable(gl::BLEND);
            gl.disable(gl::CULL_FACE);
            gl.disable(gl::DEPTH_TEST);
            gl.bind_vertex_array(Some(m.vao));
            for p in [&self.stage, &self.solid] {
                gl.use_program(Some(p.id));
                gl.uniform_matrix_3_f32_slice(p.view.as_ref(), false, &rotation);
                gl.uniform_2_f32(p.pan.as_ref(), pan.x, pan.y);
                gl.uniform_2_f32(p.scale.as_ref(), scale.x, scale.y);
                gl.uniform_1_f32(p.hero.as_ref(), u8::from(v.hero) as f32);
                gl.uniform_1_f32(p.perspective.as_ref(), v.perspective * 0.29);
                if p.id == self.stage.id {
                    gl.uniform_2_f32(p.size.as_ref(), size.x, size.y);
                    gl.uniform_1_f32(p.bottom.as_ref(), m.bottom);
                    gl.uniform_1_f32(p.grid.as_ref(), v.grid);
                    gl.draw_arrays(gl::TRIANGLES, 0, 3);
                } else {
                    gl.enable(gl::DEPTH_TEST);
                    gl.depth_mask(true);
                    gl.depth_func(gl::LESS);
                    gl.clear_depth_f32(1.);
                    gl.clear(gl::DEPTH_BUFFER_BIT);
                    gl.uniform_3_f32(p.center.as_ref(), m.center.x, m.center.y, m.center.z);
                    gl.uniform_1_f32(p.radius.as_ref(), m.radius);
                    gl.uniform_1_f32(p.mesh.as_ref(), v.wire);
                    gl.uniform_1_f32(p.normals.as_ref(), v.normals);
                    gl.uniform_1_f32(p.material.as_ref(), u8::from(m.paint.is_some()) as f32);
                    gl.active_texture(gl::TEXTURE0);
                    for b in &m.batches {
                        gl.uniform_1_f32(p.textured.as_ref(), u8::from(b.image.is_some()) as f32);
                        gl.uniform_1_f32(p.alpha_cutoff.as_ref(), b.alpha_cutoff);
                        if let Some(i) = b.image {
                            gl.bind_texture(gl::TEXTURE_2D, Some(m.images[i]));
                        }
                        gl.draw_arrays(gl::TRIANGLES, b.start, b.count);
                    }
                }
            }
            gl.bind_texture(gl::TEXTURE_2D, None);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.disable(gl::DEPTH_TEST);
        }
    }
}
pub fn paint(p: &egui::Painter, rect: egui::Rect, renderer: &Pipeline, view: View, settled: bool) {
    let renderer = renderer.clone();
    let size = Vec2::new(rect.width(), rect.height());
    p.add(egui::PaintCallback {
        rect,
        callback: Arc::new(CallbackFn::new(move |info, painter| {
            if let Ok(mut r) = renderer.lock() {
                let a = info.viewport_in_pixels();
                r.draw(
                    painter.gl(),
                    view,
                    size,
                    [a.left_px, a.from_bottom_px, a.width_px, a.height_px],
                    settled,
                )
            }
        })),
    });
}
