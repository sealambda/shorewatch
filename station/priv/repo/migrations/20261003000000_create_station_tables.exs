defmodule Station.Repo.Migrations.CreateStationTables do
  use Ecto.Migration

  # Spec 14.5 data model.
  def change do
    create table(:devices, primary_key: false) do
      # u24 over-the-air ID (spec 6.1)
      add :id, :integer, primary_key: true
      add :kind, :string, null: false
      add :label, :string
      add :profile, :string
      # Replay window (spec 6.5): highest seq and the 64-entry bitmap below it,
      # stored as a signed 64-bit integer.
      add :last_seq, :integer
      add :seq_bitmap, :integer
      timestamps(type: :utc_datetime_usec)
    end

    create table(:sessions) do
      add :device_id, references(:devices, type: :integer, on_delete: :delete_all), null: false
      add :rider_name, :string, null: false
      add :started_at, :utc_datetime_usec, null: false
      add :ended_at, :utc_datetime_usec
    end

    create index(:sessions, [:device_id, :ended_at])

    create table(:frames) do
      add :device_id, :integer, null: false
      add :seq, :integer, null: false
      add :type, :string, null: false
      add :received_at, :utc_datetime_usec, null: false
      add :rssi, :float
      add :snr, :float
      add :decoded, :map
      add :receiver_id, :integer
    end

    create index(:frames, [:received_at])
    create index(:frames, [:device_id, :received_at])

    create table(:positions) do
      add :device_id, :integer, null: false
      add :ts, :utc_datetime_usec, null: false
      add :lat, :float
      add :lon, :float
      add :speed, :float
      add :course, :float
      add :state, :string
    end

    create index(:positions, [:device_id, :ts])

    create table(:alerts, primary_key: false) do
      # ULID
      add :id, :string, primary_key: true
      add :device_id, :integer, null: false
      add :level, :string, null: false
      add :rule, :string, null: false
      add :raised_at, :utc_datetime_usec, null: false
      add :acked_at, :utc_datetime_usec
      add :responding_at, :utc_datetime_usec
      add :resolved_at, :utc_datetime_usec
      add :actor, :string
      add :notes, :text
    end

    create index(:alerts, [:resolved_at])
    create index(:alerts, [:device_id])

    # Append-only audit log and future sync outbox (synced_at null = unsynced).
    create table(:events, primary_key: false) do
      add :id, :string, primary_key: true
      add :ts, :utc_datetime_usec, null: false
      add :kind, :string, null: false
      add :payload, :map
      add :synced_at, :utc_datetime_usec
    end

    create index(:events, [:synced_at])

    create table(:config, primary_key: false) do
      add :key, :string, primary_key: true
      add :value, :map
    end
  end
end
