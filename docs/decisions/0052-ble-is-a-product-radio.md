# 0052 — BLE is a product radio

Date: 2026-10-05 · Status: Accepted (Giorgio, 2026-10-05)

## Context

- **Hardware.** The nRF52840 on the RAK4631 has a BLE radio with its own antenna connector, separate from LoRa.
- **v0 firmware** uses no SoftDevice and no BLE (spec 10).
- **The RIB** already plans a BLE link to a phone (spec 15).
- **Compliance.** Adding a radio function after the RED conformity assessment means updating the test reports and the technical file (spec 19).

## Decision

- **Scope.** BLE is part of the product, on tags and on the RIB modem, from the first unit that leaves the lab. The station's modem talks USB to its host and does not need BLE.
- **Uses.**
  - Provisioning and settings from a phone.
  - Check-in at the station.
  - Session upload (ADR 0050).
  - Firmware updates (ADR 0053).
  - The RIB modem's phone link (spec 15).
  - An instructor app.
- **Shore use only.** BLE never carries safety traffic, and never delays a LoRa transmission or RX window. On the water, the body and the water absorb 2.4 GHz anyway.
- **Compliance.** The first RED assessment covers BLE, even if BLE firmware ships later. Confirm the approach with the test lab.
- **Antennas.** Every tag gets a 2.4 GHz antenna, starting with the bench build (spec 18, ADR 0054).
- **v0 firmware** stays without BLE.

## Consequences

- **Stack choice moves earlier.** The BLE stack must be chosen before the first unit leaves the lab rather than at the RIB phase, because it fixes the flash layout (ADR 0053). The candidates:
  - Nordic's S140 SoftDevice through `nrf-softdevice`. It occupies fixed low flash addresses.
  - The SoftDevice Controller through `nrf-sdc`, with the TrouBLE host. It links into the application image.
- **Power.** BLE current on a tag is measured before shipping. A reasonable default is to advertise only while docked, IDLE or inside a launch zone. The session current target (spec 10.1) stays the limit.
