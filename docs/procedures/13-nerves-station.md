# 13 — Field station on a Raspberry Pi 4 (Nerves)

Checks the `station_fw` image (spec 14.6, ADR 0108) on a Pi 4:

- the settings burnt into the card;
- the access point, `rescue.local` and the dashboard on port 80;
- the radio modem, and the alarm relay once its pins are set;
- a restart that keeps the database and the secret;
- a card burnt without the community key.

## Setup

- Raspberry Pi 4 with its PSU and a microSD card of at least 8 GB.
- The modem from procedure 01, on a USB port of the Pi, antenna fitted.
- A laptop or phone for the Wi-Fi, and Ethernet with DHCP (optional, for ssh and NTP).
- The firmware, built on the laptop (once and online: `just station-fw-setup`):
  ```sh
  just station-fw
  ```
- `just station-fw-qemu-check` passes. It boots the same firmware in QEMU, so a failure there is not the Pi's.

## Steps

1. **Burn the card** with this unit's settings. Choose the SSID and the passphrase; don't use these examples:
   ```sh
   BEACON_KEY=<32 hex, the community key> BEACON_STATION_ID=0xF00001 \
   BEACON_WIFI_SSID=<ssid> BEACON_WIFI_PSK=<8–63 characters> BEACON_WIFI_COUNTRY=CH \
   BEACON_PIN=<4–6 digits> just station-fw-burn
   ```
   Insert the card, connect Ethernet if you have it, and power the Pi.
2. **Access point.** Within 60 s the SSID appears. Join it with the passphrase. Expect:
   - an address in 192.168.4.10–250;
   - `http://rescue.local` and `http://192.168.4.1` both showing the dashboard. Try a laptop and a phone, Android if you have one; it may resolve `rescue.local` only through the access point's DNS.
3. **Logs.** With Ethernet, `ssh rescue.local` (or the Pi's Ethernet address) opens IEx. Run `log_attach` and expect:
   - `station started as 0xF00001`;
   - no `no access point` line;
   - `relay pins unset … console alarm only`, which is expected until the relay is chosen.

   Without Ethernet, ssh over the access point works too, at `ssh 192.168.4.1`.
4. **Radio.** The dashboard shows no `radio_down`. Switch on a tag (procedure 02) within range: it appears on the map within 30 s. Unplug the modem: `radio_down` sounds within about a minute. Plug it back: it clears.
5. **Clock.** In IEx, `NervesTime.synchronized?()` is `true` with Ethernet uplinked. Note `DateTime.utc_now()` against your phone's time, with and without Ethernet.
6. **Restart.** Raise an SOS from a tag and acknowledge it, then pull the power and restore it. After the boot:
   - the alert is still in the Alerts list;
   - your operator login asks for the PIN again only if it had expired. The secret survived if the session is still valid.
7. **Missing key.** Burn a second card without `BEACON_KEY` and boot it. Over ssh, `log_attach` must show `station not started: BEACON_KEY missing (procedure 13)`, and port 80 must not answer.

## Paste back

- Step 2: which devices reached `rescue.local` and which only the IP.
- The `log_attach` output of step 3.
- Steps 4 to 7: pass or fail, with the log lines of any failure.
- `fwup --version` and the `station_fw.fw` size from `just station-fw`.
