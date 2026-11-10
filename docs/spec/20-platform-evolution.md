## 20. Platform evolution

v0 is the safety core for one spot. The platform is meant to grow into a community of riders, schools and spots, with statistics, gamification and weather on top of the safety function. This section sets that direction and the constraints that v0 hardware and formats must keep, so growth never needs a hardware recall. Nothing here is built in v0 unless a milestone says so.

### 20.1 Principles

- **Two data paths (ADR 0050).** The LoRa channel carries only safety traffic: positions, state, alerts, acknowledgements and, later, a safety downlink (20.6). Community data is logged on the tag and uploaded on shore over USB (the dock) or BLE. That covers full-rate tracks, motion data and session statistics. None of it goes over LoRa, because the channel is already the capacity limit at about 30 riders (section 19).
- **Safety first on every device.** On the tag, logging and BLE run below the safety loop, and a failed log write never delays a transmission. On the station, analytics run in their own supervision tree and their own SQLite file, never on the receive → rules → alert → SEEN path.
- **Offline by design still holds.** A spot works with no uplink. Community and forecast features that need internet are mirrors and caches, never dependencies.
- **Any spot, any tag (ADR 0051).** A tag works at every station, whoever owns it.

### 20.2 Identity and ownership (ADR 0051)

- The manufacturer allocates every device ID (tags, shore stations, mobile responders) from one global registry. IDs are never reused, and a device keeps its ID for life.
- A tag may be bought by a rider or owned by a school that rents it out. Both are supported.
  - The ID, and from v1 the device key, belong to the device.
  - Who is riding it is bound at the station per session (`Station.Roster`).
  - A rider-owned tag can also be linked to a rider profile, opt-in.
- Roaming between deployments needs three things in v1:
  - **Per-device keys**, under a key scheme in which a station that is offline still decodes an SOS from a tag it has never seen.
  - **The spot's launch zones, supplied by the spot.** They are loaded at check-in over the dock or BLE, or sent over the downlink. The tag holds at most 8 zones (10.3), and without the local ones it would pre-alert on a foreign beach.
  - **A split registry**: a global ID registry kept by the manufacturer, and per-deployment key and roster data.

The v0 frame format already allows per-device keys. Receivers can pick the key by the cleartext `src_id`, and a SEEN can be sealed under the target tag's key, so a tag only ever needs its own.

### 20.3 Radios (ADR 0052)

The product has two radios:

- **LoRa** at 869.525 MHz, for safety.
- **BLE**, for shore use: provisioning and settings from a phone, check-in, session upload, firmware updates, the RIB modem's phone link (section 15) and an instructor app.

BLE never carries safety traffic. v0 firmware has no BLE, but every unit that leaves the lab has BLE in its RED assessment scope.

### 20.4 Field updates (ADR 0053, 0102)

Every unit, tag or modem, carries a bootloader (10.7). It installs only images signed by the manufacturer and not older than the installed one, keeps the previous image, and rolls back an image that does not confirm itself. Updates arrive over USB (the dock, USB DFU) first and BLE later, never over LoRa. A unit whose application is broken still enters DFU mode without it. The tag's storage region (10.6) never moves.

A BLE update will be received by the application into DFU. It then needs the bootloader to check the image before the swap, which embassy-boot's `verify_update` provides once released (ADR 0102).

### 20.5 Growth hardware (ADR 0054)

Section 18 lists the parts:

- **Standard tags.** Every tag from the bench on carries a 2 MB log flash in slot B, a BLE antenna and a sealed charge-and-data connector. All three stay idle in v0 firmware.
- **Evaluation parts.** Every rev B board carries a 6-axis IMU and a vibration-motor driver (21.1). Their data decides what rev C keeps. The IMU is also the impact sensor (ADR 0139).

The custom board now exists from the bench on (section 21, ADR 0055). Rev B carries every growth part:
- the log flash;
- the IMU;
- the vibration driver;
- the dock pads;
- the BLE antenna on the module's IPEX connector.

It uses the RAK4630 stamp module, the module inside the RAK4631, so the firmware carries over. GNSS is a u-blox MAX-M10S on UART, 11.8 mA while tracking against about 25 mA for the ZOE-M8Q. Its MAX footprint takes the MAX-M10N and MAX-M11N later (21.5). The M10 is configured through UBX-CFG-VALSET, so `core::ubx` needs a second configuration path. NAV-PVT parsing is unchanged.

