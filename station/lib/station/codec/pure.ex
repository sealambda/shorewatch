defmodule Station.Codec.Pure do
  @moduledoc """
  Pure-Elixir codec on `:crypto` (spec 6.4, 8): the fallback if the Rustler NIF
  is impractical to cross-compile for Nerves (spec 19). Must stay byte-identical
  to `beacon-core`; `test/station/codec_conformance_test.exs` checks both.
  """
  @behaviour Station.Codec.Backend

  import Bitwise

  @position_body 14
  @seen_body 8
  @shore_body 2
  # hops, rssi_dbm, snr_db_x4, then a 19-byte SEEN or a 25-byte distress frame (6.7)
  @relay_bodies [3 + 19, 3 + 25]
  @max_frame 39
  @u24_max 0xFFFFFF

  # ------------------------------------------------------------------ crypto

  @doc "K_enc = AES-ECB(K, 0x01 ‖ 0×15), K_mic = AES-ECB(K, 0x02 ‖ 0×15)."
  def derive_keys(<<k::binary-16>>) do
    {ecb(k, <<1, 0::120>>), ecb(k, <<2, 0::120>>)}
  end

  # One fixed block per key, for key derivation (spec 6.4): ECB has no pattern to leak.
  # sobelow_skip ["Crypto.WeakCipher"]
  defp ecb(k, block), do: :crypto.crypto_one_time(:aes_128_ecb, k, block, true)

  # Authenticated by the CMAC: frame_decode/2 checks it before it decrypts.
  # sobelow_skip ["Crypto.WeakCipher"]
  defp ctr(k_enc, header, data) do
    iv = <<1, header::binary-7, 0::56, 1>>
    :crypto.crypto_one_time(:aes_128_ctr, k_enc, iv, data, true)
  end

  defp mic(k_mic, data) do
    <<m::binary-4, _::binary>> = :crypto.mac(:cmac, :aes_128_cbc, k_mic, data)
    m
  end

  # ------------------------------------------------------------------ frames

  @impl true
  def frame_decode(<<key::binary-16>>, bytes) when is_binary(bytes) do
    with :ok <- min_len(bytes),
         <<ver::4, type::4, src::little-24, seq::little-24, rest::binary>> = bytes,
         :ok <- if(ver == 0, do: :ok, else: {:error, :unsupported_version}),
         {:ok, type_atom, body_lens} <- msg_type(type),
         body_len = byte_size(rest) - 4,
         :ok <- if(body_len in body_lens, do: :ok, else: {:error, :bad_length}),
         <<header::binary-7, _::binary>> = bytes,
         <<ct::binary-size(^body_len), tag::binary-4>> = rest,
         {k_enc, k_mic} = derive_keys(key),
         :ok <-
           if(:crypto.hash_equals(mic(k_mic, header <> ct), tag),
             do: :ok,
             else: {:error, :bad_mic}
           ),
         :ok <- if(src in [0, @u24_max], do: {:error, :reserved_id}, else: :ok),
         {:ok, fields} <- parse_body(type_atom, ctr(k_enc, header, ct), key) do
      {:ok, {type_atom, src, seq, fields}}
    end
  end

  def frame_decode(_key, _bytes), do: {:error, :bad_key}

  defp min_len(b) when byte_size(b) >= 11, do: :ok
  defp min_len(_), do: {:error, :too_short}

  defp msg_type(1), do: {:ok, :beacon, [@position_body]}
  defp msg_type(2), do: {:ok, :sos, [@position_body]}
  defp msg_type(3), do: {:ok, :seen, [@seen_body]}
  defp msg_type(4), do: {:ok, :relay, @relay_bodies}
  defp msg_type(5), do: {:ok, :shore, [@shore_body]}
  defp msg_type(_), do: {:error, :unknown_type}

  defp parse_body(:seen, <<tid::little-24, tseq::little-24, level, kind>>, _key) do
    {:ok, %{target_id: tid, target_seq: tseq, level: level, responder_kind: kind}}
  end

  # 6.8: `period_s` is never 0.
  defp parse_body(:shore, <<_pwr, 0>>, _key), do: {:error, :bad_field}

  defp parse_body(:shore, <<pwr::signed-8, period>>, _key),
    do: {:ok, %{tx_power_dbm: pwr, period_s: period}}

  defp parse_body(:relay, <<hops, rssi::signed-8, snr::signed-8, inner::binary>>, key) do
    with :ok <- check_relay(hops, inner, key) do
      {:ok, %{hops: hops, rssi_dbm: rssi, snr_db_x4: snr, inner: inner}}
    end
  end

  # 6.2: the state is the low nibble, 0–5; the reason the high nibble, any value.
  defp parse_body(_pos, <<_::binary-8, _reason::4, state::4, _::binary>>, _key) when state > 5,
    do: {:error, :bad_field}

  defp parse_body(
         _pos,
         <<lat::little-signed-24, lon::little-signed-24, speed, course, reason::4, state::4,
           flags, battery, fix_age, h_acc, state_age>>,
         _key
       ) do
    {:ok,
     %{
       lat: lat,
       lon: lon,
       speed: speed,
       course: course,
       state: state,
       reason: reason,
       flags: flags,
       battery: battery,
       fix_age: fix_age,
       h_acc: h_acc,
       state_age: state_age
     }}
  end

  # 6.7: hops 1 or 2, and an inner frame that passes its own checks and is an
  # SOS, an ALERT BEACON or a SEEN. A nested RELAY never passes: no RELAY is
  # 19 or 25 bytes long.
  defp check_relay(hops, _inner, _key) when hops not in 1..2, do: {:error, :bad_relay}

  defp check_relay(_hops, inner, key) do
    case frame_decode(key, inner) do
      {:ok, {t, _, _, _}} when t in [:sos, :seen] -> :ok
      {:ok, {:beacon, _, _, %{state: 4}}} -> :ok
      _ -> {:error, :bad_relay}
    end
  end

  # Encode checks follow `native/beacon_nif` (ADR 0022 amendment): a fixed
  # order (key, type, src_id, seq, then fields in wire order), :bad_term for a
  # missing or non-integer field and :out_of_range for a value outside its
  # field, which spec 6 narrows for SEEN level and responder kind, state, flags
  # and battery. Nothing is truncated.
  @u8 0..255
  @position_fields [
    lat: -0x800000..0x7FFFFF,
    lon: -0x800000..0x7FFFFF,
    speed: @u8,
    course: @u8,
    # spec 7 states IDLE … SOS
    state: 0..5,
    # alert reason, the high nibble (ADR 0114)
    reason: 0..15,
    # every bit defined (6.2, ADR 0129)
    flags: @u8,
    # percent, or 255 = unknown
    battery: Enum.to_list(0..100) ++ [255],
    fix_age: @u8,
    h_acc: @u8,
    state_age: @u8
  ]
  @seen_fields [
    target_id: 0..@u24_max,
    target_seq: 0..@u24_max,
    level: 1..3,
    responder_kind: 1..3
  ]
  @shore_fields [tx_power_dbm: -128..127, period_s: 1..255]
  @relay_fields [hops: 1..2, rssi_dbm: -128..127, snr_db_x4: -128..127]

  @impl true
  def frame_encode(key, type, src, seq, fields) do
    with {:ok, key} <- check_key(key),
         {:ok, code} <- type_code(type),
         :ok <- check_src(src),
         {:ok, seq} <- int(seq, 0..@u24_max),
         {:ok, body} <- build_body(type, fields, key) do
      {k_enc, k_mic} = derive_keys(key)
      header = <<0::4, code::4, src::little-24, seq::little-24>>
      ct = ctr(k_enc, header, body)
      {:ok, header <> ct <> mic(k_mic, header <> ct)}
    end
  end

  defp check_key(<<_::binary-16>> = key), do: {:ok, key}
  defp check_key(_), do: {:error, :bad_key}

  defp type_code(:beacon), do: {:ok, 1}
  defp type_code(:sos), do: {:ok, 2}
  defp type_code(:seen), do: {:ok, 3}
  defp type_code(:relay), do: {:ok, 4}
  defp type_code(:shore), do: {:ok, 5}
  defp type_code(_), do: {:error, :unknown_type}

  defp check_src(src) when is_integer(src) and src >= 1 and src < @u24_max, do: :ok
  defp check_src(src) when is_integer(src), do: {:error, :reserved_id}
  defp check_src(_), do: {:error, :bad_term}

  defp int(v, range) when is_integer(v),
    do: if(v in range, do: {:ok, v}, else: {:error, :out_of_range})

  defp int(_, _), do: {:error, :bad_term}

  # Values of `specs` in order, or the first field's error.
  defp take(map, specs) when is_map(map) do
    Enum.reduce_while(specs, {:ok, []}, fn {k, range}, {:ok, acc} ->
      case int(Map.get(map, k), range) do
        {:ok, v} -> {:cont, {:ok, [v | acc]}}
        err -> {:halt, err}
      end
    end)
    |> case do
      {:ok, vs} -> {:ok, Enum.reverse(vs)}
      err -> err
    end
  end

  defp take(_, _), do: {:error, :bad_term}

  defp build_body(:seen, fields, _key) do
    with {:ok, [t, s, l, k]} <- take(fields, @seen_fields) do
      {:ok, <<t::little-24, s::little-24, l, k>>}
    end
  end

  defp build_body(:shore, fields, _key) do
    with {:ok, [pwr, period]} <- take(fields, @shore_fields) do
      {:ok, <<pwr::signed-8, period>>}
    end
  end

  defp build_body(:relay, fields, key) do
    with {:ok, [hops, rssi, snr]} <- take(fields, @relay_fields),
         {:ok, inner} <- bin(Map.get(fields, :inner)),
         :ok <- if(byte_size(inner) <= @max_frame, do: :ok, else: {:error, :out_of_range}),
         :ok <- check_relay(hops, inner, key) do
      {:ok, <<hops, rssi::signed-8, snr::signed-8, inner::binary>>}
    end
  end

  defp build_body(_position, fields, _key) do
    with {:ok, [lat, lon, speed, course, state, reason | bytes]} <-
           take(fields, @position_fields) do
      {:ok,
       <<lat::little-signed-24, lon::little-signed-24, speed, course, reason::4, state::4>> <>
         :binary.list_to_bin(bytes)}
    end
  end

  # ------------------------------------------------------------- modem (8)

  @doc "CRC-16/CCITT-FALSE."
  def crc16(data), do: crc16(data, 0xFFFF)

  # p10: allow R1 -- tail recursion, one step per input byte (ADR 0075).
  defp crc16(<<>>, crc), do: crc

  defp crc16(<<b, rest::binary>>, crc) do
    crc =
      Enum.reduce(1..8, bxor(crc, b <<< 8), fn _, c ->
        if band(c, 0x8000) != 0,
          do: band(bxor(c <<< 1, 0x1021), 0xFFFF),
          else: band(c <<< 1, 0xFFFF)
      end)

    crc16(rest, crc)
  end

  @doc "COBS-encodes without the trailing delimiter (same block layout as beacon-core)."
  def cobs_encode(data) do
    data
    |> :binary.split(<<0>>, [:global])
    |> Enum.map(&cobs_segment/1)
    |> IO.iodata_to_binary()
  end

  # p10: allow R1 -- one step per 254 bytes of a segment; frames are at most 255 bytes (ADR 0075).
  defp cobs_segment(<<run::binary-254, rest::binary>>), do: [0xFF, run | cobs_segment(rest)]
  defp cobs_segment(seg), do: [byte_size(seg) + 1, seg]

  @doc "Decodes one COBS block (delimiter stripped)."
  def cobs_decode(block), do: cobs_decode(block, [])

  # p10: allow R1 -- tail recursion that consumes at least one byte per step (ADR 0075).
  defp cobs_decode(<<>>, acc), do: {:ok, IO.iodata_to_binary(Enum.reverse(acc))}
  defp cobs_decode(<<0, _::binary>>, _acc), do: {:error, :cobs}

  defp cobs_decode(<<code, rest::binary>>, acc) do
    n = code - 1

    case rest do
      <<run::binary-size(^n), more::binary>> ->
        cond do
          :binary.match(run, <<0>>) != :nomatch -> {:error, :cobs}
          code != 0xFF and more != <<>> -> cobs_decode(more, [<<0>>, run | acc])
          true -> cobs_decode(more, [run | acc])
        end

      _ ->
        {:error, :cobs}
    end
  end

  defp frame_wire(raw) do
    {:ok, cobs_encode(raw <> <<crc16(raw)::little-16>>) <> <<0>>}
  end

  # Modem messages are checked like frames (ADR 0022 amendment): a non-tuple or
  # a non-atom tag is :bad_term, an unknown tag :unknown_type, a known tag with
  # the wrong arity :bad_term; then each field in order, and a LoRa frame over
  # 255 bytes is :too_long once every other field has passed.
  @widths %{
    u8: 0..255,
    u16: 0..0xFFFF,
    u32: 0..0xFFFFFFFF,
    u64: 0..0xFFFFFFFFFFFFFFFF,
    i8: -128..127,
    i16: -32_768..32_767
  }
  @config_fields [
    freq_hz: :u32,
    sf: :u8,
    bw_khz: :u16,
    cr: :u8,
    preamble: :u16,
    sync_word: :u8,
    tx_power_dbm: :i8
  ]
  @status_fields [
    fw_version: :u32,
    uptime_s: :u32,
    duty_used_ms_last_hour: :u32,
    rx_count: :u32,
    crc_error_count: :u32
  ]
  @host_arity %{config: 1, tx: 2, ping: 1, get_status: 0}
  @modem_arity %{rx: 4, tx_done: 2, tx_rejected: 1, pong: 2, status: 1, log: 2, hello: 3}

  defp message(msg, arities) do
    {tag, args} =
      case msg do
        t when is_atom(t) -> {t, []}
        t when is_tuple(t) and tuple_size(t) > 0 -> {elem(t, 0), t |> Tuple.to_list() |> tl()}
        _ -> {nil, nil}
      end

    cond do
      not is_atom(tag) or args == nil -> {:error, :bad_term}
      not Map.has_key?(arities, tag) -> {:error, :unknown_type}
      length(args) != arities[tag] -> {:error, :bad_term}
      true -> {:ok, tag, args}
    end
  end

  defp w(v, width), do: int(v, Map.fetch!(@widths, width))

  defp ws(values, widths) do
    Enum.zip(values, widths)
    |> Enum.reduce_while({:ok, []}, fn {v, width}, {:ok, acc} ->
      case w(v, width) do
        {:ok, v} -> {:cont, {:ok, [v | acc]}}
        err -> {:halt, err}
      end
    end)
    |> case do
      {:ok, vs} -> {:ok, Enum.reverse(vs)}
      err -> err
    end
  end

  defp lora_frame(f) when byte_size(f) <= 255, do: {:ok, f}
  defp lora_frame(_), do: {:error, :too_long}

  defp config_bin(c) when is_map(c) do
    with {:ok, [freq, sf, bw, cr, pre, sync, pwr]} <-
           ws(
             Enum.map(@config_fields, fn {k, _} -> Map.get(c, k) end),
             Keyword.values(@config_fields)
           ) do
      {:ok,
       <<freq::little-32, sf, bw::little-16, cr, pre::little-16, sync, pwr::little-signed-8>>}
    end
  end

  defp config_bin(_), do: {:error, :bad_term}

  @impl true
  def modem_encode_host(msg) do
    with {:ok, tag, args} <- message(msg, @host_arity) do
      host_raw(tag, args)
    end
  end

  defp host_raw(:config, [c]),
    do: with({:ok, cb} <- config_bin(c), do: frame_wire(<<0x01>> <> cb))

  defp host_raw(:tx, [at, frame]) do
    with {:ok, at} <- w(at, :u64),
         {:ok, frame} <- bin(frame),
         {:ok, frame} <- lora_frame(frame) do
      frame_wire(<<0x02, at::little-64, byte_size(frame), frame::binary>>)
    end
  end

  defp host_raw(:ping, [t]),
    do: with({:ok, t} <- w(t, :u32), do: frame_wire(<<0x03, t::little-32>>))

  defp host_raw(:get_status, []), do: frame_wire(<<0x04>>)

  defp bin(b) when is_binary(b), do: {:ok, b}
  defp bin(_), do: {:error, :bad_term}

  @impl true
  def modem_encode_modem(msg) do
    with {:ok, tag, args} <- message(msg, @modem_arity) do
      modem_raw(tag, args)
    end
  end

  defp modem_raw(:rx, [done, rssi, snr, frame]) do
    with {:ok, [done, rssi, snr]} <- ws([done, rssi, snr], [:u64, :i16, :i16]),
         {:ok, frame} <- bin(frame),
         {:ok, frame} <- lora_frame(frame) do
      frame_wire(
        <<0x81, done::little-64, rssi::little-signed-16, snr::little-signed-16, byte_size(frame),
          frame::binary>>
      )
    end
  end

  defp modem_raw(:tx_done, args) do
    with {:ok, [e, a]} <- ws(args, [:u64, :u32]),
         do: frame_wire(<<0x82, e::little-64, a::little-32>>)
  end

  # Any reason outside 1–4 is :bad_value, as when decoding (spec 8).
  defp modem_raw(:tx_rejected, [r]) when r in 1..4, do: frame_wire(<<0x83, r>>)
  defp modem_raw(:tx_rejected, [r]) when is_integer(r), do: {:error, :bad_value}
  defp modem_raw(:tx_rejected, _), do: {:error, :bad_term}

  defp modem_raw(:pong, args) do
    with {:ok, [t, now]} <- ws(args, [:u32, :u64]),
         do: frame_wire(<<0x84, t::little-32, now::little-64>>)
  end

  defp modem_raw(:status, [s]) when is_map(s) do
    with {:ok, [fw, up, duty, rx, crc]} <-
           ws(
             Enum.map(@status_fields, fn {k, _} -> Map.get(s, k) end),
             Keyword.values(@status_fields)
           ),
         {:ok, cb} <- config_bin(Map.get(s, :config)) do
      frame_wire(
        <<0x85, fw::little-32, up::little-32, duty::little-32, rx::little-32, crc::little-32>> <>
          cb
      )
    end
  end

  defp modem_raw(:status, _), do: {:error, :bad_term}

  defp modem_raw(:log, [level, text]) do
    with {:ok, level} <- w(level, :u8),
         {:ok, text} <- utf8(text),
         do: frame_wire(<<0x86, level>> <> truncate_utf8(text, 200))
  end

  defp modem_raw(:hello, args) do
    with {:ok, [pv, fw, chip]} <- ws(args, [:u8, :u32, :u8]),
         do: frame_wire(<<0x87, pv, fw::little-32, chip>>)
  end

  defp utf8(t) when is_binary(t),
    do: if(String.valid?(t), do: {:ok, t}, else: {:error, :bad_term})

  defp utf8(_), do: {:error, :bad_term}

  # p10: allow R1 -- at most 3 steps: a UTF-8 character is at most 4 bytes (ADR 0075).
  defp truncate_utf8(text, max) when byte_size(text) <= max, do: text

  defp truncate_utf8(text, max) do
    cut = binary_part(text, 0, max)
    if String.valid?(cut), do: cut, else: truncate_utf8(binary_part(text, 0, max - 1), max - 1)
  end

  @impl true
  def modem_decode(block, direction) do
    with {:ok, raw_crc} <- cobs_decode(block),
         :ok <- if(byte_size(raw_crc) >= 3, do: :ok, else: {:error, :truncated}),
         raw_len = byte_size(raw_crc) - 2,
         <<raw::binary-size(^raw_len), crc::little-16>> = raw_crc,
         :ok <- if(crc16(raw) == crc, do: :ok, else: {:error, :crc}) do
      parse_raw(direction, raw)
    end
  end

  defp parse_config(
         <<freq::little-32, sf, bw::little-16, cr, pre::little-16, sync, pwr::little-signed-8>>
       ) do
    %{
      freq_hz: freq,
      sf: sf,
      bw_khz: bw,
      cr: cr,
      preamble: pre,
      sync_word: sync,
      tx_power_dbm: pwr
    }
  end

  # Mirrors beacon-core's sequential reader (spec 8): a payload that ends
  # before its last field is :truncated, bytes left after it are :too_long.
  defp parse_raw(:host_to_modem, <<0x01, rest::binary>>),
    do: fixed(rest, 12, &{:config, parse_config(&1)})

  defp parse_raw(:host_to_modem, <<0x02, rest::binary>>),
    do: prefixed(rest, 8, fn <<at::little-64>>, f -> {:tx, at, f} end)

  defp parse_raw(:host_to_modem, <<0x03, rest::binary>>),
    do: fixed(rest, 4, fn <<t::little-32>> -> {:ping, t} end)

  defp parse_raw(:host_to_modem, <<0x04, rest::binary>>),
    do: fixed(rest, 0, fn _ -> :get_status end)

  defp parse_raw(:modem_to_host, <<0x81, rest::binary>>) do
    prefixed(rest, 12, fn <<done::little-64, rssi::little-signed-16, snr::little-signed-16>>, f ->
      {:rx, done, rssi, snr, f}
    end)
  end

  defp parse_raw(:modem_to_host, <<0x82, rest::binary>>),
    do: fixed(rest, 12, fn <<e::little-64, a::little-32>> -> {:tx_done, e, a} end)

  defp parse_raw(:modem_to_host, <<0x83>>), do: {:error, :truncated}

  defp parse_raw(:modem_to_host, <<0x83, r, _::binary>>) when r not in 1..4,
    do: {:error, :bad_value}

  defp parse_raw(:modem_to_host, <<0x83, rest::binary>>),
    do: fixed(rest, 1, fn <<r>> -> {:tx_rejected, r} end)

  defp parse_raw(:modem_to_host, <<0x84, rest::binary>>),
    do: fixed(rest, 12, fn <<t::little-32, now::little-64>> -> {:pong, t, now} end)

  defp parse_raw(:modem_to_host, <<0x85, rest::binary>>) do
    fixed(rest, 32, fn <<fw::little-32, up::little-32, duty::little-32, rx::little-32,
                         crc::little-32, c::binary-12>> ->
      {:status,
       %{
         fw_version: fw,
         uptime_s: up,
         duty_used_ms_last_hour: duty,
         rx_count: rx,
         crc_error_count: crc,
         config: parse_config(c)
       }}
    end)
  end

  defp parse_raw(:modem_to_host, <<0x86>>), do: {:error, :truncated}

  defp parse_raw(:modem_to_host, <<0x86, level, text::binary>>) do
    if String.valid?(text), do: {:ok, {:log, level, text}}, else: {:error, :bad_value}
  end

  defp parse_raw(:modem_to_host, <<0x87, rest::binary>>),
    do: fixed(rest, 6, fn <<pv, fw::little-32, chip>> -> {:hello, pv, fw, chip} end)

  defp parse_raw(_, _), do: {:error, :unknown_type}

  defp fixed(rest, n, _parse) when byte_size(rest) < n, do: {:error, :truncated}
  defp fixed(rest, n, _parse) when byte_size(rest) > n, do: {:error, :too_long}
  defp fixed(rest, _n, parse), do: {:ok, parse.(rest)}

  # `n` header bytes, a length byte, then that many frame bytes.
  defp prefixed(rest, n, parse) do
    case rest do
      <<head::binary-size(^n), len, f::binary>> when byte_size(f) == len -> {:ok, parse.(head, f)}
      <<_::binary-size(^n), len, f::binary>> when byte_size(f) > len -> {:error, :too_long}
      _ -> {:error, :truncated}
    end
  end
end
