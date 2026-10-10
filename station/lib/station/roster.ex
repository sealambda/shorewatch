defmodule Station.Roster do
  @moduledoc """
  Device registry and the day's rider check-in (spec 14.1 `Station.Roster`):
  maps tag IDs to rider names via open `sessions`.
  """
  import Ecto.Query
  require Logger

  alias Station.Repo
  alias Station.Schema.{Device, Session}

  @names_key {__MODULE__, :names}

  @doc "Kind of device implied by its ID range (spec 6.1)."
  def kind_for_id(id) when id in 0x000001..0x0FFFFF, do: "tag"
  def kind_for_id(id) when id in 0xF00000..0xF0FFFF, do: "station"
  def kind_for_id(id) when id in 0xF10000..0xF1FFFF, do: "mobile"
  def kind_for_id(_), do: "other"

  def list_devices, do: Repo.all(from d in Device, order_by: d.id)

  def get_device(id), do: Repo.get(Device, id)

  @doc "Creates or updates a device's label/profile."
  def upsert_device(id, attrs) do
    device = get_device(id) || %Device{id: id, kind: kind_for_id(id)}

    result =
      device
      |> Device.changeset(Map.merge(%{id: id, kind: device.kind || kind_for_id(id)}, attrs))
      |> Repo.insert_or_update()

    _ = refresh_names()
    result
  end

  def delete_device(id) do
    if d = get_device(id), do: Repo.delete(d)
    _ = refresh_names()
    :ok
  end

  @doc "Checks a rider in on a tag for the day, closing any open session."
  def check_in(device_id, rider_name) do
    unless get_device(device_id), do: upsert_device(device_id, %{})
    check_out(device_id)
    now = DateTime.utc_now()
    Repo.insert!(%Session{device_id: device_id, rider_name: rider_name, started_at: now})
    Station.Events.log(:check_in, %{device_id: device_id, rider_name: rider_name})
    _ = refresh_names()
    :ok
  end

  def check_out(device_id) do
    now = DateTime.utc_now()

    {n, _} =
      Repo.update_all(from(s in Session, where: s.device_id == ^device_id and is_nil(s.ended_at)),
        set: [ended_at: now]
      )

    if n > 0, do: Station.Events.log(:check_out, %{device_id: device_id})
    _ = refresh_names()
    :ok
  end

  def open_sessions do
    Repo.all(from s in Session, where: is_nil(s.ended_at), order_by: s.device_id)
  end

  @doc "Display name for a device: rider name if checked in, else label, else hex ID."
  def display_name(id) do
    Map.get(names(), id) || default_name(id)
  end

  defp default_name(id) do
    if id == Station.Config.station_id(), do: "Station " <> format_id(id), else: format_id(id)
  end

  def rider_name(id), do: Map.get(names(), id)

  def format_id(id), do: "#" <> String.pad_leading(Integer.to_string(id, 16), 6, "0")

  def names do
    case :persistent_term.get(@names_key, nil) do
      nil -> refresh_names()
      n -> n
    end
  end

  def refresh_names do
    labels =
      Repo.all(
        from d in Device, where: not is_nil(d.label) and d.label != "", select: {d.id, d.label}
      )
      |> Map.new()

    riders =
      Repo.all(from s in Session, where: is_nil(s.ended_at), select: {s.device_id, s.rider_name})
      |> Map.new()

    names = Map.merge(labels, riders)
    :persistent_term.put(@names_key, names)
    _ = Phoenix.PubSub.broadcast(Station.PubSub, "roster", :roster_changed)
    names
  rescue
    # The cached names stay; say so rather than show stale names silently.
    e ->
      Logger.error("roster names refresh failed: #{Exception.message(e)}")
      %{}
  end
end
