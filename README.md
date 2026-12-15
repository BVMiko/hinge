# hinge

A tablet-mode switch for 2-in-1 laptops that have two accelerometers but no working `SW_TABLET_MODE`.

Some convertibles have an accelerometer in the display and one in the base, but no tablet-mode switch: on Windows, a vendor service computes the posture from the two. On Linux they never enter tablet mode. The keyboard and touchpad stay live when folded, and desktops don't switch to their tablet behavior. The kernel [stopped reporting](https://lore.kernel.org/all/20201106140130.46820-1-hdegoede@redhat.com/T/) the Yoga 11e's always-off switch, noting that the angle math belongs in userspace.

`hinge` computes the hinge angle from the two sensors and exposes tablet mode as a virtual `SW_TABLET_MODE` switch through `/dev/uinput`. libinput and every desktop see an ordinary kernel switch. The device lives only as long as the process, so a crash never leaves the keyboard disabled.

## Requirements

- Linux with `uinput`, and a kernel that labels the two accelerometers `accel-display` and `accel-base`. Check with:

  ```sh
  grep . /sys/bus/iio/devices/*/label
  ```

- systemd and udev, to run it as a service.

## How it works

After each sensor's mount matrix, the two sensor frames coincide when the laptop is folded into a tablet and rotate about the shared hinge axis as it opens. The hinge angle is the display's gravity direction around that axis minus the base's: about 100° while typing, 180° flat, 270° in tent, and 360° (read as 0°) folded.

Tablet mode starts at 200° and ends at 185°, each after two consecutive samples at 0.5 s. A sample is skipped while a sensor is accelerating, while the hinge axis is near vertical (the tablet standing on its side), and while the lid is closed. If the first sample is unmeasurable, it starts in laptop mode.

Sensors are read through `in_accel_*_raw` only, so `hinge` runs alongside iio-sensor-proxy.

The bmc150 driver doesn't restore its range register after suspend, so a chip that lost power reports twice its real acceleration. A systemd sleep hook writes the scale back on resume, which fixes the readings for every consumer, not only `hinge`.

## Supported hardware

| Model | Axis |
|---|---|
| Lenovo ThinkPad Yoga 11e 5th Gen | `x` (default) |

### Other models

Run `hinge --dry-run` (no root needed) and fold through laptop, flat, tent and tablet. The angles should read about 100, 180, 270 and 0. If they don't, try `--axis y` and `--axis z`, then set that axis for the service (see [Configuration](#configuration)). Please open an issue with the model and the axis that worked, so it can be added to the table.

The CHUWI MiniBook X (i3-U300) fits with `--axis y`, going by [published readings](https://github.com/pxgray/minibook-x-u300-tablet-mode/blob/main/docs/findings.md), but its sensors carry a large bias that `hinge` doesn't correct.

## Install

Debian and Ubuntu:

```sh
cargo build --release
packaging/build-deb.sh
sudo apt install ./dist/hinge_*.deb
```

Elsewhere, build with `cargo build --release` and install:

| File | Destination |
|---|---|
| `target/release/hinge` | `/usr/bin/hinge` |
| `packaging/hinge.service` | `/usr/lib/systemd/system/hinge.service` |
| `packaging/60-hinge.rules` | `/usr/lib/udev/rules.d/60-hinge.rules` |
| `packaging/hinge.sleep` | `/usr/lib/systemd/system-sleep/hinge` (mode 755) |
| `doc/hinge.8` | `/usr/share/man/man8/hinge.8` |

There is nothing to enable: udev starts the service when the sensors appear, so it never runs on other machines. To start it without a reboot: `systemctl daemon-reload && systemctl start hinge`.

## Configuration

The only setting is the hinge axis. Override it with `systemctl edit hinge`:

```ini
[Service]
ExecStart=
ExecStart=/usr/bin/hinge --axis y
```

See `man 8 hinge` for the details.

## Troubleshooting

- `journalctl -u hinge` shows the sensors and lid switch found, and each mode change with its angle.
- `sudo libinput debug-events` shows the `hinge tablet mode switch` device and its toggles.
- `hinge --dry-run` prints the live angle, or `-` for a skipped sample.

## License

[GPL-3.0-or-later](LICENSE)
