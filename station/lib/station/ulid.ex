defmodule Station.ULID do
  @moduledoc "ULID generator (Crockford base32: 48-bit ms timestamp + 80 random bits)."

  @alphabet ~c"0123456789ABCDEFGHJKMNPQRSTVWXYZ"

  def generate(ms \\ System.system_time(:millisecond)) do
    <<rand::80>> = :crypto.strong_rand_bytes(10)
    encode(<<ms::48, rand::80>>)
  end

  defp encode(<<bits::128>>) do
    # 128 bits → 26 chars of 5 bits (first char carries 3 bits).
    for i <- 25..0//-1, into: "" do
      <<Enum.at(@alphabet, Bitwise.band(Bitwise.bsr(bits, i * 5), 31))>>
    end
  end
end
