use crate::{
    controls::center,
    gpu::{Probe, View},
    inspection::{Inspection, number},
    paint::*,
};
use eframe::egui::*;

#[derive(Default)]
pub(crate) struct Handles {
    // Last painted positions, so hit testing uses the view the user pressed.
    centers: [Option<Pos2>; 2],
    drag: Option<Drag>,
    pub(super) hover: Option<usize>,
}

struct Drag {
    index: usize,
    offset: Vec2,
    last: Pos2,
}

fn handle_rect(pt: Pos2) -> Rect {
    Rect::from_center_size(pt, vec2(22., 22.))
}

fn badge(i: usize, pt: Pos2) -> Pos2 {
    pt + vec2(if i == 0 { -15. } else { 15. }, -16.)
}

impl Handles {
    pub(super) fn drag_index(&self) -> Option<usize> {
        self.drag.as_ref().map(|d| d.index)
    }
    pub(super) fn drag_position(&self) -> Option<Pos2> {
        self.drag.as_ref().map(|drag| drag.last + drag.offset)
    }
    fn nearest(&self, at: Pos2) -> Option<(usize, Pos2)> {
        self.centers
            .iter()
            .enumerate()
            .filter_map(|(i, &p)| {
                let p = p?;
                let tag = badge(i, p);
                (handle_rect(p).contains(at) || handle_rect(tag).contains(at)).then_some((
                    i,
                    p,
                    at.distance_sq(p).min(at.distance_sq(tag)),
                ))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, p, _)| (i, p))
    }

    // Capture on press rather than waiting for egui's orbit threshold. Even
    // a one-pixel adjustment belongs to the endpoint, never a new pair.
    pub(super) fn interact(&mut self, canvas: &Response, shift: bool, probe: &mut Probe) -> bool {
        if self.centers == [None; 2] && self.drag.is_none() {
            self.hover = None;
            return false;
        }
        let ctx = &canvas.ctx;
        let primary = PointerButton::Primary;
        let (press, position, down, release, focused) = ctx.input(|i| {
            let press = i.events.iter().find_map(|event| match event {
                Event::PointerButton {
                    button: PointerButton::Primary,
                    pressed: true,
                    pos,
                    ..
                } => Some(*pos),
                _ => None,
            });
            (
                press,
                i.pointer.interact_pos(),
                i.pointer.button_down(primary),
                i.pointer.button_released(primary),
                i.focused,
            )
        });
        self.hover = None;
        if !focused || (!down && !release) {
            self.drag = None
        }
        if let Some(origin) = press {
            self.drag = None;
            if !shift
                && focused
                && (canvas.is_pointer_button_down_on()
                    || canvas.clicked_by(primary)
                    || canvas.drag_stopped())
                && let Some((index, center)) = self.nearest(origin)
            {
                self.drag = Some(Drag {
                    index,
                    offset: center - origin,
                    last: origin,
                });
            }
        }
        if let Some(drag) = &mut self.drag {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            if let Some(pt) = position
                && pt != drag.last
            {
                drag.last = pt;
                probe.click = Some(pt + drag.offset);
                probe.adjust = Some(drag.index);
            }
            if release || !down {
                self.drag = None;
            }
            return true;
        }
        if canvas.hovered()
            && !canvas.dragged()
            && !down
            && !shift
            && let Some(pt) = position
            && let Some((i, _)) = self.nearest(pt)
        {
            self.hover = Some(i);
        }
        false
    }

