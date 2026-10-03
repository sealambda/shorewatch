defmodule Station.Codec do
  @moduledoc """
  Verify and decode frames, build SEEN frames, and frame modem messages
  (spec 14.1). Delegates to the configured backend (`:nif` by default, `:pure`
  as the Nerves fallback) using the deployment's community key.
  """

  alias Station.Frame

  @doc "Backend module from config (`config :station, :codec_backend`)."
  def backend do
    case Application.get_env(:station, :codec_backend, :nif) do
      :pure -> Station.Codec.Pure
      _ -> Station.Codec.Nif
    end
  end

  @doc "Community key (16 bytes) from config / `BEACON_KEY`."
  def key, do: Application.fetch_env!(:station, :community_key)

  @doc "Verify and decode one received frame."
  @spec decode(binary(), binary(), module()) :: {:ok, Frame.t()} | {:error, atom()}
  def decode(bytes, key \\ key(), backend \\ backend()) do
    with {:ok, {type, src, seq, fields}} <- backend.frame_decode(key, bytes) do
      {:ok, Frame.new(type, src, seq, fields)}
    end
  end

  @doc "Encode a frame from raw wire fields."
  def encode(type, src_id, seq, fields, key \\ key(), backend \\ backend()) do
    backend.frame_encode(key, type, src_id, seq, fields)
  end

  @doc "Build a SEEN frame (spec 6.3)."
  def encode_seen(src_id, seq, target_id, target_seq, level, responder_kind \\ 1) do
    encode(:seen, src_id, seq, %{
      target_id: target_id,
      target_seq: target_seq,
      level: level,
      responder_kind: responder_kind
    })
  end

  def modem_encode_host(msg, backend \\ backend()), do: backend.modem_encode_host(msg)
  def modem_encode_modem(msg, backend \\ backend()), do: backend.modem_encode_modem(msg)

  def modem_decode(block, direction, backend \\ backend()),
    do: backend.modem_decode(block, direction)

  @doc "Parses a 32-character hex key."
  def parse_key(hex) when is_binary(hex) do
    case Base.decode16(String.trim(hex), case: :mixed) do
      {:ok, <<_::binary-16>> = k} -> {:ok, k}
      _ -> {:error, :bad_key}
    end
  end
end
