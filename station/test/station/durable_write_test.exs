defmodule Station.DurableWriteTest do
  @moduledoc """
  `Config.put(_, _, durable: true)` commits with `synchronous=FULL` (ADR 0093).
  Outside the sandbox, whose open transaction SQLite would refuse the pragma
  in, so the write really commits; not async, so no sandbox holds the lock.
  """
  use ExUnit.Case, async: false

  alias Ecto.Adapters.SQL.Sandbox
  alias Station.{Config, Repo}

  @key "durable_write_test"

  setup do
    :ok = Sandbox.checkout(Repo, sandbox: false)
    Application.put_env(:station, :full_sync, true)

    on_exit(fn ->
      Application.put_env(:station, :full_sync, false)
      :ok = Sandbox.checkout(Repo, sandbox: false)
      Repo.query!(~s(DELETE FROM "config" WHERE key = ?1), [@key])
    end)
  end

  test "the write runs between synchronous=FULL and a reset to NORMAL" do
    test_pid = self()
    handler = "durable-write-#{System.unique_integer()}"

    :telemetry.attach(
      handler,
      [:station, :repo, :query],
      fn _, _, meta, _ -> send(test_pid, {:query, meta.query}) end,
      nil
    )

    assert :ok = Config.put(@key, 7, durable: true)
    :telemetry.detach(handler)

    queries = for {:query, q} <- Process.info(self(), :messages) |> elem(1), do: q
    at = fn pattern -> Enum.find_index(queries, &(&1 =~ pattern)) end
    full = at.("PRAGMA synchronous = FULL")
    write = at.(~s(INSERT INTO "config"))
    normal = at.("PRAGMA synchronous = NORMAL")

    assert Enum.all?([full, write, normal], &is_integer/1), inspect(queries)
    assert full < write and write < normal, inspect(queries)
    assert Config.get(@key) == 7
    assert %{rows: [[1]]} = Repo.query!("PRAGMA synchronous"), "back to NORMAL"
  end
end