### 20.6 Planned features (not scheduled)

**Safety from data already collected**

- **Coverage from traffic.** Every frame is a coverage sample: position, RSSI and SNR, with seq gaps as misses. It keeps the section 12 model calibrated and shows where riders go against where the station hears them, which tells you where a second station belongs.
- **Public coverage planner.** A static page on the commercial website where a prospective school places a station on its shore and sees the estimated coverage, precomputed per region with the engine of 12.2 (`web/planner/`).
- **Tuning labels.** Rider cancels of PRE\_ALERT and operator resolutions label events for section 13 tuning on real sessions.
- **Fleet wind drop.** Many riders going RIDING → STOPPED in one area within minutes means the wind has died. The station raises a spot-wide WATCH before single drift alerts fire.

**Downlink to riders.** Tags already receive continuously for the relay (ADR 0112), so the downlink needs no RX window of its own and costs no extra power. (Before the relay, the estimate was about 0.4 mA for a 1.3 s window after every beacon.) The station answers in the existing responder slots, so reaching 30 tags costs about 1.5 s of airtime. Uses:

- a spot-wide recall (storm, wind front, fog);
- an instructor's "come back" to one student;
- wind-drop warnings;
- the spot's launch zones for visiting tags.

The downlink takes a reserved message type, so it needs a protocol version bump, new vectors and the twin first.

**School**

- Lesson groups with their own area, alerting that group's instructor.
- Instructor phones as mobile responders (the RIB app).
- Post-lesson replay through a QR code on the local Wi-Fi.
- Hours on the water for lesson packages.
- Incident reports built from the `events` log (timeline plus track).
- Tags on rental gear: hours of use, unreturned gear and lost boards.

**Weather**

- **Local stations first.** Davis WeatherLink Live and Ecowitt gateways serve their data on the local network without internet. Otherwise build a pier node: a RAK4631 with a wired anemometer, sending one frame a minute under its own ID range and message type.
- **Station sensors** (section 18). A pressure trend and a lightning sensor feed the recall.
- **Forecasts** only when online (e.g. Open-Meteo). They are cached with their age and never required.
- **Rideability history.** Over a season, wind readings, forecasts and the sessions actually ridden build a history for each spot. It could learn, for example, when upper Como's afternoon Breva starts and stops, and warn "wind expected to drop at 18:00, 6 riders more than 1 km out".

**Community** (opt-in, through the cloud mirror fed by the `events` sync, 14.6)

- Rider profiles across spots.
- Per-spot leaderboards, challenges, badges and streaks.
- "Who's out now" counts.
- GPX/FIT export to the apps riders already use.

**Events (ADR 0118)**

- Live positions and results for regattas and swim races come from a separate app that reads the station's `positions`, `events` and `devices` read-only (14.5) and runs beside the station, never inside it.
- It never raises the beacon rate or adds LoRa traffic. Live views run at the safety rate, and results come from the tags' full-rate logs after the race.
- It ranks organised races on a course only, opt-in per event, with pseudonymous public views (20.7).
- A field larger than the spot's capacity needs capacity work first (section 19).
- Its hook, a read-only, PIN-gated and streamed `GET /export/positions` shaped like the survey export (14.8), is built with the first real consumer.

**Interoperability (not planned, ADR 0120).** Paragliders from the slopes above the lake sometimes land in it. A station could one day listen to FANET on a second modem and show a pilot down in the water. That would be a station feature only: a tag's one radio would have to time-share reception, taken from relay listening (ADR 0112).

**Capacity.** Growth hits the one-channel limit first. Section 19 lists the options, and section 25 sizes them.

**An open protocol.** Other makers' devices speaking this protocol, in the spirit of FANET. Section 25.6 lists what that takes.

### 20.7 Guardrails

- **Don't reward risk.** Open top-speed or distance-from-shore rankings push beginners beyond their level, which is wrong for a safety product. Reward time on the water, consistency and milestones such as a first foiling run or a first upwind return. Rank speed only within bounded categories. Rankings exclude data recorded outside the boundary or during an alert.
- **Privacy.** This is continuous location data on identifiable people, many of them minors at schools, so GDPR and the Swiss FADP apply. Community features need opt-in, retention limits, pseudonymous IDs, and export and delete. Public views show aggregates only. Consent and retention are open questions (section 19).

