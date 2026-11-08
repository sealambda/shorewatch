## 2. Project overview

**Name.** The product's public and commercial name is **Shorewatch**. `beacon` stays the internal codename for crates, packages and the repository's code (ADR 0002). Public text never calls the product a beacon: the word suggests a certified distress device.

A low-cost LoRa system that shows a spot's rescuers where every wing-foil and kite rider is, and raises an alarm when one needs help, with no dependency on internet or cellular coverage.

Riders on lakes and coasts are hard to see. Typical incidents are the wind shutting off and leaving riders stranded, gear failure, and injury after a crash at speed. PLBs and satellite messengers are expensive and alert distant services or contacts, not the people with a boat 500 m away.

**v0 goals**

1. A tag on the rider broadcasts GNSS position and state every 5–30 s.
2. A shore station receives, tracks, detects events, sounds an alarm and shows a live map over its own Wi-Fi.
3. Alerts come from an SOS button and from automatic rules (stopped too long, impact, lost contact).
4. The operator's acknowledgement reaches the rider's tag ("seen", "help coming"), relayed by a nearby rider's tag when the station cannot reach it directly (ADR 0112).
5. Everything is verified in simulation before hardware.
6. Custom boards for the tag and the modem, designed as code and checked in CI before anything is ordered (section 21).

**Non-goals for v0:** a certified distress device; cloud or multi-site operation; the RIB receiver hardware and phone app (but v0 must stay compatible, section 15); per-device key management. Tags relaying distress for each other was a non-goal until ADR 0112 adopted it (7.9).

**Never in scope** (ADR 0120): mountain and forest sports, where coverage is an infrastructure problem and the rescue chain is mountain rescue; paragliding, which FANET and FLARM already serve; and avalanche rescue, ever: avalanche transceivers are a standardised 457 kHz system, and this device must never be presented as one. Water sports beyond wing and kite are sport profiles (section 24).

**After v0** the platform grows into a community of riders, schools and spots, with statistics, gamification and weather (section 20). v0 hardware and formats keep that growth possible without a hardware recall.

**Principles**

- **Broadcast and stateless.** Tags broadcast, and listen only to relay another rider's distress (ADR 0112). Any receiver with the community key decodes every frame. There are no joins and no sessions.
- **Local-first.** The station is the source of truth on site. Internet is optional and only used for later sync.
- **One core everywhere.** The same Rust `core` crate (codec, crypto, state machine, scheduler) runs in the tag firmware, the simulator, the station via a NIF, and later the RIB app.
- **Simulation-first.** Every feature lands with a simulated test. Hardware tests cover only what simulation cannot answer: a submerged antenna and real-world range.
