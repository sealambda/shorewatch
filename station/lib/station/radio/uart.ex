defmodule Station.Radio.UART do
  @moduledoc """
  Serial transport over `circuits_uart`: the USB CDC modem (`/dev/ttyACM0`) or
  a twin pseudo-terminal. circuits_uart discards bytes that arrived before the
  port was opened, so the Radio always sends CONFIG + PING on open (ADR 0006).
  """
  @behaviour Station.Radio.Transport

  @impl true
  def open(device, _owner) do
    {:ok, pid} = Circuits.UART.start_link()

    case Circuits.UART.open(pid, device, speed: 115_200, active: true) do
      :ok ->
        {:ok, {pid, device}}

      {:error, reason} ->
        GenServer.stop(pid)
        {:error, reason}
    end
  end

  @impl true
  def write({pid, _}, data), do: Circuits.UART.write(pid, data)

  @impl true
  def close({pid, _}) do
    # Stopping the UART process below releases the port whether close worked or not.
    _ = Circuits.UART.close(pid)
    GenServer.stop(pid)
    :ok
  catch
    :exit, _ -> :ok
  end

  @impl true
  def translate({:circuits_uart, dev, data}, {_pid, dev}) when is_binary(data),
    do: {:modem_bytes, data}

  def translate({:circuits_uart, dev, {:error, reason}}, {_pid, dev}), do: {:modem_closed, reason}
  def translate(_msg, _handle), do: :ignore
end