    pub(super) fn paint(
        &mut self,
        ui: &Ui,
        r: Rect,
        view: View,
        t: &Inspection,
        visible: [bool; 2],
    ) {
        let p = &ui.painter().with_clip_rect(r);
        let points = t.points.map(|pt| {
            pt.map(|pt| {
                let (xy, _) = view.project(pt);
                r.center() + vec2(xy.x, xy.y)
            })
        });
        self.centers = std::array::from_fn(|i| {
            points[i].filter(|pt| visible[i] && r.contains(*pt) && !locked(ui))
        });
        if self.hover.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if let [Some(a), Some(b)] = points {
            line(p, a, b, BG, 4.);
            line(p, a, b, ACC, 1.7);
        }
        for (i, point) in points.into_iter().enumerate() {
            let Some(pt) = point else { continue };
            if !r.expand(30.).contains(pt) {
                continue;
            }
            let color = if i == 0 { ACC } else { GREEN };
            let tag = badge(i, pt);
            let id = Id::unique(("measurement", i));
            if self.centers[i].is_some() {
                for c in [pt, tag] {
                    crate::pointer::control(handle_rect(c).intersect(r), id);
                }
            }
            let grabbed = self.drag.as_ref().is_some_and(|d| d.index == i);
            let over = self.hover == Some(i) || grabbed;
            let h = anim(
                ui.ctx(),
                id.with("hover"),
                over,
                if over { 0.105 } else { 0.19 },
            );
            let down = anim(ui.ctx(), id.with("press"), grabbed, 0.08);
            let rad = 4. + h * 2.6 - down;
            glow(p, pt, vec2(23., 23.), color, h * 0.45);
            p.circle_filled(pt, rad + 2., BG);
            p.circle_stroke(pt, rad, Stroke::new(1.6, color));
            if visible[i] {
                p.circle_filled(pt, rad - 1., color);
            }
            let tag_radius = 9. + 1.6 * h - down;
            p.circle_filled(tag, tag_radius + 1., BG);
            p.circle_stroke(tag, tag_radius, Stroke::new(1., color));
            if visible[i] {
                p.circle_filled(tag, tag_radius, mix(color, FG, 0.25 * h));
            }
            center(
                p,
                tag,
                if i == 0 { "A" } else { "B" },
                bold(12.),
                if visible[i] { BG } else { color },
            );
        }
    }
}

fn chip(ui: &Ui, r: Rect, id: &str, text: &str, selected: bool, enabled: bool) -> bool {
    let h = hit(ui, r, id, enabled);
    let active = enabled && !locked(ui) && ui.is_enabled();
    h.response
        .widget_info(|| WidgetInfo::selected(Role::Button, active, selected, id));
    let a = anim(ui.ctx(), h.response.id.with("selected"), selected, 0.14);
    let p = ui.painter();
    let b = r.shrink(h.down);
    p.rect_filled(
        b,
        8.,
        mix(mix(rgb(0x1b2331), rgb(0x303e53), h.hover), rgb(0x184254), a),
    );
    border(p, b, 8., mix(mix(LINE, rgb(0x367089), a), ACC, h.focus));
    let ink = if enabled {
        mix(mix(SECOND, FG, h.hover), ACC, a)
    } else {
        rgb(0x5c6b82)
    };
    center(p, b.center(), text, bold(13.), ink);
    let clicked = active && h.response.clicked();
    if clicked {
        ui.ctx().request_repaint()
    }
    clicked
}

fn card(ui: &mut Ui, b: Rect, id: &str, a: f32) -> Ui {
    let mut inner = ui.new_child(UiBuilder::new().id_salt(id).max_rect(b));
    inner.set_opacity(a);
    if !locked(ui) {
        crate::pointer::control(b, inner.scope_id());
        inner.interact(b, inner.scope_id().with("back"), Sense::click_and_drag());
    }
    panel(inner.painter(), b, 15.);
    inner
}

