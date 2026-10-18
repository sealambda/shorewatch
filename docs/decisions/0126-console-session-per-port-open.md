# 0126 — The tag console starts a session each time the host opens the port

Date: 2026-10-18 · Status: Accepted (not yet checked on hardware) · Spec 10.3 · Same open signal as the modem ([0031](0031-modem-firmware-behaviour.md))

## Context

On the reference kit under Linux, the first line typed after opening the console always answered `err unknown command (try help)`, and the banner never showed (bench findings, 2026-10-18). The tag sent its banner once per USB enumeration, before any program had the port open, and kept one line buffer for the whole enumeration. The likely cause: when a program then opened the port, the host tty still had echo on until the program set raw mode, so the queued banner came back as input and prefixed the next command. Bytes left over from an earlier program, or from ModemManager's AT probes, would do the same.

## Decision

- DTR rising (port opened) and falling (port closed) each start a fresh line buffer.
- The banner goes out 100 ms after DTR rises, and only if the host has not sent anything by then. A script that writes straight after opening gets no banner; `beacon-provision` ignores it anyway.
- A reply still being written when DTR falls is dropped, so the next program does not start with a stale reply.
- Input is never gated on DTR: a host that does not assert it still gets answers, only no banner.

## Alternatives

- **No banner at all.** Simplest and immune to echo, but a human opening the port gets no sign that the console is alive. Spec 10.3 keeps the banner.
- **Discard input for a settle time after the open.** It would also drop echoes that arrive late, but it would swallow the first command of a script that writes at once.

The 100 ms is not a tuned parameter: it only has to outlast the gap between `open()` and `tcsetattr()` in the host program.
