## 15. RIB compatibility requirements

v0 does not build the RIB receiver. These seven rules keep it a drop-in later, and the twin checks them continuously.

1. **Stateless broadcast.** Any receiver with the key decodes every frame; tags keep no state about receivers.
2. **Own SEEN slot.** SEEN carries `responder_kind`, and mobiles answer at `rx_done` + 900 ms, so station and RIB never collide (section 7.6).
3. **Transport-independent modem protocol.** The same COBS frames run over USB now and over a BLE GATT serial service later.
4. **Portable core.** `core` stays no\_std and allocation-free, so a thin `core-ffi` crate (std + UniFFI) can wrap it for Android and iOS.
5. **Virtual RIB in every twin run.** `rib-cli`, dispatched on ALERT, must reach the target using RF frames only, with no IP link to the station. It runs as a regression test.
6. **RELAY reserved.** Message type 0x4 is held for a mobile rebroadcasting the latest frame of a tag the shore has lost; it is specified later.
7. **ID range reserved.** Mobile responders use 0xF10000–0xF1FFFF.

**Later hardware sketch:** the same RAK4631 plus BLE (Nordic SoftDevice S140 or an Embassy BLE stack, chosen before the first unit leaves the lab, ADR 0052), an external antenna 1–2 m up on the console or A-frame, 12 V supply, and a phone app that shows a bearing arrow and distance first, the map second.
