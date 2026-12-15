use std::fs::{self, File};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::angle::Vec3;

const IIO: &str = "/sys/bus/iio/devices";

/// An accelerometer polled through its sysfs raw attributes, which leaves its buffer and trigger to
/// iio-sensor-proxy.
pub struct Accel {
    pub dir: PathBuf,
    raw: [File; 3],
    scale: f64,
    mount: [Vec3; 3],
}

impl Accel {
    /// The IIO device with this label, or None when the machine has none.
    pub fn find(label: &str) -> Result<Option<Self>> {
        for e in fs::read_dir(IIO).with_context(|| IIO)? {
            let dir = e?.path();
            if fs::read_to_string(dir.join("label")).is_ok_and(|l| l.trim() == label) {
                return Self::open(dir).map(Some);
            }
        }
        Ok(None)
    }

    fn open(dir: PathBuf) -> Result<Self> {
        let open =
            |a: &str| File::open(dir.join(format!("in_accel_{a}_raw"))).with_context(|| dir.display().to_string());
        let raw = [open("x")?, open("y")?, open("z")?];
        let scale = match fs::read_to_string(dir.join("in_accel_scale")) {
            Ok(s) => s.trim().parse()?,
            Err(_) => 1.0,
        };
        let mount = match read_any(&dir, &["in_accel_mount_matrix", "in_mount_matrix", "mount_matrix"]) {
            Some(m) => parse_matrix(&m).with_context(|| format!("{}: mount matrix {m:?}", dir.display()))?,
            None => [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        };
        Ok(Self { dir, raw, scale, mount })
    }

    /// Gravity in the device frame, per the kernel's mount-matrix convention.
    pub fn read(&self) -> Result<Vec3> {
        let mut r = [0.0; 3];
        for (v, f) in r.iter_mut().zip(&self.raw) {
            let mut buf = [0u8; 32];
            let n = f.read_at(&mut buf, 0).with_context(|| self.dir.display().to_string())?;
            *v = std::str::from_utf8(&buf[..n])?.trim().parse::<f64>()? * self.scale;
        }
        Ok(self.mount.map(|row| row.iter().zip(r).map(|(m, v)| m * v).sum()))
    }
}

fn read_any(dir: &Path, names: &[&str]) -> Option<String> {
    names.iter().find_map(|n| fs::read_to_string(dir.join(n)).ok())
}

fn parse_matrix(s: &str) -> Result<[Vec3; 3]> {
    let rows: Vec<Vec<f64>> =
        s.trim().split(';').map(|r| r.split(',').map(|c| c.trim().parse()).collect()).collect::<Result<_, _>>()?;
    let mut m = [[0.0; 3]; 3];
    if rows.len() != 3 || rows.iter().any(|r| r.len() != 3) {
        bail!("not 3x3");
    }
    for (dst, src) in m.iter_mut().zip(rows) {
        dst.copy_from_slice(&src);
    }
    Ok(m)
}

#[test]
fn matrix() {
    assert_eq!(parse_matrix("-1, 0, 0; 0, -1, 0; 0, 0, -1\n").unwrap(), [[-1., 0., 0.], [0., -1., 0.], [0., 0., -1.]]);
    assert!(parse_matrix("1, 0; 0, 1").is_err());
}
