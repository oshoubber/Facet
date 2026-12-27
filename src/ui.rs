use crate::{App, camera::Pose, controls::*, gpu, model::TYPES, paint::*, shell, windows};
use eframe::egui::*;
use glam::Vec2 as V;
mod inspection;
pub(crate) use inspection::Handles;
use std::{sync::atomic::Ordering::Relaxed, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Shaded,
    Wire,
    Normals,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Files,
    Units,
    Help,
    About,
}
pub struct Dialog {
    page: Page,
    tab_position: f32,
    visible: Page,
    fade: f32,
    alpha: f32,
    closing: bool,
}

fn clear_focus(ctx: &Context) {
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id)
        }
    });
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Dialog {
    fn tabs(&mut self, ui: &Ui, bar: Rect, dt: f32, reduced: bool) {
        let ctx = ui.ctx();
        let p = ui.painter();
        let target = self.page as u8 as f32;
        let step = if reduced { 3. } else { dt / 0.075 };
        self.tab_position += (target - self.tab_position).clamp(-step, step);
        let t = self.tab_position;
        if reduced {
            self.visible = self.page;
            self.fade = 1.;
        } else if self.visible != self.page {
            self.fade = (self.fade - dt / 0.08).max(0.);
            if self.fade == 0. {
                self.visible = self.page;
            }
        } else {
            self.fade = (self.fade + dt / 0.14).min(1.);
        }
        if self.visible != self.page || self.fade < 1. {
            ctx.request_repaint();
        }
        p.rect_filled(bar, 12., rgb(0x0b1019));
        border(p, bar, 12., LINE);
        let inner = bar.shrink(4.);
        let slot = |index: usize| {
            let stops = [0., 0.25, 0.45, 0.78, 1.];
            let edge = |i: usize| inner.left() + inner.width() * stops[i];
            Rect::from_x_y_ranges(edge(index)..=edge(index + 1), inner.y_range())
        };
        let i = (t.floor() as usize).min(2);
        let active = slot(i).lerp_towards(&slot(i + 1), t - i as f32);
        p.rect_filled(active, 9., rgb(0x183547));
        border(p, active, 9., rgb(0x316079));
        for (page, name, ic) in [
            (Page::Files, "File types", Icon::File),
            (Page::Units, "Units", Icon::Measure),
            (Page::Help, "Controls & GPU", Icon::Info),
            (Page::About, "About", Icon::Download),
        ] {
            let area = slot(page as usize);
            let weight = (1. - (t - page as u8 as f32).abs()).max(0.);
            let h = hit(ui, area, name, true);
            let enabled = !self.closing;
            let selected = self.page == page;
            h.response
                .widget_info(|| WidgetInfo::selected(Role::Button, enabled, selected, name));
            p.rect_filled(
                area.shrink(h.down),
                9.,
                C::from_white_alpha((h.hover * 10. + h.down * 8.) as u8),
            );
            if h.focus > 0. {
                border(p, area, 9., ACC.gamma_multiply(h.focus));
            }
            let ink = mix(mix(SECOND, FG, h.hover), ACC, weight);
            let label_width = p.layout_no_wrap(name.into(), bold(14.), ink).size().x;
            let anchor = area.center() - vec2((label_width + 25.) * 0.5, 0.);
            icon(p, anchor + vec2(8., 0.), ic, 17. - h.down, ink);
            label(p, anchor + vec2(25., 0.), name, bold(14.), ink);
            if enabled && h.response.clicked() {
                self.page = page;
            }
        }
        if self.tab_position != target {
            ctx.request_repaint();
        }
    }
}

