# 0051 — Manufacturer-allocated global IDs; tags work at any spot

Date: 2026-10-05 · Status: Accepted (Giorgio, 2026-10-05)

## Context

Spec 6.1 had the provisioning tool allocate IDs from a per-deployment registry, and spec 6.4 uses one community key per deployment.

Giorgio, 2026-10-05:

- the project allocates IDs as the manufacturer, and possibly as the seller;
- a rider may buy their own tag, or a school may rent tags out, and both stay valid;
- a tag should work wherever there is a community.

## Decision

- **One global registry.** The manufacturer allocates every device ID from a single registry: tags 0x000001–0x0FFFFF, shore stations 0xF00000–0xF0FFFF and mobile responders 0xF10000–0xF1FFFF. IDs are never reused, and a device keeps its ID for life.
- **Owned or rented.** Both ownership models are supported.
  - The ID, and from v1 the device key, belong to the device.
  - Who rides the tag is bound at the station per session (`Station.Roster`, spec 14).
  - A rider-owned tag may also be linked to a rider profile, opt-in.
- **Any spot.** A tag must work at every station. This is a v1 requirement. v0 stays a single deployment with a shared key.

## Consequences

- **Keys.** v0 tags decode only where their deployment's community key is held. Roaming needs per-device keys, already planned for v1 (spec 6.4).
  - Whatever scheme v1 picks must meet one safety requirement: **a station that is offline still decodes an SOS from a tag it has never seen.**
  - Candidates, to decide in v1:
    - Per-device keys synced to stations whenever an uplink exists, plus enrolment at check-in, over the dock or BLE, for tags newer than the station's last sync.
    - Device keys derived from a master key that every station holds. No sync is needed, but one stolen station exposes every tag.
    - A combination of the two.
  - The v0 frame format already allows per-device keys. Receivers can select the key by the cleartext `src_id`, and a SEEN can be sealed under the target tag's key, so a tag only ever needs its own key.
- **Launch zones.** Zones are per spot, but they are provisioned into the tag (at most 8, spec 10.3). A visiting tag without the spot's zones would pre-alert on the beach. Before tags roam, zones must come from the spot: loaded at check-in over the dock or BLE, or sent over the downlink (spec 20.6).
- **Registry tooling.** `beacon-provision`'s registry is per deployment and bound to one community key's check value.
  - While a single deployment exists, that registry is the global registry.
  - Before a second deployment or the first unit sold, it splits into a global ID registry and per-deployment key and roster data.
  - The code is unchanged for now.
- **Before units leave the lab.** Spec 20.8 lists what goes with manufacturer identity: a registered USB PID (ADR 0030) and access-port protection (spec 19).
