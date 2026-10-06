defmodule Station.CodecTest do
  @moduledoc """
  Codec error paths (spec 6, 8; ADR 0022). Both backends must reject the same
  malformed input. Where the shared vectors fix no error reason, only the
  rejection itself is asserted.
  """
  use ExUnit.Case, async: true

  alias Station.{Codec, Frame}
  alias Station.Codec.{Nif, Pure}

  @key Base.decode16!("000102030405060708090A0B0C0D0E0F")
  @position Frame.position_fields(lat: 46.15, lon: 9.35, state: :riding)
  @seen %{target_id: 0x10, target_seq: 5, level: 1, responder_kind: 1}

  # A modem block (COBS, CRC appended, no delimiter) around raw message bytes.
  defp block(raw), do: Pure.cobs_encode(raw <> <<Pure.crc16(raw)::little-16>>)

  test "community keys parse from 32 hex characters only" do
    assert Codec.parse_key(" 000102030405060708090a0b0c0d0e0f\n") == {:ok, @key}
    assert Codec.parse_key("0001") == {:error, :bad_key}
    assert Codec.parse_key(String.duplicate("zz", 16)) == {:error, :bad_key}
  end

  test "SEEN frames carry no position and are never an emergency" do
    {:ok, bytes} = Codec.encode_seen(0xF00001, 1, 0x10, 5, 2)
    {:ok, seen} = Codec.decode(bytes)
    assert seen.responder_kind == 1, "a shore station by default"
    refute Frame.position?(seen)
    refute Frame.emergency?(seen)
    assert Frame.states()[5] == :sos
  end

  test "beacons are an emergency only in ALERT or SOS" do
    for {state, emergency} <- [
          riding: false,
          stopped: false,
          pre_alert: false,
          alert: true,
          sos: true
        ] do
      {:ok, b} = Codec.encode(:beacon, 9, 1, Frame.position_fields(state: state))
      {:ok, f} = Codec.decode(b)
      assert Frame.emergency?(f) == emergency, "#{state}"
    end
  end

  for backend <- [Nif, Pure] do
    describe "#{inspect(backend)} rejects" do
      @backend backend

      test "keys that are not 16 bytes" do
        {:ok, frame} = @backend.frame_encode(@key, :beacon, 9, 1, @position)
        assert {:error, :bad_key} = @backend.frame_decode(<<1, 2, 3>>, frame)
        assert {:error, :bad_key} = @backend.frame_encode(<<1, 2, 3>>, :beacon, 9, 1, @position)
      end

      test "frames it cannot build" do
        assert {:error, :unknown_type} = @backend.frame_encode(@key, :relay, 9, 1, @position)

        assert {:error, :out_of_range} =
                 @backend.frame_encode(@key, :seen, 0xF00001, 1, %{@seen | target_id: 0x1000000})

        assert {:error, :bad_term} =
                 @backend.frame_encode(@key, :beacon, 9, 1, Map.delete(@position, :speed))

        assert {:error, :bad_term} =
                 @backend.frame_encode(@key, :beacon, 9, 1, %{@position | speed: 1.5})

        assert {:error, :bad_term} =
                 @backend.frame_encode(@key, :seen, 0xF00001, 1, %{target_id: 1})
      end

      test "host messages it cannot send" do
        assert {:error, :too_long} =
                 @backend.modem_encode_host({:tx, 0, :binary.copy(<<1>>, 256)})

        assert {:ok, _} = @backend.modem_encode_host({:tx, 0, :binary.copy(<<1>>, 255)})

        assert @backend.modem_encode_host({:get_status}) ==
                 @backend.modem_encode_host(:get_status)

        assert {:error, :unknown_type} = @backend.modem_encode_host({:reboot})
        assert {:error, :unknown_type} = @backend.modem_encode_modem({:reboot})
        assert {:error, :bad_value} = @backend.modem_encode_modem({:tx_rejected, 5})

        assert {:error, :too_long} =
                 @backend.modem_encode_modem({:rx, 0, 0, 0, :binary.copy(<<1>>, 256)})
      end

      test "corrupt serial blocks" do
        assert {:error, :truncated} = @backend.modem_decode(<<>>, :modem_to_host)
        assert {:error, :cobs} = @backend.modem_decode(<<0, 1, 2>>, :modem_to_host)
        assert {:error, :cobs} = @backend.modem_decode(<<9, 1, 2>>, :modem_to_host)
        assert {:error, :truncated} = @backend.modem_decode(block(<<0x84, 0>>), :modem_to_host)
      end

      test "well-framed messages with bad contents" do
        for {raw, dir, reason} <- [
              {<<0x83, 0>>, :modem_to_host, :bad_value},
              {<<0x83, 5>>, :modem_to_host, :bad_value},
              {<<0x86, 1, 0xFF, 0xFE>>, :modem_to_host, :bad_value},
              {<<0x84, 1, 2>>, :modem_to_host, :truncated},
              {<<0x81, 0::64, 0::16, 0::16, 5, 1, 2>>, :modem_to_host, :truncated},
              {<<0x03, 1>>, :host_to_modem, :truncated},
              {<<0x09, 1>>, :host_to_modem, :unknown_type},
              {<<0x90, 1>>, :modem_to_host, :unknown_type},
              {<<0x84, 1::32, 2::64>>, :host_to_modem, :unknown_type}
            ] do
          assert {:error, ^reason} = @backend.modem_decode(block(raw), dir), inspect(raw)
        end

        # Trailing bytes (ADR 0022 amendment; `codec_parity_test.exs` covers every type).
        assert {:error, :too_long} =
                 @backend.modem_decode(block(<<0x84, 1::32, 2::64, 9>>), :modem_to_host)

        assert {:error, :too_long} = @backend.modem_decode(block(<<0x04, 1>>), :host_to_modem)
      end
    end
  end

  test "both backends cut long LOG text at 200 bytes on a UTF-8 boundary, identically" do
    text = "a" <> String.duplicate("é", 150)

    {:ok, wire} = Pure.modem_encode_modem({:log, 1, text})
    assert {:ok, ^wire} = Nif.modem_encode_modem({:log, 1, text})

    block = binary_part(wire, 0, byte_size(wire) - 1)
    assert {:ok, {:log, 1, cut}} = Pure.modem_decode(block, :modem_to_host)
    assert byte_size(cut) <= 200 and String.valid?(cut)
    assert String.starts_with?(text, cut)
  end
end
