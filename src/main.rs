mod angle;
mod iio;
mod input;

use std::time::Duration;

use anyhow::Result;

use angle::{Switch, hinge_angle};
use iio::Accel;
use input::{Lid, TabletSwitch};

const USAGE: &str = "usage: hinge [--axis x|y|z] [--dry-run]

Exposes a SW_TABLET_MODE switch computed from the accel-display and accel-base IIO sensors.
  --axis x|y|z   hinge axis in the mount-corrected sensor frames (default x)
  --dry-run      print each measured angle; no uinput device
  -h, --help     print this help
  -V, --version  print the version

See hinge(8).";

fn usage_error() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2)
}

const POLL: Duration = Duration::from_millis(500);

fn main() -> Result<()> {
    let (mut axis, mut dry_run) = (0, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--axis" => {
                axis = match args.next().as_deref() {
                    Some("x") => 0,
                    Some("y") => 1,
                    Some("z") => 2,
                    _ => usage_error(),
                }
            }
            "--dry-run" => dry_run = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("hinge {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            _ => usage_error(),
        }
    }

    let (Some(display), Some(base)) = (Accel::find("accel-display")?, Accel::find("accel-base")?) else {
        eprintln!("no accel-display and accel-base IIO sensors; nothing to do");
        return Ok(());
    };
    let lid = Lid::find()?;
    eprintln!(
        "display {}, base {}, lid {}, hinge axis {}",
        display.dir.display(),
        base.dir.display(),
        lid.as_ref().map_or("none".into(), |l| l.0.display().to_string()),
        ["x", "y", "z"][axis],
    );

    let measure = || -> Result<Option<f64>> {
        if lid.as_ref().map(Lid::closed).transpose()? == Some(true) {
            return Ok(None);
        }
        Ok(hinge_angle(display.read()?, base.read()?, axis))
    };

    let mut sw = Switch::new(measure()?);
    let mut dev = if dry_run { None } else { Some(TabletSwitch::create(sw.tablet)?) };
    eprintln!("{}", if sw.tablet { "tablet" } else { "laptop" });

    loop {
        std::thread::sleep(POLL);
        let Some(a) = measure()? else {
            if dry_run {
                println!("-");
            }
            continue;
        };
        if dry_run {
            println!("{a:.1}");
        }
        if sw.update(a) {
            eprintln!("{} at {a:.0}°", if sw.tablet { "tablet" } else { "laptop" });
            if let Some(d) = &mut dev {
                d.set(sw.tablet)?;
            }
        }
    }
}