impl App {
    pub fn show(&mut self, root: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = &root.ctx().clone();
        let (now, focused) = ctx.input(|i| (i.time, i.focused));
        let dt = ((now - self.last) as f32).clamp(0., 0.05);
        self.last = now;
        let r = root.max_rect();
        crate::pointer::begin(ctx.pixels_per_point());
        if focused && !self.was_focused && self.dialog.is_some() {
            self.defaults = windows::defaults();
        }
        self.was_focused = focused;
        let radius = shell::corner_radius(ctx);
        #[cfg(feature = "portable")]
        let (updating, offered) = (self.updates.modal(), self.updates.view.version.is_some());
        #[cfg(not(feature = "portable"))]
        let (updating, offered) = (false, false);
        let blocked = self.dialog.is_some() || self.picker.is_some() || updating;
        shell::set_caption_state(blocked, self.model.is_some(), offered, ctx.zoom_factor());
        let mut ui = root.new_child(UiBuilder::new().max_rect(r).id_salt("base"));
        lock(ctx, blocked);
        ui.painter().rect_filled(r, radius, BG);
        let mut hovering = false;
        if !blocked {
            hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
            if let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()))
            {
                self.load(ctx, path);
            }
            if !ctx.egui_wants_keyboard_input()
                || !self
                    .model
                    .as_ref()
                    .is_some_and(|m| m.tools.section() && m.tools.editing)
            {
                self.keys(ctx, frame, now);
            }
        }
        let stage = rect(1., 64., r.width() - 2., r.height() - 82.);
        if self.model.is_some() {
            self.viewer(&mut ui, stage, now, dt);
        } else {
            self.welcome(&ui, stage, dt);
        }
        self.header(&ui, r.width());
        self.status(&ui, r, now);
        let drag = anim(ctx, Id::unique("drop"), hovering, 0.15);
        if drag > 0. {
            let mut over = ui.new_child(UiBuilder::new().id_salt("drop-layer").max_rect(r));
            over.set_opacity(drag);
            let p = over.painter();
            p.rect_filled(r.shrink(3.), radius, rgb(0x07141e).gamma_multiply(0.91));
            border(p, r.shrink(12.), 15., ACC);
            icon(p, r.center() - vec2(0., 35.), Icon::Folder, 47., ACC);
            center(
                p,
                r.center() + vec2(0., 20.),
                "Release to open",
                bold(25.),
                FG,
            );
        }
        lock(ctx, false);
        #[cfg(feature = "portable")]
        if updating {
            progress_dialog(
                root,
                r,
                &self.updates,
                self.job.is_some() || self.picker.is_some(),
            );
        }
        if !updating && self.dialog.is_some() {
            self.overlay(root, r, dt, radius)
        }
        if crate::pointer::finish() {
            shell::sync_pointer();
        }
        if radius > 0. {
            border(root.painter(), r, radius, rgb(0x303948))
        }
    }

    fn keys(&mut self, ctx: &Context, frame: &mut eframe::Frame, now: f64) {
        let key = |k| ctx.input(|i| i.key_pressed(k));
        let ctrl = ctx.input(|i| i.modifiers.command);
        if key(Key::Escape) {
            if self.job.is_some() {
                self.job = None
            } else if self.alert.is_some() {
                self.alert = None
            } else if !self.model.as_mut().is_some_and(|m| m.tools.escape()) {
                self.camera.stop();
            }
            return;
        }
        if ctrl && key(Key::O) {
            self.browse(ctx);
            return;
        }
        if ctrl && key(Key::Comma) {
            self.open(ctx, Page::Files);
            return;
        }
        if key(Key::F1) {
            self.open(ctx, Page::Help);
            return;
        }
        let Some(active) = &self.model else { return };
        if ctrl && key(Key::W) {
            if let Some(gl) = frame.gl()
                && let Ok(mut pipe) = self.pipeline.lock()
            {
                let _ = pipe.replace(gl, None);
            }
            self.model = None;
            self.job = None;
            self.camera.stop();
            ctx.send_viewport_cmd(ViewportCommand::Title("Facet".into()));
            return;
        }
        if key(Key::F5) {
            self.load(ctx, active.path.clone());
            return;
        }
        if ctrl {
            return;
        }
        if key(Key::S) {
            self.model.as_mut().unwrap().tools.toggle_section()
        }
        if key(Key::M) {
            self.toggle_measure()
        }
        if self.model.as_ref().is_some_and(|m| m.tools.section())
            && ctx.memory(|m| m.has_focus(Id::unique("cut-slider")))
            && [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
                Key::Home,
                Key::End,
            ]
            .into_iter()
            .any(key)
        {
            return;
        }
        if key(Key::G) {
            self.grid = !self.grid
        }
        if key(Key::P) {
            self.perspective = !self.perspective
        }
        if key(Key::W) {
            self.mode = if self.mode == Mode::Wire {
                Mode::Shaded
            } else {
                Mode::Wire
            }
        }
        if key(Key::N) {
            self.mode = if self.mode == Mode::Normals {
                Mode::Shaded
            } else {
                Mode::Normals
            }
        }
        if key(Key::R) {
            self.toggle_spin();
        }
        if key(Key::F) {
            self.fit(now)
        }
        if key(Key::Home) {
            self.camera.go(Pose::default(), now, self.reduced)
        }
        for (axis, k) in [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
        ]
        .into_iter()
        .enumerate()
        {
            if key(k) {
                self.axis(axis, now);
            }
        }
        let step = |a, b| u8::from(key(a)) as f32 - u8::from(key(b)) as f32;
        let delta = V::new(
            step(Key::ArrowLeft, Key::ArrowRight),
            step(Key::ArrowUp, Key::ArrowDown),
        );
        if delta != V::ZERO {
            let mut p = self.camera.pose;
            p.orbit(delta * 0.26);
            self.camera.go(p, now, self.reduced)
        }
        if key(Key::Plus) || key(Key::Equals) || key(Key::Minus) {
            self.camera.stop();
            self.camera
                .pose
                .scale(if key(Key::Minus) { -0.20 } else { 0.20 }, V::ZERO);
        }
    }
    fn toggle_measure(&mut self) {
        self.camera.stop();
        self.model.as_mut().unwrap().tools.toggle_measure();
    }
    fn toggle_spin(&mut self) {
        if self.model.as_ref().is_some_and(|m| m.tools.measuring()) {
            self.toggle_measure();
        }
        self.camera.spin = !self.camera.spin;
    }
    fn fit(&mut self, now: f64) {
        self.camera.go(
            Pose {
                pan: V::ZERO,
                zoom: 1.,
                ..self.camera.pose
            },
            now,
            self.reduced,
        );
    }
    fn axis(&mut self, axis: usize, now: f64) {
        self.camera.go(Pose::axis(axis), now, self.reduced)
    }
    fn open(&mut self, ctx: &Context, page: Page) {
        #[cfg(feature = "portable")]
        {
            self.selected = windows::registered();
        }
        self.defaults = windows::defaults();
        self.alert = None;
        self.dialog = Some(Dialog {
            page,
            tab_position: page as u8 as f32,
            visible: page,
            fade: 1.,
            alpha: 0.,
            closing: false,
        });
        clear_focus(ctx);
        ctx.request_repaint();
    }
    fn header(&mut self, ui: &Ui, w: f32) {
        let ctx = ui.ctx();
        let p = ui.painter();
        p.image(
            self.mark.id(),
            rect(23., 16., 34., 34.),
            rect(0., 0., 1., 1.),
            C::WHITE,
        );
        label(p, pos2(66., 33.), "Facet", bold(24.), FG);
        let open_left = shell::OPEN_LEFT;
        #[cfg(feature = "portable")]
        let open_left = if let Some(v) = &self.updates.view.version {
            if button(
                ui,
                rect(w - shell::OPEN_LEFT + 3., 16., 34., 34.),
                "update-header",
                &format!("Update available · v{v}"),
                Icon::Download,
                Look::Tool(true),
            ) {
                self.updates.send(crate::updater::Action::Install);
            }
            p.circle_filled(pos2(w - shell::OPEN_LEFT + 34., 19.), 3.5, ACC);
            open_left + 46.
        } else {
            open_left
        };
        if let Some(active) = &self.model {
            if w >= 612. {
                line(p, pos2(147., 22.), pos2(147., 44.), LINE, 1.);
                let name = active
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                fit(
                    p,
                    pos2(166., 33.),
                    &name,
                    font(15.),
                    SECOND,
                    w - open_left - 182.,
                );
            }
            if button(
                ui,
                rect(w - open_left, 13., 42., 40.),
                "open-header",
                "Open model  ·  Ctrl+O",
                Icon::Folder,
                Look::Plain,
            ) {
                self.browse(ctx);
            }
        }
        if button(
            ui,
            rect(w - shell::SETTINGS_LEFT, 13., 40., 40.),
            "settings",
            "Settings",
            Icon::Settings,
            Look::Plain,
        ) {
            self.open(ctx, Page::Files)
        }
        line(p, pos2(w - 149., 22.), pos2(w - 149., 44.), LINE, 1.);
        let max = ctx.input(|i| i.viewport().maximized == Some(true));
        if button(
            ui,
            rect(w - 139., 13., 42., 40.),
            "min",
            "Minimize",
            Icon::Minus,
            Look::Plain,
        ) {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if button(
            ui,
            rect(w - 97., 13., 42., 40.),
            "maximize",
            if max { "Restore" } else { "Maximize" },
            if max { Icon::Restore } else { Icon::Max },
            Look::Plain,
        ) {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
        }
        if button(
            ui,
            rect(w - 55., 13., 42., 40.),
            "close",
            "Close",
            Icon::X,
            Look::Close,
        ) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
    fn welcome(&mut self, ui: &Ui, r: Rect, dt: f32) {
        let ctx = ui.ctx();
        let cx = r.center().x;
        let span = (r.height() * 0.215).min(r.width() * 0.235).min(178.);
        let center_y = r.center().y - 99.;
        let mut tilting = false;
        if !self.reduced && !locked(ui) {
            let offset = crate::pointer::dial(pos2(cx, center_y), span * 1.30);
            // The ray through the cursor tilts the real mesh. Ease the
            // response out at the outer ring and leave the dial stationary.
            let fade = 1. - smooth(((offset.length() - 0.72) / 0.28).clamp(0., 1.));
            let target = offset * (0.28 * fade);
            let blend = 1. - (-dt.min(0.025) * 17.).exp();
            self.welcome_tilt = self.welcome_tilt.lerp(target, blend);
            tilting = self.welcome_tilt.distance_squared(target) > 0.000_001;
            if tilting {
                crate::pointer::tilt_pending();
                ctx.request_repaint_after(Duration::from_millis(15));
            } else {
                self.welcome_tilt = target;
            }
        }
        let t = if self.reduced {
            1.
        } else {
            smooth(self.started.elapsed().as_secs_f32() / 0.52)
        };
        if t < 1. {
            ctx.request_repaint()
        }
        let camera = Pose {
            yaw: -0.28 - 0.42 * (1. - t),
            pitch: 1.31,
            zoom: 0.94 + 0.06 * t,
            pan: V::new(0., center_y - r.center().y),
        };
        gpu::paint(
            ui.painter(),
            r,
            &self.pipeline,
            gpu::View {
                hero: true,
                tilt: self.welcome_tilt,
                camera,
                span,
                ..Default::default()
            },
            t >= 1. && !tilting,
            gpu::Probe::default(),
        );
        let y = center_y + span * 1.32 + 28.;
        let p = ui.painter();
        center(
            p,
            pos2(cx, y),
            "Drop a model here",
            bold(if r.height() < 490. { 28. } else { 34. }),
            FG,
        );
        center(
            p,
            pos2(cx, y + 39.),
            "STL   ·   OBJ   ·   GLB   ·   glTF   ·   PLY   ·   OFF   ·   VTK   ·   3MF",
            font(15.),
            SECOND,
        );
        let b = Rect::from_center_size(pos2(cx, y + 103.), vec2(184., 49.));
        if button(
            ui,
            b,
            "open-main",
            "Open model",
            Icon::Folder,
            Look::Primary,
        ) {
            self.browse(ctx);
        }
        if r.bottom() - b.bottom() > 50. {
            center(p, pos2(cx, b.bottom() + 26.), "Ctrl + O", font(13.), QUIET);
        }
    }

    fn viewer(&mut self, ui: &mut Ui, r: Rect, now: f64, dt: f32) {
        let ctx = ui.ctx();
        let compact = r.width() < 612.;
        let anchor = r.center() - vec2(0., if compact { 2. } else { 25. });
        let model = self.model.as_mut().unwrap();
        let measuring = model.tools.measuring();
        let mut probe = gpu::Probe::default();
        let mut cursor = None;
        if locked(ui) || !measuring || model.tools.points[0].is_none() {
            model.handles = Handles::default();
        }
        if !locked(ui) {
            let response = ui.interact(r, ui.make_persistent_id("canvas"), Sense::click_and_drag());
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "3D model"));
            let d = response.drag_delta();
            let shift = ctx.input(|i| i.modifiers.shift);
            if model.handles.interact(&response, shift, &mut probe) {
                self.camera.stop();
            } else {
                if response.dragged() {
                    self.camera.stop();
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                    if response.dragged_by(PointerButton::Secondary)
                        || response.dragged_by(PointerButton::Middle)
                        || shift
                    {
                        self.camera.pose.pan += V::new(d.x, d.y);
                    } else {
                        self.camera.pose.orbit(V::new(d.x, d.y) * 0.007);
                    }
                }
                if measuring && !response.dragged() {
                    if response.hovered() {
                        ctx.set_cursor_icon(CursorIcon::Crosshair);
                        if model.handles.hover.is_none() && !shift {
                            cursor = response.hover_pos()
                        }
                    }
                    if response.clicked_by(PointerButton::Primary) && !shift {
                        probe.click = response.interact_pointer_pos();
                        self.camera.stop();
                    }
                } else if !measuring && response.double_clicked() {
                    self.fit(now)
                }
                if response.hovered()
                    && let Some(pt) = response.hover_pos()
                {
                    let step = ctx.input(|i| i.smooth_scroll_delta.y * 0.004 + i.zoom_delta().ln());
                    if step.abs() > 0.00001 {
                        self.camera.stop();
                        let d = pt - anchor;
                        self.camera.pose.scale(step, V::new(d.x, d.y));
                    }
                }
            }
            if self.camera.advance(now, dt) {
                ctx.request_repaint();
            }
        }
        let m = self.model.as_mut().unwrap();
        let sliding = m.tools.advance(dt, self.reduced);
        if sliding {
            ctx.request_repaint();
        }
        let t = if self.reduced {
            1.
        } else {
            smooth(m.loaded.elapsed().as_secs_f32() / 0.24)
        };
        if t < 1. {
            ctx.request_repaint();
        }
        let mut camera = self.camera.pose;
        camera.pan.y += anchor.y - r.center().y;
        camera.zoom *= 0.955 + 0.045 * t;
        let view = gpu::View {
            camera,
            span: ((r.height() - if compact { 143. } else { 92. }).min(r.width() - 58.) * 0.48)
                .max(30.),
            grid: anim(ctx, Id::unique("grid-fade"), self.grid, 0.22),
            perspective: anim(ctx, Id::unique("projection"), self.perspective, 0.25),
            wire: anim(ctx, Id::unique("wire-fade"), self.mode == Mode::Wire, 0.15),
            normals: anim(
                ctx,
                Id::unique("normals-fade"),
                self.mode == Mode::Normals,
                0.15,
            ),
            hero: false,
            cut: m.tools.clip(),
            tilt: V::ZERO,
        };
        let p = ui.painter();
        let settled = t >= 1.
            && !sliding
            && !self.camera.moving()
            && !ctx.input(|i| i.pointer.any_down() || i.smooth_scroll_delta.y != 0.)
            && [view.grid, view.perspective, view.wire, view.normals]
                .iter()
                .all(|&v| v == 0. || v == 1.);
        let mut visible = [false; 2];
        let mut snap_available = false;
        let mut guides = None;
        let mut diameter = None;
        if let Ok(mut render) = self.pipeline.lock() {
            let size = V::new(r.width(), r.height());
            let (hit, visibility) = render.feedback(view, size);
            snap_available =
                measuring && render.snap_available() && !render.guides_skipped(view, size);
            probe.snap = snap_available && m.tools.snap;
            visible = visibility;
            if measuring && let Some(hit) = hit {
                let pt = hit.point;
                m.tools.place(pt, hit.adjust, hit.target);
                if self.profile.is_some() {
                    eprintln!(
                        "Surface pick {pt:?}, distance {:?} {}",
                        m.tools.distance(),
                        m.tools.unit
                    );
                }
            }
            if probe.snap
                && !locked(ui)
                && let Some(map) = &render.guides
                && map.view == view
                && map.size == size
            {
                crate::pointer::features(r, map.clone());
                let pos = probe.click.or(cursor).or_else(|| m.handles.drag_position());
                let anchor = probe
                    .adjust
                    .or_else(|| m.handles.drag_index())
                    .map(|index| 1 - index)
                    .or_else(|| m.tools.points[1].is_none().then_some(0));
                if let Some(i) = anchor
                    && visible[i]
                    && let (Some(from), Some(group)) = (m.tools.points[i], m.tools.groups[i])
                    && let Some(opposite) = map.opposite(from, group)
                {
                    let pt = r.center() + vec2(opposite.pos.x, opposite.pos.y);
                    let area = Rect::from_center_size(pt, vec2(22., 22.));
                    crate::pointer::control(area, Id::unique("diameter-target"));
                    let over = pos.is_some_and(|p| area.contains(p));
                    diameter = Some((view.project(from).0, opposite, over));
                }
                if let Some(pt) = pos.filter(|pt| r.contains(*pt)) {
                    let delta = pt - r.center();
                    let target = if let Some((_, target, true)) = diameter {
                        Some(target)
                    } else {
                        map.nearest(V::new(delta.x, delta.y))
                    };
                    if let Some(target) = target {
                        if probe.click.is_some() {
                            probe.target = Some(target)
                        }
                        guides = Some((map.clone(), target));
                    }
                }
            }
        }
        gpu::paint(
            p,
            r,
            &self.pipeline,
            view,
            settled,
            gpu::Probe {
                points: m.tools.points,
                ..probe
            },
        );
        if let Some((map, target)) = guides {
            inspection::guide(p, r, &map, target)
        }
        if let Some((from, target, over)) = diameter {
            inspection::diameter_guide(ui, r, from, target.pos, over);
        }
        m.handles.paint(ui, r, view, &m.tools, visible);
        let mut y = r.top() + 25.;
        if r.width() < 612. {
            let name = m.path.file_name().unwrap_or_default().to_string_lossy();
            fit(p, pos2(26., y), &name, bold(14.5), FG, r.width() - 165.);
            y += 22.;
        }
        fit(
            p,
            pos2(26., y),
            &m.size,
            bold(14.),
            SECOND,
            r.width() - 160.,
        );
        label(
            ui.painter(),
            pos2(26., y + 23.),
            &m.triangles,
            font(13.),
            QUIET,
        );
        inspection::panels(ui, r, &mut m.tools, y + 48., snap_available);
        self.axes(ui, pos2(r.right() - 69., r.top() + 66.), now);
        self.toolbar(ui, r, now);
    }
    fn axes(&mut self, ui: &Ui, c: Pos2, now: f64) {
        let p = ui.painter();
        let offsets = axis_offsets(self.camera.pose);
        let axes = [
            (
                rgb(0xff8b9f),
                [("X", "Right  ·  2", 1), ("−X", "Left  ·  5", 4)],
            ),
            (
                rgb(0x6fe5b4),
                [("Y", "Back  ·  4", 3), ("−Y", "Front  ·  1", 0)],
            ),
            (
                rgb(0x85beff),
                [("Z", "Top  ·  3", 2), ("−Z", "Bottom  ·  6", 5)],
            ),
        ];
        for ((tint, _), d) in axes.into_iter().zip(offsets) {
            line(p, c, c + d, tint.gamma_multiply(0.82), 1.7);
            line(p, c, c - d, tint.gamma_multiply(0.23), 1.3);
        }
        // Keep the tooltip below the entire gizmo and hit boxes independent of animation.
        let bounds = Rect::from_center_size(c, vec2(104., 104.));
        let enabled = !locked(ui) && ui.is_enabled();
        for ((tint, ends), d) in axes.into_iter().zip(offsets) {
            for (side, (name, hint, index)) in ends.into_iter().enumerate() {
                let negative = side == 1;
                let at = if negative { c - d } else { c + d };
                let h = hit(ui, Rect::from_center_size(at, vec2(23., 23.)), name, true);
                h.response
                    .widget_info(|| WidgetInfo::labeled(Role::Button, enabled, hint));
                let active = h.hover.max(h.focus);
                let (radius, fill) = if negative {
                    (3. + 9. * active, mix(mix(BG, tint, 0.48), tint, active))
                } else {
                    (10. + 2. * h.hover, mix(tint, FG, h.hover * 0.4))
                };
                let radius = radius - h.down;
                p.circle_filled(at, radius, fill);
                if h.focus > 0. {
                    p.circle_stroke(
                        at,
                        radius + 2.,
                        Stroke::new(1., ACC.gamma_multiply(h.focus)),
                    );
                }
                if negative {
                    let alpha = smooth((active - 0.5) * 2.);
                    if alpha > 0. {
                        center(p, at, name, bold(11.), BG.gamma_multiply(alpha));
                    }
                } else {
                    center(p, at, name, bold(11.5), BG);
                }
                tooltip_at(ui, &h, hint, bounds);
                if h.response.clicked() && enabled {
                    self.axis(index, now);
                }
            }
        }
    }
    fn toolbar(&mut self, ui: &Ui, r: Rect, now: f64) {
        let w = 504.;
        let b = Rect::from_center_size(pos2(r.center().x, r.bottom() - 37.), vec2(w, 58.));
        let p = ui.painter();
        p.rect_filled(b.translate(vec2(0., 5.)), 19., C::from_black_alpha(44));
        panel(p, b, 19.);
        if !locked(ui) {
            ui.interact(b, ui.scope_id().with("toolbar-bg"), Sense::click_and_drag());
        }
        for x in [154., 298., 400.] {
            line(
                p,
                b.min + vec2(x, 16.),
                b.min + vec2(x, 42.),
                rgb(0x2e394c),
                1.,
            );
        }
        let tool = |x, id, label, ic, look| {
            button(
                ui,
                rect(b.left() + x, b.top() + 8., 42., 42.),
                id,
                label,
                ic,
                look,
            )
        };
        for (x, id, title, ic, mode) in [
            (9., "shaded", "Shaded", Icon::Shaded, Mode::Shaded),
            (55., "wire", "Mesh edges  ·  W", Icon::Wire, Mode::Wire),
            (
                101.,
                "normals",
                "Normals  ·  N",
                Icon::Normals,
                Mode::Normals,
            ),
        ] {
            if tool(x, id, title, ic, Look::Tool(self.mode == mode)) {
                self.mode = mode
            }
        }
        if tool(
            161.,
            "grid",
            "Grid  ·  G",
            Icon::Grid,
            Look::Tool(self.grid),
        ) {
            self.grid = !self.grid
        }
        if tool(
            206.,
            "camera",
            "Perspective  ·  P",
            Icon::Camera,
            Look::Tool(self.perspective),
        ) {
            self.perspective = !self.perspective
        }
        if tool(
            251.,
            "spin",
            "Auto-rotate  ·  R",
            if self.camera.spin {
                Icon::Pause
            } else {
                Icon::Spin
            },
            Look::Tool(self.camera.spin),
        ) {
            self.toggle_spin();
        }
        let tools = &mut self.model.as_mut().unwrap().tools;
        if tool(
            307.,
            "section",
            "Section  ·  S",
            Icon::Section,
            Look::Tool(tools.section()),
        ) {
            tools.toggle_section();
        }
        if tool(
            353.,
            "measure",
            "Measure  ·  M",
            Icon::Measure,
            Look::Tool(tools.measuring()),
        ) {
            self.toggle_measure();
        }
        if tool(405., "fit", "Fit model  ·  F", Icon::Fit, Look::Action) {
            self.fit(now)
        }
        if tool(
            452.,
            "reset",
            "Reset view  ·  Home",
            Icon::Reset,
            Look::Action,
        ) {
            self.camera.go(Pose::default(), now, self.reduced)
        }
        if r.width() > 1020. {
            label(
                p,
                pos2(26., b.center().y),
                if self
                    .model
                    .as_ref()
                    .is_some_and(|m| m.tools.points[0].is_some())
                {
                    "Drag A or B to adjust"
                } else {
                    "Drag to orbit    ·    Scroll to zoom"
                },
                font(13.),
                QUIET,
            );
            right(
                p,
                pos2(r.right() - 26., b.center().y),
                &format!("{:.0}%", self.camera.pose.zoom * 100.),
                font(14.),
                SECOND,
            );
        }
    }

    fn status(&mut self, ui: &Ui, r: Rect, now: f64) {
        let p = ui.painter();
        let ctx = ui.ctx();
        if self.dialog.is_some() {
            return;
        }
        let b = Rect::from_center_size(
            pos2(r.center().x, r.top() + 107.),
            vec2((r.width() - 54.).min(490.), 57.),
        );
        if let Some(task) = &self.job {
            panel(p, b, 14.);
            let name = task.path.file_name().unwrap_or_default().to_string_lossy();
            let pct = task.progress.0.load(Relaxed);
            let indicator = if pct > 0 {
                format!("{pct}%")
            } else {
                "Opening".to_string()
            };
            label(
                p,
                b.left_center() + vec2(18., -3.),
                &indicator,
                bold(14.),
                ACC,
            );
            fit(
                p,
                b.left_center() + vec2(96., -3.),
                &name,
                font(14.),
                FG,
                b.width() - 152.,
            );
            let length = b.width() - 34.;
            let track = rect(b.left() + 17., b.bottom() - 12., length, 2.);
            p.rect_filled(track, 1., LINE);
            let u = if pct > 0 { pct as f32 / 100. } else { 0.25 };
            let x = if pct > 0 || self.reduced {
                0.
            } else {
                (0.5 + 0.5 * (now as f32 * 5.).sin()) * 0.75
            };
            p.rect_filled(
                rect(track.left() + length * x, track.top(), length * u, 2.),
                1.,
                ACC,
            );
            if button(
                ui,
                rect(b.right() - 45., b.top() + 6., 36., 36.),
                "cancel",
                "Cancel import",
                Icon::Stop,
                Look::Plain,
            ) {
                self.job = None;
            }
        } else if let Some((msg, start)) = &self.alert {
            let age = (now - *start) as f32;
            if age >= 6. {
                self.alert = None;
                return;
            }
            let mut pp = p.clone();
            if !self.reduced {
                pp.set_opacity(smooth(age / 0.13) * smooth((6. - age) / 0.22));
            }
            panel(&pp, b, 14.);
            icon(&pp, b.left_center() + vec2(26., 0.), Icon::Info, 19., BAD);
            fit(
                &pp,
                b.left_center() + vec2(48., 0.),
                msg,
                font(14.),
                FG,
                b.width() - 98.,
            );
            if button(
                ui,
                rect(b.right() - 45., b.top() + 10., 36., 36.),
                "dismiss",
                "Dismiss error",
                Icon::X,
                Look::Plain,
            ) {
                self.alert = None;
            }
            if !(0.16..5.74).contains(&age) {
                ctx.request_repaint()
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32(5.75 - age));
            }
        }
    }
    fn overlay(&mut self, root: &mut Ui, r: Rect, dt: f32, radius: f32) {
        let ctx = &root.ctx().clone();
        let dialog = self.dialog.as_mut().unwrap();
        let b = Rect::from_center_size(r.center(), vec2((r.width() - 40.).min(495.), 474.));
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let outside = ctx.input(|i| {
            i.pointer.primary_clicked()
                && i.pointer.interact_pos().is_some_and(|pt| !b.contains(pt))
        });
        if escape || outside && dialog.alpha > 0. {
            dialog.closing = true
        }
        if let Some(page) = ctx.input(|i| {
            if i.modifiers.command && i.key_pressed(Key::Comma) {
                Some(Page::Files)
            } else if i.key_pressed(Key::F1) {
                Some(Page::Help)
            } else {
                None
            }
        }) {
            dialog.closing = false;
            dialog.page = page;
        }
        let step = if self.reduced {
            1.
        } else {
            dt / if dialog.closing { 0.14 } else { 0.23 }
        };
        dialog.alpha = (dialog.alpha + if dialog.closing { -step } else { step }).clamp(0., 1.);
        if dialog.closing && dialog.alpha == 0. {
            self.dialog = None;
            clear_focus(ctx);
            self.alert = None;
            ctx.request_repaint();
            return;
        }
        let mut ui = root.new_child(UiBuilder::new().id_salt("modal").max_rect(r));
        ui.set_opacity(smooth(dialog.alpha));
        let p = ui.painter();
        p.rect_filled(r, radius, C::from_black_alpha(169));
        panel(p, b, 22.);
        let x = b.left() + 27.;
        let y = b.top();
        let width = b.width() - 54.;
        lock(ctx, dialog.closing);
        let mut close = button(
            &ui,
            rect(b.right() - 57., y + 17., 37., 37.),
            "modal-x",
            "Dismiss",
            Icon::X,
            Look::Plain,
        );
        label(p, pos2(x, y + 35.), "Settings", bold(23.), FG);
        dialog.tabs(&ui, rect(x, y + 62., width, 44.), dt, self.reduced);
        // Fade the content through the midpoint. Keep pending file choices
        // intact and prevent the outgoing page from accepting clicks.
        let changing = dialog.visible != dialog.page;
        lock(ctx, dialog.closing || changing);
        let mut ui = ui.new_child(UiBuilder::new().id_salt("settings-page").max_rect(b));
        ui.multiply_opacity(smooth(dialog.fade));
        let p = ui.painter();
        if dialog.visible == Page::About {
            #[cfg(feature = "portable")]
            about(&ui, &self.updates, x, y, width);
            #[cfg(not(feature = "portable"))]
            store_about(&ui, x, y, width);
        } else if dialog.visible == Page::Units {
            if let Some(unit) = unit_choices(&ui, x, y, width, self.default_unit) {
                match crate::inspection::save_unit(unit) {
                    Ok(()) => {
                        self.default_unit = unit;
                        if let Some(model) = &mut self.model {
                            model.tools.set_default_unit(unit);
                            model.size = model.tools.dimensions();
                        }
                        self.alert = None;
                    }
                    Err(_) => {
                        self.alert = Some((
                            "Could not save the unit preference.".into(),
                            ctx.input(|i| i.time),
                        ))
                    }
                }
                ctx.request_repaint();
            }
            if let Some((error, _)) = &self.alert {
                fit(p, pos2(x, y + 435.), error, font(13.), BAD, width);
            }
        } else if dialog.visible == Page::Files {
            para(
                p,
                pos2(x, y + 119.),
                if cfg!(not(feature = "portable")) {
                    "Facet appears in Open with for these formats. Choose your defaults in Windows Settings."
                } else {
                    "Choose where Facet appears in Open with. Confirm each default in Windows Settings."
                },
                font(14.),
                SECOND,
                width,
            );
            for (i, t) in TYPES.iter().enumerate() {
                let w = (width - 10.) * 0.5;
                let row = rect(
                    x + (i % 2) as f32 * (w + 10.),
                    y + 166. + (i / 2) as f32 * 48.,
                    w,
                    42.,
                );
                let name = crate::model::NAMES[i];
                #[cfg(feature = "portable")]
                let (indent, ink) = {
                    let h = hit(&ui, row, t, true);
                    let value = &mut self.selected[i];
                    h.response.widget_info(|| {
                        WidgetInfo::selected(
                            Role::CheckBox,
                            !dialog.closing && !changing,
                            *value,
                            format!("{t} {name}"),
                        )
                    });
                    if h.response.clicked() && !dialog.closing && !changing {
                        *value = !*value;
                        self.alert = None;
                    }
                    let on = anim(ctx, h.response.id.with("selected"), *value, 0.16);
                    let fill = mix(
                        mix(rgb(0x191f2c), rgb(0x162c39), on),
                        rgb(0x23394c),
                        h.hover * 0.52,
                    );
                    let row = row.shrink(0.9 * h.down);
                    p.rect_filled(row, 11., fill);
                    border(p, row, 11., mix(mix(LINE, rgb(0x38637b), on), ACC, h.focus));
                    let check =
                        Rect::from_center_size(row.left_center() + vec2(23., 0.), vec2(18., 18.));
                    p.rect_filled(check, 5., mix(rgb(0x0c101a), ACC, on));
                    border(p, check, 5., mix(QUIET, ACC, on.max(h.hover)));
                    icon(p, check.center(), Icon::Check, 14., BG.gamma_multiply(on));
                    (47., mix(FG, ACC, on))
                };
                #[cfg(not(feature = "portable"))]
                let (indent, ink) = {
                    p.rect_filled(row, 11., rgb(0x191f2c));
                    border(p, row, 11., LINE);
                    icon(
                        p,
                        row.left_center() + vec2(22., 0.),
                        if self.defaults[i] {
                            Icon::Check
                        } else {
                            Icon::File
                        },
                        18.,
                        if self.defaults[i] { GREEN } else { QUIET },
                    );
                    (43., ACC)
                };
                label(
                    p,
                    row.left_center() + vec2(indent, 0.),
                    &if *t == "gltf" {
                        "glTF".into()
                    } else {
                        t.to_ascii_uppercase()
                    },
                    bold(14.5),
                    ink,
                );
                if self.defaults[i] {
                    right(
                        p,
                        row.right_center() - vec2(16., 0.),
                        "Default",
                        bold(13.),
                        GREEN,
                    );
                } else {
                    let short = match *t {
                        "stl" => "Mesh",
                        "off" => "Polygon",
                        "ply" => "Scan",
                        _ => name,
                    };
                    right(
                        p,
                        row.right_center() - vec2(15., 0.),
                        short,
                        font(13.),
                        SECOND,
                    );
                }
            }
            if let Some((error, _)) = &self.alert {
                fit(p, pos2(x, y + 373.), error, font(13.), BAD, width);
            } else {
                label(
                    p,
                    pos2(x, y + 373.),
                    if cfg!(not(feature = "portable")) {
                        "Search Default apps by extension, such as .stl."
                    } else {
                        "Keep Facet.exe in place after registering."
                    },
                    font(13.),
                    QUIET,
                );
            }
            if button(
                &ui,
                rect(x, y + 402., 99., 45.),
                "cancel-types",
                if cfg!(not(feature = "portable")) {
                    "Close"
                } else {
                    "Cancel"
                },
                Icon::X,
                Look::Secondary,
            ) {
                close = true;
            }
            if button(
                &ui,
                rect(b.right() - 272., y + 402., 245., 45.),
                "apply-types",
                if cfg!(not(feature = "portable")) {
                    "Open Default apps"
                } else {
                    "Save and open Settings"
                },
                Icon::Arrow,
                Look::Primary,
            ) {
                #[cfg(feature = "portable")]
                let result = windows::save(self.selected);
                #[cfg(not(feature = "portable"))]
                let result = windows::open_defaults();
                match result {
                    Ok(()) => {
                        self.defaults = windows::defaults();
                        self.alert = None;
                    }
                    Err(e) => self.alert = Some((e, ctx.input(|i| i.time))),
                }
            }
        } else {
            for (i, (action, shortcut)) in [
                (
                    "Open  /  reload  /  close model",
                    "Ctrl+O   /   F5   /   Ctrl+W",
                ),
                ("Orbit", "Drag or arrow keys"),
                ("Pan", "Right or middle drag"),
                ("Zoom", "Scroll or + / –"),
                ("Fit  /  reset", "Double-click or F   /   Home"),
                (
                    "Front, right, top  /  opposites",
                    "1   2   3    /    4   5   6",
                ),
                ("Mesh edges  /  normals", "W   /   N"),
                ("Grid  /  perspective  /  rotate", "G   /   P   /   R"),
                ("Section  /  measure  /  cancel", "S   /   M   /   Esc"),
                ("Settings  /  controls", "Ctrl+,   /   F1"),
            ]
            .iter()
            .enumerate()
            {
                let cy = y + 131. + i as f32 * 26.5;
                label(p, pos2(x, cy), action, font(14.), SECOND);
                right(p, pos2(b.right() - 27., cy), shortcut, bold(14.), FG);
            }
            line(p, pos2(x, y + 387.), pos2(x + width, y + 387.), LINE, 1.);
            fit(p, pos2(x, y + 414.), &self.gpu, bold(15.), ACC, width);
            fit(
                p,
                pos2(x, y + 440.),
                &format!(
                    "OpenGL {}   ·   Facet {}",
                    self.version,
                    env!("CARGO_PKG_VERSION")
                ),
                font(13.),
                QUIET,
                width,
            );
        }
        lock(ctx, false);
        dialog.closing |= close;
        if dialog.closing || dialog.alpha < 1. {
            ctx.request_repaint();
        }
    }
}

