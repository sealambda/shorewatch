defmodule Station.ULID do
  @moduledoc """
  ULID generator (Crockford base32: 48-bit ms timestamp + 80 bits). The 80
  bits start with a per-node monotonic counter, so ids made in the same
  millisecond still sort in the order they were made; the rest is random.
  """

  @alphabet ~c"0123456789ABCDEFGHJKMNPQRSTVWXYZ"

  def generate(ms \\ System.system_time(:millisecond)) do
    # shortcut: the counter wraps after 2^32 ids per node run; only ids in that same millisecond can then misorder.
    seq = System.unique_integer([:monotonic, :positive])
    <<rand::48>> = :crypto.strong_rand_bytes(6)
    encode(<<ms::48, seq::32, rand::48>>)
  end

  defp encode(<<bits::128>>) do
    # 128 bits → 26 chars of 5 bits (first char carries 3 bits).
    for i <- 25..0//-1, into: "" do
      <<Enum.at(@alphabet, Bitwise.band(Bitwise.bsr(bits, i * 5), 31))>>
    end
  end
end
