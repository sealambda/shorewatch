defmodule Station.ReplayWindow do
  @moduledoc """
  Per-sender sequence window (spec 6.5), mirroring `beacon_core::replay`:
  highest seq plus a 64-entry bitmap (bit i ⇔ seq `highest - (i + 1)` seen).
  Accepts a higher seq (jumps up to 2^20) or an unseen seq up to 64 behind.
  """
  import Bitwise

  @max_jump 1 <<< 20
  @window 64
  @mask (1 <<< 64) - 1

  defstruct highest: nil, bitmap: 0

  def new, do: %__MODULE__{}
  def from_parts(nil, _), do: %__MODULE__{}

  def from_parts(highest, bitmap),
    do: %__MODULE__{highest: highest, bitmap: band(bitmap || 0, @mask)}

  @doc "Returns `{verdict, window}`; verdict is `{:accept, gap}`, `:duplicate`, `:too_old` or `:too_far_ahead`."
  def accept(%__MODULE__{highest: nil}, seq),
    do: {{:accept, 0}, %__MODULE__{highest: seq, bitmap: 0}}

  def accept(%__MODULE__{highest: h, bitmap: b} = w, seq) do
    cond do
      seq > h and seq - h > @max_jump ->
        {:too_far_ahead, w}

      seq > h ->
        d = seq - h
        shifted = if d >= 64, do: 0, else: band(b <<< d, @mask)
        old = if d - 1 < 64, do: 1 <<< (d - 1), else: 0
        {{:accept, d - 1}, %__MODULE__{highest: seq, bitmap: bor(shifted, old)}}

      seq == h ->
        {:duplicate, w}

      h - seq > @window ->
        {:too_old, w}

      band(b, 1 <<< (h - seq - 1)) != 0 ->
        {:duplicate, w}

      true ->
        {{:accept, 0}, %__MODULE__{w | bitmap: bor(b, 1 <<< (h - seq - 1))}}
    end
  end

  @doc "Unique frames received among the last 65 seqs, as a fraction of those expected."
  def recent_delivery(%__MODULE__{highest: nil}, _first), do: nil

  def recent_delivery(%__MODULE__{highest: h, bitmap: b}, first_seq) do
    span = min(@window + 1, h - (first_seq || h) + 1)
    bits = for(i <- 0..(span - 2)//1, band(b, 1 <<< i) != 0, reduce: 0, do: (acc -> acc + 1))
    (bits + 1) / span
  end

  @doc "u64 bitmap ↔ signed int64 for SQLite."
  def to_signed(u) when u >= 1 <<< 63, do: u - (1 <<< 64)
  def to_signed(u), do: u
  def to_unsigned(nil), do: 0
  def to_unsigned(s) when s < 0, do: s + (1 <<< 64)
  def to_unsigned(s), do: s
end
