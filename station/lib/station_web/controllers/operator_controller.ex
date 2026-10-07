defmodule StationWeb.OperatorController do
  use StationWeb, :controller

  alias StationWeb.OperatorAuth

  def new(conn, _params) do
    render(conn, :new,
      pin_required: Station.Config.operator_pin() != nil,
      name: get_session(conn, :operator_name) || "",
      error: nil
    )
  end

  def create(conn, %{"operator" => params}) do
    name = params |> Map.get("name", "") |> String.trim() |> String.slice(0, 40)
    pin = Station.Config.operator_pin()

    cond do
      name == "" ->
        render(conn, :new, pin_required: pin != nil, name: name, error: "Enter your name")

      pin == :unavailable ->
        render(conn, :new,
          pin_required: true,
          name: name,
          error: "The PIN cannot be checked right now (database error). Try again."
        )

      pin != nil and Map.get(params, "pin") != pin ->
        Station.Events.log(:operator_pin_failed, %{name: name})
        render(conn, :new, pin_required: true, name: name, error: "Wrong PIN")

      true ->
        conn
        |> put_session(:operator_name, name)
        |> put_session(:operator_pin_fp, OperatorAuth.fingerprint(pin))
        |> put_flash(:info, "Operator: #{name}")
        |> redirect(to: ~p"/")
    end
  end

  def delete(conn, _params) do
    conn
    |> delete_session(:operator_name)
    |> delete_session(:operator_pin_fp)
    |> redirect(to: ~p"/")
  end
end