pub(super) fn diameter_guide(ui: &Ui, r: Rect, from: glam::Vec2, to: glam::Vec2, over: bool) {
    let p = &ui.painter().with_clip_rect(r);
    let a = r.center() + vec2(from.x, from.y);
    let b = r.center() + vec2(to.x, to.y);
    let h = anim(ui.ctx(), Id::unique("diameter-hover"), over, 0.11);
    let color = mix(rgb(0x68dfbc), FG, h * 0.5);
    p.extend(Shape::dashed_line(
        &[a, b],
        Stroke::new(1.5, color.gamma_multiply(0.8)),
        5.,
        4.,
    ));
    let rad = 6. + h * 2.;
    glow(p, b, vec2(28., 28.), GREEN, 0.35 + h * 0.3);
    p.circle(b, rad, BG, Stroke::new(1.8, color));
    p.circle_filled(b, 2.5, color);
    let x = if b.x >= a.x { b.x + 15. } else { b.x - 91. };
    let badge = rect(
        x.clamp(r.left() + 4., r.right() - 80.),
        (b.y - 12.).clamp(r.top() + 4., r.bottom() - 28.),
        76.,
        24.,
    );
    p.rect_filled(badge, 8., rgb(0x102c29));
    center(p, badge.center(), "Diameter", bold(12.), color);
}

pub(super) fn guide(p: &Painter, r: Rect, map: &crate::snap::Map, target: crate::snap::Target) {
    let p = &p.with_clip_rect(r);
    let screen = |v: glam::Vec2| r.center() + vec2(v.x, v.y);
    let pt = screen(target.pos);
    if !target.corner {
        // Stroke adjacent facets together. A gap due to occlusion or a
        // section cut must always start a new path.
        let mut runs = map.highlight(target).peekable();
        while let Some([a, mut b]) = runs.next() {
            let mut path = vec![screen(a)];
            while let Some([_, next]) = runs.next_if(|[start, _]| start.distance(b) < 0.001) {
                if b.distance(a) > 0.001 && b.distance(next) > 0.001 {
                    path.push(screen(b));
                }
                b = next;
            }
            if path.len() == 1 && a.distance(b) < 0.001 {
                continue;
            }
            let closed = path.len() >= 3 && a.distance(b) < 0.001;
            if !closed {
                path.push(screen(b));
            }
            let stroke = if closed {
                Shape::closed_line
            } else {
                Shape::line
            };
            p.add(stroke(
                path.clone(),
                Stroke::new(6., ACC.gamma_multiply(0.24)),
            ));
            p.add(stroke(path, Stroke::new(2., ACC)));
        }
    }
    if target.diameter {
        return;
    }
    glow(p, pt, vec2(28., 28.), ACC, 0.5);
    let stroke = Stroke::new(2., ACC);
    if target.corner {
        let b = Rect::from_center_size(pt, vec2(12., 12.));
        p.rect_filled(b, 2., BG);
        p.rect_stroke(b, 2., stroke, StrokeKind::Middle);
    } else {
        p.circle(pt, 6., BG, stroke);
    }
    p.circle_filled(pt, 2., ACC);
    let w = if target.corner { 60. } else { 48. };
    let x = (pt.x + 17.).min(r.right() - w - 4.);
    let y = (pt.y - 37.).max(r.top() + 4.);
    let b = rect(x, y, w, 23.);
    p.rect_filled(b, 7., rgb(0x122633));
    center(
        p,
        b.center(),
        if target.corner { "Corner" } else { "Edge" },
        bold(12.),
        ACC,
    );
}

