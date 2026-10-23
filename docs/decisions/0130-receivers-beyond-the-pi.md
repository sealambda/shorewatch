# 0130 — Receivers beyond the Pi: a Linux shore station, one microcontroller console, phones as viewers

Date: 2026-10-23 · Status: Proposed · Spec 2, 3, 14.4, 14.6, 15, 17 (M8), 19, 20.3, 20.9 · Adds to ADR 0108 without changing M8's Nerves image

## Context

Giorgio asked (2026-10-23) whether the station needs a Raspberry Pi at all, or whether one microcontroller receiver with a touchscreen or buttons could serve both the station and the RIB, across:

- a station with internet and one without;
- phones and tablets, whose owners want to stay online rather than join a closed network;
- the shore station and the RIB;
- USB, BLE and Wi-Fi links.

He also asked whether the Pi should run a browser kiosk when a screen is attached.

**What each job needs, and where:**

| Job | Needed at | On a microcontroller |
| --- | --- | --- |
| Receive, verify, decode | every receiver | Yes: `beacon-core` is no_std |
| Station rules, alerts, SEEN | shore, RIB, pop-up | Only once the rules are in Rust. Today they are Elixir (`Station.Rules`, `Station.Alerts`) |
| Alarm | shore, RIB | Yes |
| Operator screen: the top alert, bearing and distance, Seen | everywhere | Yes, on a 320×240 TFT or a memory LCD |
| Live map on the PMTiles basemap (4.9 MB) | shore; second on the RIB (15) | Barely: only by serving files to a browser that draws |
| Many viewers at once | shore | No: the nRF52840 has no Wi-Fi |
| History: `positions` for 7 days, `events`, the survey export | shore | Only with an SD card and a rewrite |
| Setup, uplink, sync, weather gateways, a second modem, section 20 | shore | No |

Everything that needs Linux is at the fixed shore station. The RIB, an instructor's handheld and a battery pop-up need only the first four rows.

**Constraints**

- **Phones cannot be the alarm.**
  - A locked phone or a background tab does not play `chime.ts`, and a reloaded page waits for a tap before it can sound (14.4).
  - Web Push needs internet to reach a phone.
  - Only a native app holding a local link (a BLE foreground service, a local socket) can wake a pocketed phone offline.
- **The modem never holds the key** (3, 8). A receiver that decides alerts on its own must hold it.
- **BLE never carries safety traffic** (20.3). The RIB's phone link (15) already strains this rule.
- **Every new device class needs its own RED assessment** (22).
- **M8 and the pilot (May–June 2027) stay on Nerves** (ADR 0108). The RIB is a v0 non-goal (2).

**Phone links.**
- iPhones have no generic USB serial and Safari has no Web Bluetooth. An iPhone reaches a receiver only over BLE, through a native app.
- On Android, Chrome has Web Bluetooth and USB OTG serial works.

**Phones on the station's Wi-Fi.** The access point hands out its own address as the router (`StationFw.Boot`), so phones may treat it as their internet route (19). Apple's developer forum says iOS usually keeps cellular as its default route on a network without a gateway, and warns that a network pretending to give internet pulls the default route off cellular. How Android behaves varies by version and vendor [unverified].

## Decision (proposed)

1. **The fixed shore station stays a Linux host:** the Pi on Nerves for M8 and the pilot, and any NixOS host via `nixosModules.station` otherwise.

2. **After v0, one microcontroller receiver, the console.** It is a modem with a display, buttons, a buzzer and BLE, powered from 12 V (RIB) or a battery (pop-up). One product fills three roles:
   - **Station modem** over USB, speaking section 8 as today.
     - It also gives the shore a second alarm path. When the host has been silent for a bounded time (*initial guess* in config), the console sounds and shows SOS and ALERT itself.
     - It sends no SEEN while the host is alive, so the station never answers twice.
   - **RIB console**, standalone: bearing and distance first (15), alerts, Seen and its own buzzer. BLE to a phone app adds the map.
   - **Pop-up station**, on a battery where there is no Linux host: alerts, the alarm and SEEN. No history and no web.

   It must work with gloves and in sunlight: buttons and a memory LCD on the RIB, a TFT touchscreen at most on shore.

   The prototype is RAK's WisMesh TAP v1: RAK19007 and RAK4631, a 320×240 TFT touchscreen and GNSS in an IP65 case. That is our module and radio. The TAP V2 moved to an ESP32-S3 (RAK3312), so v1 is the one to use, if it is still sold. A rev C modem board follows.

