defmodule Station.Radio.FakeTransport do
  @moduledoc "In-process transport to a `Station.FakeModem` (tests, demos)."
  @behaviour Station.Radio.Transport

  @impl true
  def open(fake, owner) do
    Station.FakeModem.attach(fake, owner)
    {:ok, fake}
  end

  @impl true
  def write(fake, data), do: Station.FakeModem.host_bytes(fake, IO.iodata_to_binary(data))

  @impl true
  def close(_fake), do: :ok

  @impl true
  def translate({:fake_modem, data}, _fake), do: {:modem_bytes, data}
  def translate(_msg, _fake), do: :ignore
end
