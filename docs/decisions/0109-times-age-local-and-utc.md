# 0109 — Alert and log times: age, the viewer's local clock, and UTC

Date: 2026-10-12 · Status: Accepted (Giorgio, 2026-10-12); on the map page's cards the clock forms are one tap away (0128, proposed)

## Context

Alert cards and the log printed bare `HH:MM:SS` in UTC. On the beach at 18:47 CEST a card read 16:47:42, which looks two hours stale (spec 14.4, principle "honest about what it knows"). The station is an offline appliance with no time-zone setting, and radio traffic, logs and the Survey CSV are kept in UTC.

## Decision

Every alert time (raised, seen, responding) and every log line shows three forms (spec 14.4):

- the age, for example "4 min ago", rendered by the server against the page clock and refreshed every second;
- the viewer's local clock with its zone ("18:47:42 CEST"), filled in by the browser (`LocalTime` hook, `assets/js/local_time.ts`);
- UTC ("16:47:42 UTC"), the standard for radio communication, rendered by the server.

`StationWeb.LiveCommon.stamp/1` renders the local and UTC forms. Without JavaScript, or for a viewer whose zone is UTC, only UTC shows. The Survey page and its CSV stay UTC only.

## Not adopted

- **A station time-zone setting.** It needs a time-zone database on the Pi and another per-unit setting at burn time (ADR 0108). The phone in the operator's hand already knows where it is.
- **Age only.** An age cannot be matched against a radio log, a RIB crew's notes or a 112 call record.
- **UTC with a label only.** It is honest, but it leaves the operator doing arithmetic under stress.

## Consequences

- The Alerts page now ticks every second, as the Map page does, so the ages move.
- Cards are one line taller.
