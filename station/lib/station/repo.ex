defmodule Station.Repo do
  use Ecto.Repo,
    otp_app: :station,
    adapter: Ecto.Adapters.SQLite3
end