fn unit_choices(ui: &Ui, x: f32, y: f32, width: f32, current: &str) -> Option<&'static str> {
    let p = ui.painter();
    label(p, pos2(x, y + 139.), "Default units", bold(18.), FG);
    para(
        p,
        pos2(x, y + 160.),
        "Choose how to label measurements in files without units, such as STL. This won’t rescale the model.",
        font(14.),
        SECOND,
        width,
    );
    let mut choice = None;
    let w = (width - 10.) * 0.5;
    for (i, (name, suffix)) in crate::inspection::UNITS.into_iter().enumerate() {
        let area = rect(
            x + (i % 2) as f32 * (w + 10.),
            y + 217. + (i / 2) as f32 * 55.,
            w,
            46.,
        );
        let selected = current == suffix;
        let h = hit(ui, area, name, true);
        let enabled = !locked(ui);
        h.response
            .widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, name));
        let on = anim(ui.ctx(), h.response.id.with("selected"), selected, 0.15);
        let r = area.shrink(h.down);
        let accent = mix(SECOND, ACC, on);
        let bg = mix(rgb(0x191f2c), rgb(0x162f3d), on);
        p.rect_filled(r, 11., mix(bg, rgb(0x244054), h.hover * 0.5));
        border(p, r, 11., mix(mix(LINE, rgb(0x367089), on), ACC, h.focus));
        let dot = r.left_center() + vec2(21., 0.);
        p.circle_stroke(dot, 7., Stroke::new(1.5, mix(QUIET, ACC, on.max(h.hover))));
        if on > 0. {
            p.circle_filled(dot, 3.7 * on, ACC);
        }
        label(
            p,
            r.left_center() + vec2(39., 0.),
            name,
            bold(14.),
            mix(FG, ACC, on),
        );
        right(
            p,
            r.right_center() - vec2(15., 0.),
            suffix,
            font(14.),
            accent,
        );
        if enabled && h.response.clicked() && !selected {
            choice = Some(suffix)
        }
    }
    line(p, pos2(x, y + 392.), pos2(x + width, y + 392.), LINE, 1.);
    label(
        p,
        pos2(x, y + 414.),
        "3MF uses millimeters. GLB and glTF use meters.",
        font(13.),
        SECOND,
    );
    choice
}

