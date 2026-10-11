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

  alias Station.{Alerts, Tracker, Twin}

  @speed 20
  @scenario Path.expand("../../../scenarios/upper-como-30-riders-wind-drop.toml", __DIR__)
  # No RIB: its own level-2 SEEN would otherwise mask the station's.
  @no_rib Path.expand("../../../scenarios/e2e/upper-como-30-riders-no-rib.toml", __DIR__)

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

    # Lost contact only applies to non-IDLE tags last seen outside launch zones
    # (14.2), so wait until the rider is out on the water, well clear of them.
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
