ExUnit.start(exclude: [:fake_twin, :e2e])
Ecto.Adapters.SQL.Sandbox.mode(Station.Repo, :manual)
