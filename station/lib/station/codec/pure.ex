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
  @u24_max 0xFFFFFF

  # ------------------------------------------------------------------ crypto

  @doc "K_enc = AES-ECB(K, 0x01 ‖ 0×15), K_mic = AES-ECB(K, 0x02 ‖ 0×15)."
  def derive_keys(<<k::binary-16>>) do
    {ecb(k, <<1, 0::120>>), ecb(k, <<2, 0::120>>)}
  end

  defp ecb(k, block), do: :crypto.crypto_one_time(:aes_128_ecb, k, block, true)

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
         {:ok, type_atom, body_len} <- msg_type(type),
         :ok <- if(byte_size(rest) == body_len + 4, do: :ok, else: {:error, :bad_length}),
         <<header::binary-7, _::binary>> = bytes,
         <<ct::binary-size(^body_len), tag::binary-4>> = rest,
         {k_enc, k_mic} = derive_keys(key),
         :ok <-
           if(:crypto.hash_equals(mic(k_mic, header <> ct), tag),
             do: :ok,
             else: {:error, :bad_mic}
           ),
         :ok <- if(src in [0, @u24_max], do: {:error, :reserved_id}, else: :ok) do
      {:ok, {type_atom, src, seq, parse_body(type_atom, ctr(k_enc, header, ct))}}
    end
  end

  def frame_decode(_key, _bytes), do: {:error, :bad_key}

  defp min_len(b) when byte_size(b) >= 11, do: :ok
  defp min_len(_), do: {:error, :too_short}

  defp msg_type(1), do: {:ok, :beacon, @position_body}
  defp msg_type(2), do: {:ok, :sos, @position_body}
  defp msg_type(3), do: {:ok, :seen, @seen_body}
  defp msg_type(_), do: {:error, :unknown_type}

  defp parse_body(:seen, <<tid::little-24, tseq::little-24, level, kind>>) do
    %{target_id: tid, target_seq: tseq, level: level, responder_kind: kind}
  end

  defp parse_body(
         _pos,
         <<lat::little-signed-24, lon::little-signed-24, speed, course, state, flags, battery,
           fix_age, h_acc, state_age>>
       ) do
    %{
      lat: lat,
      lon: lon,
      speed: speed,
      course: course,
      state: state,
      flags: flags,
      battery: battery,
      fix_age: fix_age,
      h_acc: h_acc,
      state_age: state_age
    }
  end

  @impl true
  def frame_encode(<<key::binary-16>>, type, src, seq, fields) do
    with :ok <- check_src(src),
         :ok <- if(seq in 0..@u24_max, do: :ok, else: {:error, :out_of_range}),
         {:ok, code, body} <- build_body(type, fields) do
      {k_enc, k_mic} = derive_keys(key)
      header = <<0::4, code::4, src::little-24, seq::little-24>>
      ct = ctr(k_enc, header, body)
      {:ok, header <> ct <> mic(k_mic, header <> ct)}
    end
  end

  def frame_encode(_key, _type, _src, _seq, _fields), do: {:error, :bad_key}

  defp check_src(src) when is_integer(src) and src >= 1 and src < @u24_max, do: :ok
  defp check_src(_), do: {:error, :reserved_id}

  defp build_body(:seen, %{target_id: t, target_seq: s, level: l, responder_kind: k})
       when t in 0..@u24_max and s in 0..@u24_max do
    {:ok, 3, <<t::little-24, s::little-24, l, k>>}
  end

  defp build_body(:seen, %{target_id: _, target_seq: _}), do: {:error, :out_of_range}

  defp build_body(type, f) when type in [:beacon, :sos] do
    code = if type == :sos, do: 2, else: 1

    {:ok, code,
     <<f.lat::little-signed-24, f.lon::little-signed-24, f.speed, f.course, f.state,
       band(f.flags, 0x3F), f.battery, f.fix_age, f.h_acc, f.state_age>>}
  rescue
    _ -> {:error, :bad_term}
  end

  defp build_body(_, _), do: {:error, :unknown_type}

  # ------------------------------------------------------------- modem (8)

  @doc "CRC-16/CCITT-FALSE."
  def crc16(data), do: crc16(data, 0xFFFF)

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

  defp cobs_segment(<<run::binary-254, rest::binary>>), do: [0xFF, run | cobs_segment(rest)]
  defp cobs_segment(seg), do: [byte_size(seg) + 1, seg]

  @doc "Decodes one COBS block (delimiter stripped)."
  def cobs_decode(block), do: cobs_decode(block, [])

  defp cobs_decode(<<>>, acc), do: {:ok, IO.iodata_to_binary(Enum.reverse(acc))}
  defp cobs_decode(<<0, _::binary>>, _acc), do: {:error, :cobs}

  defp cobs_decode(<<code, rest::binary>>, acc) do
    n = code - 1

    case rest do
      <<run::binary-size(^n), more::binary>> ->
        if :binary.match(run, <<0>>) != :nomatch do
          {:error, :cobs}
        else
          tail = if code != 0xFF and more != <<>>, do: [<<0>>, run], else: [run]
          cobs_decode(more, tail ++ acc)
        end

      _ ->
        {:error, :cobs}
    end
  end

  defp frame_wire(raw) do
    {:ok, cobs_encode(raw <> <<crc16(raw)::little-16>>) <> <<0>>}
  end

  defp config_bin(c) do
    <<c.freq_hz::little-32, c.sf, c.bw_khz::little-16, c.cr, c.preamble::little-16, c.sync_word,
      c.tx_power_dbm::little-signed-8>>
  end

  @impl true
  def modem_encode_host({:config, c}), do: frame_wire(<<0x01>> <> config_bin(c))

  def modem_encode_host({:tx, at, frame}) when byte_size(frame) <= 255,
    do: frame_wire(<<0x02, at::little-64, byte_size(frame), frame::binary>>)

  def modem_encode_host({:tx, _at, _frame}), do: {:error, :too_long}
  def modem_encode_host({:ping, token}), do: frame_wire(<<0x03, token::little-32>>)
  def modem_encode_host(:get_status), do: frame_wire(<<0x04>>)
  def modem_encode_host({:get_status}), do: frame_wire(<<0x04>>)
  def modem_encode_host(_), do: {:error, :unknown_type}

  @impl true
  def modem_encode_modem({:rx, done, rssi, snr, frame}) when byte_size(frame) <= 255 do
    frame_wire(
      <<0x81, done::little-64, rssi::little-signed-16, snr::little-signed-16, byte_size(frame),
        frame::binary>>
    )
  end

  def modem_encode_modem({:tx_done, tx_end, air}),
    do: frame_wire(<<0x82, tx_end::little-64, air::little-32>>)

  def modem_encode_modem({:tx_rejected, reason}) when reason in 1..4,
    do: frame_wire(<<0x83, reason>>)

  def modem_encode_modem({:pong, token, now}),
    do: frame_wire(<<0x84, token::little-32, now::little-64>>)

  def modem_encode_modem({:status, s}) do
    frame_wire(
      <<0x85, s.fw_version::little-32, s.uptime_s::little-32, s.duty_used_ms_last_hour::little-32,
        s.rx_count::little-32, s.crc_error_count::little-32>> <> config_bin(s.config)
    )
  end

  def modem_encode_modem({:log, level, text}),
    do: frame_wire(<<0x86, level>> <> truncate_utf8(text, 200))

  def modem_encode_modem({:hello, pv, fw, chip}),
    do: frame_wire(<<0x87, pv, fw::little-32, chip>>)

  def modem_encode_modem(_), do: {:error, :unknown_type}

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

  defp parse_raw(:host_to_modem, <<0x01, c::binary-12>>), do: {:ok, {:config, parse_config(c)}}

  defp parse_raw(:host_to_modem, <<0x02, at::little-64, len, f::binary-size(len)>>),
    do: {:ok, {:tx, at, f}}

  defp parse_raw(:host_to_modem, <<0x03, t::little-32>>), do: {:ok, {:ping, t}}
  defp parse_raw(:host_to_modem, <<0x04>>), do: {:ok, :get_status}

  defp parse_raw(
         :modem_to_host,
         <<0x81, done::little-64, rssi::little-signed-16, snr::little-signed-16, len,
           f::binary-size(len)>>
       ),
       do: {:ok, {:rx, done, rssi, snr, f}}

  defp parse_raw(:modem_to_host, <<0x82, e::little-64, a::little-32>>),
    do: {:ok, {:tx_done, e, a}}

  defp parse_raw(:modem_to_host, <<0x83, r>>) when r in 1..4, do: {:ok, {:tx_rejected, r}}
  defp parse_raw(:modem_to_host, <<0x83, _>>), do: {:error, :bad_value}

  defp parse_raw(:modem_to_host, <<0x84, t::little-32, now::little-64>>),
    do: {:ok, {:pong, t, now}}

  defp parse_raw(
         :modem_to_host,
         <<0x85, fw::little-32, up::little-32, duty::little-32, rx::little-32, crc::little-32,
           c::binary-12>>
       ) do
    {:ok,
     {:status,
      %{
        fw_version: fw,
        uptime_s: up,
        duty_used_ms_last_hour: duty,
        rx_count: rx,
        crc_error_count: crc,
        config: parse_config(c)
      }}}
  end

  defp parse_raw(:modem_to_host, <<0x86, level, text::binary>>) do
    if String.valid?(text), do: {:ok, {:log, level, text}}, else: {:error, :bad_value}
  end

  defp parse_raw(:modem_to_host, <<0x87, pv, fw::little-32, chip>>),
    do: {:ok, {:hello, pv, fw, chip}}

  defp parse_raw(:host_to_modem, <<t, _::binary>>) when t in 1..4, do: {:error, :truncated}
  defp parse_raw(:modem_to_host, <<t, _::binary>>) when t in 0x81..0x87, do: {:error, :truncated}
  defp parse_raw(_, _), do: {:error, :unknown_type}
end
