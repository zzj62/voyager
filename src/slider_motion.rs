use std::time::{Duration, Instant};

// Only the thumb deforms. Position, value and hit testing stay on the rail.
#[derive(Clone, Copy, Default, Debug)]
pub struct ThumbPose {
    pub lift: f32,
    pub glass: f32,
    pub stretch: f32,
}

#[derive(Default)]
pub struct ThumbMotion {
    pressed: bool,
    spring: Option<Spring>,
    drag: Option<(Instant, f32, f32)>,
}

struct Spring {
    start: Instant,
    lift: f32,
    speed: f32,
}

impl ThumbMotion {
    const SETTLE: Duration = Duration::from_millis(365);
    const COAST: Duration = Duration::from_millis(240);

    // Closed-form damped spring, sampled at the presentation time. Preserve
    // both position and velocity when a press interrupts the previous release.
    fn state(&self, now: Instant) -> (f32, f32) {
        let target = if self.pressed { 1. } else { 0. };
        let Some(s) = &self.spring else {
            return (target, 0.);
        };
        let elapsed = now.duration_since(s.start);
        if elapsed >= Self::SETTLE {
            return (target, 0.);
        }
        let t = elapsed.as_secs_f32();
        let (decay, frequency) = if self.pressed {
            (13.5, 30.)
        } else {
            (14., 32.)
        };
        let a = s.lift - target;
        let b = (s.speed + decay * a) / frequency;
        let (sin, cos) = (t * frequency).sin_cos();
        let envelope = (-decay * t).exp();
        let displacement = a * cos + b * sin;
        let speed = frequency * (b * cos - a * sin) - decay * displacement;
        (target + envelope * displacement, envelope * speed)
    }

    pub fn press(&mut self, now: Instant, x: f32, animate: bool) {
        let (lift, speed) = self.state(now);
        // A small initial impulse gives taps shorter than one refresh a response.
        let resting = self
            .spring
            .as_ref()
            .is_none_or(|s| now.duration_since(s.start) >= Self::SETTLE);
        self.spring = animate.then_some(Spring {
            start: now,
            lift,
            speed: if resting { 14. } else { speed },
        });
        self.pressed = true;
        self.drag = animate.then_some((now, x, 0.));
    }

    pub fn drag(&mut self, now: Instant, x: f32) {
        if let Some((at, last, speed)) = self.drag {
            let dt = now.duration_since(at).as_secs_f32().max(0.001);
            let input = ((x - last) / (dt * 850.)).clamp(-1., 1.);
            let weight = (-dt * 90.).exp();
            self.drag = Some((now, x, speed * weight + input * (1. - weight)));
        }
    }

    pub fn release(&mut self, now: Instant) {
        if self.spring.is_some() {
            let (lift, speed) = self.state(now);
            self.spring = Some(Spring {
                start: now,
                lift,
                speed,
            });
        }
        self.pressed = false;
    }

    pub fn active(&self, now: Instant) -> bool {
        self.spring
            .as_ref()
            .is_some_and(|s| now.duration_since(s.start) < Self::SETTLE)
            || self
                .drag
                .is_some_and(|(t, _, v)| v != 0. && now.duration_since(t) < Self::COAST)
    }

    pub fn pose(&self, now: Instant) -> ThumbPose {
        // The size can pass through rest. The optical effect fades only once,
        // so the smaller return bounce never flashes back to glass.
        let lift = self.state(now).0.clamp(-0.4, 1.4);
        let t = ((lift - 0.13) / 0.84).clamp(0., 1.);
        let glass = t * t * (3. - 2. * t);
        let stretch = self.drag.map_or(0., |(at, _, speed)| {
            let dt = now.duration_since(at);
            if dt >= Self::COAST {
                0.
            } else {
                speed * (-20. * dt.as_secs_f32()).exp() * glass
            }
        });
        ThumbPose {
            lift,
            glass,
            stretch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_edges_bounce_then_settle_without_a_second_flash() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut m = ThumbMotion::default();
        m.press(start, 0., true);
        assert!(m.pose(at(90)).lift > 1.2);
        assert!(m.pose(at(190)).lift < 1.);
        assert_eq!(m.pose(at(400)).lift, 1.);
        assert!(!m.active(at(400)));
        m.release(at(400));
        assert!(m.pose(at(496)).lift < -0.2);
        assert!(m.pose(at(595)).lift > 0.04);
        for ms in 480..800 {
            assert_eq!(m.pose(at(ms)).glass, 0.);
        }
        assert_eq!(m.pose(at(800)).lift, 0.);
        assert!(!m.active(at(800)));
    }

    #[test]
    fn taps_and_interruptions_keep_momentum() {
        let now = Instant::now();
        let mut m = ThumbMotion::default();
        m.press(now, 0., true);
        m.release(now);
        let t = now + Duration::from_millis(30);
        let (lift, speed) = m.state(t);
        assert!(lift > 0.2);
        m.press(t, 0., true);
        assert!((m.state(t).0 - lift).abs() < 0.0001);
        assert!((m.state(t).1 - speed).abs() < 0.0001);
    }

    #[test]
    fn reduced_motion_changes_material_immediately_and_stays_idle() {
        let now = Instant::now();
        let mut m = ThumbMotion::default();
        m.press(now, 0., false);
        m.drag(now, 55.);
        assert_eq!(m.pose(now).glass, 1.);
        assert_eq!(m.pose(now).stretch, 0.);
        assert!(!m.active(now));
        m.release(now);
        assert_eq!(m.pose(now).lift, 0.);
        assert!(!m.active(now));
    }
}
