## 5. Radio parameters and regulatory limits

All devices use one fixed LoRa channel at 869.525 MHz, SF7/BW125, inside the EU 869.40–869.65 MHz sub-band, which allows 500 mW ERP at a 10% duty cycle and applies identically in Italy and Switzerland. Every value below is configurable; SF and interval are confirmed by the M2 sweep.

| Parameter | Default | Notes |
| --- | --- | --- |
| Centre frequency | 869.525 MHz | The whole channel must stay within 869.400–869.650 MHz |
| Bandwidth | 125 kHz |  |
| Spreading factor | 7 | Sweep 7–9 in M2 |
| Coding rate | 4/5 |  |
| Preamble | 8 symbols |  |
| Header / CRC | Explicit header, CRC on |  |
| Sync word | Private, 0x12 (SX126x register value 0x1424) | Differs from LoRaWAN (0x34) and Meshtastic (0x2B) |
| Tag TX power | 22 dBm conducted | ERP = P + antenna gain − cable loss − 2.15 dB must stay ≤ 27 dBm (500 mW) |
| Station TX power | 14 dBm | Used only for SEEN and the SHORE beacon (ADR 0113) |
| Duty cycle | ≤ 10% per transmitter over a rolling hour | Enforced in the tag scheduler and in modem firmware |
| Airtime, 25-byte frame | ≈ 61.7 ms | Semtech formula; validate against Semtech's LoRa calculator |
| Airtime, 19-byte SEEN | ≈ 51.5 ms | Same formula |

The sub-band is shared with Meshtastic's EU default channel. Different sync words mean neither side decodes the other, but their frames still collide, so the simulator models background traffic as a configurable Poisson rate (default 0).

The airtime formula, used in `core::airtime` and in tests:

```latex
T = (n_{pre} + 4.25)\,T_{sym} + \left(8 + \max\left(\left\lceil \frac{8PL - 4SF + 28 + 16\,CRC - 20\,IH}{4(SF - 2DE)} \right\rceil (CR + 4),\ 0\right)\right) T_{sym}, \quad T_{sym} = \frac{2^{SF}}{BW}
```

PL = payload bytes, IH = 1 for implicit header, DE = 1 when low-data-rate optimisation is on (symbol time above 16 ms), CR = 1 for 4/5.
