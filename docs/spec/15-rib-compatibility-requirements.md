## 15. RIB compatibility requirements

v0 does not build the RIB receiver. These seven rules keep it a drop-in later, and the twin checks them continuously.

1. **Stateless broadcast.** Any receiver with the key decodes every frame; tags keep no state about receivers. A tag's only receive-side state is its bounded relay table (7.9).
2. **Own SEEN slot.** SEEN carries `responder_kind`, and mobiles answer at `rx_done` + 900 ms, so station and RIB never collide (section 7.6).
3. **Transport-independent modem protocol.** The same COBS frames run over USB now and over a BLE GATT serial service later.
4. **Portable core.** `core` stays no\_std and allocation-free, so a thin `core-ffi` crate (std + UniFFI) can wrap it for Android and iOS.
5. **Virtual RIB in every twin run.** `rib-cli`, dispatched on ALERT, must reach the target using RF frames only, with no IP link to the station. It runs as a regression test.
6. **RELAY for any device.** Message type 0x4 wraps another device's frame verbatim with a hop count and the RSSI and SNR it was heard at (6.7). Tags relay distress (7.9), and a mobile responder uses the same frame, under the same rules, to pass on a tag the shore cannot hear (ADR 0112).
7. **ID range reserved.** Mobile responders use 0xF10000–0xF1FFFF.

**Later hardware sketch:** the same RAK4631, or a rev B board or tag in the modem role (ADR 0121), plus BLE (Nordic SoftDevice S140 or an Embassy BLE stack, chosen before the first unit leaves the lab, ADR 0052), an external antenna 1–2 m up on the console or A-frame, 12 V supply, and a phone app that shows a bearing arrow and distance first, the map second.

**Proposed (ADR 0130): the console.** The RIB receiver becomes one role of a single microcontroller product: a modem with a display, buttons and a buzzer. It shows the bearing and distance itself, sounds its own alarm and sends SEEN, so a phone is optional and adds the map over BLE. iPhones need BLE and a native app: they have no generic USB serial, and Safari has no Web Bluetooth. Under a two-channel plan, a single-radio RIB keeps hearing every alert only with a calling channel (I11, ADR 0131). See 20.9.