### 20.8 Before units leave the lab

Before the first tag is sold, rented or lent (section 22):

- [ ] Self-declared CE on the sold version: EN 300 220-2 V3.3.1, EN 300 328 (or the module's results), EN 303 413, EN 301 489, EN 62368-1, the RF-exposure calculation, EN 18031-2. Technical file and DoC (ADR 0058)
- [ ] Over-the-air and modem protocols v0 frozen: from the first unit out, any change bumps the version field (ADR 0111)
- [ ] Authenticated provisioning over USB and BLE, with no password-less option (22.4)
- [ ] Airtime capped at 10 % over any 6 minutes, for the RF-exposure exclusion (22.2)
- [ ] Vulnerability handling: security contact, SBOM, CRA Art. 14 reporting (22.4)
- [ ] Producer registrations (WEEE, batteries) and, if the manufacturer is Swiss, an EU economic operator for Italy (22.6)
- [ ] Field-update bootloader on tags and modems (ADR 0053): built (ADR 0102), awaiting procedure 11 on hardware and the production key's custody
- [ ] BLE stack chosen and flash layout fixed (ADR 0052, 0053). The layout in 10.7 assumes a controller linked into the application (`nrf-sdc`); the S140 SoftDevice would move it (ADR 0102)
- [ ] BLE in the RED assessment scope (ADR 0052, section 19)
- [ ] Global ID registry split from per-deployment data (ADR 0051)
- [ ] Registered USB VID:PID (ADR 0030)
- [ ] nRF52840 access-port protection, so a lost tag does not give up its key (section 19): the `debug-lock` bootloader (ADR 0102), on build code F or later silicon, checked in procedure 11
- [ ] Rider-data consent and retention decided (section 19)
- [ ] Per-device keys, before any tag is used outside its home deployment (ADR 0051)
- [ ] Battery Regulation Art. 11 (from 18 February 2027): end-user instructions for removing and replacing the cell, and spare cells available for the period the Regulation sets, checked in its text (ADR 0081, spec 23.5)

### 20.9 Receivers and the station platform (ADR 0130, proposed)

**Which jobs need Linux.** Every job that needs Linux sits at the fixed shore station:
- many viewers at once;
- history;
- setup;
- uplink and sync;
- weather gateways;
- a second modem or a concentrator;
- the features of this section.

The RIB, an instructor's handheld and a battery pop-up need only:
- receive and decode;
- the rules, alerts and SEEN;
- an alarm;
- a small operator screen.

A microcontroller does all of those.

**What runs where**

| Place | Receiver | Viewers |
| --- | --- | --- |
| Fixed shore, mains | Linux host (Nerves Pi, or NixOS) with one or more modems | Browsers on the station's Wi-Fi or the venue's; an optional kiosk |
| Pop-up, battery | The console, standalone | Its own screen |
| RIB, 12 V | The console, standalone | Its own screen; a phone app over BLE for the map |

**The console.** One microcontroller product, after v0: a modem with a display, buttons, a buzzer, BLE and a 12 V or battery supply.
- **As the station modem** it speaks section 8 over USB. When the host falls silent, it also sounds SOS and ALERT itself. It sends no SEEN while the host is alive.
- **On the RIB and at a pop-up** it is standalone (15).
- **The prototype** is the WisMesh TAP v1 (RAK4631, a 320×240 touchscreen, IP65), if it is still sold. A rev C modem board follows.
- **It needs:**
  - the station rules moved into `beacon-core` first;
  - the key decision (19);
  - the BLE stack (ADR 0052);
  - its own RED assessment (22).

**Phones and tablets are viewers, never the alarm.**
- A locked phone or a background tab stays silent, and Web Push needs internet.
- The alarm comes from the siren, the console's buzzer or a native app's local link.

**Network modes for viewers**, chosen per site:
- an offline access point without a gateway, so phones keep cellular;
- an access point with a NAT uplink;
- the station as a client of the venue's Wi-Fi.

In every mode, a service worker caches the basemap.

**The kiosk is optional.** On Nerves it needs a forked system with a browser, a compositor and the Pi's GPU driver. On a NixOS host it takes a few lines.

**Not adopted:** a microcontroller-only shore station, an ESP32 web station, an Android tablet as the host, and the cloud as the viewing path (ADR 0130).
