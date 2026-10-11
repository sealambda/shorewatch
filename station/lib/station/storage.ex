defmodule Station.Storage do
  @moduledoc """
  Whether SQLite can be written (spec 14.7, ADR 0077). Every write path
  reports here: a failed write marks storage down, the next successful one
  marks it up again. `Station.Rules` raises `storage_down` from it.

  One atomic, kept like `Station.Clock`'s: the time storage went down in
  system ms, or 0 while it is up.
  """
  require Logger

  @key {__MODULE__, :down_since}

  @doc """
  Runs a write. Returns `{:ok, result}`, or `{:error, reason}` when it raised
  or exited, never raising itself.
  """
  def write(fun) do
    result = fun.()
    ok()
    {:ok, result}
  rescue
    e ->
      failed(Exception.message(e))
      {:error, e}
  catch
    :exit, reason ->
      failed(inspect(reason))
      {:error, reason}
  end

  @doc "Marks storage down; logs only the transition."
  def failed(reason) do
    if :atomics.compare_exchange(ref(), 1, 0, System.system_time(:millisecond)) == :ok do
      Logger.error("storage down: #{reason}")
    end

    :ok
  end

  @doc "Marks storage up after a successful write; logs only the transition."
  def ok do
    case :atomics.exchange(ref(), 1, 0) do
      0 -> :ok
      _ -> Logger.warning("storage writable again")
    end

    :ok
  end

  def down?, do: :atomics.get(ref(), 1) != 0

  @doc "Creates the flag (the application calls it at boot, before any writer starts)."
  def init do
    _ = ref()
    :ok
  end

  defp ref do
    case :persistent_term.get(@key, nil) do
      nil ->
        ref = :atomics.new(1, signed: true)
        :persistent_term.put(@key, ref)
        ref

      ref ->
        ref
    end
  end
end
