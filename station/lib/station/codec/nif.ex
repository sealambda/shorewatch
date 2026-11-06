defmodule Station.Codec.Nif do
  @moduledoc """
  Rustler NIF around `beacon-core` (`native/beacon_nif`). See `Station.Codec.Backend`.
  """
  @behaviour Station.Codec.Backend

  use Rustler,
    otp_app: :station,
    crate: "beacon_nif",
    env: [{"CARGO_TARGET_DIR", Path.expand("../../../_build/cargo", __DIR__)}]

  @impl true
  def frame_decode(_key, _bytes), do: :erlang.nif_error(:nif_not_loaded)
  @impl true
  def frame_encode(_key, _type, _src_id, _seq, _fields), do: :erlang.nif_error(:nif_not_loaded)
  @impl true
  def modem_encode_host(_msg), do: :erlang.nif_error(:nif_not_loaded)
  @impl true
  def modem_encode_modem(_msg), do: :erlang.nif_error(:nif_not_loaded)
  @impl true
  def modem_decode(_block, _direction), do: :erlang.nif_error(:nif_not_loaded)

  @doc "Coverage bands per DEM pixel (spec 12.2), on a dirty CPU scheduler. See `Station.Coverage`."
  def coverage_bands(_dem, _water, _model, _station), do: :erlang.nif_error(:nif_not_loaded)

  @doc "LoRa time on air in µs (spec 5); `cr` is the denominator 5–8."
  def airtime_us(_sf, _bw_khz, _cr, _preamble, _payload_len),
    do: :erlang.nif_error(:nif_not_loaded)
end
