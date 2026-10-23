# 0131 — Capacity: the channel plan first, two modems before a concentrator, the default channel off 869.525 MHz

Date: 2026-10-23 · Status: Proposed · Spec 5, 8, 11, 17 (M8), 19, 23.4, 25.2 (F2, F4, F6, F9, F10), 25.3 (I8–I11, I14, I18), 25.8

## Context

Giorgio asked (2026-10-23) how an SX1302 or SX1303 concentrator would let the station support more bands and more devices.

**What a concentrator is**

- A gateway baseband with two radio front-ends:
  - up to 8 channels of 125 kHz, each demodulating every SF at once;
  - one single-SF channel of up to 500 kHz;
  - all inside one region's band.
- **Half-duplex across every channel.** A SEEN (about 51 ms) deafens the station on all of them.
- **Hardware timing.** Microsecond timestamps (32-bit, wrapping after about 71 minutes) and scheduled TX, the same model as section 8's `tx_at_us`.
- **Sync word.** Semtech's `sx1302_hal` sets the LoRa sync word to private 0x12 or public 0x34 only (`sx1302_lora_syncword`). Ours is 0x12 (5), so it fits. Meshtastic's 0x2B does not.
- **Parts.** RAK2287 (SX1302) and RAK5146 (SX1303):
  - mini-PCIe cards, with SPI for a Pi HAT or with USB;
  - one SKU per region;
  - the RAK5146's listen-before-talk option adds an SX126x.

**What limits capacity is collisions on the one channel every tag shares** (F2, F4). A concentrator removes the station's one-receiver limit, not that. With every tag on 869.525 MHz at SF7, it hears exactly what today's modem hears.

**"More bands" means two things.**

- **Other EU sub-bands.**
  - Only 869.40–869.65 MHz allows 500 mW ERP, at a 10 % duty cycle (5).
  - Secondary sources give:
    - 868.0–868.6 MHz at 25 mW and 1 %;
    - 869.7–870.0 MHz at 5 or 25 mW (they disagree);
    - 868.6–868.7 and 869.65–869.7 MHz as alarm bands.

    None of these is checked against the current ERC/REC 70-03.
  - 25 mW is 13 dB below 500 mW. Over water that is about half the range [calc]: F3 scales with d⁴, and 10^(−13/40) ≈ 0.47.
  - Beacons on such a channel would halve the distance at which lost contact works.
- **Other regions** (US915). These need a different concentrator SKU and a different tag antenna, matching and certification. That is a product question, not a station one.

**The channel arithmetic.**
- The sub-band holds exactly two 125 kHz channels: 869.4625 MHz (869.400–869.525) and 869.5875 MHz (869.525–869.650).
- Today's 869.525 MHz spans 869.4625–869.5875 and overlaps both. Any two-channel plan therefore moves the default first.
- That is a parameter change while every unit is in the lab, and a fleet migration after (ADR 0111, 25.6).
- MeshCore's EU narrow preset is reported at 869.618 MHz, 62.5 kHz (F6, unverified), inside the upper channel.

## Decision (proposed)

1. **Capacity comes from the tags' channel plan, chosen in the simulator.** This is post-v0 work, done before any deployment beyond about 30 tags.
   - **I9 first:** GNSS-timed slots, about ×2 [calc], with no new radio.
   - **I11 next:** a calling channel (distress, SEEN, SHORE, relays) and a working channel (routine beacons).
     - Tags listen on the calling channel only. Relays (ADR 0112) and a single-radio console or RIB (ADR 0130) therefore still hear every alert.
     - Its gain in a mass event depends on which frames count as calling traffic. The simulator answers that; it already keeps channels apart.
   - **I10 not preferred:** splitting tags across two channels by ID doubles capacity, but halves what a relay and a single-radio RIB hear.

2. **Move the default channel to 869.4625 MHz before units leave the lab**, so that I10 or I11 never needs a fleet migration.
   - The lower channel, because it is clear of MeshCore's preset (unverified).
   - These change together:
     - spec 5;
     - `beacon_core::params`;
     - the scenarios;
     - the modem vectors (`spec/test-vectors/modem-v0.json` carries the frequency), with `just vectors-check` staying clean.

3. **Two station modems before a concentrator.**
   - Two or three RAK4631 modems, or rev B boards (ADR 0121), cover both channels of the sub-band.
   - They keep `fw-modem`, section 8 and the twin unchanged, and they answer F10.
   - The station learns to run several modems in M8, where 23.4 already compares a second, horizontal antenna:
     - a frame heard by two modems is kept once, with the best RSSI and SNR;
     - `radio_down` is raised per modem.

4. **A concentrator only on one of these conditions:**
   - the simulator shows two channels are not enough;
   - several SFs are wanted on one channel (I14);
   - the listen-before-talk variant's spectral scan proves to answer F9.

   Then:
   - **The hardware:** a RAK5146 USB (EU868) behind a bridge process on the host.
     - The bridge runs ChirpStack Concentratord (Rust, MIT) or `sx1302_hal` directly, and speaks section 8 on a pty or socket.
     - So `Station.Radio` and the twin stay unchanged, and the key stays off the radio.
   - **Section 8 grows additively:**
     - RX gains the frequency and the SF;
     - a channel-plan message sits beside CONFIG;
     - TX gains a frequency and an SF;
     - STATUS reports duty per sub-band;
     - the bridge extends the 32-bit timestamps to the u64 modem clock.
   - **The duty ledger becomes per sub-band**, in the modem and in the tags.
   - **The simulator comes first.** It gains a concentrator receiver (channels, SFs, the concurrent-demodulator limit from the datasheet, half-duplex) and finite SF rejection (F6), on which any multi-SF gain rests.
   - **Conformity:** the station's transmitter becomes the concentrator's PA. Check the module's RED status (22).
   - **The concentrator stays on Linux.** No no_std SX1302 driver on the nRF: the HAL loads the chip's firmware and calibrates it (a judgement, not checked).

## Not adopted

- **A concentrator now.** It adds no capacity without a channel plan, and it brings a new driver, a bridge and a conformity question for the pilot's 30 tags (Giorgio, 2026-10-04).
- **Routine beacons on the 25 mW sub-bands.** They halve the range at which lost contact works.
- **I10 as the plan.** See decision 1.

## Consequences

- M8 gains the two-modem station (decision 3), and the channel move (decision 2) if Giorgio takes it.
- The comparison lives in 25.8, and the open questions in 19.
- **Unverified:**
  - the sub-band figures;
  - MeshCore's frequency;
  - the RAK5146's spectral scan;
  - the concentrator's number of concurrent demodulators;
  - the licence of `sx1302_hal`, which would ship in the product.

Sources: [RAK5146 datasheet](https://docs.rakwireless.com/product-categories/wislink/rak5146/datasheet/); [RAK forum, RAK5146 sync word](https://forum.rakwireless.com/t/rak5146-customize-syncword/10854); [ChirpStack Concentratord hardware support](https://www.chirpstack.io/docs/concentratord/hardware-support.html); [Short-range device (Wikipedia)](https://en.wikipedia.org/wiki/Short-range_device); [CEPT EFIS, ERC/REC 70-03 Annex 10](https://efis.cept.org/adhoc_grabber.jsp?annex=10).
