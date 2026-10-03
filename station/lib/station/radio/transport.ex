defmodule Station.Radio.Transport do
  @moduledoc """
  Byte transport between `Station.Radio` and a modem. Incoming bytes reach
  the Radio process as `{:modem_bytes, data}`; a lost link as
  `{:modem_closed, reason}`.
  """
  @callback open(device :: term(), owner :: pid()) :: {:ok, term()} | {:error, term()}
  @callback write(handle :: term(), iodata()) :: :ok | {:error, term()}
  @callback close(handle :: term()) :: :ok
  @doc "Translates a transport-specific message into `{:modem_bytes, data}` / `{:modem_closed, r}` / :ignore."
  @callback translate(msg :: term(), handle :: term()) :: term()
end
