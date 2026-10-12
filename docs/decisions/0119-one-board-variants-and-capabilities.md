# 0119 — One board assembled as variants; capabilities found at boot; submersion sensing decided by M8 data

Date: 2026-10-12 · Status: Proposed · Builds on [0054](0054-growth-hardware.md), [0055](0055-custom-boards-from-the-bench.md) and [0080](0080-sealed-usb-c.md)

## Context

For the future custom PCB, the review proposes one board with optional footprints, assembled as variants, carrying:

- a sealed dive-watch pressure sensor;
- a vibration motor;
- sealed charging (pogo pins or wireless) for IP68;
- BLE for phone setup and heart-rate straps.

It also asks for firmware traits for optional sensors, a capability set in provisioning, and what can be prototyped on WisBlock.

Most of this is already decided:

- **One board with every evaluation part.** Rev B carries the LSM6DSV32X IMU, the SPA06-003 barometer behind the enclosure's ePTFE vent, the vibration-motor driver, the BLE antenna and the log flash, all idle in v0 (ADR 0055, spec 21, 20.5). "Their data decides what rev C keeps."
- **Sealed charging.** ADR 0080 chose a sealed USB-C. It weighed a pogo-pad cradle and Qi there, and rejected them: non-standard parts, no wired data, extra parts.
- **BLE is a product radio** for shore use (ADR 0052), never for safety traffic.

## Decision

- **Rev C is one board, assembled as variants.** There is one netlist and one layout. Each variant is a BOM and CPL column that marks parts do-not-place: `hw-fab --variant <name>`. Which variants exist (for example rider, hull, pressure) is decided after M8 and the M9 pilot, from what rev B's evaluation parts proved. Rev B stays fully populated. Variants pay only at volume: JLCPCB assembles one BOM per order, so below about 15 boards fitting everything is cheaper (spec 21.1).
- **Submersion sensing is decided by M8 data, not now.**
  - The question is whether rev B's vent-coupled barometer sees an immersion. The ePTFE membrane blocks water, and the shell is nearly rigid, so the air inside may hardly feel 10 cm of water. M8 gains a check: dunk the tag 10 cm and 50 cm, and log the SPA06 step and its time constant (spec 23.9).
  - **If it sees the step**, the `submersion` detector runs on rev B as it is.
  - **If not**, rev C gets a gel-filled sealed pressure sensor (the dive-watch kind) on its own port. That port is a fourth enclosure opening, and amends ADR 0083's three.
  - Altitude is no use on a lake; a pressure trend for weather belongs to the station (spec 20.6).
- **The `submersion` detector** (spec 24.2, M9):
  - it fires when the pressure stays at least `p_submerged` (1 kPa, about 10 cm) above a slow atmospheric baseline for `t_submerged` (15 s), and escalates to PRE_ALERT with reason `submersion` and `T_cancel_submersion` (30 s);
  - it is recovered when the pressure is back to the baseline for 10 s;
  - all values are initial guesses. It complements ADR 0008, which already counts a lost fix after an impact as stillness.
- **Capabilities are found at boot, not provisioned.**
  - The boot self-test already identifies every part (spec 21.7). Its result is the tag's capability set: `accel`, `imu`, `pressure`, `haptic`, `ble`.
  - `show` prints it (10.3), and `profile` refuses a profile whose `requires` (24.1) the set lacks.
  - A provisioned list could disagree with the hardware. A detected one cannot.
  - In the firmware, each optional part is an `Option` of its hardware trait (`Pressure`, `Haptic`), in the firmware crates as spec 9 says. `core` sees only events.
- **The vibration motor** joins the buzzer through one `Haptic` output for every pattern, in M9, with the first feature that uses it. The relay cue (ADR 0112) is the first candidate.
- **Sealed charging stays as ADR 0080 decided.** Pogo pins and wireless are not reopened. They come back only if the sealed USB-C fails the spec 23.9 seal and charging checks.
- **BLE heart-rate straps are logged data, never a detector.** A 2.4 GHz strap drops out under water, which is exactly when it would matter, and a wet chest strap reads badly. As an alert input it would add false alarms, or worse, false reassurance. Heart rate is community data on the second path (ADR 0050), once the BLE stack lands (ADR 0052).

### Prototyping

| Feature | WisBlock reference kit | Rev B |
| --- | --- | --- |
| Capsize (gravity vector) | Yes, RAK1904 LIS3DH | Yes, LIS2DH12 or the IMU |
| Separation | Yes (station only) | Yes |
| Submersion, vent-coupled barometer | No: RAK1906 is an environment sensor, not sealed | Yes: the M8 check |
| Submersion, sealed gel sensor | Only a hand-wired breakout on I2C, outside any seal | No: a rev C candidate |
| Vibration motor | A hand-wired motor and transistor on a spare IO | Yes: the driver and pads are fitted |
| BLE (setup, straps) | Yes: the nRF52840 and the RAK4631's BLE antenna | Yes |
| Sealed charging | Not applicable | Sealed USB-C port board (ADR 0080) |

## Alternatives

- **Several boards per sport.** That means several layouts to check, order and certify (section 22). Variants of one board share the conformity file for the radio. Rejected.
- **Order the sealed sensor now.** It would add an opening and a part before rev B's barometer has been tried. Deferred to the M8 result.
- **A capability set written at provisioning.** It can be wrong, a sensor can die, and it is one more field to keep. Detection is free.

## Consequences

- Spec 10.3 (`show` capabilities, `profile` refusal), 21 (rev C as variants), 23.9 (the barometer immersion check), 24.2 (`submersion`), 17 (the M8 check, M9 drivers) and 19.
- **Open: a required sensor that is missing at boot.** It keeps beaconing; silence is never the answer. Whether it also warns the rider, and how, is Giorgio's call (spec 19).
