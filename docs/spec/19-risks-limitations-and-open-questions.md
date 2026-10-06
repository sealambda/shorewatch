## 19. Risks, limitations and open questions

The one risk that can sink the concept is a submerged or low antenna losing most packets; everything else has a known mitigation.

| Risk or limitation | Impact | Mitigation |
| --- | --- | --- |
| Antenna at or under the water loses most frames | Core concept | M8 float test as early as possible; compare helmet, vest and board mounts; lost-contact rule as a backstop |
| Shared community key allows forged frames | False alerts possible | Accepted for v0; per-device keys and a station key table in v1 |
| Key stored in plain internal flash | Key extractable from a lost tag | Accepted for v0; enable nRF52840 access-port protection before units leave the lab (spec 20.8), a secure element later |
| One channel limits capacity | Roughly tens of riders per spot: a station position younger than 30 s for 97% of riding time at 30 riders and 94% at 45 (ADR 0010, 0013). Community growth hits this first | v0 and the pilot target a school with ≤ 30 tags (Giorgio, 2026-10-04), so capacity work (listen-before-talk with SX1262 CAD, a longer RIDING interval, several channels or an SX1302 concentrator) is post-v0 |
| Roaming tags reach stations that lack their key or are offline | A visiting rider's SOS goes unheard | v0 is a single deployment. The v1 key scheme must let an offline station decode an SOS from a tag it has never seen (ADR 0051) |
| Visiting tags lack the spot's launch zones | Pre-alerts on a foreign beach | Before tags roam, zones come from the spot, at check-in or over the downlink (ADR 0051) |
| Gamification rewards risk-taking | A safety product pushes riders beyond their level | Reward time on the water and progression; no open speed or distance-from-shore rankings (spec 20.7) |
| Location data of identifiable riders, many of them minors | GDPR and Swiss FADP obligations | Opt-in, retention limits, pseudonymous IDs, aggregate-only public views. Consent and retention are open questions below |
| Sub-band shared with Meshtastic's EU default | Extra collisions | Background traffic in the simulator; check local traffic during M8 |
| Rustler NIF cross-compiling for Nerves | Station build friction | Pure Elixir codec fallback validated by test vectors |
| BLE maturity in embedded Rust | Delays BLE on tags and the RIB | Choose between S140 (`nrf-softdevice`) and the SoftDevice Controller with TrouBLE (`nrf-sdc`) before the first unit leaves the lab, because the choice fixes the flash layout (ADR 0052, 0053) |
| Own radio device needs RED conformity before sale | Cannot sell tags | Certified modules for testing. Plan the RED assessment before any paid pilot units, with BLE in scope (ADR 0052) |
| Not a certified distress device | Liability | UI and product copy say "awareness tool, call 112 in an emergency" |

**Known issues (review of 2026-10-04, not yet fixed)**

- **Station, M8 appliance config:** `prod.exs` forces SSL, the URL host defaults to `example.com`, and the default `check_origin` would reject the LiveView socket on `rescue.local`. Fix these when building `station_fw`.
- **Station:** each SEEN writes an `events` row synchronously in `Station.Responder`, which delays the SEENs behind it. Move it off the hot path if SEEN timing tightens.
- **Station, found by the ADR 0060 tests (2026-10-06):**
  - **Position retention.** `Station.Janitor` deletes `positions` older than 7 days, and its doc cites 14.5. But 14.5 and the open question below call retention undecided. Align the code or the spec when retention is decided.
  - **Codec error atoms.** The NIF and pure-Elixir codecs return different error atoms for some malformed inputs. ADR 0022 says the backends must agree. Wire bytes are not affected.

    | Input | NIF | Pure |
    | --- | --- | --- |
    | SEEN with missing fields | `:bad_term` | `:unknown_type` |
    | `tx_rejected` reason outside 1–4 | `:bad_value` | `:unknown_type` |
    | RX frame over 255 bytes | `:too_long` | `:unknown_type` |
    | PONG or GET_STATUS with a trailing byte | `:too_long` | `:truncated` |

    Both backends also truncate out-of-range values on encode instead of rejecting them, e.g. SEEN level 0 or 300.
  - **Oversize TX.** `Station.Radio` reports an oversize TX frame as `:not_connected`. SEEN frames (19 bytes) cannot reach that limit.
- **Simulator:**
  - shadowing is drawn per frame, which is optimistic for stationary tags;
  - capture ignores arrival order;
  - the incident flag is sticky;
  - `regression/sos-los` never submerges the SOS rider, so it is the best case;
  - HIL-injected frames bypass the air model.

  All are in ADR 0011 or 0012.
- **Firmware:** `lora.rx()` is cancelled inside `select3`, the watchdog misses hung sensor tasks, and there are timestamp offsets. See ADR 0034. Everything in ADR 0034 is unverified until the M6 procedures run.

**Open questions for Giorgio**

- [ ] Candidate station sites on upper Lake Como: coordinates, mounting height, power available
- [ ] Sample GPX/FIT sessions and one phone sensor log from a ride
- [x] Which sport profile comes first (wing or kite)? Wing (ADR 0002)
- [x] Repository host and CI: local only for now; the workflow is host-agnostic (ADR 0002)
- [x] License: closed for now; decide before any paid pilot (ADR 0002)
- [x] Product name to replace the `beacon` codename: keep `beacon` for now (ADR 0002)
- [ ] Acceptable false-alarm targets (sections 13 and 16)
- [x] Who allocates device IDs? The manufacturer, from one global registry. Riders may own tags and schools may rent them out (ADR 0051)
- [x] BLE? Part of the product from the first unit that leaves the lab (ADR 0052)
- [x] Growth hardware? Fitted from the bench build on, idle in v0 (ADR 0054)
- [ ] Rider-data consent and retention: `positions` has no retention limit (14.5), and community features need an opt-in and retention policy, especially for minors (spec 20.7). Deferred while the system is a prototype (Giorgio, 2026-10-05); it must be decided before units leave the lab (spec 20.8)
- [x] Two data paths and a field-update bootloader? Yes (ADR 0050, 0053)
