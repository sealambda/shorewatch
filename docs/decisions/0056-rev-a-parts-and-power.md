# 0056 — Rev A parts and power architecture

Date: 2026-10-06 · Status: Accepted (Giorgio, 2026-10-06: GNSS choice and "go ahead with your other recommendations")

## Context

Spec 21.4 has the full design. The research behind each choice is in `hw/research/2026-10-06-*.md`.

The constraints:
- keep cost low;
- JLCPCB assembly;
- a sealed tag charged daily through a hot-plugged magnetic connector;
- reuse the RAK4631 firmware;
- "latest and greatest" for GNSS (Giorgio), with a later swap made easy.

## Decision

- **Module: RAK4630-8-SM-I**, C32315253, $16.50, stocked at JLCPCB.
  - IPEX for LoRa and BLE, so the board has no LoRa or BLE RF trace.
  - High-voltage mode as on the RAK4631: battery on VDDH, a 3.3 V LDO for the SX1262, VDD from REG0 (ADR 0035).
- **GNSS: MAX-M10S** (C4153167, $10.60, 11.8 mA tracking) on UART.
  - The MAX footprint takes the MAX-M10N and the MAX-M11N later (21.5).
  - The M11N is u-blox's newest but cannot be bought yet.
  - A soft-start P-FET keeps the V_IO ramp within u-blox's 25–35000 µs/V; ngspice gives 420–860 µs/V with ADR 0059's gate-source capacitor (380–630 µs/V without it).
  - Antenna on U.FL for rev A; active-antenna bias-T not fitted.
- **Charger: BQ24073** ($0.72) rather than a $0.13 TP4054.
  - Power path, so the board runs from USB without a battery and can be a modem.
  - 6.6 V OVP, IN rated 28 V, for the hot-plugged magnetic connector.
  - An NTC on TS stops charging outside 0–50 °C.
- **Regulator: RT9080-33** ($0.12, 2 µA, 600 mA), enabled by the nRF, default off.
- **Accelerometer: LIS2DH12** ($0.77). The existing LIS3DH register plan applies unchanged. SA0 is tied high (0x19), so no current flows through its internal pull-up.
- **Evaluation parts:** LSM6DSV32X IMU ($3.74), SPA06-003 barometer ($0.62), AO3400A motor driver.
- **Log flash: P25Q32SH** 4 MB on QSPI ($0.49), on the WisBlock slot SPI pins.
- **Buzzer: MLT-8540H** ($0.22, 85 dB, 2.7 kHz) from VSYS. The firmware frequency becomes a board fact (`tag_rev_a::BUZZER_FREQ_HZ`).
- **Battery voltage** through the nRF's VDDH/5 input: no divider, no leakage.
- **Protection and test access:**
  - a reverse-polarity P-FET on the battery;
  - a TVS on VBUS and an ESD array on USB;
  - bridged solder jumpers on the battery, 3V3 and GNSS rails for current measurement;
  - Tag-Connect SWD pads;
  - wire pads for the button, the motor and the dock.
- **Battery packs have their own protection circuit**, so there is none on the board.

## Consequences

- 29 BOM lines, 12 extended: about $37 in loading fees per order. (30 lines, still 12 extended, after ADR 0059.)
- The firmware changes are listed in spec 21.7: 3V3 enable, GNSS over UART with VALSET, new accelerometer address, VDDH battery reading, buzzer frequency, charger status, soft off, and new drivers for the evaluation parts.
- Reflow at JLCPCB Economic (255 ± 5 °C) against u-blox's recommended 245 °C peak is open (spec 19).
