# 15 — Capture bench: which frame survives a collision

Decides the simulator's capture rule (ADR 0016, spec 11.7, 25.5 step 2), the biggest unknown in the channel model:

- **`sum`**, the default: the stronger frame survives a collision if it is at least `capture_db` (6 dB) above the other, whatever the arrival order;
- **`preamble_lock`**: the receiver locks onto the first preamble it hears. A later frame takes the lock only while that preamble is still on air (about 12.5 ms at SF7), and only if it is `capture_db` stronger. After that it is lost, however strong.

The two rules disagree when the stronger frame arrives more than about 12.5 ms after the weaker one. This procedure measures exactly that, conducted, with no antennas.

## What you need

- **Three radios running `fw-modem`** (procedure 01): A and B transmit, RX receives. The reference kit is one; rev B boards converted to modems (ADR 0121) or two more RAK4631 kits are the others. This procedure waits for the third radio.
- **A 3-port 868 MHz power splitter/combiner** with SMA connectors (any 2-way splitter rated 800–1000 MHz, about 3.5 dB per path).
- **Attenuation:** 30 dB fixed on each transmitter path, and a step attenuator (0–30 dB in 1 dB steps) on B's path. Fixed SMA attenuators also work, swapped per step.
- **Pigtails** from each board's IPEX connector to SMA, and a 50 Ω termination.
- **Shielding:** each board in a closed metal tin, or at least 2 m apart. At 0 dBm a bare board leaks through the air past the attenuators.

**Never transmit into an open connector.** Every transmitter output must reach the splitter or a 50 Ω load before any TX.

## Setup

1. Wire A → 30 dB → splitter port 1, B → 30 dB → step attenuator → splitter port 2, splitter common → RX. Each transmitter puts 0 dBm − 30 dB − 3.5 dB ≈ −34 dBm into RX, far above sensitivity (−124.5 dBm) and far below the SX1262's input limit. The capture rule depends on the power *difference*, not the level.
2. **Leakage check.** Disconnect B's cable at the splitter and terminate both ends with 50 Ω loads. Run one capture pass (below) with `--offsets 0 --pairs 20`. RX must decode only A, in every pair. If it decodes B, B is leaking through the air: shield it better and repeat. Do the same for A.
3. Note each modem's port, for example `/dev/tty.usbmodemRX`, `…A`, `…B`.

## Steps

The tool sends one SEEN from A and one from B per pair, B shifted by each offset, 50 pairs per offset. It prints which one RX decoded and appends every pair to a CSV. Offsets are B's start minus A's, from −40 to +40 ms. A SEEN lasts 51 ms, so every offset overlaps.

For each power step ΔP = 0, 2, 4, 6, 8, 10 and 15 dB (B **weaker** by ΔP, set on the step attenuator), run:

```sh
uv run docs/procedures/tools/modem_bench.py capture --port /dev/tty.usbmodemRX \
    --tx-a /dev/tty.usbmodemA --tx-b /dev/tty.usbmodemB \
    --label weaker-b-dp6 --csv capture.csv
```

Then swap the step attenuator to A's path and repeat, B now **stronger** by ΔP (`--label stronger-b-dp6`). Fourteen runs of about 15 minutes each: 450 pairs, each about 1.8 s with its listening window. Each run costs a transmitter about 23 s of airtime (450 SEENs of 51 ms), and its duty ledger allows 360 s an hour, so about 4 runs an hour never reach the limit. Any `rejected: duty cycle` line means runs were started back to back too fast: wait a few minutes and repeat that run.

Check the `measured_offset_ms` column in the CSV against `offset_ms`. They should agree within about 2 ms. A larger spread means USB timing is too loose for this measurement: note it.

## Reading it

With B stronger by ΔP ≥ 6 dB:

| B arrives | `sum` predicts | `preamble_lock` predicts |
| --- | --- | --- |
| before A (offset < 0) | B | B |
| within A's preamble (0 to about +12 ms) | B | B |
| after A's preamble (+20, +40 ms) | B | **none**: RX is locked on A, and A drowns under B |

With B weaker by ΔP ≥ 6 dB, both rules predict A. Below 6 dB, both predict mostly none. The table the tool prints shows which rule the SX1262 follows, and where its real threshold sits.

## Paste back

- `capture.csv`.
- The printed table of every run.
- The leakage check result.
- The splitter and attenuator part numbers, and their measured losses if you have a way to measure them.

`analysis/calibrate.py` does not read this yet. The result is an ADR choosing `capture` and `capture_db` for the simulator's defaults (ADR 0016).