// Separate projected ends in opposite pairs. At exact alignment the hidden
// axis sits diagonally between the two visible axes.
fn axis_offsets(pose: Pose) -> [Vec2; 3] {
    let basis = pose.matrix();
    let mut offsets = [basis.x_axis, basis.y_axis, basis.z_axis].map(|v| vec2(v.x, -v.y) * 37.);
    for d in &mut offsets {
        if d.length_sq() < 0.001 {
            *d = vec2(10., -10.);
        } else if d.length() < 13. {
            *d = d.normalized() * 13.;
        }
    }
    for (i, j) in [(0, 1), (1, 2), (0, 2)] {
        let sign = if offsets[i].dot(offsets[j]) < 0. {
            -1.
        } else {
            1.
        };
        let delta = offsets[i] - offsets[j] * sign;
        let distance = delta.length();
        if distance < 25. {
            let direction = if distance < 0.01 {
                offsets[i].rot90().normalized()
            } else {
                delta / distance
            };
            let shift = direction * ((25. - distance) * 0.5);
            offsets[i] += shift;
            offsets[j] -= shift * sign;
        }
    }
    offsets
}

#[test]
fn axis_controls_stay_reachable() {
    for yaw in 0..72 {
        for pitch in -18..=18 {
            let step = std::f32::consts::PI / 36.;
            let offsets = axis_offsets(Pose {
                yaw: yaw as f32 * step,
                pitch: pitch as f32 * step,
                ..Pose::default()
            });
            let ends = offsets
                .into_iter()
                .flat_map(|d| [d, -d])
                .collect::<Vec<_>>();
            for (i, a) in ends.iter().enumerate() {
                assert!(a.length() < 54.);
                for b in &ends[..i] {
                    assert!((*a - *b).length() > 22., "{yaw} {pitch} {a:?} {b:?}");
                }
            }
        }
    }
}

