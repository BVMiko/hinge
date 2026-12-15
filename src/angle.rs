pub type Vec3 = [f64; 3];

const ENTER: f64 = 200.0;
const EXIT: f64 = 185.0;
/// Readings this close to 0° are a folded tablet, not a closed lid (the lid switch covers that).
const WRAP: f64 = 20.0;
/// Consecutive samples needed to flip.
const DEBOUNCE: u8 = 2;

/// Hinge angle in degrees in [0, 360), from mount-corrected display and base gravity vectors whose frames
/// coincide when folded flat into a tablet and rotate about `axis`. None while the hinge is unmeasurable:
/// either sensor is accelerating, or the hinge axis is near vertical.
pub fn hinge_angle(d: Vec3, b: Vec3, axis: usize) -> Option<f64> {
    let (dn, bn) = (norm(d), norm(b));
    if dn == 0.0 || bn == 0.0 || !(0.85..=1.15).contains(&(dn / bn)) {
        return None;
    }
    // Gravity's component along the shared hinge axis is the same in both frames while still.
    if (d[axis] / dn - b[axis] / bn).abs() > 0.15 {
        return None;
    }
    let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
    if d[i].hypot(d[j]) < 0.4 * dn || b[i].hypot(b[j]) < 0.4 * bn {
        return None;
    }
    Some((d[j].atan2(d[i]) - b[j].atan2(b[i])).to_degrees().rem_euclid(360.0))
}

fn norm(v: Vec3) -> f64 {
    v.iter().map(|c| c * c).sum::<f64>().sqrt()
}

pub struct Switch {
    pub tablet: bool,
    pending: u8,
}

fn unwrap(angle: f64) -> f64 {
    if angle < WRAP { angle + 360.0 } else { angle }
}

impl Switch {
    /// Starts from the first reading, as laptop when it was unmeasurable.
    pub fn new(angle: Option<f64>) -> Self {
        Self { tablet: angle.is_some_and(|a| unwrap(a) >= ENTER), pending: 0 }
    }

    /// Feeds one measured angle; true when the state flipped.
    pub fn update(&mut self, angle: f64) -> bool {
        let a = unwrap(angle);
        let want = if self.tablet { a > EXIT } else { a >= ENTER };
        if want == self.tablet {
            self.pending = 0;
            return false;
        }
        self.pending += 1;
        if self.pending < DEBOUNCE {
            return false;
        }
        self.pending = 0;
        self.tablet = want;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Yoga 11e 5th Gen raw counts, mount matrices applied: display diag(-1, 1, 1), base diag(-1, -1, -1).
    fn yoga(d: Vec3, b: Vec3) -> Option<f64> {
        hinge_angle([-d[0], d[1], d[2]], [-b[0], -b[1], -b[2]], 0)
    }

    fn near(a: Option<f64>, want: f64) {
        let a = a.expect("measurable");
        let diff = (a - want + 180.0).rem_euclid(360.0) - 180.0;
        assert!(diff.abs() < 6.0, "{a} vs {want}");
    }

    #[test]
    fn yoga_poses() {
        near(yoga([174., -980., -147.], [174., 18., -995.]), 97.5);
        near(yoga([121., -46., -1012.], [127., 43., -1001.]), 175.0);
        near(yoga([-54., 898., -519.], [-57., -941., -359.]), 309.0);
        near(yoga([-46., 56., -1012.], [-57., -57., 1036.]), 0.0);
        near(yoga([105., -998., -11.], [93., 1020., 55.]), 0.0);
        near(yoga([-51., 1037., -87.], [-64., -1011., 73.]), 0.0);
    }

    #[test]
    fn yoga_portrait_unmeasurable() {
        assert_eq!(yoga([1036., 57., 11.], [1033., -14., 67.]), None);
        assert_eq!(yoga([-988., -17., -106.], [-1009., 28., 69.]), None);
    }

    #[test]
    fn moving_unmeasurable() {
        assert_eq!(yoga([174., -1500., -147.], [174., 18., -995.]), None);
    }

    // pxgray/minibook-x-u300-tablet-mode docs/findings.md: raw counts minus its z offsets (display -178.4,
    // base -603.6), no mount matrix, hinge axis y.
    #[test]
    fn minibook_poses() {
        let m = |d: Vec3, b: Vec3| hinge_angle([d[0], d[1], d[2] + 178.4], [b[0], b[1], b[2] + 603.6], 1);
        assert!((100.0..140.0).contains(&m([-787., 36., 450.], [-3., 8., -1632.]).unwrap()), "typing");
        near(m([3., 21., 809.], [13., 2., -1620.]), 178.3);
        near(m([3., 26., 793.], [2., -6., 426.]), 0.0);
    }

    #[test]
    fn switch_hysteresis() {
        let mut s = Switch::new(None);
        for a in [97.5, 175.0, 190.0, 190.0, 199.0, 199.0] {
            assert!(!s.update(a));
        }
        assert!(!s.update(210.0));
        assert!(s.update(309.0) && s.tablet);
        for a in [359.0, 2.0, 190.0, 186.0, 190.0, 186.0] {
            assert!(!s.update(a));
        }
        assert!(!s.update(180.0));
        assert!(s.update(175.0) && !s.tablet);
    }

    #[test]
    fn switch_initial() {
        assert!(Switch::new(Some(2.0)).tablet && Switch::new(Some(309.0)).tablet);
        assert!(!Switch::new(Some(175.0)).tablet && !Switch::new(None).tablet);
    }

    #[test]
    fn switch_folded_through_wrap() {
        let mut s = Switch::new(None);
        s.update(1.0);
        assert!(s.update(358.0) && s.tablet);
    }
}
