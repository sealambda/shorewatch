defmodule Station.DataCase do
  @moduledoc """
  This module defines the setup for tests requiring
  access to the application's data layer.

  You may define functions here to be used as helpers in
  your tests.

  Finally, if the test case interacts with the database,
  we enable the SQL sandbox, so changes done to the database
  are reverted at the end of every test. If you are using
  PostgreSQL, you can even run database tests asynchronously
  by setting `use Station.DataCase, async: true`, although
  this option is not recommended for other databases.
  """

  use ExUnit.CaseTemplate

  alias Ecto.Adapters.SQL.Sandbox

  using do
    quote do
      alias Station.Repo

      import Ecto
      import Ecto.Changeset
      import Ecto.Query
      import Station.DataCase
    end
  end

  setup tags do
    Station.DataCase.setup_sandbox(tags)
    :ok
  end

  @doc """
  Sets up the sandbox based on the test tags.
  """
  def setup_sandbox(tags) do
    pid =
      Sandbox.start_owner!(Station.Repo,
        shared: not tags[:async],
        # Long-running e2e tests hold the connection for minutes.
        ownership_timeout: tags[:ownership_timeout] || 120_000
      )

    on_exit(fn -> Sandbox.stop_owner(pid) end)
    # The sandbox rolls the config table back, not the cached radio CONFIG.
    Station.Config.forget_radio()
    # The storage flag is global: a test that broke writes must not leak it (ADR 0077).
    Station.Storage.ok()
  end

  @doc """
  A helper that transforms changeset errors into a map of messages.

      assert {:error, changeset} = Accounts.create_user(%{password: "short"})
      assert "password is too short" in errors_on(changeset).password
      assert %{password: ["password is too short"]} = errors_on(changeset)

  """
  def errors_on(changeset) do
    Ecto.Changeset.traverse_errors(changeset, fn {message, opts} ->
      Regex.replace(~r"%{(\w+)}", message, fn _, key ->
        opts |> Keyword.get(String.to_existing_atom(key), key) |> to_string()
      end)
    end)
  end
end
