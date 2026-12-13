use eframe::egui::{self, *};
pub type C = Color32;
pub const BG: C = rgb(0x090b11);
pub const FG: C = rgb(0xf3f7ff);
pub const SECOND: C = rgb(0xafbdd1);
pub const QUIET: C = rgb(0x94a3bc);
pub const LINE: C = rgb(0x283142);
pub const ACC: C = rgb(0x71e4ff);
pub const GREEN: C = rgb(0x7bddb2);
pub const BAD: C = rgb(0xff8c77);
pub const fn rgb(x: u32) -> C {
    C::from_rgb((x >> 16) as _, (x >> 8) as _, x as _)
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn bold(pt: f32) -> FontId {
    FontId::new(pt, FontFamily::Name("Strong".into()))
}
pub fn font(pt: f32) -> FontId {
    FontId::proportional(pt)
}
pub fn mix(c: C, d: C, t: f32) -> C {
    let f = |v: u8, w: u8| (v as f32 + (w as f32 - v as f32) * t.clamp(0., 1.)).round() as u8;
    C::from_rgba_premultiplied(
        f(c.r(), d.r()),
        f(c.g(), d.g()),
        f(c.b(), d.b()),
        f(c.a(), d.a()),
    )
}
fn pixel(p: &Painter, pt: Pos2) -> Pos2 {
    let scale = p.pixels_per_point();
    pos2(
        (pt.x * scale).round() / scale,
        (pt.y * scale).round() / scale,
    )
}
pub fn label(p: &Painter, at: Pos2, s: &str, f: FontId, c: C) {
    p.text(pixel(p, at), Align2::LEFT_CENTER, s, f, c);
}
pub fn right(p: &Painter, at: Pos2, s: &str, f: FontId, c: C) {
    p.text(pixel(p, at), Align2::RIGHT_CENTER, s, f, c);
}
pub fn fit(p: &Painter, at: Pos2, s: &str, mut f: FontId, c: C, width: f32) {
    let w = p.layout_no_wrap(s.into(), f.clone(), c).size().x;
    if w > width {
        f.size *= (width / w).max(0.83)
    }
    let mut job = egui::text::LayoutJob::simple_singleline(s.into(), f, c);
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = p.layout_job(job);
    p.galley(pixel(p, at - vec2(0., galley.size().y * 0.5)), galley, c);
}
pub fn para(p: &Painter, at: Pos2, s: &str, f: FontId, c: C, w: f32) -> f32 {
    let galley = p.layout(s.into(), f, c, w);
    let h = galley.size().y;
    p.galley(pixel(p, at), galley, c);
    h
}
pub fn line(p: &Painter, a: Pos2, b: Pos2, color: C, width: f32) {
    p.line_segment([a, b], Stroke::new(width, color));
}
pub fn border(p: &Painter, r: Rect, radius: f32, c: C) {
    p.rect_stroke(r, radius, Stroke::new(1.0_f32, c), StrokeKind::Inside);
}
pub fn panel(p: &Painter, r: Rect, radius: f32) {
    p.rect_filled(r, radius, rgb(0x121722));
    border(p, r, radius, rgb(0x2d394c));
    glow(
        p,
        r.center_top() + vec2(0., 1.),
        vec2(r.width() * 0.45, 1.3),
        rgb(0x87dcff),
        0.15,
    );
}
// A smooth, additive elliptical falloff, independent of the text atlas.
pub fn glow(p: &Painter, center: Pos2, r: Vec2, c: C, strength: f32) {
    if strength < 0.002 || !p.is_visible() {
        return;
    }
    let mut mesh = Mesh::default();
    let slices = if r.x < 20. { 16 } else { 56 };
    let tint = |s| C::from_rgb_additive(c.r(), c.g(), c.b()).gamma_multiply(s);
    mesh.colored_vertex(center, tint(strength));
    for (ring, at) in [0.13, 0.28, 0.47, 0.72, 1.0].into_iter().enumerate() {
        let k = strength * [0.84, 0.55, 0.24, 0.055, 0.][ring];
        for i in 0..slices {
            let v = Vec2::angled(i as f32 * std::f32::consts::TAU / slices as f32);
            mesh.colored_vertex(center + v * r * at, tint(k));
            let a = 1 + ring as u32 * slices + i;
            let b = 1 + ring as u32 * slices + (i + 1) % slices;
            if ring == 0 {
                mesh.add_triangle(0, a, b)
            } else {
                mesh.add_triangle(a - slices, a, b);
                mesh.add_triangle(a - slices, b, b - slices);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

pub fn anim(ctx: &Context, id: Id, on: bool, seconds: f32) -> f32 {
    if ctx.global_style().animation_time == 0. {
        return u8::from(on) as f32;
    }
    let v = ctx.animate_bool_with_time(id, on, seconds);
    v * v * (3. - 2. * v)
}
pub fn locked(ui: &Ui) -> bool {
    ui.ctx()
        .data(|m| m.get_temp::<bool>(Id::unique("suspend")).unwrap_or(false))
}
pub fn lock(ctx: &Context, value: bool) {
    ctx.data_mut(|m| m.insert_temp(Id::unique("suspend"), value));
}
pub struct Hit {
    pub response: Response,
    pub hover: f32,
    pub down: f32,
    pub focus: f32,
}
pub fn hit(ui: &Ui, r: Rect, id: &str, enabled: bool) -> Hit {
    let key = ui.make_persistent_id(id);
    let active = enabled && ui.is_enabled() && !locked(ui);
    if active {
        crate::pointer::control(r, key);
    }
    let mut response = ui.interact(
        r,
        key,
        if active {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    let mut hover = response.hovered() && active;
    let mut press = response.is_pointer_button_down_on() && active;
    if id == "maximize" && active {
        let (h, d) = crate::shell::maximize_feedback();
        hover |= h;
        press |= d;
    }
    if hover {
        response = response.on_hover_cursor(CursorIcon::PointingHand)
    }
    let focus = active && response.has_focus();
    press |= focus && ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter));
    let ctx = ui.ctx();
    Hit {
        response,
        hover: anim(ctx, key.with("h"), hover, if hover { 0.105 } else { 0.19 }),
        down: anim(ctx, key.with("d"), press, if press { 0.055 } else { 0.145 }),
        focus: anim(ctx, key.with("f"), focus, 0.12),
    }
}
