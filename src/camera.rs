use glam::{Mat3, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: Vec2,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            yaw: 0.64,
            pitch: 0.48,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}
impl Pose {
    pub fn axis(index: usize) -> Self {
        // Front is viewed from -Y. Keep the original 1/2/3 shortcuts.
        let (yaw, pitch) = [
            (0., 0.),
            (FRAC_PI_2, 0.),
            (0., FRAC_PI_2),
            (PI, 0.),
            (-FRAC_PI_2, 0.),
            (0., -FRAC_PI_2),
        ][index];
        Self {
            yaw,
            pitch,
            ..Self::default()
        }
    }
    pub fn matrix(self) -> Mat3 {
        let (s, c) = self.yaw.sin_cos();
        let (u, v) = self.pitch.sin_cos();
        let right = Vec3::new(c, s, 0.);
        let eye = Vec3::new(s * v, -c * v, u);
        Mat3::from_cols(right, eye.cross(right), eye).transpose()
    }
    pub fn orbit(&mut self, by: Vec2) {
        self.yaw = (self.yaw - by.x).rem_euclid(TAU);
        self.pitch = (self.pitch + by.y).clamp(-FRAC_PI_2, FRAC_PI_2);
    }
    pub fn scale(&mut self, steps: f32, anchor: Vec2) {
        let old = self.zoom;
        self.zoom = (old * steps.exp()).clamp(0.04, 250.);
        self.pan = anchor + (self.pan - anchor) * (self.zoom / old);
    }
}

#[derive(Default)]
pub struct Camera {
    pub pose: Pose,
    flight: Option<(Pose, Pose, f64)>,
    pub spin: bool,
}
impl Camera {
    pub fn go(&mut self, mut target: Pose, time: f64, reduced: bool) {
        self.spin = false;
        let yaw = self.pose.yaw;
        target.yaw = yaw + (target.yaw - yaw + PI).rem_euclid(TAU) - PI;
        if reduced {
            self.pose = target;
            self.flight = None
        } else {
            self.flight = Some((self.pose, target, time))
        }
    }
    pub fn moving(&self) -> bool {
        self.spin || self.flight.is_some()
    }
    pub fn stop(&mut self) {
        self.flight = None;
        self.spin = false;
    }
    pub fn advance(&mut self, time: f64, dt: f32) -> bool {
        if let Some((a, b, start)) = self.flight {
            let t = ((time - start) as f32 / 0.29).clamp(0., 1.);
            let t = t * t * (3. - 2. * t);
            self.pose = Pose {
                yaw: a.yaw + (b.yaw - a.yaw) * t,
                pitch: a.pitch + (b.pitch - a.pitch) * t,
                zoom: a.zoom + (b.zoom - a.zoom) * t,
                pan: a.pan.lerp(b.pan, t),
            };
            if t >= 1. {
                self.pose = b;
                self.flight = None;
            }
            return self.flight.is_some();
        }
        if self.spin {
            self.pose.orbit(Vec2::new(-0.53 * dt, 0.));
        }
        self.spin
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_axis_views() {
        for (i, eye) in [-Vec3::Y, Vec3::X, Vec3::Z, Vec3::Y, -Vec3::X, -Vec3::Z]
            .into_iter()
            .enumerate()
        {
            let mut camera = Camera::default();
            camera.go(Pose::axis(i), 0., false);
            assert!(!camera.advance(0.4, 0.));
            assert!((camera.pose.matrix() * eye - Vec3::Z).length() < 1e-5);
        }
    }
    #[test]
    fn cursor_anchor_stays_put() {
        let mut p = Pose::default();
        let a = Vec2::new(156., -23.);
        p.scale(0.5, a);
        assert!((p.pan + a * p.zoom - a).length() < 0.0001);
        p.scale(-0.5, a);
        assert!(p.pan.length() < 0.0001)
    }
    #[test]
    fn flight_reversal_and_poles() {
        let mut cam = Camera::default();
        cam.go(
            Pose {
                pitch: FRAC_PI_2,
                ..Default::default()
            },
            0.,
            false,
        );
        assert!(cam.advance(0.14, 0.));
        let mid = cam.pose.pitch;
        cam.go(Pose::default(), 0.14, false);
        cam.advance(0.14, 0.);
        assert_eq!(mid, cam.pose.pitch);
        assert!(!cam.advance(0.5, 0.));
        assert_eq!(cam.pose.pitch, Pose::default().pitch);
        cam.pose.orbit(Vec2::new(1., 4.));
        assert!((cam.pose.matrix().determinant() - 1.).abs() < 0.001)
    }
}
