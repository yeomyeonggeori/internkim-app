use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

pub const EASE_OUT: Curve = Curve {
    x1: 0.23,
    y1: 1.0,
    x2: 0.32,
    y2: 1.0,
};

const SOLVE_STEPS: usize = 8;
const SOLVE_PRECISION: f64 = 1e-6;

impl Curve {
    pub fn at(&self, progress: f64) -> f64 {
        let progress = progress.clamp(0.0, 1.0);
        let parameter = self.parameter_for(progress);
        bezier(parameter, self.y1, self.y2)
    }

    fn parameter_for(&self, x: f64) -> f64 {
        let mut parameter = x;
        for _ in 0..SOLVE_STEPS {
            let error = bezier(parameter, self.x1, self.x2) - x;
            if error.abs() < SOLVE_PRECISION {
                return parameter;
            }
            let slope = bezier_slope(parameter, self.x1, self.x2);
            if slope.abs() < SOLVE_PRECISION {
                break;
            }
            parameter -= error / slope;
        }
        self.bisect(x)
    }

    fn bisect(&self, x: f64) -> f64 {
        let (mut low, mut high) = (0.0, 1.0);
        let mut parameter = x;
        while high - low > SOLVE_PRECISION {
            parameter = (low + high) / 2.0;
            if bezier(parameter, self.x1, self.x2) < x {
                low = parameter;
            } else {
                high = parameter;
            }
        }
        parameter
    }
}

fn bezier(parameter: f64, first: f64, second: f64) -> f64 {
    let rest = 1.0 - parameter;
    3.0 * rest * rest * parameter * first
        + 3.0 * rest * parameter * parameter * second
        + parameter.powi(3)
}

fn bezier_slope(parameter: f64, first: f64, second: f64) -> f64 {
    let rest = 1.0 - parameter;
    3.0 * rest * rest * first
        + 6.0 * rest * parameter * (second - first)
        + 3.0 * parameter * parameter * (1.0 - second)
}

#[derive(Debug, Clone, Copy)]
pub struct Tween {
    from: f64,
    to: f64,
    started: Instant,
    duration: Duration,
}

impl Tween {
    pub fn settled(value: f64) -> Self {
        Self {
            from: value,
            to: value,
            started: Instant::now(),
            duration: Duration::ZERO,
        }
    }

    pub fn toward(&self, to: f64, duration: Duration, now: Instant) -> Self {
        Self {
            from: self.value(now),
            to,
            started: now,
            duration,
        }
    }

    pub fn value(&self, now: Instant) -> f64 {
        self.from + (self.to - self.from) * EASE_OUT.at(self.progress(now))
    }

    pub fn target(&self) -> f64 {
        self.to
    }

    pub fn is_moving(&self, now: Instant) -> bool {
        self.progress(now) < 1.0
    }

    fn progress(&self, now: Instant) -> f64 {
        if self.duration.is_zero() {
            return 1.0;
        }
        now.saturating_duration_since(self.started).as_secs_f64() / self.duration.as_secs_f64()
    }
}

pub fn shake_offset(progress: f64, amplitude: f64) -> f64 {
    const SWINGS: f64 = 3.0;
    if !(0.0..1.0).contains(&progress) {
        return 0.0;
    }
    amplitude * (1.0 - progress) * (progress * SWINGS * std::f64::consts::TAU).sin()
}

pub fn follow(current: f64, target: f64, rising_share: f64, falling_share: f64) -> f64 {
    let share = if target > current {
        rising_share
    } else {
        falling_share
    };
    current + (target - current) * share
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ease_out_curve_starts_fast_and_lands_exactly() {
        assert_eq!(EASE_OUT.at(0.0), 0.0);
        assert!((EASE_OUT.at(1.0) - 1.0).abs() < 1e-9);
        assert!(EASE_OUT.at(0.25) > 0.7);
        assert!(EASE_OUT.at(0.5) < EASE_OUT.at(0.6));
    }

    #[test]
    fn a_tween_retargets_from_where_it_is() {
        let start = Instant::now();
        let opening = Tween::settled(0.0).toward(1.0, Duration::from_millis(200), start);
        let halfway = start + Duration::from_millis(100);
        let midway = opening.value(halfway);
        let closing = opening.toward(0.0, Duration::from_millis(150), halfway);
        assert_eq!(closing.value(halfway), midway);
        assert_eq!(closing.value(halfway + Duration::from_millis(150)), 0.0);
        assert!(!closing.is_moving(halfway + Duration::from_millis(150)));
    }

    #[test]
    fn a_shake_rests_where_it_began_and_ended() {
        assert_eq!(shake_offset(0.0, 5.0), 0.0);
        assert_eq!(shake_offset(1.0, 5.0), 0.0);
        assert!(shake_offset(0.08, 5.0) > 0.0);
    }

    #[test]
    fn a_level_rises_faster_than_it_falls() {
        assert!(follow(0.0, 1.0, 0.5, 0.1) > 1.0 - follow(1.0, 0.0, 0.5, 0.1));
    }
}
