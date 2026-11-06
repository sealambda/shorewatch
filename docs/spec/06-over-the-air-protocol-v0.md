## 6. Over-the-air protocol v0

Every frame is a 7-byte cleartext header, an AES-128-CTR encrypted body and a 4-byte CMAC tag: 25 bytes for BEACON and SOS, 19 bytes for SEEN. All integers are little-endian.

**v0 is still open** (ADR 0111): no unit that speaks it has left the lab, so it is amended in place. Bench hardware reflashed with every change does not freeze it. It freezes when the first unit leaves the lab; after that a change bumps the version.

### 6.1 Header (7 bytes, cleartext, authenticated)

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 1 | `ver_type` | High nibble = protocol version (0 for this spec); low nibble = message type |
| 1 | 3 | `src_id` | u24 sender ID; 0x000000 and 0xFFFFFF reserved |
| 4 | 3 | `seq` | u24 per-sender counter, strictly increasing, never reused under one key |

| Type | Name | Sent by | Body |
| --- | --- | --- | --- |
| 0x1 | BEACON | Tag | Position body, 14 bytes |
| 0x2 | SOS | Tag | Position body, 14 bytes |
| 0x3 | SEEN | Station or mobile responder | SEEN body, 8 bytes |
| 0x4 | RELAY | Any tag or mobile responder; never a shore station | RELAY body, 6.7 (ADR 0112) |
| 0x5 | SHORE | Shore station, every `shore_period_s` | SHORE body, 6.8 (ADR 0113) |
| 0x6–0xE | Reserved |  | Receivers drop unknown types |
| 0xF | Reserved: extension | | A later version puts the real type in the next byte, so the type space never runs out. Receivers drop it as unknown (ADR 0122) |

**ID ranges:** tags 0x000001–0x0FFFFF; shore stations 0xF00000–0xF0FFFF; mobile responders 0xF10000–0xF1FFFF. The manufacturer allocates every ID from one global registry and never reuses one, so a device keeps its ID for life and can roam between deployments (ADR 0051). In v0, with a single deployment, `beacon-provision`'s registry file is that registry.

### 6.2 Position body (BEACON and SOS, 14 bytes)

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 3 | `lat` | i24 = round(lat × 2^23 / 90), clamped; ≈ 1.2 m resolution |
| 3 | 3 | `lon` | i24 = round(lon × 2^23 / 180), clamped; ≈ 1.7 m at 46°N |
| 6 | 1 | `speed` | u8, 0.1 m/s units, saturates at 255 (25.5 m/s ≈ 50 kn) |
| 7 | 1 | `course` | u8, degrees × 256 / 360 |
| 8 | 1 | `state` | Low nibble: state enum from section 7 (0–5; receivers reject a higher value). High nibble: alert reason, 0 none, 1 `stopped_timeout`, 2 `impact`, 3 `capsize`, 4 `submersion`, 5 `manual`, 6–15 reserved; receivers accept any reason (ADR 0114) |
| 9 | 1 | `flags` | bit0 fix\_valid, bit1 low\_battery, bit2 impact\_detected, bit3 seen\_received, bit4 responder\_coming, bit5 test\_mode, bit6 resolved\_remotely (ADR 0122), bit7 sensor\_fault: a sensor the tag's profile needs is missing or stalled (ADR 0129) |
| 10 | 1 | `battery` | u8 percent 0–100; 255 = unknown |
| 11 | 1 | `fix_age` | u8 seconds since last valid fix, saturating |
| 12 | 1 | `h_acc` | u8 metres of estimated horizontal accuracy, saturating |
| 13 | 1 | `state_age` | u8 time in current state, rounded down, in two steps (ADR 0136): 0–179 is value × 10 s (to 29 min 50 s); 180–254 is 30 min + (value − 180) × 5 min (to 6 h 40 min); 255 is at least 6 h 45 min |

Without a current fix, the tag still transmits its last known position with `fix_valid` = 0 and a growing `fix_age`. A submerged rider must keep sending whatever gets through.

