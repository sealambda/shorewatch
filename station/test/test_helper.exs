ExUnit.start(exclude: [:fake_twin, :e2e, :soak])
Ecto.Adapters.SQL.Sandbox.mode(Station.Repo, :manual)
