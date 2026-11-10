# 0119 — One board assembled as variants; capabilities found at boot; no submersion sensing

Date: 2026-10-12 · Status: Proposed; submersion sensing dropped by [0139](0139-one-imu-no-barometer.md) (2026-11-10) · Builds on [0054](0054-growth-hardware.md), [0055](0055-custom-boards-from-the-bench.md) and [0080](0080-sealed-usb-c.md)

## Context

For the future custom PCB, the review proposes one board with optional footprints, assembled as variants, carrying:

- a sealed dive-watch pressure sensor;
- a vibration motor;
- sealed charging (pogo pins or wireless) for IP68;
- BLE for phone setup and heart-rate straps.

It also asks for firmware traits for optional sensors, a capability set in provisioning, and what can be prototyped on WisBlock.

Most of this is already decided:

- **One board with every evaluation part.** Rev B carries the IMU, the vibration-motor driver, the BLE antenna and the log flash, all idle in v0 (ADR 0055, spec 21, 20.5). "Their data decides what rev C keeps." Since ADR 0139 the IMU is an LSM6DSVETR that also raises the impact interrupt, and no barometer is fitted.
- **Sealed charging.** ADR 0080 chose a sealed USB-C. It weighed a pogo-pad cradle and Qi there, and rejected them: non-standard parts, no wired data, extra parts.
- **BLE is a product radio** for shore use (ADR 0052), never for safety traffic.

## Decision

- **Rev C is one board, assembled as variants.** There is one netlist and one layout. Each variant is a BOM and CPL column that marks parts do-not-place: `hw-fab --variant <name>`. Which variants exist (for example rider, hull, pressure) is decided after M8 and the M9 pilot, from what rev B's evaluation parts proved. Rev B stays fully populated. Variants pay only at volume: JLCPCB assembles one BOM per order, so below about 15 boards fitting everything is cheaper (spec 21.1).
- **No submersion sensing** (ADR 0139). A tag under water sends nothing, and the station alarms on silence; ADR 0008 already counts a lost fix after an impact as stillness. Rev B fits no barometer, and rev C gets no sealed pressure sensor, so the enclosure keeps ADR 0083's three openings. Altitude is no use on a lake; a pressure trend for weather belongs to the station (spec 20.6).
- **Capabilities are found at boot, not provisioned.**
  - The boot self-test already identifies every part (spec 21.7). Its result is the tag's capability set: `accel`, `imu`, `haptic`, `ble`.
  - `show` prints it (10.3), and `profile` refuses a profile whose `requires` (24.1) the set lacks.
  - A provisioned list could disagree with the hardware. A detected one cannot.
  - In the firmware, each optional part is an `Option` of its hardware trait (`Haptic`), in the firmware crates as spec 9 says. `core` sees only events.
- **The vibration motor** joins the buzzer through one `Haptic` output for every pattern, in M9, with the first feature that uses it. The relay cue (ADR 0112) is the first candidate.
- **Sealed charging stays as ADR 0080 decided.** Pogo pins and wireless are not reopened. They come back only if the sealed USB-C fails the spec 23.9 seal and charging checks.
- **BLE heart-rate straps are logged data, never a detector.** A 2.4 GHz strap drops out under water, which is exactly when it would matter, and a wet chest strap reads badly. As an alert input it would add false alarms, or worse, false reassurance. Heart rate is community data on the second path (ADR 0050), once the BLE stack lands (ADR 0052).

### Prototyping

| Feature | WisBlock reference kit | Rev B |
| --- | --- | --- |
| Capsize (gravity vector) | Yes, RAK1904 LIS3DH | Yes, the IMU |
| Separation | Yes (station only) | Yes |
| Vibration motor | A hand-wired motor and transistor on a spare IO | Yes: the driver and pads are fitted |
| BLE (setup, straps) | Yes: the nRF52840 and the RAK4631's BLE antenna | Yes |
| Sealed charging | Not applicable | Sealed USB-C port board (ADR 0080) |

## Alternatives

- **Several boards per sport.** That means several layouts to check, order and certify (section 22). Variants of one board share the conformity file for the radio. Rejected.
- **Sense submersion with a pressure sensor**, the vent-coupled barometer or a sealed one on a fourth opening. Dropped by ADR 0139: silence already reports a tag under water.
- **A capability set written at provisioning.** It can be wrong, a sensor can die, and it is one more field to keep. Detection is free.

## Consequences

- Spec 10.3 (`show` capabilities, `profile` refusal), 21 (rev C as variants), 17 (M9 drivers) and 19.
- **Open: a required sensor that is missing at boot.** It keeps beaconing; silence is never the answer. Whether it also warns the rider, and how, is Giorgio's call (spec 19).

## History

- 2026-10-12: submersion sensing was left to M8 data. A `submersion` detector (pressure ≥ 1 kPa above a slow baseline for 15 s, PRE_ALERT with reason `submersion`) would run on rev B's SPA06-003 behind the ePTFE vent if a dip test to 10 cm and 50 cm saw the step; otherwise rev C would get a sealed gel sensor on a fourth opening. The capability set included `pressure`.
- 2026-11-10: ADR 0139 dropped the barometer and the detector, and replaced the LIS2DH12 and the LSM6DSV32X with one LSM6DSVETR.