#[cfg(not(feature = "portable"))]
fn store_about(ui: &Ui, x: f32, y: f32, w: f32) {
    let p = ui.painter();
    label(p, pos2(x, y + 144.), "Facet", bold(21.), FG);
    right(
        p,
        pos2(x + w, y + 144.),
        concat!("v", env!("CARGO_PKG_VERSION")),
        bold(15.),
        ACC,
    );
    line(p, pos2(x, y + 171.), pos2(x + w, y + 171.), LINE, 1.);
    for (offset, title, text) in [
        (
            202.,
            "Microsoft Store edition",
            "Updates are managed by the Microsoft Store. Open Library in the Store to check for new versions.",
        ),
        (
            311.,
            "Your privacy",
            "Facet reads models and textures locally. It does not upload your files, collect analytics or require a Facet account.",
        ),
    ] {
        label(p, pos2(x, y + offset), title, bold(16.), FG);
        para(p, pos2(x, y + offset + 18.), text, font(14.), SECOND, w);
    }
    label(p, pos2(x, y + 429.), "Almantix", bold(14.), ACC);
}

#[cfg(feature = "portable")]
fn about(ui: &Ui, client: &crate::updater::Client, x: f32, y: f32, w: f32) {
    use crate::updater::{Action, Phase};
    let p = ui.painter();
    let view = &client.view;
    label(p, pos2(x, y + 144.), "About Facet", bold(21.), FG);
    right(
        p,
        pos2(x + w, y + 144.),
        concat!("v", env!("CARGO_PKG_VERSION")),
        bold(15.),
        ACC,
    );
    line(p, pos2(x, y + 171.), pos2(x + w, y + 171.), LINE, 1.);
    let row = rect(x, y + 186., w, 42.);
    let h = hit(ui, row, "automatic-update", true);
    let enabled = !locked(ui);
    let name = "Check for updates daily";
    h.response
        .widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, view.automatic, name));
    label(p, row.left_center(), name, font(15.), mix(FG, ACC, h.hover));
    let t = anim(ui.ctx(), h.response.id.with("auto"), view.automatic, 0.16);
    let toggle = rect(row.right() - 44., row.center().y - 12., 44., 24.);
    p.rect_filled(toggle, 12., mix(mix(LINE, QUIET, h.hover * 0.5), ACC, t));
    p.circle_filled(
        toggle.left_center() + vec2(12. + 20. * t, 0.),
        8. - h.down,
        mix(FG, BG, t),
    );
    if h.focus > 0. {
        border(p, toggle.expand(3.), 15., ACC.gamma_multiply(h.focus));
    }
    if h.response.clicked() && enabled {
        client.send(Action::Auto(!view.automatic));
    }
    para(
        p,
        pos2(x, y + 232.),
        "Facet checks GitHub in the background. You choose when to install and restart.",
        font(14.),
        SECOND,
        w,
    );
    let offered = view.version.as_ref();
    let (message, color) = match &view.phase {
        Phase::CheckFailed(e) => (e.clone(), BAD),
        Phase::Checking => ("Checking GitHub…".into(), SECOND),
        _ if offered.is_some() => ("Your model will reopen after the update.".into(), ACC),
        Phase::Current => ("You’re up to date.".into(), GREEN),
        _ => ("Updates are verified before installation.".into(), SECOND),
    };
    fit(p, pos2(x, y + 315.), &message, font(14.), color, w);
    if button(
        ui,
        rect(x, y + 346., w, 44.),
        "check-updates",
        "Check for updates",
        Icon::Reset,
        Look::Secondary,
    ) && view.phase != Phase::Checking
    {
        client.send(Action::Check);
    }
    if let Some(version) = offered
        && button(
            ui,
            rect(x, y + 402., w, 44.),
            "install-update",
            &format!("Update available · v{version}"),
            Icon::Download,
            Look::Primary,
        )
    {
        client.send(Action::Install);
    }
}

