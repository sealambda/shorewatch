defmodule Station.Codec.Backend do
  @moduledoc """
  Codec backend contract (spec 14.1). Two implementations must agree byte for
  byte, return the same error atom for the same bad input (ADR 0022
  amendment, `codec_parity_test.exs`) and pass `spec/test-vectors/*.json`:

    * `Station.Codec.Nif` wraps `beacon-core` through Rustler (default).
    * `Station.Codec.Pure` is pure Elixir on `:crypto`, the Nerves fallback (spec 19).

  Frames are `{type, src_id, seq, fields}` where `type` is
  `:beacon | :sos | :seen | :relay | :shore` and `fields` holds raw wire values
  (spec 6.2, 6.3, 6.7, 6.8). A RELAY's `inner` is the inner frame's bytes,
  which decoding has already verified. Modem messages are tagged
  tuples mirroring spec 8, e.g. `{:rx, rx_done_us, rssi_dbm_x10, snr_db_x10, frame}`.
  """

  @type frame_type :: :beacon | :sos | :seen | :relay | :shore
  @type decoded :: {frame_type(), non_neg_integer(), non_neg_integer(), map()}
  @type direction :: :host_to_modem | :modem_to_host

  @callback frame_decode(key :: binary(), bytes :: binary()) ::
              {:ok, decoded()} | {:error, atom()}
  @callback frame_encode(
              key :: binary(),
              frame_type(),
              non_neg_integer(),
              non_neg_integer(),
              map()
            ) ::
              {:ok, binary()} | {:error, atom()}
  @callback modem_encode_host(msg :: tuple() | atom()) :: {:ok, binary()} | {:error, atom()}
  @callback modem_encode_modem(msg :: tuple()) :: {:ok, binary()} | {:error, atom()}
  @callback modem_decode(block :: binary(), direction()) ::
              {:ok, tuple() | atom()} | {:error, atom()}
end
