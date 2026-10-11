# 0085 — The browser repeats the alarm until it is acknowledged

Date: 2026-10-11 · Status: Accepted (Giorgio took the proposed defaults, 2026-10-11)

## Context

ADR 0075 #2. Until the M8 GPIO alarm, builds run `Station.Alarm.Console`, which only logs. The station's one sound was the browser chime, and it played 0.65 s once, when an alert was first raised:

- a WATCH escalating to ALERT updates the same row, so it was silent;
- alerts raised while the page was disconnected never chimed;
- before the first click the `AudioContext` stays suspended, with no sound and no sign of it.

An operator who looked away for one second missed an SOS.

## Decision

The server already knows the alarm level: `Station.Alarm` sounds for unacknowledged ALERT and SOS alerts and broadcasts the level, and every page shows it as the alarm indicator. The browser follows that level.

- **Repeat.** Every page renders the alarm level and `chime_repeat_s` (5 s, initial guess, `config :station, StationWeb.Layouts`) in a hidden element. A 1 s timer in the browser sounds the level whenever the last sound is older than the period. Acknowledging silences it, because the server's level falls to none.
- **Patterns.** ALERT is three even 1200 Hz beeps. SOS is a two-tone siren, six beeps alternating 1400 and 1000 Hz. WATCH keeps its single soft chime and does not repeat.
- **At once** when the level rises (none → ALERT, ALERT → SOS) and when a page loads with the alarm on. A reconnecting page that kept its DOM keeps its timer, so it sounds within one period. A sound in the last 2 s, such as the new-alert chime pushed with the same change, is not doubled.
- **Sound blocked.** While the `AudioContext` is not running, a banner in the root layout reads "Sound is off: tap to turn on the alarm sound". A tap anywhere resumes the context; the banner hides when it runs. The banner uses the ink and paper colours, never a level colour (spec 14.4).
- **Offline.** Web Audio oscillators only: no audio files, no CDN.

## Consequences

- A page that loses its connection keeps sounding the last level it knew, even if another operator acknowledged meanwhile. Failing loud is the safer side; it stops on reconnect.
- The physical alarm (M8) does not replace this: the browser keeps repeating as a second channel. Turning it off then is a later decision.
- The repeat logic runs in the browser and has no host test. The server half (the level and the period in every page) is tested; procedure: open the dashboard on a phone, raise an SOS with the twin, and listen.
