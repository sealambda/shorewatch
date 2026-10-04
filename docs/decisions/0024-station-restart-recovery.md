# 0024 — Station restart recovery

Date: 2026-10-04 · Status: Accepted (downtime semantics chosen by Giorgio, 2026-10-04)

## Context

A review of the station found that a reboot, or a crash of `Station.Tracker`, closed every open alert:

- The tracker rebuilt each tag from `devices` with only its replay window and `frame: nil`.
- The rules engine returns no conditions for a tag without a frame, so `Rules` reconciled every device to "no conditions".
- `Alerts` then auto-resolved every open alert ("contact restored"), SOS included, and the alarm went silent.
- A tag that was already silent never transmitted again, so with no frame it could never raise lost contact.

Other processes lost state the same way:

- `Alarm` restarted silent;
- `Responder` forgot an operator's Responding (level 2), and the UI hides the button once it has been pressed;
- the shared ETS table died with `Tracker` while `Rules` and the LiveViews kept reading it.

All pipeline children and the Endpoint shared one `one_for_one` supervisor, so repeated crashes also took the dashboard down.

## Decision

- **Restore, don't forget.** On start, the tracker rebuilds each tag's last frame and 30-minute track from the `frames` table (the stored `decoded.raw` wire fields, through `Station.Frame.new/4`).
- **Only listening time counts** (Giorgio). Restored times are mapped onto the rule clock as if the station had never been down: `t = now − (deaf_since − received_at) × time_scale`, where `deaf_since` is the newest `received_at` in the database. A 10-minute reboot therefore raises no lost-contact burst, and a tag silent for 100 s before the reboot reaches WATCH 20 s after the station is listening again.
- **No frame, no verdict.** `Rules` never reconciles a tag that has no frame.
- **Supervision.** The pipeline runs under `Station.Pipeline` (`rest_for_one`, start order Config → Store → Tracker → Alarm → Responder → Alerts → Rules → Ingest → Radio → Janitor), separate from the Endpoint. A crash restarts every later process, so:
  - `Alerts.init` re-sounds the alarm for unacknowledged ALERT/SOS alerts;
  - `Alerts.init` re-applies SEEN level 2 for open SOS/ALERT alerts with `responding_at`.
- **Alarm resync.** `Alarm.init` silences the output first, so the relay state is known before the first refresh.

## Consequences

- A pending Resolved (level 3) is not re-applied after a restart. The alert is closed, and if the tag is still in SOS it raises a new alert that the operator resolves again. This is a visible, safe failure.
- Operator suppression (`suppressed`, ADR 0021) is in memory and is lost on restart. The worst case is a re-raised alert.
- Track points from before the restart keep their relative timing, so drifting and ashore keep working across a reboot.
- Tests: `test/station/restart_test.exs` restarts the pipeline with an open SOS and an open lost-contact WATCH and checks that they stay open, the alarm sounds, the silent tag escalates at 300 s of listening time, and level 2 is re-sent.
