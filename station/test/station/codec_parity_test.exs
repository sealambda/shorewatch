defmodule Station.CodecParityTest do
  @moduledoc """
  The two codec backends agree on malformed input (ADR 0022 amendment): every
  case runs through `Station.Codec.Nif` and `Station.Codec.Pure`, and both
  must return the same result, which is also checked against the expected
  atom. Covers the spec 19 table (Pure now returns the NIF's atoms), the
  out-of-range values both used to truncate on encode, and random input.
  """
  use ExUnit.Case, async: true

  alias Station.Codec.{Nif, Pure}
  alias Station.Frame

  @key Base.decode16!("000102030405060708090A0B0C0D0E0F")
  @pos Frame.position_fields(lat: 46.15, lon: 9.35, state: :riding)
  @seen %{target_id: 0x10, target_seq: 5, level: 1, responder_kind: 1}
  @shore %{tx_power_dbm: 14, period_s: 60}
  @config %{
    freq_hz: 869_525_000,
    sf: 7,
    bw_khz: 125,
    cr: 5,
    preamble: 8,
    sync_word: 0x12,
    tx_power_dbm: 14
  }
  @status %{
    fw_version: 0x100,
    uptime_s: 1,
    duty_used_ms_last_hour: 0,
    rx_count: 0,
    crc_error_count: 0,
    config: @config
  }
  @frame :binary.copy(<<1>>, 25)
  @big 0x1_0000_0000_0000_0000

  # Runs `fun` through both backends; they must agree.
  defp both(fun) do
    nif = fun.(Nif)
    assert nif == fun.(Pure), "NIF #{inspect(nif)} vs Pure #{inspect(fun.(Pure))}"
    nif
  end

  defp check(cases) do
    for {label, fun, expected} <- cases do
      got = both(fun)

      case expected do
        :ok -> assert match?({:ok, _}, got), "#{label}: #{inspect(got)}"
        atom -> assert got == {:error, atom}, "#{label}: #{inspect(got)}"
      end
    end
  end

  defp enc(type, fields, src \\ 9, seq \\ 1),
    do: fn b -> b.frame_encode(@key, type, src, seq, fields) end

  defp host(msg), do: fn b -> b.modem_encode_host(msg) end
  defp modem(msg), do: fn b -> b.modem_encode_modem(msg) end

  # A modem block (COBS, CRC appended, no delimiter) around raw message bytes.
  defp block(raw), do: Pure.cobs_encode(raw <> <<Pure.crc16(raw)::little-16>>)
  defp dec(raw, dir), do: fn b -> b.modem_decode(block(raw), dir) end

  describe "the spec 19 table: Pure returns the NIF's atom" do
    test "SEEN with missing fields is :bad_term" do
      check([
        {"only target_id", enc(:seen, %{target_id: 1}, 0xF00001), :bad_term},
        {"no level", enc(:seen, Map.delete(@seen, :level), 0xF00001), :bad_term}
      ])
    end

    test "a tx_rejected reason outside 1–4 is :bad_value" do
      check(
        for r <- [0, 5, 255, 256, -1], do: {"reason #{r}", modem({:tx_rejected, r}), :bad_value}
      )
    end

    test "an RX frame over 255 bytes is :too_long" do
      check([
        {"256 bytes", modem({:rx, 0, 0, 0, :binary.copy(<<1>>, 256)}), :too_long},
        {"255 bytes", modem({:rx, 0, 0, 0, :binary.copy(<<1>>, 255)}), :ok}
      ])
    end

    test "PONG or GET_STATUS with a trailing byte is :too_long" do
      check([
        {"pong", dec(<<0x84, 1::32, 2::64, 9>>, :modem_to_host), :too_long},
        {"get_status", dec(<<0x04, 1>>, :host_to_modem), :too_long}
      ])
    end
  end

  describe "frame encode refuses out-of-range values instead of truncating" do
    test "SEEN level and responder kind are 1–3 (6.3); ids and seqs are u24" do
      check(
        for(
          l <- [0, 4, 300, -1],
          do: {"level #{l}", enc(:seen, %{@seen | level: l}), :out_of_range}
        ) ++
          for(
            k <- [0, 4, 256],
            do: {"kind #{k}", enc(:seen, %{@seen | responder_kind: k}), :out_of_range}
          ) ++
          [
            {"level 3", enc(:seen, %{@seen | level: 3}), :ok},
            {"level 1.0", enc(:seen, %{@seen | level: 1.0}), :bad_term},
            {"level nil", enc(:seen, %{@seen | level: nil}), :bad_term},
            {"target_id 2^24", enc(:seen, %{@seen | target_id: 0x1000000}), :out_of_range},
            {"target_seq -1", enc(:seen, %{@seen | target_seq: -1}), :out_of_range}
          ]
      )
    end

    test "position fields keep to their wire width and spec 6.2 values" do
      bad = [
        lat: 0x800000,
        lat: -0x800001,
        lon: @big,
        speed: 256,
        speed: -1,
        course: 300,
        state: 6,
        state: 0x24,
        reason: 16,
        reason: -1,
        flags: 0x80,
        flags: 0xFF,
        battery: 101,
        battery: 254,
        battery: 256,
        fix_age: 256,
        h_acc: 1000,
        state_age: -1
      ]

      good = [
        lat: -0x800000,
        lon: 0x7FFFFF,
        state: 5,
        reason: 15,
        reason: 0,
        flags: 0x7F,
        battery: 100,
        battery: 255,
        battery: 0
      ]

      check(
        for({k, v} <- bad, do: {"#{k} #{v}", enc(:beacon, Map.put(@pos, k, v)), :out_of_range}) ++
          for({k, v} <- good, do: {"#{k} #{v}", enc(:sos, Map.put(@pos, k, v)), :ok}) ++
          [
            {"speed 1.5", enc(:beacon, %{@pos | speed: 1.5}), :bad_term},
            {"no speed", enc(:beacon, Map.delete(@pos, :speed)), :bad_term},
            {"fields not a map", enc(:beacon, speed: 1), :bad_term}
          ]
      )
    end

    test "SHORE and RELAY fields (6.7, 6.8)" do
      {:ok, alert} = Nif.frame_encode(@key, :beacon, 9, 1, %{@pos | state: 4, reason: 2})
      {:ok, riding} = Nif.frame_encode(@key, :beacon, 9, 2, @pos)
      relay = %{hops: 1, rssi_dbm: -97, snr_db_x4: -18, inner: alert}
      bad_mic = binary_part(alert, 0, 24) <> <<Bitwise.bxor(:binary.last(alert), 1)>>

      check([
        {"shore", enc(:shore, @shore, 0xF00001), :ok},
        {"shore -128 dBm", enc(:shore, %{@shore | tx_power_dbm: -128}, 0xF00001), :ok},
        {"shore period 0", enc(:shore, %{@shore | period_s: 0}, 0xF00001), :out_of_range},
        {"shore period 256", enc(:shore, %{@shore | period_s: 256}, 0xF00001), :out_of_range},
        {"shore 128 dBm", enc(:shore, %{@shore | tx_power_dbm: 128}, 0xF00001), :out_of_range},
        {"shore order", enc(:shore, %{tx_power_dbm: 200, period_s: nil}, 0xF00001),
         :out_of_range},
        {"shore missing", enc(:shore, %{period_s: 60}, 0xF00001), :bad_term},
        {"relay", enc(:relay, relay), :ok},
        {"relay hops 2", enc(:relay, %{relay | hops: 2}), :ok},
        {"relay hops 0", enc(:relay, %{relay | hops: 0}), :out_of_range},
        {"relay hops 3", enc(:relay, %{relay | hops: 3}), :out_of_range},
        {"relay rssi -129", enc(:relay, %{relay | rssi_dbm: -129}), :out_of_range},
        {"relay snr 128", enc(:relay, %{relay | snr_db_x4: 128}), :out_of_range},
        {"relay inner atom", enc(:relay, %{relay | inner: :alert}), :bad_term},
        {"relay no inner", enc(:relay, Map.delete(relay, :inner)), :bad_term},
        {"relay inner 40 bytes", enc(:relay, %{relay | inner: :binary.copy(<<1>>, 40)}),
         :out_of_range},
        {"relay inner riding", enc(:relay, %{relay | inner: riding}), :bad_relay},
        {"relay inner bad MIC", enc(:relay, %{relay | inner: bad_mic}), :bad_relay},
        {"relay inner empty", enc(:relay, %{relay | inner: <<>>}), :bad_relay},
        {"relay hops before inner", enc(:relay, %{relay | hops: 0, inner: riding}), :out_of_range}
      ])
    end

    test "src_id, seq, type and key" do
      check([
        {"src 0", enc(:beacon, @pos, 0), :reserved_id},
        {"src 0xFFFFFF", enc(:beacon, @pos, 0xFFFFFF), :reserved_id},
        {"src 2^24", enc(:beacon, @pos, 0x1000000), :reserved_id},
        {"src -1", enc(:beacon, @pos, -1), :reserved_id},
        {"src 2^64", enc(:beacon, @pos, @big), :reserved_id},
        {"src string", enc(:beacon, @pos, "9"), :bad_term},
        {"seq -1", enc(:beacon, @pos, 9, -1), :out_of_range},
        {"seq 2^24", enc(:beacon, @pos, 9, 0x1000000), :out_of_range},
        {"seq 2^64", enc(:beacon, @pos, 9, @big), :out_of_range},
        {"seq float", enc(:beacon, @pos, 9, 1.0), :bad_term},
        {"mesh", enc(:mesh, @pos), :unknown_type},
        {"short key", fn b -> b.frame_encode(<<1, 2, 3>>, :beacon, 9, 1, @pos) end, :bad_key},
        {"atom key", fn b -> b.frame_encode(:key, :beacon, 9, 1, @pos) end, :bad_key}
      ])
    end

    test "with several faults, both report the first in a fixed order" do
      check([
        {"bad key and type", fn b -> b.frame_encode(<<1>>, :relay, 0, -1, nil) end, :bad_key},
        {"type before src", enc(:mesh, @pos, 0), :unknown_type},
        {"src before seq", enc(:beacon, @pos, 0, -1), :reserved_id},
        {"seq before fields", enc(:beacon, %{}, 9, -1), :out_of_range},
        {"wire order", enc(:beacon, %{@pos | lat: @big} |> Map.delete(:speed)), :out_of_range},
        {"wire order 2", enc(:beacon, %{Map.delete(@pos, :speed) | battery: 300}), :bad_term},
        {"seen order", enc(:seen, %{@seen | target_seq: -1, level: nil}), :out_of_range}
      ])
    end
  end

  describe "modem encode refuses values its fields cannot carry" do
    test "host messages" do
      check(
        for(
          {k, v} <- [
            sf: 256,
            freq_hz: 0x1_0000_0000,
            bw_khz: -1,
            tx_power_dbm: 128,
            tx_power_dbm: -129
          ],
          do: {"config #{k} #{v}", host({:config, Map.put(@config, k, v)}), :out_of_range}
        ) ++
          [
            {"config -128 dBm", host({:config, %{@config | tx_power_dbm: -128}}), :ok},
            {"config missing", host({:config, Map.delete(@config, :cr)}), :bad_term},
            {"config not a map", host({:config, nil}), :bad_term},
            {"tx at -1", host({:tx, -1, @frame}), :out_of_range},
            {"tx at 2^64", host({:tx, @big, @frame}), :out_of_range},
            {"tx at u64 max", host({:tx, @big - 1, @frame}), :ok},
            {"tx frame atom", host({:tx, 0, :frame}), :bad_term},
            {"tx 256 bytes", host({:tx, 0, :binary.copy(<<1>>, 256)}), :too_long},
            {"tx fields first", host({:tx, -1, :binary.copy(<<1>>, 256)}), :out_of_range},
            {"ping 2^32", host({:ping, 0x1_0000_0000}), :out_of_range},
            {"ping -1", host({:ping, -1}), :out_of_range},
            {"ping string", host({:ping, "1"}), :bad_term}
          ]
      )
    end

    test "modem messages" do
      check([
        {"rx at -1", modem({:rx, -1, 0, 0, @frame}), :out_of_range},
        {"rx rssi 40000", modem({:rx, 0, 40_000, 0, @frame}), :out_of_range},
        {"rx snr -32769", modem({:rx, 0, 0, -32_769, @frame}), :out_of_range},
        {"rx fields first", modem({:rx, 0, 40_000, 0, :binary.copy(<<1>>, 256)}), :out_of_range},
        {"tx_done 2^64", modem({:tx_done, @big, 0}), :out_of_range},
        {"tx_done airtime 2^32", modem({:tx_done, 0, 0x1_0000_0000}), :out_of_range},
        {"tx_rejected atom", modem({:tx_rejected, :busy}), :bad_term},
        {"pong token 2^32", modem({:pong, 0x1_0000_0000, 0}), :out_of_range},
        {"status rx_count", modem({:status, %{@status | rx_count: 0x1_0000_0000}}),
         :out_of_range},
        {"status config sf", modem({:status, put_in(@status, [:config, :sf], 256)}),
         :out_of_range},
        {"status no config", modem({:status, Map.delete(@status, :config)}), :bad_term},
        {"status not a map", modem({:status, 1}), :bad_term},
        {"log level 256", modem({:log, 256, "x"}), :out_of_range},
        {"log invalid UTF-8", modem({:log, 1, <<0xFF, 0xFE>>}), :bad_term},
        {"log atom", modem({:log, 1, :text}), :bad_term},
        {"hello pv 256", modem({:hello, 256, 0, 0}), :out_of_range},
        {"hello fw 2^32", modem({:hello, 0, 0x1_0000_0000, 0}), :out_of_range},
        {"hello chip -1", modem({:hello, 0, 0, -1}), :out_of_range}
      ])
    end

    test "message shapes: unknown tag, wrong arity, not a message" do
      check([
        {"bare :ping", host(:ping), :bad_term},
        {"{:ping}", host({:ping}), :bad_term},
        {"{:ping, 1, 2}", host({:ping, 1, 2}), :bad_term},
        {"{:get_status, 1}", host({:get_status, 1}), :bad_term},
        {":get_status", host(:get_status), :ok},
        {"{:get_status}", host({:get_status}), :ok},
        {"unknown tag", host({:reboot}), :unknown_type},
        {"unknown atom", host(:reboot), :unknown_type},
        {"modem tag on host", host({:pong, 1, 2}), :unknown_type},
        {"host tag on modem", modem({:ping, 1}), :unknown_type},
        {"non-atom tag", host({1, 2}), :bad_term},
        {"empty tuple", host({}), :bad_term},
        {"string", modem("rx"), :bad_term},
        {"rx arity", modem({:rx, 0, 0, 0}), :bad_term},
        {"hello arity", modem({:hello, 0, 0}), :bad_term}
      ])
    end
  end

  describe "modem decode mirrors beacon-core's reader" do
    # Valid raw messages of every type: one byte more is :too_long, one fewer :truncated.
    @fixed [
      {<<0x01, 869_525_000::little-32, 7, 125::little-16, 5, 8::little-16, 0x12, 14>>,
       :host_to_modem},
      {<<0x03, 1::little-32>>, :host_to_modem},
      {<<0x82, 1::little-64, 2::little-32>>, :modem_to_host},
      {<<0x83, 2>>, :modem_to_host},
      {<<0x84, 1::little-32, 2::little-64>>, :modem_to_host},
      {<<0x85, 0::160, 869_525_000::little-32, 7, 125::little-16, 5, 8::little-16, 0x12, 14>>,
       :modem_to_host},
      {<<0x87, 0, 0x100::little-32, 1>>, :modem_to_host}
    ]

    test "every fixed-size message, with a byte too many or too few" do
      check(
        Enum.flat_map(@fixed, fn {raw, dir} ->
          short = binary_part(raw, 0, byte_size(raw) - 1)

          [
            {"#{inspect(raw)}", dec(raw, dir), :ok},
            {"#{inspect(raw)} + 1", dec(raw <> <<0>>, dir), :too_long},
            {"#{inspect(raw)} - 1", dec(short, dir), :truncated}
          ]
        end) ++
          [
            {"get_status", dec(<<0x04>>, :host_to_modem), :ok},
            {"get_status + 2", dec(<<0x04, 1, 2>>, :host_to_modem), :too_long}
          ]
      )
    end

    test "length-prefixed TX and RX, TX_REJECTED and LOG" do
      rx_head = <<0x81, 0::64, -900::little-signed-16, 75::little-signed-16>>

      check([
        {"tx", dec(<<0x02, 0::64, 2, 1, 2>>, :host_to_modem), :ok},
        {"tx extra", dec(<<0x02, 0::64, 2, 1, 2, 3>>, :host_to_modem), :too_long},
        {"tx short", dec(<<0x02, 0::64, 2, 1>>, :host_to_modem), :truncated},
        {"tx no length", dec(<<0x02, 0::64>>, :host_to_modem), :truncated},
        {"tx short header", dec(<<0x02, 0::32>>, :host_to_modem), :truncated},
        {"rx", dec(rx_head <> <<1, 7>>, :modem_to_host), :ok},
        {"rx extra", dec(rx_head <> <<1, 7, 8>>, :modem_to_host), :too_long},
        {"rx short", dec(rx_head <> <<3, 7>>, :modem_to_host), :truncated},
        {"tx_rejected empty", dec(<<0x83>>, :modem_to_host), :truncated},
        {"tx_rejected 9", dec(<<0x83, 9>>, :modem_to_host), :bad_value},
        {"tx_rejected 9 + 1", dec(<<0x83, 9, 0>>, :modem_to_host), :bad_value},
        {"tx_rejected 1 + 1", dec(<<0x83, 1, 0>>, :modem_to_host), :too_long},
        {"log empty", dec(<<0x86>>, :modem_to_host), :truncated},
        {"log level only", dec(<<0x86, 1>>, :modem_to_host), :ok},
        {"log invalid UTF-8", dec(<<0x86, 1, 0xC3>>, :modem_to_host), :bad_value}
      ])
    end
  end

  describe "random input" do
    test "random modem payloads decode identically" do
      types = [0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88]

      for _ <- 1..2_000 do
        raw = <<Enum.random(types)>> <> :rand.bytes(Enum.random(0..40))
        dir = Enum.random([:host_to_modem, :modem_to_host])
        both(dec(raw, dir))
      end
    end

    test "random frame bytes decode identically" do
      {:ok, good} = Nif.frame_encode(@key, :beacon, 9, 1, @pos)
      {:ok, alert} = Nif.frame_encode(@key, :sos, 9, 2, %{@pos | state: 5, reason: 5})

      {:ok, good_relay} =
        Nif.frame_encode(@key, :relay, 7, 3, %{hops: 1, rssi_dbm: -97, snr_db_x4: 8, inner: alert})

      {:ok, good_shore} = Nif.frame_encode(@key, :shore, 0xF00001, 4, @shore)

      for _ <- 1..1_000 do
        bytes =
          case Enum.random(1..3) do
            1 ->
              :rand.bytes(Enum.random(0..30))

            2 ->
              <<Enum.random(0..0x15)>> <> :rand.bytes(Enum.random([10, 12, 18, 24, 25, 32, 38]))

            3 ->
              flip(Enum.random([good, good_relay, good_shore]))
          end

        both(fn b -> b.frame_decode(@key, bytes) end)
      end
    end

    test "random, partly invalid fields encode identically" do
      for _ <- 1..2_000 do
        {type, base} =
          Enum.random([{:beacon, @pos}, {:sos, @pos}, {:seen, @seen}, {:shore, @shore}])

        fields =
          Map.new(base, fn {k, v} -> {k, maybe_bad(v)} end)
          |> Map.reject(fn {_, v} -> v == :drop end)

        both(enc(type, fields, maybe_bad(9), maybe_bad(1)))
      end
    end
  end

  defp maybe_bad(v) do
    Enum.random([
      v,
      v,
      v,
      v,
      v,
      -1,
      0,
      3,
      4,
      101,
      255,
      256,
      0x800000,
      0x1000000,
      @big,
      1.5,
      nil,
      :drop
    ])
  end

  defp flip(bytes) do
    i = Enum.random(0..(byte_size(bytes) - 1))
    <<pre::binary-size(^i), b, post::binary>> = bytes
    <<pre::binary, Bitwise.bxor(b, Bitwise.bsl(1, Enum.random(0..7)))::8, post::binary>>
  end
end
