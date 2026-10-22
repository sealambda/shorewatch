defmodule Station.Frame do
  @moduledoc """
  A decoded over-the-air frame: raw wire fields (spec 6.2, 6.3, 6.7, 6.8)
  plus the derived engineering units the station works with. A RELAY carries
  its inner frame, decoded, in `inner` (6.7).
  """

  import Bitwise
  alias Station.Geo

  @states %{0 => :idle, 1 => :riding, 2 => :stopped, 3 => :pre_alert, 4 => :alert, 5 => :sos}
  @state_codes Map.new(@states, fn {k, v} -> {v, k} end)

  # The high nibble of the state byte (6.2, ADR 0114); 6–15 are reserved and
  # stay integers, shown as "reason n".
  @reasons %{
    0 => :none,
    1 => :stopped_timeout,
    2 => :impact,
    3 => :capsize,
    4 => :submersion,
    5 => :manual
  }
  @reason_codes Map.new(@reasons, fn {k, v} -> {v, k} end)

  @flag_bits [
    fix_valid: 0x01,
    low_battery: 0x02,
    impact_detected: 0x04,
    seen_received: 0x08,
    responder_coming: 0x10,
    test_mode: 0x20,
    resolved_remotely: 0x40,
    sensor_fault: 0x80
  ]

  @type t :: %__MODULE__{}

  defstruct [
    :type,
    :src_id,
    :seq,
    :fields,
    # position frames
    :lat,
    :lon,
    :speed_mps,
    :course_deg,
    :state,
    :reason,
    :flags,
    :battery,
    :fix_age_s,
    :h_acc_m,
    :state_age_s,
    # SEEN frames
    :target_id,
    :target_seq,
    :level,
    :responder_kind,
    # RELAY frames: how the relayer heard the inner frame, and the inner frame
    :hops,
    :rssi_dbm,
    :snr_db,
    :inner,
    # SHORE frames
    :tx_power_dbm,
    :period_s
  ]

  def new(:seen, src, seq, f) do
    %__MODULE__{
      type: :seen,
      src_id: src,
      seq: seq,
      fields: f,
      target_id: f.target_id,
      target_seq: f.target_seq,
      level: f.level,
      responder_kind: f.responder_kind
    }
  end

  def new(:relay, src, seq, f) do
    %__MODULE__{
      type: :relay,
      src_id: src,
      seq: seq,
      fields: f,
      hops: f.hops,
      rssi_dbm: f.rssi_dbm,
      snr_db: f.snr_db_x4 / 4
    }
  end

  def new(:shore, src, seq, f) do
    %__MODULE__{
      type: :shore,
      src_id: src,
      seq: seq,
      fields: f,
      tx_power_dbm: f.tx_power_dbm,
      period_s: f.period_s
    }
  end

  def new(type, src, seq, f) when type in [:beacon, :sos] do
    %__MODULE__{
      type: type,
      src_id: src,
      seq: seq,
      fields: f,
      lat: Geo.i24_to_lat(f.lat),
      lon: Geo.i24_to_lon(f.lon),
      speed_mps: f.speed / 10,
      course_deg: f.course * 360 / 256,
      state: state_atom(f.state),
      reason: reason_atom(f.reason),
      flags: decode_flags(f.flags),
      battery: if(f.battery == 255, do: nil, else: f.battery),
      fix_age_s: f.fix_age,
      h_acc_m: f.h_acc,
      state_age_s: f.state_age * 10
    }
  end

  def state_atom(code), do: Map.get(@states, code, :unknown)
  def state_code(atom), do: Map.fetch!(@state_codes, atom)
  def states, do: @states

  @doc "Alert reason (ADR 0114): an atom, or the integer for a reserved value."
  def reason_atom(code), do: Map.get(@reasons, code, code)
  def reason_code(atom) when is_atom(atom), do: Map.fetch!(@reason_codes, atom)
  def reason_code(code) when is_integer(code), do: code

  def decode_flags(byte), do: Map.new(@flag_bits, fn {k, bit} -> {k, band(byte, bit) != 0} end)

  def encode_flags(flags) when is_map(flags) do
    Enum.reduce(@flag_bits, 0, fn {k, bit}, acc -> if flags[k], do: bor(acc, bit), else: acc end)
  end

  @doc """
  False for a position frame from a tag with no fix since boot (spec 6.2,
  ADR 0026): `fix_valid` = 0 with lat = lon = 0 carries no position.
  """
  def position?(%__MODULE__{type: t, fields: %{lat: 0, lon: 0}, flags: %{fix_valid: false}})
      when t in [:beacon, :sos],
      do: false

  def position?(%__MODULE__{type: t}) when t in [:beacon, :sos], do: true
  def position?(_), do: false

  @doc "True for SOS frames and position frames in ALERT or SOS state."
  def emergency?(%__MODULE__{type: :sos}), do: true
  def emergency?(%__MODULE__{type: :beacon, state: s}), do: s in [:alert, :sos]
  def emergency?(_), do: false

  @doc "Raw position fields from engineering units (for tests and the fake modem)."
  def position_fields(opts) do
    %{
      lat: Geo.lat_to_i24(Keyword.get(opts, :lat, 0.0)),
      lon: Geo.lon_to_i24(Keyword.get(opts, :lon, 0.0)),
      speed: Geo.speed_to_wire(Keyword.get(opts, :speed_mps, 0.0)),
      course: Geo.course_to_wire(Keyword.get(opts, :course_deg, 0.0)),
      state: state_code(Keyword.get(opts, :state, :riding)),
      reason: reason_code(Keyword.get(opts, :reason, :none)),
      flags: encode_flags(Map.new(Keyword.get(opts, :flags, fix_valid: true))),
      battery: Keyword.get(opts, :battery, 80),
      fix_age: min(Keyword.get(opts, :fix_age_s, 0), 255),
      h_acc: min(Keyword.get(opts, :h_acc_m, 3), 255),
      state_age: min(div(Keyword.get(opts, :state_age_s, 0), 10), 255)
    }
  end
end
