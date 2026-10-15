defmodule Station.CodecConformanceTest do
  @moduledoc """
  Conformance job (spec 16): both codec backends must pass every case in
  `spec/test-vectors/v0.json` and `spec/test-vectors/modem-v0.json`.
  """
  use ExUnit.Case, async: true

  alias Station.Codec.{Nif, Pure}
  alias Station.Geo

  @vectors_dir Path.expand("../../../spec/test-vectors", __DIR__)
  @ota Jason.decode!(File.read!(Path.join(@vectors_dir, "v0.json")))
  @modem Jason.decode!(File.read!(Path.join(@vectors_dir, "modem-v0.json")))
  @key Base.decode16!(@ota["key"], case: :lower)

  defp atomize(map), do: Map.new(map, fn {k, v} -> {String.to_atom(k), v} end)

  # A RELAY vector names its inner frame in hex; the backends carry the bytes.
  defp wire_fields(%{"inner_hex" => hex} = f),
    do:
      f
      |> Map.delete("inner_hex")
      |> atomize()
      |> Map.put(:inner, Base.decode16!(hex, case: :lower))

  defp wire_fields(f), do: atomize(f)
  defp type_atom(t), do: t |> String.downcase() |> String.to_atom()

  test "key derivation matches k_enc / k_mic" do
    {k_enc, k_mic} = Pure.derive_keys(@key)
    assert Base.encode16(k_enc, case: :lower) == @ota["k_enc"]
    assert Base.encode16(k_mic, case: :lower) == @ota["k_mic"]
  end

  test "geo cases" do
    for g <- @ota["geo"] do
      assert Geo.lat_to_i24(g["deg"]) == g["lat_i24"], "lat #{g["deg"]}"
      assert Geo.lon_to_i24(g["deg"]) == g["lon_i24"], "lon #{g["deg"]}"
    end
  end

  test "engineering-unit inputs convert to the expected wire fields" do
    for %{"input" => i, "fields" => f} = c <- @ota["frames"] do
      assert Geo.lat_to_i24(i["lat_deg"]) == f["lat"], c["name"]
      assert Geo.lon_to_i24(i["lon_deg"]) == f["lon"], c["name"]
      assert Geo.speed_to_wire(i["speed_mps"]) == f["speed"], c["name"]
      assert Geo.course_to_wire(i["course_deg"]) == f["course"], c["name"]
    end
  end

  for backend <- [Nif, Pure] do
    describe "#{inspect(backend)}" do
      @backend backend

      test "decodes and re-encodes every frame vector" do
        for c <- @ota["frames"] do
          bytes = Base.decode16!(c["frame_hex"], case: :lower)
          type = type_atom(c["type"])
          fields = wire_fields(c["fields"])
          assert {:ok, {^type, src, seq, got}} = @backend.frame_decode(@key, bytes), c["name"]
          assert {src, seq} == {c["src_id"], c["seq"]}, c["name"]
          assert got == fields, c["name"]

          assert {:ok, ^bytes} = @backend.frame_encode(@key, type, c["src_id"], c["seq"], fields),
                 c["name"]
        end
      end

      test "Station.Codec.decode unwraps every RELAY vector" do
        for %{"type" => "RELAY", "inner" => inner} = c <- @ota["frames"] do
          bytes = Base.decode16!(c["frame_hex"], case: :lower)
          assert {:ok, f} = Station.Codec.decode(bytes, @key, @backend), c["name"]
          assert {f.type, f.src_id, f.hops} == {:relay, c["src_id"], c["fields"]["hops"]}
          assert f.inner.type == type_atom(inner["type"]), c["name"]
          assert {f.inner.src_id, f.inner.seq} == {inner["src_id"], inner["seq"]}, c["name"]
          assert f.inner.fields == atomize(inner["fields"]), c["name"]
        end
      end

      test "rejects every error vector with the expected reason" do
        for c <- @ota["errors"] do
          bytes = Base.decode16!(c["frame_hex"], case: :lower)
          reason = String.to_atom(c["error"])
          assert {:error, ^reason} = @backend.frame_decode(@key, bytes), c["name"]
        end
      end

      test "encode refuses reserved ids and oversized seqs" do
        f = Station.Frame.position_fields(lat: 46.0, lon: 9.0)
        assert {:error, :reserved_id} = @backend.frame_encode(@key, :beacon, 0, 1, f)
        assert {:error, :reserved_id} = @backend.frame_encode(@key, :beacon, 0xFFFFFF, 1, f)
        assert {:error, :out_of_range} = @backend.frame_encode(@key, :beacon, 1, 0x1000000, f)
      end

      test "modem messages: raw, wire and both directions" do
        for c <- @modem["messages"] do
          wire = Base.decode16!(c["wire_hex"], case: :lower)
          dir = String.to_atom(c["direction"])
          block = binary_part(wire, 0, byte_size(wire) - 1)
          assert {:ok, msg} = @backend.modem_decode(block, dir), c["name"]
          assert msg == expected_msg(c), c["name"]

          encoded =
            case dir do
              :host_to_modem -> @backend.modem_encode_host(msg)
              :modem_to_host -> @backend.modem_encode_modem(msg)
            end

          assert encoded == {:ok, wire}, c["name"]
        end
      end

      test "modem decode detects corruption" do
        {:ok, wire} = @backend.modem_encode_host({:ping, 1})
        block = binary_part(wire, 0, byte_size(wire) - 1)
        <<a, b, rest::binary>> = block

        assert {:error, :crc} =
                 @backend.modem_decode(<<a, Bitwise.bxor(b, 0x80), rest::binary>>, :host_to_modem)
      end
    end
  end

  test "pure CRC check value and COBS edge cases" do
    assert Pure.crc16("123456789") == @modem["crc16_check"]["crc"]

    for {raw, enc} <- [{<<0>>, <<1, 1>>}, {<<0x11, 0x22, 0, 0x33>>, <<3, 0x11, 0x22, 2, 0x33>>}] do
      assert Pure.cobs_encode(raw) == enc
      assert Pure.cobs_decode(enc) == {:ok, raw}
    end

    long = :binary.copy(<<7>>, 600)
    assert {:ok, ^long} = Pure.cobs_decode(Pure.cobs_encode(long))
  end

  test "backends agree on random frames" do
    for _ <- 1..200 do
      key = :crypto.strong_rand_bytes(16)
      src = Enum.random(1..0xFFFFFE)
      seq = Enum.random(0..0xFFFFFF)

      f = %{
        lat: Enum.random(-8_388_608..8_388_607),
        lon: Enum.random(-8_388_608..8_388_607),
        speed: Enum.random(0..255),
        course: Enum.random(0..255),
        state: Enum.random(0..5),
        reason: Enum.random(0..15),
        flags: Enum.random(0..127),
        # 0–100 %, or 255 = unknown (6.2)
        battery: Enum.random([255 | Enum.to_list(0..100)]),
        fix_age: Enum.random(0..255),
        h_acc: Enum.random(0..255),
        state_age: Enum.random(0..255)
      }

      type = Enum.random([:beacon, :sos])
      {:ok, a} = Nif.frame_encode(key, type, src, seq, f)
      assert {:ok, ^a} = Pure.frame_encode(key, type, src, seq, f)
      assert {:ok, {^type, ^src, ^seq, ^f}} = Pure.frame_decode(key, a)
    end
  end

  defp expected_msg(%{"name" => name, "fields" => f}) do
    frame = fn -> Base.decode16!(f["frame_hex"], case: :lower) end
    cfg = fn c -> atomize(c) end

    case name do
      "config" ->
        {:config, cfg.(f)}

      "ping" ->
        {:ping, f["token"]}

      "get_status" ->
        :get_status

      "rx" ->
        {:rx, f["rx_done_us"], f["rssi_dbm_x10"], f["snr_db_x10"], frame.()}

      "tx_done" ->
        {:tx_done, f["tx_end_us"], f["airtime_us"]}

      "tx_rejected" <> _ ->
        {:tx_rejected, f["reason"]}

      "tx_" <> _ ->
        {:tx, f["tx_at_us"], frame.()}

      "pong" ->
        {:pong, f["token"], f["modem_now_us"]}

      "status" ->
        {:status, f |> Map.delete("config") |> atomize() |> Map.put(:config, cfg.(f["config"]))}

      "log" ->
        {:log, f["level"], f["text"]}

      "hello" ->
        {:hello, f["protocol_version"], f["fw_version"], f["radio_chip"]}
    end
  end
end
