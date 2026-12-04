// Damped spring physics (semi-implicit Euler, <=4ms sub-stepped) and WPF-accurate easings & tweens.
use std::f64::consts::PI;
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f64,
    pub target: f64,
    pub vel: f64,
    pub k: f64,
    pub d: f64,
    pub eps: f64,
}

impl Spring {
    pub fn new(v: f64, eps: f64) -> Self {
        Self {
            value: v,
            target: v,
            vel: 0.0,
            k: 300.0,
            d: 30.0,
            eps,
        }
    }

    pub fn tune(&mut self, k: f64, zeta: f64) {
        self.k = k;
        self.d = 2.0 * zeta * k.sqrt();
    }

    pub fn step(&mut self, dt: f64) {
        let a = self.k * (self.target - self.value) - self.d * self.vel;
        self.vel += a * dt;
        self.value += self.vel * dt;
    }

    pub fn settle(&mut self) -> bool {
        if (self.target - self.value).abs() < self.eps && self.vel.abs() < self.eps * 4.0 {
            self.value = self.target;
            self.vel = 0.0;
            true
        } else {
            false
        }
    }

    pub fn snap(&mut self, v: f64) {
        self.value = v;
        self.target = v;
        self.vel = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.target - self.value).abs() < self.eps && self.vel.abs() < self.eps * 4.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
    Linear,
    OutCubic,
    InCubic,
    InOutCubic,
    OutQuint,
    OutQuad,
    InQuad,
    OutBack,
    Elastic,
    Elastic6,
    SineInOut,
}

impl Ease {
    pub fn eval(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::OutCubic => {
                let u = 1.0 - t;
                1.0 - u * u * u
            }
            Ease::InCubic => t * t * t,
            Ease::InOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Ease::OutQuint => {
                let u = 1.0 - t;
                1.0 - u * u * u * u * u
            }
            Ease::OutQuad => {
                let u = 1.0 - t;
                1.0 - u * u
            }
            Ease::InQuad => t * t,
            Ease::OutBack => {
                // WPF BackEase EaseOut with Amplitude = 0.35
                let u = 1.0 - t;
                1.0 - (u * u * u - u * 0.35 * (u * PI).sin())
            }
            Ease::Elastic => elastic_out(t, 1.0, 5.0),
            Ease::Elastic6 => elastic_out(t, 1.0, 6.0),
            Ease::SineInOut => 0.5 * (1.0 - (PI * t).cos()),
        }
    }
}

fn elastic_out(t: f64, osc: f64, springiness: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let u = 1.0 - t;
    let expo = ((springiness * u).exp() - 1.0) / (springiness.exp() - 1.0);
    1.0 - expo * (2.0 * PI * osc * u + PI * 0.5).sin().min(1.0) * 0.0
        - expo * (2.0 * PI * osc * u).cos()
}

#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f64,
    pub to: f64,
    pub start: Instant,
    pub delay_ms: f64,
    pub dur_ms: f64,
    pub ease: Ease,
}

impl Tween {
    pub fn settled(val: f64) -> Self {
        Self {
            from: val,
            to: val,
            start: Instant::now(),
            delay_ms: 0.0,
            dur_ms: 0.0,
            ease: Ease::Linear,
        }
    }

    pub fn go(&mut self, now: Instant, to: f64, dur_ms: f64, ease: Ease) {
        let cur = self.value(now);
        self.from = cur;
        self.to = to;
        self.start = now;
        self.delay_ms = 0.0;
        self.dur_ms = dur_ms.max(0.0);
        self.ease = ease;
    }

    pub fn from_to(now: Instant, from: f64, to: f64, delay_ms: f64, dur_ms: f64, ease: Ease) -> Self {
        Self {
            from,
            to,
            start: now,
            delay_ms: delay_ms.max(0.0),
            dur_ms: dur_ms.max(0.0),
            ease,
        }
    }

    pub fn snap(&mut self, val: f64) {
        self.from = val;
        self.to = val;
        self.delay_ms = 0.0;
        self.dur_ms = 0.0;
    }

    pub fn value(&self, now: Instant) -> f64 {
        if self.dur_ms <= 0.001 {
            return self.to;
        }
        let elapsed_ms = now.saturating_duration_since(self.start).as_secs_f64() * 1000.0;
        if elapsed_ms <= self.delay_ms {
            return self.from;
        }
        let t = ((elapsed_ms - self.delay_ms) / self.dur_ms).clamp(0.0, 1.0);
        let f = self.ease.eval(t);
        self.from + (self.to - self.from) * f
    }

    pub fn is_active(&self, now: Instant) -> bool {
        if self.dur_ms <= 0.001 || (self.to - self.from).abs() < 1e-6 {
            return false;
        }
        let elapsed_ms = now.saturating_duration_since(self.start).as_secs_f64() * 1000.0;
        elapsed_ms < self.delay_ms + self.dur_ms
    }
}

pub fn dur_scaled(ms: i32, anim_scale: f64) -> f64 {
    if anim_scale <= 0.0 {
        0.0
    } else {
        ((ms as f64) * anim_scale).round().max(1.0)
    }
}

pub fn fmt_seconds(s: f64) -> String {
    let s = s.max(0.0).floor() as u64;
    let hours = s / 3600;
    let mins = (s % 3600) / 60;
    let secs = s % 60;
    if hours >= 1 {
        format!("{}:{:02}:{:02}", hours, mins, secs)
    } else {
        format!("{}:{:02}", mins, secs)
    }
}

pub fn fmt_bytes(mut b: f64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut i = 0usize;
    while b >= 1024.0 && i < UNITS.len() - 1 {
        b /= 1024.0;
        i += 1;
    }
    if b >= 100.0 || i == 0 {
        format!("{:.0} {}", b, UNITS[i])
    } else {
        format!("{:.1} {}", b, UNITS[i])
    }
}

pub fn fmt_thousands(n: i32) -> String {
    let neg = n < 0;
    let s = (n as i64).abs().to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    for (idx, ch) in s.chars().enumerate() {
        if idx > 0 && (s.len() - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
