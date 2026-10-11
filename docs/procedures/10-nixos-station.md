# 10 — Station on a NixOS host

ADR 0069. CI already boots the module in a NixOS VM (`nix flake check`, job `nix`). This procedure checks what a VM cannot: the real host, the modem on USB, and the dashboard from a phone on the station's network.

## Steps

1. In the host's flake, add the input and the module:
   ```nix
   inputs.rescue-beacon.url = "github:borgoat/rescue-beacon";

   # in the host's nixosSystem modules:
   rescue-beacon.nixosModules.station
   {
     services.rescue-beacon-station = {
       enable = true;
       openFirewall = true;
       modemDevice = "/dev/serial/by-id/<the modem's entry>";
       environmentFile = "/etc/station/secrets.env";
       environment.BEACON_STATION_ID = "0xF00001";
     };
   }
   ```
   `ls /dev/serial/by-id/` shows the modem's entry. The by-id path survives replugging; `/dev/ttyACM0` may not. `modemDevice` is required: the release refuses to start without a modem (ADR 0078).
2. Create `/etc/station/secrets.env`, owned by root, mode 0600:
   ```
   BEACON_KEY=<32 hex characters, the community key>
   BEACON_PIN=<operator PIN>
   ```
3. Deploy (`nixos-rebuild switch --flake .#<host>`), then paste the output of:
   ```sh
   systemctl status rescue-beacon-station --no-pager
   journalctl -u rescue-beacon-station -b --no-pager | head -40
   ls -l /var/lib/station/
   ```
   Expect: active (running), the migration lines, `Running StationWeb.Endpoint`, and `station.db` plus `secret_key_base` in the state directory.
4. With the modem plugged in, paste the journal lines that start with `modem`. Expect `modem connected on …` and `modem HELLO protocol=…`, and no `radio_down` alert on the dashboard after 30 s. `cannot open modem … eacces` means the serial device is not in the `dialout` group.
5. From a phone on the station's network, open `http://<host>:4000/`. Report whether the map, the roster and the operator PIN prompt work.
6. Reboot the host. Report whether the service comes back on its own, and whether `secret_key_base` is unchanged (`sha256sum /var/lib/station/secret_key_base`, before and after).
