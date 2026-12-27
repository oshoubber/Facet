use crate::paint::*;
use eframe::egui::*;

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Icon {
    Section,
    Measure,
    Download,
    Folder,
    File,
    Info,
    Settings,
    Minus,
    Max,
    Restore,
    X,
    Check,
    Arrow,
    Grid,
    Shaded,
    Wire,
    Normals,
    Spin,
    Pause,
    Fit,
    Camera,
    Reset,
    Stop,
}

pub fn icon(p: &Painter, c: Pos2, kind: Icon, size: f32, color: C) {
    let k = size / 24.;
    let at = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * k;
    let stroke = Stroke::new((1.9 * k).clamp(1.24, 2.2), color);
    let path = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let l = |x, y, a, b| {
        p.line_segment([at(x, y), at(a, b)], stroke);
    };
    let rect = |x, y, w, h, r: f32| {
        p.rect_stroke(
            Rect::from_min_size(at(x, y), vec2(w, h) * k),
            r * k,
            stroke,
            StrokeKind::Middle,
        );
    };
    let ring = |x, y, r| {
        p.circle_stroke(at(x, y), r * k, stroke);
    };
    match kind {
        Icon::Section => {
            path(&[(5., 10.), (5., 6.), (12., 2.), (19., 6.), (19., 10.)]);
            path(&[(5., 15.), (5., 18.), (12., 22.), (19., 18.), (19., 15.)]);
            path(&[(2., 12.), (12., 7.), (22., 12.), (12., 17.), (2., 12.)]);
        }
        Icon::Measure => {
            path(&[(2., 16.), (16., 2.), (22., 8.), (8., 22.), (2., 16.)]);
            for i in [6., 10., 14.] {
                let s = if i == 10. { 3.5 } else { 2. };
                l(i, 18. - i, i + s, 18. - i + s);
            }
        }
        Icon::Download => {
            l(12., 2., 12., 15.);
            path(&[(6., 10.), (12., 16.), (18., 10.)]);
            path(&[(3., 16.), (3., 21.), (21., 21.), (21., 16.)]);
        }
        Icon::Folder => {
            path(&[
                (3., 19.),
                (2., 5.),
                (9., 5.),
                (11., 7.),
                (20., 7.),
                (20., 10.),
            ]);
            path(&[(3., 19.), (6., 10.), (22., 10.), (19., 19.), (3., 19.)]);
        }
        Icon::File => {
            path(&[
                (14., 2.),
                (5., 2.),
                (5., 22.),
                (19., 22.),
                (19., 7.),
                (14., 2.),
                (14., 7.),
                (19., 7.),
            ]);
            path(&[(8., 14.), (11., 17.), (16., 11.)]);
        }
        Icon::Settings => gear(p, c, size, color, 0.),
        Icon::Info => {
            ring(12., 12., 9.4);
            p.circle_filled(at(12., 7.6), 1.23 * k, color);
            l(12., 11., 12., 17.);
        }
        Icon::Minus => l(3., 12., 21., 12.),
        Icon::Max => rect(4., 4., 16., 16., 1.4),
        Icon::Restore => {
            rect(4., 8., 12., 12., 1.);
            path(&[(8., 8.), (8., 4.), (20., 4.), (20., 16.), (16., 16.)]);
        }
        Icon::X => {
            l(4., 4., 20., 20.);
            l(20., 4., 4., 20.);
        }
        Icon::Check => path(&[(3., 12.), (9., 18.), (21., 5.)]),
        Icon::Arrow => {
            path(&[(8., 5.), (19., 5.), (19., 16.)]);
            l(5., 19., 19., 5.);
        }
        Icon::Grid => {
            rect(3., 3., 18., 18., 2.);
            for a in [9., 15.] {
                l(a, 3., a, 21.);
                l(3., a, 21., a);
            }
        }
        Icon::Shaded => {
            ring(12., 12., 9.5);
            let pts = (0..=24)
                .map(|j| {
                    let t = j as f32 / 24. * std::f32::consts::PI;
                    at(12. + 7.7 * t.cos(), 12. + 7.7 * t.sin())
                })
                .collect();
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Wire => {
            path(&[
                (12., 2.),
                (21., 7.),
                (21., 17.),
                (12., 22.),
                (3., 17.),
                (3., 7.),
                (12., 2.),
                (12., 12.),
                (3., 17.),
            ]);
            path(&[(3., 7.), (12., 12.), (21., 7.)]);
            l(12., 12., 12., 22.);
            l(12., 12., 21., 17.);
        }
        Icon::Normals => {
            for (x, y) in [(12., 7.), (7., 16.), (17., 16.)] {
                ring(x, y, 5.);
            }
        }
        Icon::Spin => {
            // End the orbit horizontally at the arrow tip, leaving the left side open.
            let tip = at(10., 7.5);
            let mut orbit = Vec::with_capacity(38);
            for i in 0..=36 {
                let t = i as f32 * std::f32::consts::PI / 24.;
                orbit.push(at(12. - 9.5 * t.cos(), 13.25 + 5.75 * t.sin()));
            }
            orbit.push(tip);
            p.add(Shape::line(orbit, stroke));
            p.add(Shape::line(vec![at(14., 3.5), tip, at(14., 11.5)], stroke));
        }
        Icon::Pause => {
            for x in [6., 14.] {
                p.rect_filled(Rect::from_min_size(at(x, 4.), vec2(4., 16.) * k), 1., color);
            }
        }
        Icon::Fit => {
            for (x, y) in [(1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] {
                path(&[
                    (12. + 4. * x, 12. + 9. * y),
                    (12. + 9. * x, 12. + 9. * y),
                    (12. + 9. * x, 12. + 4. * y),
                ]);
            }
            ring(12., 12., 3.6);
        }
        Icon::Camera => {
            // Three visible faces with one shared center and aligned vertices.
            p.add(Shape::closed_line(
                vec![
                    at(12., 2.),
                    at(21., 7.),
                    at(21., 17.),
                    at(12., 22.),
                    at(3., 17.),
                    at(3., 7.),
                ],
                stroke,
            ));
            path(&[(3., 7.), (12., 12.), (21., 7.)]);
            l(12., 12., 12., 22.);
        }
        Icon::Reset => {
            let pts = (0..=32)
                .map(|j| {
                    let t = -2.8 + j as f32 * 0.166;
                    at(12. + 9. * t.cos(), 12. + 9. * t.sin())
                })
                .collect();
            p.add(Shape::line(pts, stroke));
            path(&[(3., 3.), (3., 10.), (10., 10.)]);
        }
        Icon::Stop => rect(5., 5., 14., 14., 2.),
    }
}
fn gear(p: &Painter, center: Pos2, size: f32, color: C, turn: f32) {
    let scale = size / 24.;
    let stroke = Stroke::new(1.85 * scale, color);
    let mut outline = Vec::with_capacity(32);
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::FRAC_PI_4 + turn;
        for (offset, r) in [(-0.24, 7.8), (-0.14, 10.2), (0.14, 10.2), (0.24, 7.8)] {
            outline.push(center + Vec2::angled(angle + offset) * (r * scale));
        }
    }
    p.add(Shape::closed_line(outline, stroke));
    p.circle_stroke(center, 3.15 * scale, stroke);
}

#[derive(Copy, Clone, PartialEq)]
pub enum Look {
    Primary,
    Secondary,
    Plain,
    Close,
    Tool(bool),
    Action,
}
pub fn button(ui: &Ui, r: Rect, id: &str, name: &str, ic: Icon, look: Look) -> bool {
    let h = hit(ui, r, id, true);
    let p = ui.painter();
    let (k, d) = (h.hover, h.down);
    let key = h.response.id;
    let enabled = !locked(ui) && ui.is_enabled();
    h.response.widget_info(|| {
        if let Look::Tool(selected) = look {
            WidgetInfo::selected(Role::Button, enabled, selected, name)
        } else {
            WidgetInfo::labeled(Role::Button, enabled, name)
        }
    });
    let active = anim(
        ui.ctx(),
        key.with("active"),
        matches!(look, Look::Tool(true)),
        0.19,
    );
    let primary = look == Look::Primary;
    let (fill, rim, ink, radius) = match look {
        Look::Primary => {
            glow(
                p,
                r.center() + vec2(0., 6.),
                r.size() * vec2(1.0, 1.58),
                rgb(0x23c5ff),
                0.15 + 0.14 * k - 0.08 * d,
            );
            (
                mix(mix(ACC, rgb(0xaaf2ff), k), rgb(0x49b8dd), d),
                C::TRANSPARENT,
                rgb(0x041724),
                14.,
            )
        }
        Look::Secondary => (
            mix(mix(rgb(0x171f2d), rgb(0x233347), k), BG, d),
            mix(rgb(0x304059), rgb(0x618296), k),
            mix(rgb(0xd7e2f5), FG, k),
            11.,
        ),
        Look::Close => (
            rgb(0xc63849).gamma_multiply(k * (1. - 0.21 * d)),
            C::TRANSPARENT,
            mix(SECOND, FG, k),
            10.,
        ),
        _ => {
            let fill = C::from_white_alpha((k * 18. + d * 10.) as u8);
            (
                mix(fill, mix(rgb(0x173748), rgb(0x23516a), k), active),
                mix(C::TRANSPARENT, rgb(0x316079), active),
                mix(mix(SECOND, FG, k), ACC, active),
                11.,
            )
        }
    };
    let b = r.shrink(1.15 * d);
    let radius = if id == "update-header" { 17. } else { radius };
    p.rect_filled(b, radius, fill);
    if rim != C::TRANSPARENT {
        border(p, b, radius, rim);
    }
    if h.focus > 0. {
        border(p, r.expand(2.), radius + 2., ACC.gamma_multiply(h.focus));
    }
    if primary || look == Look::Secondary {
        let f = bold(if primary { 16. } else { 14. });
        let text = p.layout_no_wrap(name.to_owned(), f.clone(), ink).size().x;
        let x = r.center().x - (text + 30.) * 0.5;
        icon(
            p,
            pos2(x + 10., r.center().y),
            ic,
            if primary { 21. } else { 18. },
            ink,
        );
        label(p, pos2(x + 30., r.center().y), name, f, ink);
    } else {
        let size = if matches!(look, Look::Tool(_) | Look::Action) {
            21.
        } else if matches!(ic, Icon::Settings | Icon::Folder) {
            20.
        } else {
            16.
        };
        let size = size + k * 0.7 - d * 1.4;
        if ic == Icon::Settings {
            gear(p, r.center(), size, ink, 0.28 * k - 0.1 * d);
        } else {
            icon(p, r.center(), ic, size, ink);
        }
        if matches!(look, Look::Tool(_) | Look::Action)
            || matches!(ic, Icon::Settings | Icon::Folder)
        {
            tooltip(ui, &h, name);
        }
    }
    let click = enabled && h.response.clicked();
    if click {
        ui.ctx().request_repaint();
    }
    click
}

pub fn tooltip(ui: &Ui, h: &Hit, name: &str) {
    tooltip_at(ui, h, name, h.response.rect);
}

pub fn tooltip_at(ui: &Ui, h: &Hit, name: &str, r: Rect) {
    let ctx = ui.ctx();
    let a = anim(
        ctx,
        h.response.id.with("tip"),
        (h.response.hovered() || h.response.has_focus()) && !locked(ui) && h.down == 0.,
        0.16,
    );
    if a < 0.01 {
        return;
    }
    let mut p = ctx.layer_painter(LayerId::new(Order::Tooltip, h.response.id));
    p.set_opacity(a);
    let w = p.layout_no_wrap(name.into(), font(13.), FG).size().x + 24.;
    let cy = if r.center().y < ui.max_rect().center().y {
        r.bottom() + 26.
    } else {
        r.top() - 26.
    };
    let cx = r
        .center()
        .x
        .clamp(w * 0.5 + 14., ui.max_rect().right() - w * 0.5 - 14.);
    let b = Rect::from_center_size(pos2(cx, cy), vec2(w, 33.));
    p.rect_filled(b, 9., rgb(0x1a2231));
    border(&p, b, 9., rgb(0x334459));
    center(&p, b.center(), name, font(13.), FG);
}

pub fn center(p: &Painter, at: Pos2, s: &str, f: FontId, c: C) {
    p.text(at, Align2::CENTER_CENTER, s, f, c);
}
pub fn setup(ctx: &Context, reduced: bool) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("DM Sans", include_bytes!("../assets/sans.ttf").as_slice()),
        (
            "DM Sans Strong",
            include_bytes!("../assets/strong.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
    }
    let fallback = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    fallback.insert(0, "DM Sans".into());
    let mut strong = fallback.clone();
    strong.insert(0, "DM Sans Strong".into());
    fonts
        .families
        .insert(FontFamily::Name("Strong".into()), strong);
    ctx.set_fonts(fonts);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.set_theme(Theme::Dark);
    ctx.global_style_mut(|s| {
        s.visuals = Visuals::dark();
        // Keep small DM Sans strokes from looking too heavy on the dark background.
        s.visuals.text_options.color_transfer_function =
            epaint::FontColorTransferFunction::Gamma(0.78);
        s.interaction.interact_radius = 0.;
        s.animation_time = if reduced { 0. } else { 0.14 };
        s.visuals.panel_fill = BG;
    });
}
