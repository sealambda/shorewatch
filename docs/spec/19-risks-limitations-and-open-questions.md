## 19. Risks, limitations and open questions

The one risk that can sink the concept is a submerged or low antenna losing most packets; everything else has a known mitigation.

| Risk or limitation | Impact | Mitigation |
| --- | --- | --- |
| Antenna at or under the water loses most frames | Core concept | M8 float test as early as possible; compare helmet, vest and board mounts; lost-contact rule as a backstop |
| Shared community key allows forged frames | False alerts possible | Accepted for v0; per-device keys and a station key table in v1 |
| Key stored in plain internal flash | Key extractable from a lost tag | Accepted for v0; nRF52840 access-port protection or a secure element later |
| One channel limits capacity | Roughly tens of riders per spot | M2 sweep quantifies it; SX1302 concentrator and several channels later |
| Sub-band shared with Meshtastic's EU default | Extra collisions | Background traffic in the simulator; check local traffic during M8 |
| Rustler NIF cross-compiling for Nerves | Station build friction | Pure Elixir codec fallback validated by test vectors |
| BLE maturity in embedded Rust | Delays the RIB receiver | Evaluate SoftDevice S140 against Embassy BLE at the RIB phase |
| Own radio device needs RED conformity before sale | Cannot sell tags | Certified modules for testing; plan the RED assessment before any paid pilot units |
| Not a certified distress device | Liability | UI and product copy say "awareness tool, call 112 in an emergency" |

**Open questions for Giorgio**

- [ ] Candidate station sites on upper Lake Como: coordinates, mounting height, power available
- [ ] Sample GPX/FIT sessions and one phone sensor log from a ride
- [x] Which sport profile comes first (wing or kite)? Wing (ADR 0002)
- [x] Repository host and CI: local only for now; the workflow is host-agnostic (ADR 0002)
- [x] License: closed for now; decide before any paid pilot (ADR 0002)
- [x] Product name to replace the `beacon` codename: keep `beacon` for now (ADR 0002)
- [ ] Acceptable false-alarm targets (sections 13 and 16)
