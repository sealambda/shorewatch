defmodule Station.Repo.Migrations.FramesViaId do
  use Ecto.Migration

  # The relayer of a frame heard inside a RELAY, null for a direct frame
  # (spec 14.5, 14.9, ADR 0112).
  def change do
    alter table(:frames) do
      add :via_id, :integer
    end
  end
end
