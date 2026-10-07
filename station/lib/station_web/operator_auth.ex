defmodule StationWeb.OperatorAuth do
  @moduledoc """
  Optional operator PIN (spec 14.4): viewing is open on the local Wi-Fi; when
  a 4–6 digit PIN is configured, alert actions and setup changes need an
  unlocked session. The session stores the operator's name (logged as the
  alert actor) and a fingerprint of the PIN, so changing the PIN locks every
  session.
  """
  import Phoenix.Component, only: [assign: 3]
  import Phoenix.LiveView, only: [put_flash: 3]

  def fingerprint(nil), do: nil

  def fingerprint(pin),
    do:
      :crypto.hash(:sha256, "station-pin:" <> pin)
      |> Base.encode16(case: :lower)
      |> binary_part(0, 16)

  def can_act?(session) do
    case Station.Config.operator_pin() do
      nil -> true
      :unavailable -> false
      pin -> session["operator_pin_fp"] == fingerprint(pin)
    end
  end

  def on_mount(:default, _params, session, socket) do
    socket =
      socket
      |> assign(:operator, session["operator_name"])
      |> assign(:operator_pin_fp, session["operator_pin_fp"])
      |> assign(:can_act, can_act?(session))
      |> assign(:pin_required, Station.Config.operator_pin() != nil)

    {:cont, socket}
  end

  @doc "Runs `fun` if the operator may act, else flashes an error."
  def guarded(socket, fun) do
    # Re-check against the current PIN on every action, so changing the PIN
    # locks sessions that are already open (spec 14.7).
    if can_act?(%{"operator_pin_fp" => socket.assigns[:operator_pin_fp]}) do
      fun.()
    else
      {:noreply,
       socket
       |> assign(:can_act, false)
       |> put_flash(:error, "Actions are locked: unlock with the operator PIN.")}
    end
  end

  @doc "Actor name recorded in the audit log."
  def actor(socket), do: socket.assigns[:operator] || "operator"
end