**`state_age` dates a state without a clock on the tag.** A receiver works out when the state started as its own receive time minus `state_age`, so a station that restarts, or first hears a tag already in ALERT, still knows how long the emergency has lasted (14.7). The value never decreases while the tag stays in a state, so a lower one means the state was left and re-entered (14.3). It is an absolute time only through the receiver's clock: the tag has none it can trust without a fix.

**No fix since boot.** A tag that has never had a fix sends `lat` = `lon` = 0 with `fix_valid` = 0, `fix_age` = 255 and `h_acc` = 255. Receivers treat a position body with `fix_valid` = 0 and `lat` = `lon` = 0 as carrying **no position**: they keep the sender's last known position, if any, and never plot, range or steer to 0°N 0°E. The state, flags and battery fields stay valid. This is a reading rule, not a format change (ADR 0026).

### 6.3 SEEN body (8 bytes)

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 3 | `target_id` | u24 tag being acknowledged |
| 3 | 3 | `target_seq` | u24 seq of the frame being answered |
| 6 | 1 | `level` | 1 = received (automatic), 2 = responder coming (operator), 3 = resolved by operator |
| 7 | 1 | `responder_kind` | 1 = shore station, 2 = mobile responder, 3 = rider tag (reserved) |

### 6.4 Crypto

- **Key.** One AES-128 community key K per deployment, provisioned on every tag, station and future RIB app. A deployment is one operator's: each operator has its own key, even when several share a lake (Giorgio, 2026-11-06; 25.9). Modems never hold it.
- **Derived keys.** K\_enc = AES-ECB(K, 0x01 ‖ 0x00×15); K\_mic = AES-ECB(K, 0x02 ‖ 0x00×15).
- **Encryption.** AES-128-CTR with K\_enc. Counter block = 0x01 ‖ `ver_type` ‖ `src_id` (3) ‖ `seq` (3) ‖ 0x00×7 ‖ block index (1 byte, starting at 1).
- **Integrity.** MIC = first 4 bytes of AES-CMAC(K\_mic, header ‖ ciphertext). Receivers verify before decrypting and drop failures, counting them as foreign or corrupt.
- **Libraries.** Rust: RustCrypto `aes`, `ctr`, `cmac` (no\_std). Elixir fallback: `:crypto` (`aes_128_ctr`, CMAC via `:crypto.mac/4`).

### 6.5 Sequence numbers and replay

