defmodule StationWeb.SurveyController do
  @moduledoc """
  `GET /survey/export.csv?from=…&to=…&tag=…&all=1&max_fix_age_s=…` (spec 14.8,
  ADR 0041). Rider positions are personal data, so the download needs the
  operator PIN when one is set, and every download is logged.
  """
  use StationWeb, :controller

  alias Station.Survey
  alias StationWeb.OperatorAuth

  def export(conn, params) do
    if OperatorAuth.can_act?(get_session(conn)) do
      send_export(conn, params)
    else
      conn
      |> put_flash(:error, "Unlock with the operator PIN to export survey data.")
      |> redirect(to: ~p"/operator")
    end
  end

  # Streamed (ADR 0079): the headers go out with the first chunk, once the
  # spot's station point is known to exist.
  defp send_export(conn, params) do
    with {:ok, opts} <- export_opts(params),
         {:ok, {conn, rows}} <- Survey.reduce_csv(opts, conn, &send_chunk(&2, &1, opts)) do
      Station.Events.log(:survey_export, %{
        actor: get_session(conn, :operator_name) || "operator",
        rows: rows,
        options: Map.new(opts, fn {k, v} -> {k, to_string(v)} end)
      })

      conn
    else
      {:error, :no_station_position} ->
        conn
        |> put_status(422)
        |> text("The spot has no station point: upload one in Setup before exporting.")

      {:error, msg} ->
        conn |> put_status(400) |> text("Survey export: #{msg}")
    end
  end

  defp send_chunk(%{state: :chunked} = conn, data, _opts) do
    # A client that went away ends the request here.
    {:ok, conn} = chunk(conn, data)
    conn
  end

  # p10: allow R1 -- one re-dispatch, once the chunked response has started (ADR 0075).
  defp send_chunk(conn, data, opts) do
    conn
    |> put_resp_content_type("text/csv")
    |> put_resp_header("content-disposition", ~s(attachment; filename="#{filename(opts)}"))
    |> send_chunked(200)
    |> send_chunk(data, opts)
  end

  defp export_opts(params) do
    with {:ok, from} <- Survey.parse_time(params["from"]),
         {:ok, to} <- Survey.parse_time(params["to"]),
         {:ok, from, to} <- Survey.range(from, to),
         {:ok, tag} <- optional(params["tag"], &Survey.parse_tag/1),
         {:ok, max_age} <- optional(params["max_fix_age_s"], &parse_age/1) do
      opts =
        [
          from: from,
          to: to,
          tag: tag,
          max_fix_age_s: max_age,
          all_frames: params["all"] in ~w(1 true on)
        ]
        |> Enum.reject(fn {_, v} -> v in [nil, false] end)

      {:ok, opts}
    end
  end

  defp optional(v, _parse) when v in [nil, ""], do: {:ok, nil}
  defp optional(v, parse), do: parse.(v)

  defp parse_age(s) do
    case Integer.parse(String.trim(s)) do
      {n, ""} when n in 0..255 -> {:ok, n}
      _ -> {:error, "max_fix_age_s must be 0–255"}
    end
  end

  defp filename(opts) do
    stamp = fn t -> Calendar.strftime(t, "%Y%m%dT%H%M") end
    from = if t = opts[:from], do: "-" <> stamp.(t), else: ""

    tag =
      if id = opts[:tag],
        do: "-" <> String.pad_leading(Integer.to_string(id, 16), 6, "0"),
        else: ""

    "survey#{tag}#{from}.csv"
  end
end
