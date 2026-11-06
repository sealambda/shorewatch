# The station as an OTP release (ADR 0069). Everything is fetched by hash, so the
# build runs in the sandbox with no network: Hex and git deps, npm packages and
# the NIF's crates. esbuild and tailwind come from nixpkgs, not downloaded by mix.
{
  lib,
  beamPackages,
  rustToolchain,
  makeRustPlatform,
  fetchNpmDeps,
  npmHooks,
  nodejs_24,
  esbuild,
  tailwindcss_4,
}:
let
  version = "0.1.0";
  rustPlatform = makeRustPlatform {
    rustc = rustToolchain;
    cargo = rustToolchain;
  };
in
beamPackages.mixRelease {
  pname = "station";
  inherit version;

  # beacon_nif depends on rust/core and rust/coverage by path, and both inherit
  # from the rust/ workspace manifest.
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../station
      ../rust/Cargo.toml
      ../rust/Cargo.lock
      ../rust/core
      ../rust/coverage
    ];
  };
  sourceRoot = "source/station";

  # After changing mix.lock, set `hash = lib.fakeHash;` and copy the hash the build
  # reports. A stale hash fails only on a fresh machine: a store that still has the
  # old output silently reuses it.
  mixFodDeps = beamPackages.fetchMixDeps {
    pname = "station-deps";
    inherit version;
    src = lib.fileset.toSource {
      root = ../station;
      fileset = lib.fileset.unions [
        ../station/mix.exs
        ../station/mix.lock
        ../station/config
      ];
    };
    hash = "sha256-kNRDR5Uy8U+s6hGIRz9h6Hays4AmEJgrhAYjMgBi8Ws=";
  };

  # Same for assets/package-lock.json.
  npmDeps = fetchNpmDeps {
    src = ../station/assets;
    hash = "sha256-xtRJx6BwnoZDtBdc/wV/J0JMyZq7EIaV9Ztgf/j9VPQ=";
  };
  npmRoot = "assets";

  cargoDeps = rustPlatform.importCargoLock {
    lockFile = ../station/native/beacon_nif/Cargo.lock;
  };
  cargoRoot = "native/beacon_nif";

  nativeBuildInputs = [
    rustToolchain
    rustPlatform.cargoSetupHook
    nodejs_24
    npmHooks.npmConfigHook
  ];

  env = {
    MIX_ESBUILD_PATH = "${esbuild}/bin/esbuild";
    MIX_TAILWIND_PATH = "${tailwindcss_4}/bin/tailwindcss";
  };

  # Bundled, minified and digested JS and CSS (spec 14: nothing from a CDN).
  postBuild = ''
    mix do deps.loadpaths --no-deps-check + assets.deploy
  '';

  meta = {
    description = "Rescue beacon shore station (Phoenix LiveView)";
    mainProgram = "station";
    platforms = lib.platforms.unix;
  };
}
