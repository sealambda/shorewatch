# Shorewatch specification, v0

First written in October 2026 by Giorgio Azzinnaro.

This directory is the source of truth for the system. The spec changes first, then the code, and each decision with a real alternative is recorded as an ADR in [`../decisions/`](../decisions/README.md). In the code, Shorewatch goes by its internal codename `beacon`.

New here? Read the [overview](02-project-overview.md) and the [architecture](03-system-architecture.md) first. The radio and its protocol are sections 5, 6 and 8, the tag's behaviour is 7, the station is 14, and the hardware is 18, 21 and 23.

1. [Working conventions](01-working-conventions.md)
2. [Project overview](02-project-overview.md)
3. [System architecture](03-system-architecture.md)
4. [Repository layout and toolchains](04-repository-layout-and-toolchains.md)
5. [Radio parameters and regulatory limits](05-radio-parameters-and-regulatory-limits.md)
6. [Over-the-air protocol v0](06-over-the-air-protocol-v0.md)
7. [Tag behaviour](07-tag-behaviour.md)
8. [Radio modem serial protocol](08-radio-modem-serial-protocol.md)
9. [Core crate](09-core-crate.md)
10. [Firmware (tag and modem)](10-firmware-tag-and-modem.md)
11. [Simulator and digital twin](11-simulator-and-digital-twin.md)
12. [Coverage modelling pipeline](12-coverage-modelling-pipeline.md)
13. [Event-algorithm replay and tuning](13-event-algorithm-replay-and-tuning.md)
14. [Station software](14-station-software.md)
15. [RIB compatibility requirements](15-rib-compatibility-requirements.md)
16. [Testing, CI and regression thresholds](16-testing-ci-and-regression-thresholds.md)
17. [Milestones](17-milestones.md)
18. [Hardware bill of materials](18-hardware-bill-of-materials.md)
19. [Risks, limitations and open questions](19-risks-limitations-and-open-questions.md)
20. [Platform evolution](20-platform-evolution.md)
21. [Custom boards](21-custom-boards.md)
22. [Conformity: CE, RED, CRA and related rules](22-conformity.md)
23. [Enclosure, antennas, battery and connectors](23-enclosure-antennas-and-power.md)
24. [Sport profiles](24-sport-profiles.md)
25. [Radio protocol: review findings and future work](25-radio-protocol-review-and-future-work.md)
