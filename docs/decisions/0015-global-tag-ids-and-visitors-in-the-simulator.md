# 0015 — Global tag IDs and visiting tags in the simulator

Date: 2026-10-06 · Status: Accepted 2026-10-12 by Giorgio. Amends the identities section of ADR 0006.

## Context

ADR 0051 has the manufacturer allocate every device ID from one global registry. A tag keeps its ID for life and may ride at any spot. The simulator assumed the opposite: ADR 0006 fixed **tag ID = rider number**, and the engine relied on it in several places:

- tag creation;
- two station-output lookups;
- the RIB's "reached" check;
- `is_tag`, and with it the HIL clash check;
- the twin's `/state`;
- the alert record.

The station's code keys everything by device ID and does no rider-number arithmetic (`station/lib`), but no test ran it against a spot whose tags were not numbered 1 to N.

ADR 0051 also names two risks of roaming, both left to v1:

- a visiting tag provisioned under another deployment's key goes unheard, SOS included;
- a visiting tag without the spot's launch zones pre-alerts on a foreign beach.

The simulator is where both can be measured before v1 chooses a key scheme and a way to load zones.

ADRs 0050, 0052, 0053 and 0054 need no simulator change:

- the simulated LoRa channel already carries only safety traffic;
- v0 firmware has no BLE, session log or bootloader;
- the growth hardware is idle in v0.

## Decision

- **Tag IDs come from the scenario.** `riders.first_id` gives a contiguous block (a school's fleet); `riders.ids` lists them one by one (rider-owned tags bought at different times). Without either, tag ID = rider number, so ADR 0006 consumers and the station e2e suite are unchanged.
  - Every ID must be a tag ID (0x000001–0x0FFFFF) and unique across riders and visitors.
  - `first_id` and `ids` exclude each other, and `ids` must have `count` entries.
- **Rider numbers stay the handle.** Rider numbers address riders in scenario events, control commands (`sos 7`) and metrics. Tag IDs go on air. The engine maps between them with a lookup table, never by arithmetic.
- **Random streams stay keyed by rider number.** Results do not depend on which IDs a spot's tags carry.
- **Visitors.** `[[visitors]]` groups add tags from other deployments, numbered after the home riders.
  - They launch from this spot's beach and share the `[riders]` distributions.
  - `zones = "none"` (default) gives their tags no zone that covers this spot. `"spot"` stands for the v1 fix of loading zones at check-in.
  - `community_key` stands for their home deployment's key. Omitted, it is this deployment's key, which stands for a working v1 key scheme.
  - No per-device key scheme is modelled; v1 chooses one (ADR 0051).
- **Metrics.** Rider metrics keep covering the deployment's own tags, so adding visitors does not change what an existing number means. Visitors still load the channel. They get their own summary (spec 11.7).
  - `prealert_ashore` counts PRE_ALERT entries while the rider is on the beach. It is reported for home riders and visitors alike.
- **Twin.**
  - `GET /state` keeps `rider` and `id`, now distinct, and adds `visitor`.
  - The `state` and `seen` log events carry `id` next to `rider`.
  - The HIL bridge refuses a real tag whose ID equals a virtual tag's ID. Before, it refused any ID up to the rider count.
- **Stream labels.** Random-stream labels were `1000·k + rider`, so they collided from rider 1001 on. Labels for rider numbers ≥ 1000 now come from a disjoint range. Below 1000, every stream is unchanged.

## Consequences

- **No change by default.**
  - With default IDs, every batch metric is unchanged apart from the new fields. This was checked on three scenarios × 4 runs cut to 1,800 s, run and summary JSON both.
  - Every `sim regress` line is identical.
  - The station e2e suite passes against the twin unchanged. It runs with default IDs and no visitors.
  - Moving IDs (`first_id = 0x0A0000`, or ten scattered `ids`) leaves every rider metric identical. A test pins this.
- **The roaming risks, measured.** `scenarios/upper-como-visitors.toml`, 20 runs, seed 51: 30 home tags, plus 3 visitors under a foreign key and 3 under this deployment's key without zones. Every visitor has sessions of 60–90 min.

  | Who | Measured |
  | --- | --- |
  | Home riders | SOS detected 20 of 20 (p95 9.9 s); no PRE_ALERT on the beach; a position younger than 30 s for 95.6% of riding time with 36 tags on air, against 97.1% for the same 30 riders alone |
  | Visitors, foreign key | The station's radio decodes their frames, but the station accepts none: SOS detected 0 of 20 |
  | Visitors, our key, no zones | SOS detected 20 of 20. After their sessions they pre-alert on the beach: 0.77 `tag_prealert` and 0.07 `tag_alert` false alerts per visitor rider-hour |
  | The same with `zones = "spot"` | No false alerts on visitors |

  - Visitors without zones entered PRE_ALERT on the beach 337 times, about 2.8 per session. Half of those came from the foreign-key group, which the station cannot hear.
  - Unheard visitors still load the channel.
- **What v1 must deliver.** Both of the ADR 0051 conditions are needed: a key scheme that lets the station decode a never-seen tag, and zones loaded at check-in. The simulator can now test either before v1 is designed.
- **Station not yet exercised.** No station code changed. A station receiving registry IDs or a visitor's foreign-key frames from the twin has not been tested yet. `just twin scenarios/upper-como-visitors.toml` is the way to check it: the station should list devices from 0x000101 and count the foreign frames as MIC failures. The e2e suite looks riders up by tag ID, so it cannot run this scenario as it stands.
