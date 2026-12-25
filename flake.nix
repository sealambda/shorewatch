{
  description = "Wind-sports rescue beacon: dev shell, station package and NixOS module (ADR 0069)";

  # flake.lock is the only version pin for every tool except Rust, which
  # rust-toolchain.toml pins (read below), and Python, which uv pins per project.
  # nixpkgs-unstable: the stable channel lacks Elixir 1.20 and OTP 29.
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
    }:
    let
      systems = [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forAllSystems =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (
            import nixpkgs {
              inherit system;
              overlays = [ rust-overlay.overlays.default ];
            }
          )
        );

      # One BEAM set for the shell and the package: OTP 29 with Elixir 1.20 (the
      # set's default Elixir is older). Both move by decision, not by update.
      beamOf =
        otp: pkgs: pkgs.beam.packages.${otp}.overrideScope (_final: prev: { elixir = prev.elixir_1_20; });
      beam = beamOf "erlang_29";
      # nixpkgs' fwup 1.15.1 fails on macOS clang's -Werror=format-security.
      fwup = pkgs: pkgs.fwup.overrideAttrs { hardeningDisable = [ "format" ]; };
      # Channel, components and the firmware target from rust-toolchain.toml.
      rust = pkgs: pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
    in
    {
      packages = forAllSystems (pkgs: rec {
        station = pkgs.callPackage ./nix/station.nix {
          beamPackages = beam pkgs;
          rustToolchain = rust pkgs;
        };
        default = station;
      });

      nixosModules.station = import ./nix/module.nix self;
      nixosModules.default = self.nixosModules.station;

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          packages = [
            (beam pkgs).erlang
            (beam pkgs).elixir
            (rust pkgs)
            pkgs.just
            # The twin demo, a terminal per component (just twin, ADR 0138): curl for the
            # readiness probe, jq to find the RIB's pty.
            pkgs.process-compose
            pkgs.curl
            pkgs.jq
            # Station assets: npm ci, then the same esbuild and tailwind the package uses.
            pkgs.nodejs_24
            pkgs.esbuild
            pkgs.tailwindcss_4
            # Station TypeScript: esbuild only strips types, tsc checks them; biome lints (ADR 0060).
            pkgs.typescript
            pkgs.biome
            # Build-time basemap cut (just basemap).
            pkgs.pmtiles
            # Quality (ADR 0060).
            pkgs.cargo-nextest
            pkgs.cargo-llvm-cov
            pkgs.cargo-deny
            pkgs.cargo-mutants
            pkgs.cargo-shear
            pkgs.cargo-hack
            pkgs.ruff
            # Repo lint (ADR 0060): workflows, shell scripts, Nix files, licence data (ADR 0002).
            pkgs.actionlint
            pkgs.reuse
            pkgs.zizmor
            pkgs.shellcheck
            pkgs.deadnix
            pkgs.statix
            # uv also provides Python 3.12, per each project's requires-python.
            pkgs.uv
            # Java for Freerouting (just hw-route). KiCad is not here: it comes from Homebrew (spec 4).
            pkgs.temurin-jre-bin-25
            # Flashing over SWD [HW] (docs/procedures/01-flashing.md).
            pkgs.probe-rs-tools
            # Firmware updates over USB DFU [HW] (spec 10.7, procedure 11).
            pkgs.dfu-util
            # Tag link: the stack below .bss, so an overflow faults (spec 10.6).
            pkgs.flip-link
            # Nerves station firmware images (station_fw, ADR 0108).
            (fwup pkgs)
            pkgs.squashfsTools
            # Nerves calls GNU stat as `gstat` on macOS.
            pkgs.coreutils-prefixed
            pkgs.nixfmt
          ];
          MIX_ESBUILD_PATH = "${pkgs.esbuild}/bin/esbuild";
          MIX_TAILWIND_PATH = "${pkgs.tailwindcss_4}/bin/tailwindcss";
          # Keep the shell's Erlang history between sessions.
          ERL_AFLAGS = "-kernel shell_history enabled";
        };
        # The station firmware booted in QEMU (just station-fw-qemu, ADR 0108). Nerves'
        # QEMU system ships OTP 28, and a release must be compiled by its own OTP major.
        nerves-qemu = pkgs.mkShell {
          packages = [
            (beamOf "erlang_28" pkgs).erlang
            (beamOf "erlang_28" pkgs).elixir
            (rust pkgs)
            (fwup pkgs)
            pkgs.squashfsTools
            pkgs.coreutils-prefixed
            pkgs.qemu
          ];
        };
        # Coverage-guided fuzzing (just fuzz, ADR 0060): libFuzzer needs nightly.
        # The date moves by decision, like the stable pin.
        fuzz = pkgs.mkShell {
          packages = [
            pkgs.rust-bin.nightly."2026-10-01".minimal
            pkgs.cargo-fuzz
          ];
        };
      });

      checks = forAllSystems (
        pkgs:
        {
          station = self.packages.${pkgs.stdenv.hostPlatform.system}.station;
        }
        # Boots a NixOS VM with the module: the service starts, migrates, serves
        # the dashboard with its default spot and keeps its generated secret
        # across a restart. Needs KVM.
        // nixpkgs.lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
          nixos = pkgs.testers.runNixOSTest {
            name = "station";
            nodes.machine = {
              imports = [ self.nixosModules.station ];
              services.rescue-beacon-station.enable = true;
              # No modem in the VM: the station starts, cannot open it and raises
              # radio_down, as a missing modem should (ADR 0078).
              services.rescue-beacon-station.modemDevice = "/dev/serial/by-id/no-modem-in-this-vm";
              environment.systemPackages = [ pkgs.curl ];
            };
            testScript = ''
              machine.wait_for_unit("rescue-beacon-station.service")
              machine.wait_for_open_port(4000)
              page = machine.succeed("curl -sf http://localhost:4000/")
              assert "/assets/css/app-" in page, "digested assets missing"
              # The default spot loads from the release's priv/, not a build path.
              assert "&quot;geometry&quot;" in page, "default spot not loaded"
              key = machine.succeed("cat /var/lib/station/secret_key_base")
              machine.systemctl("restart rescue-beacon-station.service")
              machine.wait_for_open_port(4000)
              assert key == machine.succeed("cat /var/lib/station/secret_key_base")
              machine.succeed("test -s /var/lib/station/station.db")
            '';
          };
        }
      );

      formatter = forAllSystems (pkgs: pkgs.nixfmt-tree);
    };
}
