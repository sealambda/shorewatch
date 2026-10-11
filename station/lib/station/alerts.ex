defmodule Station.Alerts do
  @moduledoc """
  Alert lifecycle (spec 14.1, 14.3): raised → acknowledged → responding →
  resolved, persisted in `alerts`, logged to `events`, broadcast on PubSub
  `"alerts"`. One open alert per `{device, rule}`; lost contact escalates the
  same alert from WATCH to ALERT.

  Conditions that disappear auto-resolve their alert (actor `"auto"`). After an
  operator resolves an alert, the same rule stays quiet for that device until
  its condition clears or rises above the resolved level (ADR 0021), or the
  tag starts a new emergency episode (ADR 0071): a rider who presses SOS again
  is a new emergency, even if the frame in between was lost.
  """
  use GenServer
  import Ecto.Query

  alias Station.{Alarm, Events, Repo, Responder, Storage}
  alias Station.Rules.Engine
  alias Station.Schema.Alert

  @emergency_rules ~w(sos tag_alert)

  def start_link(opts \\ []), do: GenServer.start_link(__MODULE__, opts, name: __MODULE__)

  def subscribe, do: Phoenix.PubSub.subscribe(Station.PubSub, "alerts")

  @doc "Applies the current condition set of a device (from `Station.Rules`)."
  def reconcile(device_id, conditions, ctx \\ %{}),
    do: GenServer.call(__MODULE__, {:reconcile, device_id, conditions, ctx})

  def list_open, do: GenServer.call(__MODULE__, :list_open)

  def open_for(device_id), do: Enum.filter(list_open(), &(&1.device_id == device_id))

  def get(id), do: Repo.get(Alert, id)

  def list_recent(limit \\ 50) do
    Repo.all(
      from a in Alert, where: not is_nil(a.resolved_at), order_by: [desc: a.id], limit: ^limit
    )
  end

  @doc "Operator: Seen — silences the alarm and logs who acknowledged."
  def ack(id, actor), do: GenServer.call(__MODULE__, {:ack, id, actor})

  @doc "Operator: Responding — sends SEEN level 2 at the tag's next frame."
  def responding(id, actor), do: GenServer.call(__MODULE__, {:responding, id, actor})

  @doc "Operator: Resolved — sends SEEN level 3 and closes the alert."
  def resolve(id, actor, notes \\ nil),
    do: GenServer.call(__MODULE__, {:resolve, id, actor, notes})

  def emergency?(%Alert{rule: rule}), do: rule in @emergency_rules

  # ---------------------------------------------------------------- server

  @impl true
  def init(_opts) do
    open =
      Repo.all(from a in Alert, where: is_nil(a.resolved_at))
      |> Map.new(fn a -> {{a.device_id, a.rule}, a} end)

    state = %{open: open, suppressed: %{}, episodes: %{}}
    Alarm.refresh(Map.values(open))

    # Restart recovery (ADR 0024): an operator's Responding lives in the
    # Responder's memory; re-apply it so level 2 still reaches the tag.
    for a <- Map.values(open), emergency?(a), a.responding_at != nil do
      Responder.set_level(a.device_id, 2)
    end

    {:ok, state}
  end

  @impl true
  def handle_call({:reconcile, device_id, conditions, ctx}, _from, s) do
    conditions = Map.new(conditions, fn {r, l} -> {to_string(r), l} end)
    s = new_episode(s, device_id, Map.get(ctx, :episode))
    # The station's own rules reconcile one at a time (ADR 0077).
    in_scope? = fn rule -> ctx[:only] == nil or rule in ctx[:only] end

    s =
      Enum.reduce(conditions, s, fn {rule, level}, s ->
        apply_condition(s, device_id, rule, level)
      end)

    # Auto-resolve open alerts whose condition cleared.
    cleared =
      for {{^device_id, rule} = key, a} <- s.open,
          in_scope?.(rule),
          not Map.has_key?(conditions, rule),
          do: {key, a}

    s =
      Enum.reduce(cleared, s, fn {key, a}, s ->
        note = clear_note(a.rule, ctx)
        a = change(a, resolved_at: now(), actor: "auto", notes: append(a.notes, note))

        Events.log(:alert_cleared, %{
          alert_id: a.id,
          device_id: device_id,
          rule: a.rule,
          note: note
        })

        broadcast(a)
        %{s | open: Map.delete(s.open, key)}
      end)

    # Storage is back: store what changed in memory meanwhile (ADR 0077).
    if Enum.any?(cleared, fn {_key, a} -> a.rule == "storage_down" end) do
      Enum.each(Map.values(s.open), &save/1)
    end

    # A cleared condition lifts any operator suppression for that rule.
    suppressed =
      s.suppressed
      |> Enum.reject(fn {{d, r}, _} ->
        d == device_id and in_scope?.(r) and not Map.has_key?(conditions, r)
      end)
      |> Map.new()

    s = %{s | suppressed: suppressed}
    Alarm.refresh(Map.values(s.open))
    {:reply, :ok, s}
  end

  def handle_call(:list_open, _from, s) do
    list =
      s.open
      |> Map.values()
      # Oldest first within a level. Not `raised_at` itself: DateTime structs
      # compare field by field in term order, day and microsecond before
      # minute, not chronologically.
      |> Enum.sort_by(
        &{-Engine.level_rank(level_atom(&1)), DateTime.to_unix(&1.raised_at, :microsecond)}
      )

    {:reply, list, s}
  end

  def handle_call({:ack, id, actor}, _from, s) do
    with_open(s, id, fn a ->
      a = if a.acked_at, do: a, else: change(a, acked_at: now(), actor: actor)
      Events.log(:alert_acked, %{alert_id: a.id, actor: actor})
      a
    end)
  end

  def handle_call({:responding, id, actor}, _from, s) do
    with_open(s, id, fn a ->
      a =
        change(a,
          acked_at: a.acked_at || now(),
          responding_at: a.responding_at || now(),
          actor: actor
        )

      if emergency?(a), do: Responder.set_level(a.device_id, 2)
      Events.log(:alert_responding, %{alert_id: a.id, actor: actor})
      a
    end)
  end

  def handle_call({:resolve, id, actor, notes}, _from, s) do
    case Enum.find(s.open, fn {_k, a} -> a.id == id end) do
      nil ->
        {:reply, {:error, :not_found}, s}

      {key, a} ->
        a =
          change(a,
            resolved_at: now(),
            acked_at: a.acked_at || now(),
            actor: actor,
            notes: append(a.notes, notes)
          )

        if emergency?(a), do: Responder.set_level(a.device_id, 3)
        Events.log(:alert_resolved, %{alert_id: a.id, actor: actor, notes: notes})
        broadcast(a)

        s = %{
          s
          | open: Map.delete(s.open, key),
            suppressed: Map.put(s.suppressed, key, level_atom(a))
        }

        Alarm.refresh(Map.values(s.open))
        {:reply, {:ok, a}, s}
    end
  end

  # A new emergency episode (ADR 0071) lifts an operator's suppression of the
  # emergency rules, so its alert is raised and the alarm sounds again; and it
  # re-applies Responding to a still-open emergency alert, since the Responder
  # answers a new episode from level 1. The first episode seen after a start
  # is not new.
  defp new_episode(s, _device_id, nil), do: s

  defp new_episode(s, device_id, episode) do
    known = Map.get(s.episodes, device_id)
    s = %{s | episodes: Map.put(s.episodes, device_id, episode)}

    if known == nil or known == episode do
      s
    else
      for {{^device_id, rule}, a} <- s.open,
          rule in @emergency_rules,
          a.responding_at != nil,
          do: Responder.set_level(device_id, 2)

      suppressed =
        s.suppressed
        |> Enum.reject(fn {{d, r}, _} -> d == device_id and r in @emergency_rules end)
        |> Map.new()

      %{s | suppressed: suppressed}
    end
  end

  defp with_open(s, id, fun) do
    case Enum.find(s.open, fn {_k, a} -> a.id == id end) do
      nil ->
        {:reply, {:error, :not_found}, s}

      {key, a} ->
        a = fun.(a)
        broadcast(a)
        s = %{s | open: Map.put(s.open, key, a)}
        Alarm.refresh(Map.values(s.open))
        {:reply, {:ok, a}, s}
    end
  end

  defp apply_condition(s, device_id, rule, level) do
    key = {device_id, rule}
    suppressed_at = Map.get(s.suppressed, key)

    cond do
      suppressed_at && Engine.level_rank(level) <= Engine.level_rank(suppressed_at) ->
        s

      a = Map.get(s.open, key) ->
        if Engine.level_rank(level) > Engine.level_rank(level_atom(a)) do
          # Escalation re-arms the alarm: clear the acknowledgement.
          a =
            change(a,
              level: to_string(level),
              acked_at: nil,
              notes: append(a.notes, "escalated to #{level}")
            )

          Events.log(:alert_escalated, %{
            alert_id: a.id,
            device_id: device_id,
            rule: rule,
            level: level
          })

          broadcast(a)
          %{s | open: Map.put(s.open, key, a)}
        else
          s
        end

      true ->
        ts = now()

        a =
          save(%Alert{
            id: Station.ULID.generate(DateTime.to_unix(ts, :millisecond)),
            device_id: device_id,
            level: to_string(level),
            rule: rule,
            raised_at: ts
          })

        Events.log(:alert_raised, %{
          alert_id: a.id,
          device_id: device_id,
          rule: rule,
          level: level
        })

        broadcast(a)
        %{s | open: Map.put(s.open, key, a), suppressed: Map.delete(s.suppressed, key)}
    end
  end

  def level_atom(%Alert{level: l}), do: String.to_existing_atom(l)

  # Spec 7.2: the tag never clears ALERT on motion. RIDING straight after
  # ALERT follows a SEEN level 3, or a rider OK whose frame was lost before
  # the rider rode off, so the note names only what the station saw.
  defp clear_note("tag_alert", %{state: :riding}), do: "tag back to RIDING"
  defp clear_note("tag_alert", %{state: :stopped}), do: "rider reported OK"
  defp clear_note("tag_alert", %{state: :sos}), do: "rider escalated to SOS"

  defp clear_note("sos", %{state: s}) when s in [:riding, :stopped],
    do: "SOS cancelled or resolved on tag"

  defp clear_note("tag_pre_alert", %{state: :stopped}), do: "rider cancelled pre-alert"
  defp clear_note("tag_pre_alert", %{state: :alert}), do: "escalated to tag ALERT"
  defp clear_note("lost_contact", _), do: "contact restored"
  defp clear_note("weak_link", _), do: "link recovered"
  defp clear_note("radio_down", _), do: "radio restored"
  defp clear_note("storage_down", _), do: "storage writable again"
  defp clear_note(_rule, %{state: s}) when not is_nil(s), do: "condition cleared (tag #{s})"
  defp clear_note(_rule, _), do: "condition cleared"

  # Memory first, then the whole row, best-effort: a database that cannot be
  # written must not stop alerting (ADR 0077). The upsert also stores a row
  # that never reached the disk, on its next change.
  defp change(a, changes), do: save(struct!(a, changes))

  defp save(a) do
    _ =
      Storage.write(fn ->
        Repo.insert!(a, on_conflict: :replace_all, conflict_target: :id)
      end)

    a
  end

  defp now, do: DateTime.utc_now()
  defp append(nil, nil), do: nil
  defp append(nil, n), do: n
  defp append(n, nil), do: n
  defp append(a, b), do: a <> "; " <> b

  defp broadcast(a) do
    _ = Phoenix.PubSub.broadcast(Station.PubSub, "alerts", {:alert, a})
    :ok
  end
end
