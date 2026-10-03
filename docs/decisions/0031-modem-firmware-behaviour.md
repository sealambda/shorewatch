# 0031 — Modem firmware behaviour

Date: 2026-10-03 · Status: Accepted (protocol unchanged; spec 10.5 updated)

## Context

Spec 8 fixes the wire format. Several behaviours were left open, and lora-phy 3.0.1 has gaps that affect them.

## Decision

1. **CRC-valid frames only.** lora-phy 3.0.1 logs `CRCError` but still returns the payload as received (`sx126x/mod.rs`, `process_irq_event`), and it rounds RSSI and SNR to whole dB.
   - `fw_board::snoop_spi::SnoopSpi` wraps the SPI device and records the GetIrqStatus (0x12) and GetPacketStatus (0x14) responses that lora-phy reads anyway.
   - Frames with `CrcErr` or `HeaderErr` set are counted in `crc_error_count` and dropped.
   - RSSI and SNR are taken from the packet status at full resolution.
   - If a transaction is cancelled (an RX future dropped for a scheduled TX), NSS is released before the next command.
2. **Private sync word only.** lora-phy chooses 0x12 or 0x34 at construction (`enable_public_network`) and cannot switch at runtime. v0 firmware accepts only 0x12 (spec 5). A CONFIG with any other sync word is invalid.
3. **Invalid CONFIG.** It is refused with a LOG line, and reception continues on the last good config. TX is rejected with reason 4 ("bad config") until a valid CONFIG arrives, so the host notices.
4. **HELLO** is sent whenever the host opens the port (DTR), because USB is not enumerated at power-up.
5. **TX queue of 4**, non-overlapping with a 10 ms guard. This handles several tags alerting close together, each answered at its own `rx_done + 400 ms`.
   - Overlap or a full queue → reason 3.
   - In the past → reason 2.
   - More than 5 s ahead, or a bad length → reason 4.
   - Queued airtime counts against the ledger → reason 1.
   - The modem wakes 5 ms before the start time to load the FIFO, so it transmits on time.
6. **Duty cap.** The modem enforces a 10% rolling hour with `beacon_core::duty` and charges airtime before transmitting. Spec 8 says the host "may lower the cap", but protocol v0 has no field for it. Until protocol v1 adds one, the host lowers its effective use by scheduling less.
7. **Watchdog.** A 5 s hardware watchdog, fed only while the radio task's heartbeat is under 45 s old. RX restarts after 30 s of radio silence, so a hung SX1262 (for example BUSY stuck high) stops the heartbeat and the modem resets.

## Consequences

The station sees only frames whose LoRa CRC is valid, with RSSI/SNR resolution good enough for the M8 calibration. If lora-phy changes its SPI call pattern, the snooping must be revisited; its unit test pins the expected sequence.