pub(super) fn panels(ui: &mut Ui, r: Rect, t: &mut Inspection, y: f32, snap_available: bool) {
    let measure = anim(ui.ctx(), Id::unique("surface-card"), t.measuring(), 0.16);
    if measure > 0. && !t.section() {
        let width = (r.width() * 0.25).clamp(144., 184.);
        let b = rect(25., y + 5. * (1. - measure), width, 112.);
        let button_width = (width - 36.) * 0.5;
        let mut inner = card(ui, b, "measure-card", measure);
        if !t.measuring() || locked(ui) {
            inner.disable()
        }
        let p = inner.painter();
        label(
            p,
            b.min + vec2(15., 18.),
            if t.diameter { "Diameter" } else { "Distance" },
            font(12.5),
            SECOND,
        );
        let (caption, ink) = if let Some(d) = t.distance() {
            (format!("{} {}", number(d), t.unit), ACC)
        } else if t.points[0].is_some() {
            ("Pick point B".into(), GREEN)
        } else {
            ("Pick point A".into(), ACC)
        };
        fit(
            p,
            b.min + vec2(15., 43.),
            &caption,
            bold(19.),
            ink,
            width - 30.,
        );
        if chip(
            &inner,
            rect(b.left() + 14., b.top() + 65., button_width, 33.),
            "Snap to edges and corners",
            "Snap",
            t.snap && snap_available,
            snap_available,
        ) {
            t.snap = !t.snap;
        }
        if chip(
            &inner,
            rect(b.center().x + 4., b.top() + 65., button_width, 33.),
            "Clear measurement",
            "Clear",
            false,
            t.points[0].is_some(),
        ) {
            t.clear()
        }
    }
    let a = anim(ui.ctx(), Id::unique("section-card"), t.section(), 0.16);
    if a > 0. && !t.measuring() {
        let side = r.width() >= 930.;
        let b = if side {
            rect(25., y + 5. * (1. - a), 266., 173.)
        } else {
            rect(
                r.center().x - 252.,
                r.bottom() - 169. + 6. * (1. - a),
                504.,
                94.,
            )
        };
        let mut inner = card(ui, b, "section-card", a);
        if locked(ui) || !t.section() {
            inner.disable()
        }
        let old = t.plane;
        let x = b.left();
        let y = b.top();
        label(
            inner.painter(),
            pos2(x + 17., y + 25.),
            "Section",
            bold(14.),
            FG,
        );
        for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            if chip(
                &inner,
                rect(
                    x + (if side { 132. } else { 89. }) + i as f32 * 42.,
                    y + 10.,
                    36.,
                    31.,
                ),
                ["Section X", "Section Y", "Section Z"][i],
                axis,
                i == t.plane.axis,
                t.span[i] > 0.,
            ) {
                t.plane.axis = i;
            }
        }
        if chip(
            &inner,
            if side {
                rect(x + 14., y + 128., 116., 32.)
            } else {
                rect(x + 315., y + 10., 94., 31.)
            },
            "Flip side",
            "Flip side",
            t.plane.flip,
            true,
        ) {
            t.plane.flip = !t.plane.flip;
        }
        if chip(
            &inner,
            if side {
                rect(x + 137., y + 128., 115., 32.)
            } else {
                rect(x + 416., y + 10., 74., 31.)
            },
            "Reset section",
            "Reset",
            false,
            true,
        ) {
            t.reset();
            ui.ctx().request_repaint()
        }
        slider(&mut inner, t, side);
        if old != t.plane || t.goal() != t.plane.fraction {
            t.clear();
            ui.ctx().request_repaint();
        }
    }
}

