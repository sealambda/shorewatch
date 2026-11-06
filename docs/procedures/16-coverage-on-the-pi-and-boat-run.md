# 16 — Coverage layer on the Pi, and the acceptance boat run

Checks the estimated coverage layer of Setup on the field station (spec 12.2, ADR 0134), then measures the real coverage the station goes into service on. The estimate only chooses where to mount and where to run the boat; the boat run decides.

- **Part A**, at the bench: how long the Pi takes to compute a layer, and that a phone shows it.
- **Part B**, on the water: the boat run that the school accepts the station on.

## Setup

- The Pi 4 field station from procedure 13, its card built **after** the coverage assets:
  ```sh
  just coverage-assets   # writes station/priv/basemap/coverage/ (needs `just dem` once, online)
  just station-fw
  ```
  On a NixOS host (procedure 10), copy `station/priv/basemap/coverage/` next to the basemap, into `/var/lib/station/basemap/coverage/`.
- The spot's station point with its antenna height, either `antenna_height_m` (above the roof or ground) or `antenna_above_water_m`. Setup can set both the point and the height.
- For part B: one tag in test mode (2 s beacons, spec 7.8) with a good GNSS fix, worn upright as a rider wears it, and a boat. A second person ashore with the dashboard helps.

## Part A — the layer on the Pi

1. **Time a layer.** Over ssh (`ssh rescue.local`), in IEx:
   ```elixir
   st = Station.Coverage.station(Station.Config.spot().station)
   File.rm_rf!(Station.Coverage.cache_dir())
   Phoenix.PubSub.subscribe(Station.PubSub, Station.Coverage.topic())
   t = System.monotonic_time(:millisecond)
   {:pending, key} = Station.Coverage.layer(st)
   receive do
     {:coverage, ^key, r} -> {System.monotonic_time(:millisecond) - t, elem(r, 0)}
   after
     120_000 -> :timeout
   end
   ```
   Expect `{ms, :ok}`. Run it three times; the first run includes loading.
2. **Cached.** Run `Station.Coverage.layer(st)` once more. Expect `{:ok, %{url: "/coverage/…"}}` at once.
3. **No harm to the alarm.** While step 1 runs again, raise an SOS from a tag. The chime and the SOS card must arrive as quickly as usual.
4. **On a phone.** Join the station's Wi-Fi and open `http://rescue.local/setup`, section *Station position and estimated coverage*. Expect:
   - the basemap with the green bands over the water, darker where it is estimated covered;
   - the label "Estimated from terrain, not measured" and the Copernicus notice under *Assumptions*.

   Drag the pin about 300 m along the shore and drop it. Note how long until the bands move. Then set a height of 3 m: the bands should shrink.
5. **Without assets.** Optional: rename the `coverage/` directory on a NixOS host and restart the station. Setup must say "No coverage data on this station", and nothing else changes.

## Part B — the acceptance boat run

1. **Clock.** The station's clock must be right (NTP or the RTC, spec 14.8). Note the UTC time at the start.
2. **Mark the condition.** In Setup → Survey, give the test tag the mark `riding`, label "boat run, upright".
3. **Run.** Hold the tag upright about 0.3 m above the water, at the gunwale, which is the rider-in-the-water case. Drive:
   - along the riding area's outer edge, all the way round;
   - across its far side, including any bay the estimate shows as marginal or uncovered;
   - slowly, at about 10 km/h, so the 2 s beacons are about 5 m apart.

   Ashore, watch the dashboard: note where the tag goes stale (WATCH) and where it comes back.
4. **Export.** Setup → Survey → *Download CSV*, from the start time to the end of the run.
5. **Screenshot** Setup's estimated layer for the same station point and height.

## Paste back

- Part A, step 1: the three `{ms, :ok}` results, and the Pi model.
- Part A, steps 2–4: pass or fail; the time from dropping the pin to new bands; a phone screenshot.
- Part B: the survey CSV, the start and end UTC times, the antenna height and its reference, the screenshot of the estimate, and the stale and recovered spots noted ashore.

Claude turns the CSV into the measured coverage map beside the estimate. The school accepts the station on the measured map and keeps it with the installation record (spec 12.2). The estimate is never the acceptance.
