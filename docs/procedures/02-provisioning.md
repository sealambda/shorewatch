# 02 — Provisioning a tag

The console grammar is normative in spec 10.3. This procedure checks it by hand, with a serial terminal such as `tio`. `beacon-provision` (`just provision --help`) wraps the same console for real deployments.

## You need

- A tag flashed as in procedure 01, on USB.
- On Linux, the udev rules from procedure 01 step 0. Without them, opening the console gives `Permission denied`.
- `tio`: `brew install tio` on macOS. On Linux, run it from the repo root with `nix shell --inputs-from . nixpkgs#tio -c tio …`.

## Steps

1. Open the console. The tag's USB product string is `beacon rider tag`.
   ```sh
   tio /dev/tty.usbmodemXXXX                                        # macOS
   tio /dev/serial/by-id/usb-beacon_beacon_rider_tag_tag-if00       # Linux
   ```
   About 0.1 s after the port opens, you should see `beacon tag console. Type help.` (spec 10.3). If tio was already open when the tag reset, the banner comes when tio reconnects.
2. Type each line and check that it answers `ok`. Use the bench test key only for bench work; real deployments get their own key.
   ```
   show
   id 000042
   key 000102030405060708090a0b0c0d0e0f
   profile wing
   zone add 46.1491 9.3333 70
   test off
   show
   ```
3. Check the error handling. Each line must answer `err …`:
   ```
   id f00001
   key 1234
   zone add 91 9 100
   frobnicate
   ```
4. Unplug and replug USB, or press reset, then `show` again. The configuration must have survived, and `seq_reserved` must not be lower than before.

## Paste back

The full terminal transcript of steps 2–4.
