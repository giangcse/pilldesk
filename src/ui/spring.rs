//! Lò xo tắt dần — chuyển động "đàn hồi" kiểu Dynamic Island: nhanh, hơi vượt đích rồi dừng.

use crate::layout::Size;

/// Thời gian đáp ứng (giây) và độ tắt dần (< 1 => hơi nảy).
const RESPONSE: f32 = 0.42;
const DAMPING: f32 = 0.78;

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub pos: f32,
    vel: f32,
}

impl Spring {
    pub fn new(pos: f32) -> Self {
        Self { pos, vel: 0.0 }
    }

    /// Tiến `dt` giây về phía `target`. Trả về true nếu đã đứng yên ở đích.
    pub fn step(&mut self, target: f32, dt: f32) -> bool {
        let omega = std::f32::consts::TAU / RESPONSE;
        // Chia nhỏ bước để ổn định dù khung hình chậm.
        let n = (dt / 0.004).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let acc = -2.0 * DAMPING * omega * self.vel - omega * omega * (self.pos - target);
            self.vel += acc * h;
            self.pos += self.vel * h;
        }
        let settled = (self.pos - target).abs() < 0.25 && self.vel.abs() < 2.0;
        if settled {
            self.pos = target;
            self.vel = 0.0;
        }
        settled
    }
}

/// Lò xo cho cả kích thước khối (rộng, cao, bán kính).
#[derive(Clone, Copy, Debug, Default)]
pub struct SizeSpring {
    w: Spring,
    h: Spring,
    r: Spring,
}

impl SizeSpring {
    pub fn new(s: Size) -> Self {
        Self { w: Spring::new(s.w), h: Spring::new(s.h), r: Spring::new(s.r) }
    }
    pub fn get(&self) -> Size {
        Size { w: self.w.pos.max(1.0), h: self.h.pos.max(1.0), r: self.r.pos.max(0.0) }
    }
    /// Trả về true nếu đã đứng yên.
    pub fn step(&mut self, target: Size, dt: f32) -> bool {
        let a = self.w.step(target.w, dt);
        let b = self.h.step(target.h, dt);
        let c = self.r.step(target.r, dt);
        a && b && c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settles_with_small_overshoot() {
        let mut s = Spring::new(100.0);
        let mut max: f32 = 0.0;
        let mut t = 0.0;
        while !s.step(400.0, 1.0 / 60.0) {
            max = max.max(s.pos);
            t += 1.0 / 60.0;
            assert!(t < 2.0, "lò xo phải dừng trong 2 giây");
        }
        assert_eq!(s.pos, 400.0);
        assert!(max > 400.0, "nên nảy nhẹ");
        assert!(max < 400.0 + 300.0 * 0.06, "vượt đích không quá 6% (chỗ dư của cửa sổ)");
        assert!(t > 0.2, "không giật cục");
    }

    #[test]
    fn big_frame_gap_is_stable() {
        let mut s = Spring::new(0.0);
        s.step(100.0, 0.5);
        assert!(s.pos.is_finite() && s.pos > 50.0 && s.pos < 110.0);
    }
}
