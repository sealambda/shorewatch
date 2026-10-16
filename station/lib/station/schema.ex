defmodule Station.Schema do
  @moduledoc "Ecto schemas for spec 14.5."

  defmodule Device do
    use Ecto.Schema
    import Ecto.Changeset

    @primary_key {:id, :integer, autogenerate: false}
    schema "devices" do
      field :kind, :string
      field :label, :string
      field :profile, :string
      field :last_seq, :integer
      field :seq_bitmap, :integer
      timestamps(type: :utc_datetime_usec)
    end

    def changeset(d, attrs) do
      d
      |> cast(attrs, [:id, :kind, :label, :profile, :last_seq, :seq_bitmap])
      |> validate_required([:id, :kind])
      |> validate_inclusion(:kind, ~w(tag station mobile other))
      |> validate_inclusion(:profile, ~w(wing kite))
      |> validate_number(:id, greater_than: 0, less_than: 0xFFFFFF)
    end
  end

  defmodule Session do
    use Ecto.Schema

    schema "sessions" do
      field :device_id, :integer
      field :rider_name, :string
      field :started_at, :utc_datetime_usec
      field :ended_at, :utc_datetime_usec
    end
  end

  defmodule FrameRow do
    use Ecto.Schema

    schema "frames" do
      field :device_id, :integer
      field :seq, :integer
      field :type, :string
      field :received_at, :utc_datetime_usec
      field :rssi, :float
      field :snr, :float
      field :decoded, :map
      field :receiver_id, :integer
      # The relayer, for a frame heard inside a RELAY (spec 14.9).
      field :via_id, :integer
    end
  end

  defmodule Position do
    use Ecto.Schema

    schema "positions" do
      field :device_id, :integer
      field :ts, :utc_datetime_usec
      field :lat, :float
      field :lon, :float
      field :speed, :float
      field :course, :float
      field :state, :string
    end
  end

  defmodule Alert do
    use Ecto.Schema

    @primary_key {:id, :string, autogenerate: false}
    schema "alerts" do
      field :device_id, :integer
      field :level, :string
      field :rule, :string
      field :raised_at, :utc_datetime_usec
      field :acked_at, :utc_datetime_usec
      field :responding_at, :utc_datetime_usec
      field :resolved_at, :utc_datetime_usec
      field :actor, :string
      field :notes, :string
    end
  end

  defmodule Event do
    use Ecto.Schema

    @primary_key {:id, :string, autogenerate: false}
    schema "events" do
      field :ts, :utc_datetime_usec
      field :kind, :string
      field :payload, :map
      field :synced_at, :utc_datetime_usec
    end
  end

  defmodule ConfigEntry do
    use Ecto.Schema

    @primary_key {:key, :string, autogenerate: false}
    schema "config" do
      field :value, :map
    end
  end
end
