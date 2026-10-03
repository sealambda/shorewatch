# 02 — Provisioning a tag

The console grammar is normative in spec 10.3. Until `beacon-provision` exists, use any serial terminal, for example `tio` (`brew install tio`).

## Steps

1. With the tag flashed (procedure 01) and USB connected, open the console. Device names differ: the tag's USB product string is `beacon rider tag`.
   ```sh
   tio /dev/tty.usbmodemXXXX
   ```
   You should see `beacon tag console. Type help.`
2. Type each line and check that it answers `ok`. Use the bench test key only for bench work; real deployments get their own key.
   ```
   show
   id 000042
   key 000102030405060708090a0b0c0d0e0f
   profile wing
   zone add 46.1520 9.3300 120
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
