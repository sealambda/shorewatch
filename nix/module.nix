# NixOS module for the station (ADR 0069). Usage, from a host flake:
#
#   imports = [ rescue-beacon.nixosModules.station ];
#   services.rescue-beacon-station = {
#     enable = true;
#     modemDevice = "/dev/serial/by-id/usb-RAKwireless_...";
#     environmentFile = "/etc/station/secrets.env";  # BEACON_KEY, BEACON_PIN
#   };
#
# Every BEACON_* variable from config/runtime.exs goes in `environment`, or in
# `environmentFile` when it is a secret: never in the Nix store.
self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.rescue-beacon-station;
  inherit (lib) mkOption types;
in
{
  options.services.rescue-beacon-station = {
    enable = lib.mkEnableOption "the rescue beacon shore station";

    package = mkOption {
      type = types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.station;
      defaultText = lib.literalExpression "rescue-beacon.packages.\${system}.station";
      description = "The station release.";
    };

    port = mkOption {
      type = types.port;
      default = 4000;
      description = "HTTP port of the dashboard.";
    };

    host = mkOption {
      type = types.str;
      default = "rescue.local";
      description = "Host name in generated URLs (PHX_HOST, spec 14.6).";
    };

    openFirewall = mkOption {
      type = types.bool;
      default = false;
      description = "Open `port` in the firewall.";
    };

    modemDevice = mkOption {
      type = types.str;
      example = "/dev/serial/by-id/usb-RAKwireless_...";
      description = ''
        Serial device of the radio modem (BEACON_MODEM). Required: a station without
        one hears nothing, so the release refuses to start (ADR 0078). Prefer the
        /dev/serial/by-id/ path, which survives replugging.
      '';
    };

    environment = mkOption {
      type = types.attrsOf types.str;
      default = { };
      example = {
        BEACON_STATION_ID = "0xF00001";
        BEACON_SPOT = "/etc/station/spot.geojson";
        BEACON_BASEMAP = "/var/lib/station/basemap/spot.pmtiles";
      };
      description = "Other non-secret settings read by config/runtime.exs.";
    };

    environmentFile = mkOption {
      type = types.nullOr types.path;
      default = null;
      description = ''
        File of KEY=value secrets (BEACON_KEY, BEACON_PIN, optionally SECRET_KEY_BASE).
        Without SECRET_KEY_BASE, one is generated on first start and kept in the state directory.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    systemd.services.rescue-beacon-station = {
      description = "Rescue beacon shore station";
      wantedBy = [ "multi-user.target" ];
      after = [ "network.target" ];

      environment = {
        DATABASE_PATH = "/var/lib/station/station.db";
        PORT = toString cfg.port;
        PHX_HOST = cfg.host;
        # The release lives in the read-only store; its scratch files go here.
        RELEASE_TMP = "/run/station";
        # A single node: no Erlang distribution, so the cookie is never used.
        RELEASE_DISTRIBUTION = "none";
        RELEASE_COOKIE = "unused";
        BEACON_MODEM = cfg.modemDevice;
      }
      // cfg.environment;

      # Prod raises without SECRET_KEY_BASE (spec 19): generate a per-device one once.
      script = ''
        key="$STATE_DIRECTORY/secret_key_base"
        if [ -z "''${SECRET_KEY_BASE:-}" ]; then
          [ -s "$key" ] || (umask 077 && head -c 64 /dev/urandom | base64 -w0 > "$key")
          SECRET_KEY_BASE="$(cat "$key")"
          export SECRET_KEY_BASE
        fi
        exec ${lib.getExe cfg.package} start
      '';

      serviceConfig = {
        DynamicUser = true;
        StateDirectory = "station";
        RuntimeDirectory = "station";
        WorkingDirectory = "/var/lib/station";
        # The modem's USB serial port.
        SupplementaryGroups = [ "dialout" ];
        EnvironmentFile = lib.mkIf (cfg.environmentFile != null) cfg.environmentFile;
        Restart = "always";
        RestartSec = 2;
        NoNewPrivileges = true;
        PrivateTmp = true;
        ProtectHome = true;
      };
    };

    networking.firewall.allowedTCPPorts = lib.mkIf cfg.openFirewall [ cfg.port ];
  };
}