#[cfg(feature = "portable")]
fn progress_dialog(ui: &Ui, r: Rect, client: &crate::updater::Client, waiting: bool) {
    use crate::updater::{Action, Phase};
    let p = ui.painter();
    let b = Rect::from_center_size(r.center(), vec2(448., 218.));
    p.rect_filled(r, 0., C::from_black_alpha(175));
    panel(p, b, 20.);
    let x = b.left() + 25.;
    let y = b.top();
    let w = b.width() - 50.;
    if let Phase::Failed(reason) = &client.view.phase {
        label(p, pos2(x, y + 36.), "Update paused", bold(21.), FG);
        para(p, pos2(x, y + 65.), reason, font(14.), SECOND, w);
        if button(
            ui,
            rect(x, y + 151., 138., 42.),
            "dismiss-update",
            "Dismiss",
            Icon::X,
            Look::Secondary,
        ) || ui.input(|i| i.key_pressed(Key::Escape))
        {
            client.send(Action::Dismiss);
        }
        if button(
            ui,
            rect(b.right() - 166., y + 151., 141., 42.),
            "retry-update",
            "Retry",
            Icon::Download,
            Look::Primary,
        ) {
            client.send(Action::Install);
        }
        return;
    }
    let (title, t) = match client.view.phase {
        Phase::Downloading(n, total) if total > 0 => (
            format!("Downloading  ·  {}%", n * 100 / total),
            n as f32 / total as f32,
        ),
        Phase::Downloading(..) => ("Preparing download…".into(), 0.),
        Phase::Verifying => ("Verifying…".into(), 1.),
        Phase::Installing => ("Installing…".into(), 1.),
        _ if waiting => ("Waiting for the model to finish…".into(), 1.),
        _ => ("Restarting…".into(), 1.),
    };
    label(p, pos2(x, y + 41.), "Updating Facet", bold(22.), FG);
    label(p, pos2(x, y + 87.), &title, font(15.), ACC);
    p.rect_filled(rect(x, y + 112., w, 5.), 3., LINE);
    if t > 0. {
        p.rect_filled(rect(x, y + 112., w * t, 5.), 3., ACC);
    }
    para(
        p,
        pos2(x, y + 143.),
        "Facet will restart automatically and reopen your current model.",
        font(14.),
        SECOND,
        w,
    );
}
