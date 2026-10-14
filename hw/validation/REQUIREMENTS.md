# Requirements for rev B (PCB_VALIDATION_PLAN 0.4)

Taken from the spec and ADRs, which are the source of truth. Where they leave something open, it is a question for Giorgio (end of file).

| Topic | Requirement | Source |
| --- | --- | --- |
| Battery | One LiPo pouch, 1000–1100 mAh, 503450 or 603450, **with its own protection circuit (PCM)**. Preferred: Jauch LP523450JU + PCM (1000 mAh); fallback EEMB LP603449-PCM. JST PHR-2 housing crimped on the leads. | ADR 0081 |
| Battery polarity | Not standardised on JST-PH. Checked with a meter by whoever fits the cell. The board blocks a reversed cell only while undocked. | ADR 0081, spec 21.4 |
| Charging | From USB (dock VBUS), BQ24073 at 405 mA fast charge (R_ISET 2.2 kΩ, initial guess for ~1000 mAh), USB500 input limit, 0–50 °C via a 10 kΩ NTC on the board, default safety timers. | spec 21.4, ADR 0056, 0059 |
| USB role | Data and power: firmware update (DFU, ADR 0102), provisioning and console (CDC). Through a sealed USB-C on a separate port board (CC pull-downs there), wired to four dock pads on rev B. | ADR 0080, spec 21.4, 23.6 |
| Modem role | The same board runs from USB with no cell fitted (BQ24073 power path). | ADR 0121, spec 21.1 |
| Battery life | Average session current ≤ 46 mA with GNSS and LoRa reception continuous (≥ 12 h on 1000 mAh; ~21 h expected). Off-state (soft off) about 5–10 µA. | spec 10 (power targets), ADR 0057, 0059 |
| Duty cycle | Beacon every 15 s riding (5 s in ALERT/SOS, 30 s idle, 2 s test mode); SX1262 in continuous RX for relay; GNSS continuous during a session. | spec 7.1, ADR 0010, 0112 |
| LoRa | EU 869.525 MHz, SF7/BW125, **22 dBm conducted** (ERP ≤ 27 dBm), 10 % duty cycle sub-band. RAK4630-8-SM-I (EU868), antenna on the module's IPEX via pigtail. | spec 5 |
| BLE | Product radio for shore use only (setup, logs), never safety traffic. Module's IPEX. | ADR 0052 |
| GNSS | MAX-M10S, GPS + Galileo + QZSS (SBAS optional), no BeiDou B1I or GLONASS unless the antenna covers them; passive patch antenna (1575.42 ± 5 MHz) on U.FL; hot starts via V_BCKP. | spec 21.5 |
| Rider interface | SOS button (off-board, wired, wakes from System OFF), magnetic buzzer at 2.7 kHz (85 dB at 10 cm), vibration motor (wire pads), one status LED. | spec 21.4 |
| Mechanical | Board 42 × 43 mm, three M2 holes at H1 (2.75, 2.75), H2 (39.25, 2.75), H3 (2.5, 40.5) mm from the top-left corner; buzzer in the fourth corner; sealed shell, flat form factor; LoRa flexible dipole inside the shell. | spec 23 |
| Manufacturing | JLCPCB, 4 layers, 1.6 mm, stack-up JLC04161H-7628 with impedance control, Economic PCBA (single-sided, top), OSP finish, 5 boards. Reflow temperature still open (255 °C Economic vs 245 °C u-blox). | spec 21.6, 21.8, procedure 09 |

## Questions

- **Q-R1 Vibration motor part.** The board has wire pads and a driver, but no motor is specified, so its current and back-EMF cannot be checked. Which motor (or which current range) should the driver be sized for?