fn slider(ui: &mut Ui, t: &mut Inspection, side: bool) {
    let b = ui.max_rect();
    let ctx = ui.ctx().clone();
    let id = Id::unique("cut-slider");
    let length = t.span[t.plane.axis];
    let field = rect(b.right() - 131., b.top() + 50., 117., 32.);
    if side {
        label(
            ui.painter(),
            pos2(b.left() + 17., field.center().y),
            "From minimum",
            font(13.),
            SECOND,
        );
    }
    if ui.is_enabled() {
        crate::pointer::control(field, id.with("number"));
    }
    let visuals = &mut ui.style_mut().visuals;
    visuals.override_text_color = Some(ACC);
    for state in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        state.bg_fill = rgb(0x192735);
        state.weak_bg_fill = rgb(0x192735);
        state.bg_stroke = Stroke::NONE;
        state.corner_radius = CornerRadius::same(8);
    }
    visuals.widgets.hovered.weak_bg_fill = rgb(0x23394d);
    visuals.widgets.active.bg_stroke = Stroke::new(1., ACC);
    visuals.extreme_bg_color = rgb(0x152432);
    let mut value = t.offset();
    let input = ui.put(
        field,
        DragValue::new(&mut value)
            .speed(length as f64 / 500.)
            .range(0.0..=length)
            .min_decimals(2)
            .max_decimals(8)
            .custom_formatter(|n, _| number(n as f32))
            .suffix(format!(" {}", t.unit)),
    );
    t.editing = input.has_focus();
    if input.changed() {
        t.stop_travel();
        t.plane.fraction = (value / length).clamp(0., 1.)
    }
    let from = pos2(
        b.left() + 28.,
        if side {
            b.top() + 104.
        } else {
            field.center().y
        },
    );
    let to = pos2(
        if side {
            b.right() - 28.
        } else {
            field.left() - 27.
        },
        from.y,
    );
    let width = to.x - from.x;
    let thumb = from + vec2(t.plane.fraction * width, 0.);
    let target = Rect::from_center_size(thumb, vec2(44., 38.));
    if ui.is_enabled() {
        crate::pointer::control(target, id)
    }
    let response = ui
        .interact(target, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Grab);
    response
        .widget_info(|| WidgetInfo::slider(ui.is_enabled(), t.offset() as f64, "Section offset"));
    if response.clicked() || response.drag_started() {
        response.request_focus();
    }
    if response.drag_started() {
        let offset = ctx.input(|i| i.pointer.press_origin().map_or(0., |p| p.x - thumb.x));
        ctx.data_mut(|d| d.insert_temp(id.with("offset"), offset));
    }
    if ui.is_enabled()
        && (response.dragged() || response.drag_stopped())
        && let Some(pt) = response.interact_pointer_pos()
    {
        let offset = ctx
            .data(|d| d.get_temp::<f32>(id.with("offset")))
            .unwrap_or(0.);
        t.stop_travel();
        t.plane.fraction = ((pt.x - from.x - offset) / width).clamp(0., 1.);
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    }
    if ui.is_enabled() && response.has_focus() {
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::Home) {
            t.travel(0.)
        }
        if key(Key::End) {
            t.travel(1.)
        }
        if key(Key::ArrowLeft) || key(Key::ArrowDown) {
            t.travel((t.goal() - 0.01).max(0.))
        }
        if key(Key::ArrowRight) || key(Key::ArrowUp) {
            t.travel((t.goal() + 0.01).min(1.))
        }
    }
    let p = ui.painter();
    let h = anim(&ctx, id.with("hover"), response.hovered(), 0.13);
    let down = anim(
        &ctx,
        id.with("down"),
        response.is_pointer_button_down_on(),
        0.09,
    );
    let c = from + vec2(t.plane.fraction * width, 0.);
    line(p, from, to, rgb(0x334155), 4.);
    line(p, from, c, ACC, 4.);
    let radius = 7. + 1.6 * h - down;
    glow(p, c, vec2(22., 22.), ACC, 0.16 + 0.36 * h + 0.13 * down);
    p.circle_filled(c + vec2(0., 1.5), radius + 1., BG);
    p.circle_filled(c, radius, ACC);
    p.circle_filled(c - vec2(0., 2.), radius - 2., mix(rgb(0xa9efff), FG, h));
    if response.has_focus() {
        p.circle_stroke(c, radius + 3., Stroke::new(1., ACC));
    }
}

