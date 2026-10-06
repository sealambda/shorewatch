defmodule Station.SurveyTest do
  @moduledoc """
  Survey export and condition marks (spec 14.8, ADR 0041). The golden test
  drives real frames through the fake modem, so RSSI/SNR units, the stored
  `decoded` JSON and the receiver ID are the production ones, and compares
  the CSV with `analysis/tests/fixtures/station_survey.csv`, which
  `analysis/tests/test_station_survey.py` loads through `calibrate.py`.
  Regenerate it with `BEACON_UPDATE_GOLDEN=1 mix test test/station/survey_test.exs`.
  """
  use Station.PipelineCase

  alias Station.Survey

  @golden Path.expand("../../../analysis/tests/fixtures/station_survey.csv", __DIR__)
  @t0 1_000_000
  @station {46.15, 9.30}
  @spot ~s({"type":"FeatureCollection","name":"survey-test","features":[
    {"type":"Feature","properties":{"role":"station","antenna_height_m":12},
     "geometry":{"type":"Point","coordinates":[9.30,46.15]}}]})

  setup do
    {:ok, _} = Station.Config.put_spot(@spot)
    :ok
  end

  defp at(ms), do: DateTime.add(~U[2026-01-01 00:00:00.000000Z], ms, :millisecond)

  # A tag frame received `dt_s` after t0. `fix: :none` has no position (6.2),
  # `fix: :zero` reports 0,0 with fix_valid, `fix: {age, valid?}` a fix that old.
  defp rx(fake, id, seq, dt_s, opts) do
    {dlat, dlon} = Keyword.get(opts, :offset, {0.01, 0.0})
    {lat, lon} = @station
    test? = Keyword.get(opts, :test, true)

    {pos, age, valid} =
      case Keyword.get(opts, :fix, {0, true}) do
        :none -> {[lat: 0.0, lon: 0.0], 255, false}
        :zero -> {[lat: 0.0, lon: 0.0], 0, true}
        {age, valid} -> {[lat: lat + dlat, lon: lon + dlon], age, valid}
      end

    fields =
      Frame.position_fields(
        pos ++
          [
            state: Keyword.get(opts, :state, :riding),
            flags: [fix_valid: valid, test_mode: test?],
            fix_age_s: age,
            h_acc_m: 4
          ]
      )

    {:ok, bytes} = Codec.encode(Keyword.get(opts, :type, :beacon), id, seq, fields)
    Clock.set(@t0 + round(dt_s * 1000))

    receive_frame(fake, bytes, 1_000_000 + seq * 1000 + id,
      rssi_x10: -1050 - rem(seq, 50) * 3,
      snr_x10: 60 - rem(seq, 50) * 2
    )
  end

  defp mark(tag, condition, dt_s, label \\ nil) do
    {:ok, m} =
      Survey.add_mark(
        %{tag_id: tag, condition: condition, label: label, at: at(@t0 + dt_s * 1000)},
        "Giulia"
      )

    m
  end

  defp seed(fake) do
    # Recorded live, before the run: tag 7 held up in free air.
    mark(7, "reference", -10, "held up")

    rx(fake, 7, 100, 0, offset: {0.010, 0.000})
    rx(fake, 8, 5, 1, test: false, offset: {0.0, 0.020})
    rx(fake, 7, 101, 2, offset: {0.011, 0.000})
    rx(fake, 8, 6, 3, offset: {0.0, 0.021})
    # 102 and 103 missed.
    rx(fake, 7, 104, 8, offset: {0.012, 0.000})
    rx(fake, 8, 9, 9, offset: {0.0, 0.022})
    # Received without a position: dropped, but it ends the gap.
    rx(fake, 7, 105, 10, fix: :none)
    rx(fake, 8, 10, 11, fix: :zero)
    rx(fake, 7, 106, 12, offset: {0.013, 0.000})
    rx(fake, 8, 11, 13, type: :sos, state: :sos, offset: {0.0, 0.023})
    # A stale fix (45 s > max_fix_age_s): dropped.
    rx(fake, 7, 107, 14, fix: {45, false})
    rx(fake, 7, 110, 20, offset: {0.014, 0.000})
    # Reboot: the tag jumps to its next reserved block (6.5).
    rx(fake, 7, 1124, 30, offset: {0.015, 0.000})
    # A 20 s old fix is still usable.
    rx(fake, 7, 1125, 32, fix: {20, false}, offset: {0.015, 0.000})

    # Another receiver's copy of a missed frame is not the station's (receiver_id).
    Station.Store.flush()

    Station.Repo.insert_all(Station.Schema.FrameRow, [
      %{
        device_id: 7,
        seq: 102,
        type: "beacon",
        received_at: at(@t0 + 4000),
        rssi: -100.0,
        snr: 5.0,
        decoded: %{"raw" => %{"lat" => 1, "lon" => 1, "flags" => 0x21, "fix_age" => 0}},
        receiver_id: 0xF00002
      }
    ])

    # Entered after the run from the boat crew's notes, with their times.
    mark(7, "submerged", 11, "helmet")
    mark(8, "reference", 2)
    # Same time, recorded later: this one wins.
    mark(8, "riding", 2, "board, \"nose\"")
    # Withdrawn: tag 7 stays submerged.
    wrong = mark(7, "riding", 31, "helmet")
    :ok = Survey.void_mark(wrong.id, "Giulia")
  end

  test "the export matches the golden CSV that calibrate.py reads", %{fake: fake} do
    seed(fake)
    Station.Store.flush()
    {:ok, rows} = Survey.rows()
    csv = Survey.to_csv(rows)

    if System.get_env("BEACON_UPDATE_GOLDEN") do
      File.write!(@golden, csv)
    end

    assert csv == File.read!(@golden)

    # What the golden file encodes, spelled out.
    assert [
             {7, 100, 0, "reference"},
             {7, 101, 0, "reference"},
             {7, 104, 2, "reference"},
             {7, 106, 0, "submerged"},
             {7, 110, 2, "submerged"},
             {7, 1124, 4, "submerged"},
             {7, 1125, 0, "submerged"},
             {8, 6, 0, "riding"},
             {8, 9, 2, "riding"},
             {8, 11, 0, "riding"}
           ] == Enum.map(rows, &{&1.tag_id, &1.seq, &1.seq_gap, &1.condition})

    [first | _] = rows
    assert first.rssi == -105.0 and first.snr == 6.0, "stored in dBm and dB, not ×10"
    assert_in_delta first.distance_m, 1112.0, 1.0
  end

  test "options: a window counts the gap from the frame before it; all frames; one tag", %{
    fake: fake
  } do
    seed(fake)
    Station.Store.flush()

    {:ok, rows} = Survey.rows(from: at(@t0 + 5000), to: at(@t0 + 25_000), tag: 7)
    assert [{104, 2}, {106, 0}, {110, 2}] == Enum.map(rows, &{&1.seq, &1.seq_gap})

    {:ok, all} = Survey.rows(all_frames: true, tag: 8)
    assert [5, 6, 9, 11] == Enum.map(all, & &1.seq)

    {:ok, strict} = Survey.rows(max_fix_age_s: 10, tag: 7)
    refute Enum.any?(strict, &(&1.seq == 1125))
  end

  test "no station point in the spot: no export" do
    {:ok, _} = Station.Config.put_spot(~s({"type":"FeatureCollection","features":[]}))
    assert {:error, :no_station_position} = Survey.rows()
  end

  defp f(seq, s), do: %{seq: seq, t: at(s * 1000)}

  defp gaps(frames, prev \\ nil, scale \\ 1.0),
    do: frames |> Survey.with_gaps(prev, 2.0, scale) |> Enum.map(& &1.seq_gap)

  describe "sequence gaps" do
    test "count missed seqs, modulo 2^24" do
      assert gaps([f(10, 0), f(11, 2), f(14, 8)]) == [0, 0, 2]
      assert gaps([f(0xFFFFFE, 0), f(0xFFFFFF, 2), f(1, 6)]) == [0, 0, 1]
      assert gaps([f(5, 6)], f(3, 0)) == [1]
    end

    test "a reboot's jump is capped by the elapsed time; jitter does not clip real gaps" do
      # 10 s at 2 s: at most 4 missed.
      assert gaps([f(100, 0), f(1124, 10)]) == [0, 4]
      # Four misses with ±10 % interval jitter still count four.
      assert gaps([f(100, 0), f(105, 9)]) == [0, 4]
      # The twin at 20×: 0.5 s of wall time is 10 s of simulated time.
      assert gaps([%{seq: 1, t: at(0)}, %{seq: 1000, t: at(500)}], nil, 20.0) == [0, 4]
    end

    test "duplicates and backward steps (a re-keyed tag) count no misses" do
      assert gaps([f(50_000, 0), f(0, 2), f(2, 6)]) == [0, 0, 1]
      assert gaps([f(7, 0), f(7, 2)]) == [0, 0]
    end
  end

  describe "marks" do
    test "are validated" do
      ok = %{tag_id: 7, condition: "submerged"}
      assert {:ok, %{label: ""}} = Survey.add_mark(ok, "a")
      assert {:error, _} = Survey.add_mark(%{ok | condition: "wet"}, "a")
      assert {:error, _} = Survey.add_mark(%{ok | tag_id: 0}, "a")
      assert {:error, _} = Survey.add_mark(Map.put(ok, :label, String.duplicate("x", 41)), "a")

      future = DateTime.add(Clock.utc_now(), 120, :second)
      assert {:error, msg} = Survey.add_mark(Map.put(ok, :at, future), "a")
      assert msg =~ "future"

      assert {:ok, %{label: "a b"}} = Survey.add_mark(Map.put(ok, :label, " a\nb "), "a")
      assert {:error, :not_found} = Survey.void_mark("nope", "a")
    end

    test "parse typed tag IDs and UTC times" do
      for s <- ["7", "000007", "#000007", "0x7", " 07 "],
          do: assert(Survey.parse_tag(s) == {:ok, 7})

      assert {:error, _} = Survey.parse_tag("zz")
      assert {:error, _} = Survey.parse_tag("FFFFFF")

      assert Survey.parse_time("2027-04-10T13:05") == {:ok, ~U[2027-04-10 13:05:00Z]}
      assert Survey.parse_time("2027-04-10T13:05:07") == {:ok, ~U[2027-04-10 13:05:07Z]}
      assert Survey.parse_time("2027-04-10T15:05:07+02:00") == {:ok, ~U[2027-04-10 13:05:07Z]}
      assert Survey.parse_time(" ") == {:ok, nil}
      assert {:error, _} = Survey.parse_time("13:05")
    end
  end
end
