defmodule Station.Repo.Migrations.IndexPositionsTs do
  use Ecto.Migration

  # The Janitor's retention delete filters on ts alone; without this index
  # each chunk scans the table under the write lock (ADR 0075 #8).
  def change do
    create index(:positions, [:ts])
  end
end
