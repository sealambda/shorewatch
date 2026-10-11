## 8. Radio modem serial protocol

The modem and its host exchange COBS-framed binary messages over USB CDC-ACM. The same framing runs over a pseudo-terminal in the digital twin and, later, over a BLE serial service on the RIB, so the station cannot tell real hardware from simulation.

**Framing.** Each frame is `msg_type (u8) ‖ payload ‖ crc16 (LE)`, CRC-16/CCITT-FALSE over type and payload, COBS-encoded, terminated by 0x00. A frame that ends in exactly 254 non-zero bytes is encoded with a trailing `0x01` group (ADR 0100); decoders accept both that and the canonical form, and a vector pins the encoder's choice. Integers are little-endian. The modem clock is a u64 microsecond counter since boot.

**Host → modem**

| Type | Name | Payload |
| --- | --- | --- |
| 0x01 | CONFIG | freq\_hz u32, sf u8, bw\_khz u16, cr u8 (5–8 = 4/5–4/8), preamble u16, sync\_word u8, tx\_power\_dbm i8 |
| 0x02 | TX | tx\_at\_us u64 (modem clock; 0 = as soon as possible), len u8, frame bytes |
| 0x03 | PING | token u32 |
| 0x04 | GET\_STATUS | (empty) |

**Modem → host**

| Type | Name | Payload |
| --- | --- | --- |
| 0x81 | RX | rx\_done\_us u64, rssi\_dbm\_x10 i16, snr\_db\_x10 i16, len u8, frame bytes |
| 0x82 | TX\_DONE | tx\_end\_us u64, airtime\_us u32 |
| 0x83 | TX\_REJECTED | reason u8: 1 duty cycle, 2 too late, 3 busy, 4 bad config |
| 0x84 | PONG | token u32, modem\_now\_us u64 |
| 0x85 | STATUS | fw\_version u32, uptime\_s u32, duty\_used\_ms\_last\_hour u32, rx\_count u32, crc\_error\_count u32, then the current CONFIG fields |
| 0x86 | LOG | level u8, UTF-8 text |
| 0x87 | HELLO | protocol\_version u8, fw\_version u32, radio\_chip u8; sent at boot |

**Behaviour**

- The modem receives continuously except while transmitting. It forwards every frame with a valid LoRa CRC and never decrypts.
- `rx_done_us` timestamps the end of reception. The host maps modem time to host time with PING/PONG every 10 s.
- `TX` with `tx_at_us` lets the host schedule SEEN precisely at `rx_done_us` + slot delay. If that moment has already passed, the modem replies TX\_REJECTED reason 2.
- The modem keeps its own rolling one-hour airtime ledger and rejects any TX that would exceed 10%. The host may lower the cap, never raise it.
- On HELLO the host re-sends CONFIG. A hardware watchdog reboots the modem if the radio stops responding.
