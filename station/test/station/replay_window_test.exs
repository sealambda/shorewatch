defmodule Station.ReplayWindowTest do
  @moduledoc """
  Receiver replay rules (spec 6.5): accept a higher seq (forward jumps up to
  2^20) or an unseen seq up to 64 behind; drop duplicates.
  """
  use ExUnit.Case, async: true

  import Bitwise
  alias Station.ReplayWindow

  defp window(seqs) do
    Enum.reduce(seqs, ReplayWindow.new(), fn seq, w ->
      {{:accept, _}, w} = ReplayWindow.accept(w, seq)
      w
    end)
  end

  test "forward jumps up to 2^20 are accepted, larger ones are not" do
    w = window([1000])
    assert {{:accept, _}, _} = ReplayWindow.accept(w, 1000 + (1 <<< 20))
    assert {:too_far_ahead, ^w} = ReplayWindow.accept(w, 1000 + (1 <<< 20) + 1)
  end

  test "a forward jump reports the skipped seqs as a gap" do
    assert {{:accept, 0}, w} = ReplayWindow.accept(window([10]), 11)
    assert {{:accept, 4}, _} = ReplayWindow.accept(w, 16)
  end

  test "the 64-entry bitmap: exactly 64 behind is still tracked, 65 is too old" do
    w = window([1000, 1064])
    assert {:duplicate, _} = ReplayWindow.accept(w, 1000), "the old highest sits at bit 63"
    assert {{:accept, 0}, w} = ReplayWindow.accept(w, 1001)
    assert {:duplicate, _} = ReplayWindow.accept(w, 1001)
    assert {:too_old, _} = ReplayWindow.accept(w, 999)
  end

  test "a jump past the bitmap forgets everything behind the window" do
    w = window([1000, 1100])
    assert {:too_old, _} = ReplayWindow.accept(w, 1000)
    assert {{:accept, 0}, _} = ReplayWindow.accept(w, 1036), "unseen and 64 behind"
    assert {:too_old, _} = ReplayWindow.accept(w, 1035)
  end

  test "late frames inside the window are accepted once, in any order" do
    w = window([100, 110, 105, 101, 109])

    for seq <- [100, 101, 105, 109, 110] do
      assert {:duplicate, _} = ReplayWindow.accept(w, seq), "seq #{seq}"
    end

    for seq <- [102, 103, 104, 106, 107, 108] do
      assert {{:accept, 0}, _} = ReplayWindow.accept(w, seq), "seq #{seq}"
    end
  end

  test "recent delivery ratio from the bitmap" do
    assert ReplayWindow.recent_delivery(ReplayWindow.new(), nil) == nil
    assert ReplayWindow.recent_delivery(window([7]), 7) == 1.0
    assert ReplayWindow.recent_delivery(window(Enum.to_list(1..100)), 1) == 1.0

    assert_in_delta ReplayWindow.recent_delivery(window(Enum.to_list(0..128//2)), 0),
                    33 / 65,
                    1.0e-9
  end

  test "persisted parts round-trip, including a bitmap with the top bit set" do
    assert ReplayWindow.from_parts(nil, 123) == ReplayWindow.new()
    assert ReplayWindow.from_parts(5, nil) == %ReplayWindow{highest: 5, bitmap: 0}
    assert ReplayWindow.to_unsigned(nil) == 0

    w = window([1000, 1064])
    assert w.bitmap >= 1 <<< 63
    stored = ReplayWindow.to_signed(w.bitmap)
    assert stored < 0, "fits SQLite's signed 64-bit integer"
    restored = ReplayWindow.from_parts(w.highest, ReplayWindow.to_unsigned(stored))
    assert restored == w
  end
end