#[test]
fn section_drag_stays_out_of_the_camera() {
    let ctx = Context::default();
    crate::controls::setup(&ctx, true);
    let mut t = Inspection::new(glam::Vec3::splat(40.), 35., "mm");
    t.toggle_section();

    let stage = rect(1., 64., 1118., 672.);
    let frame = |tools: &mut Inspection, events| {
        let mut output = ctx.run_ui(
            RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                crate::pointer::begin(1.);
                let camera = ui.interact(stage, Id::unique("test-canvas"), Sense::click_and_drag());
                panels(ui, stage, tools, 137., true);
                assert!(!camera.clicked() && !camera.dragged());
                crate::pointer::finish();
            },
        );
        output.textures_delta.clear();
    };
    let point = |x| pos2(x, 241.);
    let button = |x, pressed| Event::PointerButton {
        pos: point(x),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(&mut t, vec![]);
    frame(
        &mut t,
        vec![Event::PointerMoved(point(162.)), button(162., true)],
    );
    frame(&mut t, vec![Event::PointerMoved(point(109.5))]);
    assert!((t.offset() - 10.).abs() < 0.01);
    assert_eq!(t.points, [None; 2]);
    frame(
        &mut t,
        vec![Event::PointerMoved(point(30.)), button(30., false)],
    );
    assert_eq!(t.offset(), 0.);
    frame(
        &mut t,
        vec![Event::Key {
            key: Key::End,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    t.advance(0., true);
    assert_eq!(t.offset(), 40.);
    t.reset();
    t.advance(0., true);
    assert_eq!(t.offset(), 20.);
}

#[test]
fn handle_capture_is_precise_and_does_not_steal_orbit() {
    let ctx = Context::default();
    let a = pos2(110., 130.);
    let b = pos2(210., 130.);
    let mut handles = Handles {
        centers: [Some(a), Some(b)],
        ..Default::default()
    };
    let mut frame = |events| {
        let mut result = (false, Probe::default());
        let mut output = ctx.run_ui(
            RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                let canvas = ui.interact(
                    rect(0., 0., 360., 300.),
                    Id::unique("canvas"),
                    Sense::click_and_drag(),
                );
                let mut probe = Probe::default();
                let claimed = handles.interact(&canvas, false, &mut probe);
                result = (claimed, probe);
            },
        );
        output.textures_delta.clear();
        result
    };
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![]);
    for (index, origin, point) in [(0, a + vec2(3., 1.), a), (1, badge(1, b), b)] {
        let (captured, p) = frame(vec![Event::PointerMoved(origin), press(origin, true)]);
        assert!(captured && p.click.is_none());
        let tiny = vec2(1., -1.);
        let (captured, p) = frame(vec![Event::PointerMoved(origin + tiny)]);
        assert!(captured);
        assert_eq!(p.adjust, Some(index));
        assert_eq!(p.click, Some(point + tiny));
        assert!(frame(vec![]).1.click.is_none());
        let end = origin + vec2(45., 23.);
        let (captured, p) = frame(vec![Event::PointerMoved(end), press(end, false)]);
        assert!(captured);
        assert_eq!(p.adjust, Some(index));
        assert_eq!(p.click, Some(point + (end - origin)));
        assert!(!frame(vec![]).0);
    }
    let away = pos2(160., 130.);
    assert!(!frame(vec![Event::PointerMoved(away), press(away, true)]).0);
    assert!(!frame(vec![Event::PointerMoved(a)]).0);
    assert!(!frame(vec![press(a, false)]).0);
    // A tap on a marker consumes the click without starting a third pick.
    let (claimed, p) = frame(vec![
        Event::PointerMoved(a),
        press(a, true),
        press(a, false),
    ]);
    assert!(claimed && p.click.is_none());
}

#[test]
fn passive_motion_inside_a_painted_handle_does_not_wake_the_viewer() {
    use crate::pointer;
    let ctx = Context::default();
    crate::controls::setup(&ctx, true);
    let mut t = Inspection::new(glam::Vec3::splat(1.), 1., "units");
    t.toggle_measure();
    t.add(glam::Vec3::ZERO);
    let mut handles = Handles::default();
    pointer::leave();
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        pointer::begin(1.25);
        handles.paint(
            ui,
            rect(0., 0., 400., 400.),
            View {
                span: 120.,
                ..Default::default()
            },
            &t,
            [true, false],
        );
        pointer::finish();
    });
    output.textures_delta.clear();
    let motion = |x: isize, y: isize| pointer::forward((y << 16) | x, false);
    assert!(motion(250, 250));
    for i in 0..1000 {
        assert!(!motion(240 + i % 21, 250))
    }
    assert!(!motion(231, 230));
    assert!(motion(200, 200));
    pointer::leave();
}
