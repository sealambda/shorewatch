defmodule Station.EventsTest do
  @moduledoc """
  The `events` audit log (spec 14.5, 14.6): append-only rows with a ULID and
  `synced_at = nil`, so a later Sync process can push it as an outbox.
  """
  use Station.DataCase

  alias Station.Events
  alias Station.Schema.Event

  test "every event is an unsynced outbox row with a ULID and a JSON payload" do
    Phoenix.PubSub.subscribe(Station.PubSub, "events")

    {:ok, ev} =
      Events.log("custom_kind", %{
        reason: :duty_cycle,
        text: "Stazione nord",
        count: 3,
        nested: %{flag: true, level: :alert}
      })

    assert_received {:event, %Event{id: id, kind: "custom_kind"}}
    assert id == ev.id
    assert String.match?(id, ~r/^[0-9A-HJKMNP-TV-Z]{26}$/), "Crockford ULID"

    stored = Repo.get!(Event, id)
    assert stored.synced_at == nil
    assert %DateTime{} = stored.ts

    assert stored.payload == %{
             "reason" => "duty_cycle",
             "text" => "Stazione nord",
             "count" => 3,
             "nested" => %{"flag" => true, "level" => "alert"}
           }
  end

  test "recent and by_kind list the newest first" do
    {:ok, a} = Events.log(:first)
    # ULIDs order by millisecond.
    Process.sleep(2)
    {:ok, b} = Events.log(:second)
    Process.sleep(2)
    {:ok, c} = Events.log(:first)

    assert Enum.map(Events.recent(), & &1.id) == [c.id, b.id, a.id]
    assert Enum.map(Events.recent(1), & &1.id) == [c.id]
    assert Enum.map(Events.by_kind(:first), & &1.id) == [c.id, a.id]
  end
end