- **Persistence.** Each sender stores `seq_reserved` in flash (or SQLite for the station). On boot it sets `seq = seq_reserved`, then writes `seq_reserved += step` before the first transmission, and again whenever `seq` reaches it. The step is 64 for tags and 1024 for the station.
  - **Tags confirm the write.** Until the firmware confirms a reservation as written, the tag asks for the same write again before every transmission. Transmission goes on regardless: in an emergency silence is worse than a reused seq (ADR 0033).
  - **What a failed write costs.** After a reset the tag restarts at the last reservation that reached flash, and the station drops every seq it has already seen as old or duplicate. So the frames lost after the reset equal the frames sent since that write:
    - a transient failure heals at the next transmission, which writes again, so about one frame is exposed instead of up to 1024;
    - a flash that fails every write until a reset exposes every frame sent while it failed, however long that was; the step does not bound it.
  - **Why 64.** A reset loop uses one step per boot, so the 2^24 space lasts about 30 days of a reset every 10 s (10.6), against about 2 days with 1024 (ADR 0039 #4).
- **Station.** The station writes its first reservation at start-up, and extends it by another 1024 once fewer than 64 numbers are left, right after a transmission. So no SQLite write sits between a received emergency frame and its SEEN; writing early never hands out a number that was not persisted first (ADR 0070). The reservation write commits with SQLite `synchronous=FULL`, so it is on disk before it returns; with the station's default `NORMAL` a power cut could roll it back and the station would reuse numbers after reboot (ADR 0093).
- **Wrap.** At 2^24 the sender stops transmitting and logs an error requiring re-provisioning. At one frame per 5 s that is about 2.6 years of continuous use.
- **Receivers** keep, per `src_id`, the highest seq seen plus a 64-entry bitmap. Accept a higher seq (forward jumps up to 2^20) or an unseen seq up to 64 behind; drop duplicates but record their RSSI. Station state survives restarts via SQLite.

### 6.6 Test vectors

`tools/vecgen` writes `spec/test-vectors/v0.json` with key, input fields and expected frame hex. Minimum cases: normal BEACON; BEACON without fix; SOS; SEEN levels 1, 2 and 3; latitude and longitude at 0, ±90 and ±180; speed and age saturation; a frame with a bad MIC. With ADR 0112's code: a RELAY of an SOS, of an ALERT BEACON and of a SEEN at `hops` 1 and 2; and RELAYs that are dropped, for a bad inner MIC, a nested RELAY, a relayed BEACON in state RIDING, and `hops` 0 and 3. With ADR 0113's code: a SHORE, and one with `period_s` 0, which is dropped. With ADR 0122's code: a STOPPED BEACON with `resolved_remotely`. With ADR 0129's code: a RIDING BEACON with `sensor_fault`. With ADR 0114's code: PRE_ALERT `stopped_timeout` (0x13), ALERT `impact` (0x24), SOS `manual` (0x55), an ALERT with reserved reason 15 (accepted), and state 6 with reason 0 (rejected). With ADR 0136's code: `state_age` at the first 5-minute step (1800 s → 180) and inside it (7265 s → 198); the `saturation` case's `state_age_s` input moved from 3000 to 30000 s and kept its bytes. Every earlier frame vector kept its bytes; the `unknown_type` case moved from type 0x5, now SHORE, to 0x6 (ADR 0111). Error cases name the reason a receiver drops the frame: `too_short`, `bad_length`, `unsupported_version`, `unknown_type`, `bad_mic`, `reserved_id`, `bad_field` (a state above 5, a SHORE `period_s` of 0) and `bad_relay` (6.7). Both `core` and the station codec must pass all of them in CI. `vecgen` also writes `spec/test-vectors/modem-v0.json` for the section 8 serial protocol, and `spec/test-vectors/check_vectors.py` re-checks every vector with an independent Python implementation.

**Known limitation:** a shared key lets anyone holding a provisioned device forge frames. Accepted for v0. v1 adds per-device keys with a station-side key table, under a scheme in which an offline station still decodes an SOS from a tag it has never seen (ADR 0051).

### 6.7 RELAY body (ADR 0112)

A RELAY carries another device's frame unchanged. Its header is the relayer's: `src_id` is the relayer, and `seq` comes from the relayer's own counter. Its body is encrypted and its MIC computed exactly as for any other type.

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 1 | `hops` | u8: 1 for a first relay, 2 for a second; receivers accept 1 and 2 and drop anything else. A tag's own `relay_hop_limit` (7.9) only decides whether it relays again |
| 1 | 1 | `rssi_dbm` | i8: RSSI at which the relayer heard the inner frame, saturating |
| 2 | 1 | `snr_db_x4` | i8: SNR in 0.25 dB units, saturating |
| 3 | 19 or 25 | inner frame | The original frame, byte for byte, with its own header and MIC: an SOS, a BEACON with `state` = ALERT, or a SEEN |

A RELAY of distress is 39 bytes (≈ 82.2 ms at SF7), and a RELAY of a SEEN is 33 bytes (≈ 71.9 ms).

**Receivers:**
- verify the RELAY's MIC first, and then the inner frame's MIC;
- drop a RELAY whose inner frame fails its MIC, is another RELAY, is not an SOS, an ALERT BEACON or a SEEN, or whose `hops` is out of range;
- apply the replay window (6.5) twice: to the RELAY under the relayer's `src_id`, and to the inner frame under its own `src_id`. A duplicate inner frame, whether it is the original or another relayer's copy, is dropped after the RELAY itself has been counted.

### 6.8 SHORE body (ADR 0113, 2 bytes)

| Offset | Size | Field | Encoding |
| --- | --- | --- | --- |
| 0 | 1 | `tx_power_dbm` | i8: the station's conducted TX power |
| 1 | 1 | `period_s` | u8: seconds until the next SHORE, before jitter; never 0 |

The frame is 13 bytes, about 46.3 ms at SF7. Tags accept it only from a shore-station ID; stations log one from another station as a neighbour heard and otherwise drop it.
