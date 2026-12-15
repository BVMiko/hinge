use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use anyhow::{Context, Result};

const EV_SYN: u16 = 0;
const EV_SW: u16 = 5;
const SW_LID: u16 = 0;
const SW_TABLET_MODE: u16 = 1;

const fn ioc(dir: u32, ty: u8, nr: u8, size: usize) -> u32 {
    dir << 30 | (size as u32) << 16 | (ty as u32) << 8 | nr as u32
}
const UI_DEV_CREATE: u32 = ioc(0, b'U', 1, 0);
const UI_DEV_SETUP: u32 = ioc(1, b'U', 3, size_of::<libc::uinput_setup>());
const UI_SET_EVBIT: u32 = ioc(1, b'U', 100, size_of::<libc::c_int>());
const UI_SET_SWBIT: u32 = ioc(1, b'U', 109, size_of::<libc::c_int>());
const EVIOCGBIT_SW: u32 = ioc(2, b'E', 0x20 + EV_SW as u8, 8);
const EVIOCGSW: u32 = ioc(2, b'E', 0x1b, 8);

fn ioctl<T>(f: &File, req: u32, arg: T) -> io::Result<()> {
    // SAFETY: each request is paired with the argument type the kernel expects for it.
    match unsafe { libc::ioctl(f.as_raw_fd(), req as _, arg) } {
        -1 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// A uinput device with one SW_TABLET_MODE switch. The kernel destroys it when the fd closes, so it never
/// outlives the process.
pub struct TabletSwitch(File);

impl TabletSwitch {
    pub fn create(tablet: bool) -> Result<Self> {
        let f = OpenOptions::new().write(true).open("/dev/uinput").context("/dev/uinput")?;
        ioctl(&f, UI_SET_EVBIT, EV_SW as libc::c_int)?;
        ioctl(&f, UI_SET_SWBIT, SW_TABLET_MODE as libc::c_int)?;
        // SAFETY: plain C struct, all-zero is valid.
        let mut setup: libc::uinput_setup = unsafe { std::mem::zeroed() };
        setup.id.bustype = 0x06; // BUS_VIRTUAL
        for (d, s) in setup.name.iter_mut().zip(b"hinge tablet mode switch") {
            *d = *s as libc::c_char;
        }
        ioctl(&f, UI_DEV_SETUP, &setup)?;
        ioctl(&f, UI_DEV_CREATE, 0)?;
        let mut sw = Self(f);
        if tablet {
            sw.set(true)?;
        }
        Ok(sw)
    }

    pub fn set(&mut self, tablet: bool) -> Result<()> {
        let mut buf = Vec::with_capacity(2 * size_of::<libc::input_event>());
        for (ty, code, value) in [(EV_SW, SW_TABLET_MODE, tablet as i32), (EV_SYN, 0, 0)] {
            // SAFETY: plain C struct; the kernel timestamps uinput events itself.
            let mut ev: libc::input_event = unsafe { std::mem::zeroed() };
            (ev.type_, ev.code, ev.value) = (ty, code, value);
            // SAFETY: reading the bytes of a plain C struct.
            buf.extend_from_slice(unsafe {
                std::slice::from_raw_parts((&raw const ev).cast::<u8>(), size_of::<libc::input_event>())
            });
        }
        self.0.write_all(&buf).context("uinput write")
    }
}

/// The first input device with a lid switch.
pub struct Lid(pub PathBuf, File);

impl Lid {
    pub fn find() -> Result<Option<Self>> {
        for e in fs::read_dir("/dev/input")? {
            let path = e?.path();
            if !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("event")) {
                continue;
            }
            let Ok(f) = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&path) else { continue };
            let mut bits = [0u8; 8];
            if ioctl(&f, EVIOCGBIT_SW, bits.as_mut_ptr()).is_ok() && bits[0] & 1 << SW_LID != 0 {
                return Ok(Some(Self(path, f)));
            }
        }
        Ok(None)
    }

    pub fn closed(&self) -> Result<bool> {
        let mut bits = [0u8; 8];
        ioctl(&self.1, EVIOCGSW, bits.as_mut_ptr()).with_context(|| self.0.display().to_string())?;
        Ok(bits[0] & 1 << SW_LID != 0)
    }
}
