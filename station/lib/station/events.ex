defmodule Station.Events do
  @moduledoc """
  Append-only audit log (spec 14.5 `events`). Every row has a ULID and
  `synced_at = nil`, so a later `Sync` process can push the log as an outbox
  without migration (spec 14.6).
  """

  alias Station.Repo
  alias Station.Schema.Event
  import Ecto.Query

  @doc """
  Inserts an event and broadcasts it. A database that cannot be written makes
  this return `{:error, _}` and mark storage down, never raise: every process
  logs events, and none of them may stop over it (ADR 0077).
  """
  def log(kind, payload \\ %{}) when is_binary(kind) or is_atom(kind) do
    case Station.Storage.write(fn -> Repo.insert(build(kind, payload)) end) do
      {:ok, {:ok, ev}} ->
        _ = broadcast(ev)
        {:ok, ev}

      {:ok, err} ->
        err

      err ->
        err
    end
  end

  @doc """
  Logs without waiting for SQLite: the row is built now, with this call's ULID
  and timestamp, and `Station.Store` inserts it with its next batch, then
  broadcasts it. For the SEEN path (ADR 0070).
  """
  def log_async(kind, payload \\ %{}) when is_binary(kind) or is_atom(kind),
    do: Station.Store.event(build(kind, payload))

  @doc "Announces events once they are stored (`log/2` and `Station.Store`)."
  def broadcast(%Event{} = ev),
    do: Phoenix.PubSub.broadcast(Station.PubSub, "events", {:event, ev})

  defp build(kind, payload) do
    ts = DateTime.utc_now()

    %Event{
      id: Station.ULID.generate(DateTime.to_unix(ts, :millisecond)),
      ts: ts,
      kind: to_string(kind),
      payload: stringify(payload)
    }
  end

  def recent(limit \\ 100) do
    Repo.all(from e in Event, order_by: [desc: e.id], limit: ^limit)
  end

  def by_kind(kind, limit \\ 100) do
    Repo.all(
      from e in Event, where: e.kind == ^to_string(kind), order_by: [desc: e.id], limit: ^limit
    )
  end

  # p10: allow R1 -- bounded by the payload's depth; payloads are built in code, a few levels deep (ADR 0075).
  defp stringify(%_{} = s), do: s |> Map.from_struct() |> stringify()
  defp stringify(m) when is_map(m), do: Map.new(m, fn {k, v} -> {to_string(k), stringify(v)} end)
  defp stringify(l) when is_list(l), do: Enum.map(l, &stringify/1)
  defp stringify(a) when is_atom(a) and a not in [nil, true, false], do: Atom.to_string(a)

  defp stringify(b) when is_binary(b),
    do: if(String.printable?(b), do: b, else: Base.encode16(b, case: :lower))

  defp stringify(t) when is_tuple(t), do: t |> Tuple.to_list() |> stringify()
  defp stringify(v), do: v
end
