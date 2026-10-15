# Research snapshots: hardware and conformity

Dated research notes behind the part choices in spec 21 and `hw/parts/`, and the conformity analysis in spec 22. Each fact cites its source. Stock and prices are live values from the day in the file name and go stale fast: re-check them before an order. **UNVERIFIED** marks what could not be confirmed.

| File | Topic |
| --- | --- |
| [2026-10-06-rak4630.md](2026-10-06-rak4630.md) | RAK4630 SKUs, JLC/LCSC availability, full pad table, footprint, power modes, reference designs, CE certificate |
| [2026-10-06-gnss.md](2026-10-06-gnss.md) | u-blox lineup (M10, M10N, M11N, F10), interfaces, currents, prices, antenna requirements |
| [2026-10-06-parts.md](2026-10-06-parts.md) | Accelerometer (LIS3DH → LIS2DH12 register check), IMU, barometer, flash, charger, regulator, switches, protection, ESD, buzzer, Hall/reed, connectors |
| [2026-10-06-conformity-eu.md](2026-10-06-conformity-eu.md) | RED conformity routes, OJ-cited standards, module integration (EG 203 367), Delegated Regulation 2022/30, CRA, making available, Batteries Regulation |
| [2026-10-06-conformity-ch-it.md](2026-10-06-conformity-ch-it.md) | Swiss FAV and the MRA, Italian rules, spectrum, trial licences, WEEE and battery registration, test-lab prices, finished-tracker alternative |
| [2026-10-06-manufacturing.md](2026-10-06-manufacturing.md) | JLCPCB Economic and Standard PCBA fees, PCBWay, Seeed, Aisler, Eurocircuits, import into CH and IT, cost-per-board estimates |
| [2026-10-08-enclosure-manufacturing.md](2026-10-08-enclosure-manufacturing.md) | JLC3DP and PCBWay processes, materials, design rules, inserts, watertightness, UV, prices for the tag enclosure |
| [2026-10-08-enclosure-parts.md](2026-10-08-enclosure-parts.md) | Cell, USB-C, SOS button, vent, antennas, motor, O-ring gland, fasteners and GoPro geometry for the tag enclosure |
| [2026-10-14-ai-native-hardware-stack.md](2026-10-14-ai-native-hardware-stack.md) | AI-assisted hardware toolchain survey, October 2026: hardware as code, KiCad 10 and its MCP servers, routers, parts, CI, manufacturing. Not independently re-checked; ADR 0123 weighs it |
| [2026-10-15-jlc-reflow.md](2026-10-15-jlc-reflow.md) | JLCPCB Economic and Standard reflow against the MAX-M10S (245 °C) and U.FL (250 °C), J-STD-020 class, other assemblers, field evidence |
| [2026-10-15-gnss-saw-and-ldo.md](2026-10-15-gnss-saw-and-ldo.md) | GNSS L1 SAW filters stocked at JLC (rejection at 869 MHz and 2.4 GHz, power rating, footprints, vendor terms) and the RT9080-30GJ5 |