3. **The station rules move into `beacon-core` before the console or the RIB app**, so the station (through the NIF), the console and the RIB app run one implementation, as spec 2 asks of the codec.
   - Size the port first.
   - Not before the pilot: it reworks the alarm path for receivers that do not exist yet.

4. **Phones and tablets are viewers.** The alarm comes from the station's siren, the console's buzzer or a native app's local link, never from a browser tab.

5. **Network modes for viewers**, all on the shore host:
   - **Offline access point without a gateway:** DHCP without the router option, so phones keep cellular for the internet and still reach the station. Procedure 13's phone checks decide it (M8).
   - **Access point with a NAT uplink** (Ethernet or a 4G router): phones stay online while the uplink lasts. The station is unaffected when the uplink drops.
   - **Client of the venue's Wi-Fi:** no second network. But guest networks often isolate clients from each other, which can hide the station, and the venue's router joins the viewing path.
   - **A BLE app** for the RIB (15).
   - **In every mode,** a service worker caches the basemap, so a reconnect costs little.

6. **The kiosk is optional.**
   - **On Nerves,** a browser needs:
     - a forked `nerves_system_rpi4` with WPE WebKit or Chromium;
     - a Wayland compositor;
     - the Pi's GPU driver for MapLibre's WebGL;
     - a supervised process that can never delay the alarm.
   - **On a NixOS host** it takes a few lines (`services.cage`).
   - The console's own screen already means something on site always shows the alert.

7. **Proposed 20.3 wording:** "BLE never carries the alarm path. It may mirror safety state to a viewer."

Open for Giorgio (19):
- may a receiver hold the community key, protected like a tag's (20.8)?
- the 20.3 wording;
- one console product replacing the modem, or a second product?

## Not adopted

- **A microcontroller-only station instead of Linux at the shore.**
  - Phones cannot connect: no Wi-Fi.
  - The station's roughly 10k lines in `station/lib` would be rewritten.
  - Section 20 has nowhere to run.

  It survives as the console's pop-up role.
- **An ESP32-S3 station serving the web UI**, in the Meshtastic style (the WisMesh TAP V2 draws SD-card maps). It would be a weaker Pi:
  - its access point serves about ten clients;
  - LiveView becomes a client-side app;
  - there is no SQLite;
  - it brings a new radio module, a new RED assessment, a new bootloader and new signing, and none of the nRF firmware.
- **An Android tablet as the station host**, with the modem on USB OTG. It has the screen, a battery and 4G in one box, but:
  - Android stops background apps;
  - an iPad cannot take a USB serial modem;
  - the siren needs a USB relay;
  - the station would be rewritten as an app.

  Tablets stay viewers.
- **The cloud as the viewing path.** It goes against "offline by design" and stays a mirror (3).
- **Faking the phones' connectivity checks** (the access point answering their internet probes): phones would route everything to a network without internet, the failure Apple warns of.

## Consequences

- The kiosk question of 2026-10-23 closes as optional.
- The console needs:
  - the BLE stack (ADR 0052);
  - the key decision;
  - an additive modem protocol change for the display (ADR 0111);
  - its own RED assessment (22).
- The RIB app (15) shares `beacon-core` and, after decision 3, the rules.
- **Unverified:**
  - how Android routes on a Wi-Fi without a gateway;
  - whether the WisMesh TAP v1 is still sold;
  - the size of the rules port.

Sources: [Meshtastic, RAK WisMesh Tap](https://meshtastic.org/docs/hardware/devices/rak-wireless/wismesh/tap/); [RAK store, WisMesh TAP V2](https://store.rakwireless.com/products/meshtastic-touch-client-wismesh-tap-v2-sx1262); [Apple developer forum, thread 706795](https://developer.apple.com/forums/thread/706795).
