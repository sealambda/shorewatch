defmodule Station.E2E.TwinTest do
  @moduledoc """
  End to end (spec 16): the station against the real `sim twin` at 20×,
  using only the ADR 0006 contract.

  Run with `mix test --only e2e` (or `just e2e`). `BEACON_SIM_CMD` overrides
  how the simulator is launched (default: `cargo run --release -p beacon-sim
  --bin sim --`); `BEACON_E2E_SCENARIO` overrides the scenario.

  NOTE: written against the contract while the twin was being built; the
  coordinator validates it once `sim twin` lands.
  """
  use ExUnit.Case, async: false

  @moduletag :e2e
  @moduletag :capture_log
  @moduletag timeout: 600_000

  import Ecto.Query

  alias Station.{Alerts, Events, Tracker, Twin}
  alias StationWeb.Present

  @speed 20
  @scenario Path.expand("../../../scenarios/upper-como-30-riders-wind-drop.toml", __DIR__)
  # No RIB: its own level-2 SEEN would otherwise mask the station's.
  @no_rib Path.expand("../../../scenarios/e2e/upper-como-30-riders-no-rib.toml", __DIR__)
  # A lossier channel, so a rider riding out loses the link for good.
  @ride_out Path.expand("../../../scenarios/e2e/ride-out.toml", __DIR__)
  # Rider 1 behind a headland, rider 2 in range of both (ADR 0112).
  @relay Path.expand("../../../scenarios/e2e/relay-out-of-range.toml", __DIR__)

  # A fresh twin per test: the scenarios change the shared world (wind drop,
  # dead tags), so tests must not depend on each other's order.
  setup tags do
    scenario = tags[:scenario] || System.get_env("BEACON_E2E_SCENARIO", @scenario)

    {:ok, twin} =
      Twin.start(
        scenario: scenario,
        speed: @speed,
        cd: Path.expand("../..", __DIR__),
        args: ["--tx-late-tolerance-ms", System.get_env("BEACON_E2E_LATE_TOLERANCE_MS", "0")]
      )

    on_exit(fn -> Twin.stop(twin) end)

    Station.DataCase.setup_sandbox(%{async: false, ownership_timeout: 900_000})
    # Restores the twin's device, time scale, station ID and key afterwards.
    env = Application.get_all_env(:station)
    on_exit(fn -> Application.put_all_env(station: env) end)
    Twin.apply_station_env(twin)
    Station.Clock.init(mode: :system, time_scale: twin.speed)
    for child <- Station.Application.pipeline_children(), do: start_supervised!(child)

    assert wait_for(fn -> Station.Radio.status().sync != nil end, 10_000),
           "modem link over the twin pty"

    %{twin: twin}
  end

  @tag scenario: @no_rib
  test "SOS → automatic SEEN 1 → operator Responding → responder_coming visible", %{twin: twin} do
    # The scenario has no RIB, so the only responder on air is this station:
    # responder_coming can only come from the operator's level-2 SEEN going
    # station → twin modem → RF → tag.
    rider = 7
    {:ok, _} = Twin.command(twin, "sos #{rider}")

    assert wait_for(fn -> Enum.any?(Alerts.open_for(rider), &(&1.rule == "sos")) end, 30_000)

    assert wait_for(
             fn -> (tag = Tracker.get(rider)) && tag.frame.flags.seen_received end,
             30_000
           ),
           "tag reports seen_received after the automatic SEEN level 1"

    refute Tracker.get(rider).frame.flags.responder_coming,
           "nobody has sent level 2 yet"

    {:ok, st} = Twin.state(twin)
    assert Enum.find(st["tags"], &(&1["rider"] == rider))["seen_level"] == 1

    [alert] = Enum.filter(Alerts.open_for(rider), &(&1.rule == "sos"))
    sent_before = Station.Responder.status().sent
    {:ok, _} = Alerts.responding(alert.id, "e2e")

    assert wait_for(
             fn -> (tag = Tracker.get(rider)) && tag.frame.flags.responder_coming end,
             30_000
           ),
           "responder_coming visible in the tag's next frames"

    {:ok, state} = Twin.state(twin)
    t = Enum.find(state["tags"], &(&1["rider"] == rider))
    assert t["seen_level"] == 2, "the tag accepted the station's level-2 SEEN over RF"
    status = Station.Responder.status()
    assert status.sent > sent_before
    assert status.rejected == %{}, "no SEEN arrived too late at #{@speed}×"
  end

  @tag scenario: @relay
  test "an SOS out of station range reaches the station through a relaying tag, and the SEEN goes back through it",
       %{twin: twin} do
    # Spec 17 M5, 14.9, ADR 0112. The station cannot hear rider 1 at all,
    # nor rider 1 the station: everything passes through rider 2's tag.
    {:ok, _} = Twin.command(twin, "sos 1")

    assert wait_for(fn -> open?(1, "sos") end, 30_000), "SOS through the relay"
    tag = Tracker.get(1)
    assert tag.via.id == 2, "the drawer and the card say via rider 2"
    assert tag.frame.type == :sos

    # Frame rows are written in batches (ADR 0023).
    assert wait_for(
             fn ->
               Station.Repo.exists?(
                 from f in Station.Schema.FrameRow, where: f.device_id == 1 and f.via_id == 2
               )
             end,
             15_000
           ),
           "frames rows record via_id"

    # The station's SEEN reaches rider 1 only inside rider 2's RELAY.
    assert wait_for(
             fn ->
               {:ok, st} = Twin.state(twin)
               Enum.find(st["tags"], &(&1["rider"] == 1))["seen_level"] >= 1
             end,
             60_000
           ),
           "rider 1 accepted the SEEN passed back by rider 2"

    {:ok, st} = Twin.state(twin)
    assert Enum.find(st["tags"], &(&1["rider"] == 2))["covered"], "rider 2 hears SHORE"
    refute Enum.find(st["tags"], &(&1["rider"] == 1))["covered"], "rider 1 does not"
    assert Station.Responder.status().rejected == %{}
  end

  test "virtual RIB dispatched on SOS reaches the rider using RF frames only", %{twin: twin} do
    # Spec 15 rule 5 / spec 16: the scenario RIB runs `dispatch_on_alert`, which
    # only sees frames its own virtual modem receives; there is no IP link to
    # the station. Pass when it is within 20 m of the rider.
    rider = 7
    {:ok, _} = Twin.command(twin, "sos #{rider}")

    assert wait_for(
             fn ->
               {:ok, st} = Twin.state(twin)
               tag = Enum.find(st["tags"], &(&1["rider"] == rider))

               Enum.any?(st["ribs"], fn rib ->
                 Station.Geo.distance_m({rib["lat"], rib["lon"]}, {tag["lat"], tag["lon"]}) <= 20
               end)
             end,
             120_000
           ),
           "RIB within 20 m of rider #{rider}"

    # The RIB's SEEN answers the tag's next frame, which can come after the RIB
    # is within 20 m (spec 15 rule 5 asks only that it arrive; ADR 0075 #13).
    assert wait_for(
             fn ->
               {:ok, st} = Twin.state(twin)
               Enum.find(st["tags"], &(&1["rider"] == rider))["seen_level"] >= 2
             end,
             30_000
           ),
           "the RIB's own SEEN level 2 reached the tag"
  end

  test "kill → Lost contact WATCH, then ALERT", %{twin: twin} do
    rider = 12
    out_on_the_water(rider)
    {:ok, _} = Twin.command(twin, "kill #{rider}")

    # 120 s and 300 s of simulated time are 6 s and 15 s of wall time at 20×.
    assert wait_for(
             fn -> Enum.any?(Alerts.open_for(rider), &(&1.rule == "lost_contact")) end,
             30_000
           )

    assert wait_for(
             fn ->
               Enum.any?(
                 Alerts.open_for(rider),
                 &(&1.rule == "lost_contact" and &1.level == "alert")
               )
             end,
             40_000
           )
  end

  test "babble → flooding; sensor_fault → sensor fault; gnss_dead → no fix (ADR 0129)", %{
    twin: twin
  } do
    {babbler, faulty, no_gnss} = {7, 9, 11}
    out_on_the_water(babbler)
    {:ok, _} = Twin.command(twin, "babble #{babbler}")
    {:ok, _} = Twin.command(twin, "sensor_fault #{faulty}")
    {:ok, _} = Twin.command(twin, "gnss_dead #{no_gnss}")

    # A copy every ~0.6 s reaches 10 in the window within seconds; the faulty
    # tag's next frame (≤ 15 s) carries the flag. Wall time at 20×.
    assert wait_for(
             fn -> Enum.any?(Alerts.open_for(babbler), &(&1.rule == "flooding")) end,
             30_000
           )

    assert wait_for(
             fn -> Enum.any?(Alerts.open_for(faulty), &(&1.rule == "sensor_fault")) end,
             30_000
           )

    refute Enum.any?(Alerts.open_for(faulty), &(&1.rule == "flooding"))

    # no_fix_watch_s (600 s) is 30 s of wall time at 20×.
    assert wait_for(
             fn -> Enum.any?(Alerts.open_for(no_gnss), &(&1.rule == "no_fix")) end,
             60_000
           )

    refute Enum.any?(Alerts.open_for(faulty), &(&1.rule == "no_fix"))
  end

  test "wind_drop → Drifting", %{twin: twin} do
    # A fresh twin starts with everyone ashore: let the session get going first.
    assert wait_for(
             fn -> Enum.count(Tracker.all(), &(&1.frame.state == :riding)) >= 10 end,
             120_000
           ),
           "at least 10 riders on the water"

    {:ok, _} = Twin.command(twin, "wind_drop")
    # Speeds decay over 2–5 min, then 5 min of drift: ≈ 10 simulated minutes.
    assert wait_for(fn -> Enum.any?(Alerts.list_open(), &(&1.rule == "drifting")) end, 90_000)
  end

  @tag scenario: @no_rib
  test "battery → low battery INFO → WATCH below 5% → stale → lost contact with the battery in its evidence",
       %{twin: twin} do
    # Spec 17 M5, ADRs 0090–0091. The twin sets the rider's battery; the tag
    # flags it low at 15%, stretches its beacons to 60 s below 5%, and dies at 0%.
    rider = 9
    out_on_the_water(rider)

    {:ok, _} = Twin.command(twin, "battery #{rider} 12")
    assert wait_for(fn -> open?(rider, "low_battery", "info") end, 30_000), "low battery INFO"

    {:ok, _} = Twin.command(twin, "battery #{rider} 3")
    assert wait_for(fn -> open?(rider, "low_battery", "watch") end, 30_000), "WATCH below 5%"
    # Wait for a frame announcing the 60 s critical interval before the cell dies.
    assert wait_for(fn -> Tracker.get(rider).frame.battery == 3 end, 30_000)

    {:ok, _} = Twin.command(twin, "battery #{rider} 0")

    # Stale after 2 missed 60 s beacons (6 s at 20×), lost contact after 3 (9 s).
    assert wait_for(fn -> stale?(rider) end, 30_000), "a stale mark first"
    refute open?(rider, "lost_contact"), "stale comes before lost contact"
    assert wait_for(fn -> open?(rider, "lost_contact") end, 30_000)

    row = Present.tag_row(Tracker.get(rider), Present.levels_by_device(Alerts.list_open()))
    assert row.stale
    assert Enum.member?(row.evidence, "Battery 3%"), inspect(row.evidence)
  end

  @tag scenario: @ride_out
  test "ride_out → weak link → lost contact with both search hypotheses drawn", %{twin: twin} do
    # Spec 17 M5, ADRs 0091–0092: the link fades as the rider rides away, so
    # the weak-link INFO comes first; once silent, the map shows where to look.
    rider = 5
    out_on_the_water(rider)
    {:ok, _} = Twin.command(twin, "ride_out #{rider}")

    assert wait_for(fn -> open?(rider, "weak_link") end, 180_000), "weak link INFO"
    refute open?(rider, "lost_contact"), "the warning comes first"
    assert wait_for(fn -> open?(rider, "lost_contact") end, 180_000)

    open = Alerts.list_open()

    vm =
      Present.tag_vm(
        Tracker.get(rider),
        Present.levels_by_device(open),
        Present.top_alerts(open),
        Present.rules_by_device(open)
      )

    assert vm.stale
    assert %{riding: %{m: m}, drift: %{r: r}} = vm.search
    assert m > 0 and r > 0
  end

  # Modem faults (spec 11.8, 16; ADR 0110). The twin breaks the station's own
  # virtual modem; the station must notice, keep its promises and recover.

  @tag scenario: @no_rib
  test "modem reboot → CONFIG sent again, no radio down, and the next SOS still gets its SEEN",
       %{twin: twin} do
    # Settings other than the ones a rebooted modem boots with (station_v0,
    # 14 dBm), so only a CONFIG from the station can bring them back.
    on_exit(&Station.Config.forget_radio/0)
    :ok = Station.Config.put_radio(%{tx_power_dbm: 12})
    assert wait_for(fn -> modem_config()[:tx_power_dbm] == 12 end, 10_000)

    hellos = length(Events.by_kind(:modem_hello))
    {:ok, _} = modem(twin, "reboot")
    assert wait_for(fn -> length(Events.by_kind(:modem_hello)) > hellos end, 10_000)

    # The STATUS the station asks for after a HELLO comes from the rebooted
    # modem, after the CONFIG it sent first.
    assert wait_for(
             fn ->
               st = Station.Radio.status().modem_status
               st.uptime_s < 5 and st.config.tx_power_dbm == 12
             end,
             10_000
           ),
           "the station's settings are back on the rebooted modem"

    # The rebooted modem's clock restarted at 0: SEEN timing must follow it.
    rider = 7
    {:ok, _} = Twin.command(twin, "sos #{rider}")

    assert wait_for(
             fn -> (tag = Tracker.get(rider)) && tag.frame.flags.seen_received end,
             30_000
           ),
           "SEEN level 1 through the rebooted modem"

    refute open?(Station.Config.station_id(), "radio_down")
  end

  test "modem deaf → radio down from silence, lost contact held, restored after the watchdog reboot",
       %{twin: twin} do
    riders_on_the_water(10)
    lost_before = lost_contact_ids()

    # 300 simulated s: the 60 s silence trigger fires at 3 s of wall time.
    {:ok, _} = modem(twin, "deaf 300")

    assert wait_for(fn -> open?(Station.Config.station_id(), "radio_down") end, 30_000),
           "radio down from silence"

    assert wait_for(
             fn ->
               assert MapSet.subset?(lost_contact_ids(), lost_before),
                      "no lost contact while the station is deaf"

               not open?(Station.Config.station_id(), "radio_down")
             end,
             60_000
           ),
           "radio restored once frames arrive again"
  end

  test "modem hang → radio down from PONG age, link recycled, restored after the watchdog reboot",
       %{twin: twin} do
    recycled = length(Events.by_kind(:modem_recycled))
    # The link timers run on the rule clock (spec 14.7): radio down after 30
    # simulated s, recycle after 40, the watchdog reboot at 120 (6 s of wall time).
    {:ok, _} = modem(twin, "hang 120")

    assert wait_for(fn -> open?(Station.Config.station_id(), "radio_down") end, 10_000),
           "radio down after 30 s without a PONG"

    assert wait_for(fn -> length(Events.by_kind(:modem_recycled)) > recycled end, 10_000),
           "the silent link is closed and opened again"

    assert wait_for(fn -> not open?(Station.Config.station_id(), "radio_down") end, 30_000),
           "radio restored by a PONG after the reboot"
  end

  test "modem garble → decode errors counted, frames keep flowing, no radio down", %{twin: twin} do
    riders_on_the_water(5)
    before = Station.Radio.status()
    {:ok, _} = modem(twin, "garble 0.005")
    Process.sleep(20_000)
    after_ = Station.Radio.status()

    assert after_.decode_errors > before.decode_errors, "bad frames are counted, not trusted"
    assert after_.rx_count > before.rx_count, "good frames still arrive"
    refute open?(Station.Config.station_id(), "radio_down")
  end

  defp modem_config do
    case Station.Radio.status().modem_status do
      %{config: c} -> c
      _ -> %{}
    end
  end

  defp modem(twin, fault),
    do: Twin.command(twin, "modem #{Twin.station_receiver(twin).id} #{fault}")

  defp riders_on_the_water(n) do
    assert wait_for(
             fn -> Enum.count(Tracker.all(), &(&1.frame.state == :riding)) >= n end,
             120_000
           ),
           "at least #{n} riders on the water"
  end

  defp lost_contact_ids do
    for a <- Alerts.list_open(), a.rule == "lost_contact", into: MapSet.new(), do: a.device_id
  end

  # Lost contact and weak link only apply to non-IDLE tags last seen outside
  # launch zones (14.2), so wait until the rider is out on the water, well
  # clear of them.
  defp out_on_the_water(rider) do
    zones =
      for z <- Station.Config.launch_zones(), do: %{z | radius_m: z.radius_m + 100}

    assert wait_for(
             fn ->
               (tag = Tracker.get(rider)) && tag.frame.state == :riding &&
                 not Station.Geo.in_circles?(Tracker.Tag.position(tag), zones)
             end,
             120_000
           ),
           "rider #{rider} riding outside the launch zones"
  end

  defp open?(rider, rule, level \\ nil),
    do:
      Enum.any?(
        Alerts.open_for(rider),
        &(&1.rule == rule and (level == nil or &1.level == level))
      )

  defp stale?(rider) do
    tag = Tracker.get(rider)
    Present.stale?(tag, Present.seen_age_s(tag.last_seen_at, Station.Clock.utc_now()))
  end

  defp wait_for(fun, timeout_ms) do
    deadline = System.monotonic_time(:millisecond) + timeout_ms
    do_wait(fun, deadline)
  end

  defp do_wait(fun, deadline) do
    cond do
      fun.() -> true
      System.monotonic_time(:millisecond) > deadline -> false
      true -> Process.sleep(100) && do_wait(fun, deadline)
    end
  end
end
