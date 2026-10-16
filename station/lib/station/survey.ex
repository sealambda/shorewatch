defmodule Station.Survey do
  @moduledoc """
  Field surveys for channel calibration (spec 14.8, 17 M8, ADR 0041).

  * **Condition marks.** An operator records which condition a tag's antenna
    is in (`reference`, `riding`, `submerged`), with an optional label and an
    optional time, as `survey_mark` events. A `survey_mark_void` event
    withdraws a mark, so the log stays append-only.
  * **Export.** One CSV row per frame the station's own receiver accepted from
    a tag, with the columns `analysis/calibrate.py` reads first. Sequence gaps
    are counted over every accepted frame before rows are dropped.

  Times are UTC on the station clock (`Station.Clock.utc_now/0`), the same
  timeline as `frames.received_at`.
  """

  import Ecto.Query

  alias Station.{Clock, Config, Events, Geo, Repo}
  alias Station.Schema.{Event, FrameRow}

  @conditions ~w(reference riding submerged)
  @default_condition "riding"
  @seq_mod 0x1000000
  @fix_valid 0x01
  @test_mode 0x20
  # A mark may be up to a minute ahead of the station clock (a phone's clock).
  @future_slack_s 60
  @label_max 40
  # Streamed export (ADR 0079): lines per chunk, and the read transaction's bound.
  @chunk_lines 500
  @export_timeout_ms 300_000

  # calibrate.py's columns first (`load_surveys`); the rest are ignored by it.
  @header ~w(time_iso tag_id lat lon distance_m rssi_dbm snr_db seq_gap condition
             label seq fix_valid fix_age_s h_acc_m state test_mode)

  def conditions, do: @conditions
  def header, do: @header

  defp cfg, do: Application.get_env(:station, __MODULE__, [])

  # ------------------------------------------------------------------ marks

  @doc """
  Records a condition mark. `attrs`: `:tag_id`, `:condition`, optional
  `:label`, optional `:at` (`DateTime`, default now). Returns `{:ok, mark}` or
  `{:error, message}`.
  """
  def add_mark(attrs, actor) do
    with {:ok, tag} <- valid_tag(attrs[:tag_id]),
         {:ok, condition} <- valid_condition(attrs[:condition]),
         {:ok, label} <- valid_label(attrs[:label]),
         {:ok, at} <- valid_time(attrs[:at]) do
      {:ok, ev} =
        Events.log(:survey_mark, %{
          tag_id: tag,
          condition: condition,
          label: label,
          at: DateTime.to_iso8601(at),
          actor: actor
        })

      {:ok, to_mark(ev)}
    end
  end

  @doc "Withdraws a mark (appends `survey_mark_void`)."
  def void_mark(id, actor) do
    case Enum.find(marks(), &(&1.id == id)) do
      nil ->
        {:error, :not_found}

      m ->
        # As in add_mark/2: a mark must never look withdrawn when it is not.
        {:ok, _} = Events.log(:survey_mark_void, %{mark_id: id, tag_id: m.tag_id, actor: actor})
        :ok
    end
  end

  @doc """
  Marks still in force, oldest first: by mark time, then by recording time, so
  of two marks for the same moment the later entry wins. (Event ULIDs are not
  monotonic within a millisecond.)
  """
  def marks do
    events =
      Repo.all(
        from e in Event,
          where: e.kind in ["survey_mark", "survey_mark_void"],
          order_by: e.id
      )

    voided = for %{kind: "survey_mark_void", payload: %{"mark_id" => id}} <- events, do: id

    events
    |> Enum.filter(&(&1.kind == "survey_mark" and &1.id not in voided))
    |> Enum.map(&to_mark/1)
    |> Enum.reject(&is_nil/1)
    |> Enum.sort_by(
      &{DateTime.to_unix(&1.at, :microsecond), DateTime.to_unix(&1.recorded_at, :microsecond),
       &1.id}
    )
  end

  defp to_mark(%Event{id: id, ts: ts, payload: p}) do
    with %{"tag_id" => tag, "condition" => c, "at" => at} <- p,
         {:ok, at, _} <- DateTime.from_iso8601(at) do
      %{
        id: id,
        tag_id: tag,
        condition: c,
        label: p["label"] || "",
        at: at,
        actor: p["actor"],
        recorded_at: ts
      }
    else
      _ -> nil
    end
  end

  defp valid_tag(id) when is_integer(id) and id >= 1 and id < 0xFFFFFF, do: {:ok, id}
  defp valid_tag(_), do: {:error, "tag IDs are hex, e.g. 000007"}

  defp valid_condition(c) when c in @conditions, do: {:ok, c}
  defp valid_condition(_), do: {:error, "condition must be reference, riding or submerged"}

  defp valid_label(nil), do: {:ok, ""}

  defp valid_label(s) when is_binary(s) do
    label = s |> String.replace(~r/[[:cntrl:]]+/u, " ") |> String.trim()

    if String.length(label) <= @label_max,
      do: {:ok, label},
      else: {:error, "labels are at most #{@label_max} characters"}
  end

  defp valid_time(nil), do: {:ok, Clock.utc_now()}

  defp valid_time(%DateTime{} = at) do
    if DateTime.diff(at, Clock.utc_now()) > @future_slack_s,
      do: {:error, "that time is in the future (times are UTC)"},
      else: {:ok, at}
  end

  @doc "Parses a tag ID typed as hex (`7`, `000007`, `#000007`, `0x7`)."
  def parse_tag(s) when is_binary(s) do
    hex = s |> String.trim() |> String.trim_leading("#") |> String.replace_prefix("0x", "")

    case Integer.parse(hex, 16) do
      {id, ""} -> valid_tag(id)
      _ -> valid_tag(nil)
    end
  end

  def parse_tag(_), do: valid_tag(nil)

  @doc """
  Parses a UTC time: ISO 8601 with an offset, or `YYYY-MM-DDTHH:MM[:SS]` (an
  HTML `datetime-local` value) taken as UTC. Blank is `{:ok, nil}`.
  """
  def parse_time(nil), do: {:ok, nil}

  def parse_time(s) when is_binary(s) do
    s = String.trim(s)

    with false <- s == "",
         {:error, _} <- DateTime.from_iso8601(s),
         s = if(Regex.match?(~r/^\d{4}-\d\d-\d\d[T ]\d\d:\d\d$/, s), do: s <> ":00", else: s),
         {:ok, naive} <- NaiveDateTime.from_iso8601(s) do
      {:ok, DateTime.from_naive!(naive, "Etc/UTC")}
    else
      true -> {:ok, nil}
      {:ok, dt, _offset} -> {:ok, dt}
      _ -> {:error, "times are YYYY-MM-DDTHH:MM[:SS], UTC"}
    end
  end

  # ----------------------------------------------------------------- export

  @doc """
  Survey rows, grouped by tag and in time order. Options:

  * `:from`, `:to`: `received_at` bounds (`from` inclusive, `to` exclusive);
  * `:tag`: one tag ID;
  * `:all_frames`: also frames without `test_mode` (default false);
  * `:max_fix_age_s`, `:test_mode_interval_s`, `:time_scale`: override config
    (time scale defaults to the rule clock's, so a twin run exported during
    the same session gets its gaps capped in simulated time).

  Returns `{:ok, rows}` or `{:error, :no_station_position}`.
  """
  def rows(opts \\ []) do
    with {:ok, station} <- station_point() do
      Repo.transaction(fn -> opts |> row_stream(station) |> Enum.to_list() end,
        timeout: @export_timeout_ms
      )
    end
  end

  @doc "The CSV for `rows/1`: header line, then one line per row."
  def to_csv(rows), do: IO.iodata_to_binary([csv_line(@header) | Enum.map(rows, &row_line/1)])

  @doc """
  Streams the CSV for `rows/1` (ADR 0079): `fun.(iodata, acc)` gets the header
  line, then chunks of up to #{@chunk_lines} lines, inside one read transaction,
  so memory stays bounded whatever the range. Returns `{:ok, {acc, row_count}}`,
  or `{:error, :no_station_position}` before any call to `fun`.
  """
  def reduce_csv(opts, acc, fun) do
    with {:ok, station} <- station_point() do
      Repo.transaction(fn -> stream_csv(opts, station, acc, fun) end,
        timeout: @export_timeout_ms
      )
    end
  end

  defp stream_csv(opts, station, acc, fun) do
    acc = fun.(csv_line(@header), acc)

    opts
    |> row_stream(station)
    |> Stream.chunk_every(@chunk_lines)
    |> Enum.reduce({acc, 0}, fn rows, {acc, n} ->
      {fun.(Enum.map(rows, &row_line/1), acc), n + length(rows)}
    end)
  end

  @doc """
  The export range (ADR 0079): `from` is required, an empty `to` is `from`
  plus `max_range_h`, and the range is at most that long.
  """
  def range(nil, _to), do: {:error, "From is required"}

  def range(from, nil), do: {:ok, from, DateTime.add(from, max_range_s())}

  def range(from, to) do
    span = DateTime.diff(to, from)

    cond do
      span <= 0 -> {:error, "To must be after From"}
      span > max_range_s() -> {:error, "a download covers at most #{max_range_h()} h"}
      true -> {:ok, from, to}
    end
  end

  defp max_range_h, do: cfg()[:max_range_h] || 24
  defp max_range_s, do: round(max_range_h() * 3600)

  defp station_point do
    case Config.station_position() do
      nil -> {:error, :no_station_position}
      station -> {:ok, station}
    end
  end

  # Lazy: each tag's frames come from `Repo.stream`, so the caller runs it
  # inside a transaction.
  defp row_stream(opts, station) do
    marks = Enum.group_by(marks(), & &1.tag_id)
    Stream.flat_map(tags(opts), &tag_rows(&1, station, Map.get(marks, &1, []), opts))
  end

  # Frames the station's own receiver accepted (the modem stores nothing
  # else, and SEENs never reach `frames`), heard directly: a relayed frame is
  # no sample of the tag's link (spec 14.9).
  defp frames_query(opts) do
    q =
      from f in FrameRow,
        where:
          f.receiver_id == ^Config.station_id() and f.type in ["beacon", "sos"] and
            is_nil(f.via_id)

    q = if tag = opts[:tag], do: where(q, [f], f.device_id == ^tag), else: q
    q = if from = opts[:from], do: where(q, [f], f.received_at >= ^from), else: q
    if to = opts[:to], do: where(q, [f], f.received_at < ^to), else: q
  end

  defp tags(opts) do
    Repo.all(
      from f in frames_query(opts), distinct: true, select: f.device_id, order_by: f.device_id
    )
  end

  defp tag_rows(tag, station, marks, opts) do
    frames =
      Repo.stream(
        from f in frames_query(opts),
          where: f.device_id == ^tag,
          order_by: [asc: f.received_at, asc: f.id],
          select: %{
            seq: f.seq,
            t: f.received_at,
            rssi: f.rssi,
            snr: f.snr,
            # Wire fields as stored by Station.Tracker (`decoded.raw`, spec 6.2).
            lat: fragment("json_extract(?, '$.raw.lat')", f.decoded),
            lon: fragment("json_extract(?, '$.raw.lon')", f.decoded),
            flags: fragment("json_extract(?, '$.raw.flags')", f.decoded),
            fix_age: fragment("json_extract(?, '$.raw.fix_age')", f.decoded),
            h_acc: fragment("json_extract(?, '$.raw.h_acc')", f.decoded),
            state: fragment("json_extract(?, '$.state')", f.decoded)
          }
      )

    interval = opts[:test_mode_interval_s] || cfg()[:test_mode_interval_s] || 2.0
    scale = opts[:time_scale] || Clock.time_scale()
    max_age = opts[:max_fix_age_s] || cfg()[:max_fix_age_s] || 30
    all? = opts[:all_frames] || false

    frames
    |> gap_stream(last_before(tag, opts), interval, scale)
    |> with_marks(marks)
    |> Stream.filter(&(usable?(&1, max_age) and (all? or flag?(&1, @test_mode))))
    |> Stream.map(&to_row(&1, tag, station))
  end

  # The frame just before the window, so the first row's gap is counted too.
  defp last_before(tag, opts) do
    if from = opts[:from] do
      Repo.one(
        from f in frames_query(Keyword.drop(opts, [:from, :to])),
          where: f.device_id == ^tag and f.received_at < ^from,
          order_by: [desc: f.received_at, desc: f.id],
          limit: 1,
          select: %{seq: f.seq, t: f.received_at}
      )
    end
  end

  @doc """
  Adds `seq_gap` to time-ordered frames (`%{seq, t}`) of one tag: the seqs
  missed since the previous frame (`prev` for the first), modulo 2^24. A
  duplicate or a backwards step (a re-keyed tag restarting at 0) counts 0. A
  gap larger than the elapsed time allows, as after a reboot to the next
  reserved block (spec 6.5), is capped at round(elapsed / interval) − 1.
  """
  def with_gaps(frames, prev, interval_s, time_scale \\ 1.0),
    do: frames |> gap_stream(prev, interval_s, time_scale) |> Enum.to_list()

  defp gap_stream(frames, prev, interval_s, time_scale) do
    Stream.transform(frames, prev, fn f, p ->
      {[Map.put(f, :seq_gap, gap(p, f, interval_s, time_scale))], f}
    end)
  end

  defp gap(nil, _f, _interval_s, _scale), do: 0

  defp gap(p, f, interval_s, scale) do
    step = Integer.mod(f.seq - p.seq, @seq_mod)

    if step == 0 or step > div(@seq_mod, 2) do
      0
    else
      elapsed_s = DateTime.diff(f.t, p.t, :microsecond) / 1_000_000 * scale
      min(step - 1, max(round(elapsed_s / interval_s) - 1, 0))
    end
  end

  # The latest mark at or before each frame (marks are sorted by time).
  defp with_marks(frames, marks) do
    Stream.transform(frames, {nil, marks}, fn f, {current, pending} ->
      {current, pending} = advance(current, pending, f.t)

      {[
         Map.merge(f, %{
           condition: (current && current.condition) || @default_condition,
           label: (current && current.label) || ""
         })
       ], {current, pending}}
    end)
  end

  # p10: allow R1 -- tail recursion over the marks list (ADR 0075).
  defp advance(current, [m | rest] = pending, t) do
    if DateTime.compare(m.at, t) == :gt, do: {current, pending}, else: advance(m, rest, t)
  end

  defp advance(current, [], _t), do: {current, []}

  # A usable position (spec 6.2, ADR 0026): present, not 0,0, fresh enough.
  defp usable?(f, max_age) do
    is_integer(f.lat) and is_integer(f.lon) and {f.lat, f.lon} != {0, 0} and
      is_integer(f.fix_age) and f.fix_age <= max_age and is_number(f.rssi) and is_number(f.snr)
  end

  defp flag?(f, bit), do: is_integer(f.flags) and Bitwise.band(f.flags, bit) != 0

  defp to_row(f, tag, station) do
    lat = Geo.i24_to_lat(f.lat)
    lon = Geo.i24_to_lon(f.lon)

    Map.merge(f, %{
      tag_id: tag,
      lat_deg: lat,
      lon_deg: lon,
      # Horizontal, as in the simulator's channel models (ADR 0041).
      distance_m: Geo.distance_m({station.lat, station.lon}, {lat, lon})
    })
  end

  defp row_line(r) do
    csv_line([
      r.t |> DateTime.truncate(:millisecond) |> DateTime.to_iso8601(),
      r.tag_id |> Integer.to_string(16) |> String.pad_leading(6, "0"),
      dec(r.lat_deg, 6),
      dec(r.lon_deg, 6),
      dec(r.distance_m, 1),
      dec(r.rssi, 1),
      dec(r.snr, 1),
      Integer.to_string(r.seq_gap),
      r.condition,
      r.label,
      Integer.to_string(r.seq),
      bit(r, @fix_valid),
      Integer.to_string(r.fix_age),
      to_string(r.h_acc),
      to_string(r.state),
      bit(r, @test_mode)
    ])
  end

  defp dec(x, n), do: :erlang.float_to_binary(x * 1.0, decimals: n)
  defp bit(r, b), do: if(flag?(r, b), do: "1", else: "0")

  defp csv_line(fields), do: [Enum.map_intersperse(fields, ",", &csv_field/1), "\n"]

  defp csv_field(s) do
    if String.contains?(s, [",", "\"", "\n", "\r"]),
      do: ["\"", String.replace(s, "\"", "\"\""), "\""],
      else: s
  end
end
