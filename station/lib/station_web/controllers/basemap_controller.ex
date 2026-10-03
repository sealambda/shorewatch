defmodule StationWeb.BasemapController do
  @moduledoc """
  Serves the local PMTiles basemap (`priv/static/basemap/spot.pmtiles`) with
  HTTP Range support, which the pmtiles client needs. The file is optional and
  produced at build time by `scripts/fetch_basemap.sh`; nothing is fetched at
  runtime.
  """
  use StationWeb, :controller

  def path,
    do:
      Application.get_env(:station, :basemap_path) ||
        Application.app_dir(:station, "priv/static/basemap/spot.pmtiles")

  def available?, do: File.regular?(path())

  def show(conn, _params) do
    case File.stat(path()) do
      {:ok, %{size: size}} -> serve(conn, size, get_req_header(conn, "range"))
      _ -> send_resp(conn, 404, "no basemap")
    end
  end

  defp serve(conn, size, ["bytes=" <> spec | _]) do
    with [a, b] <- String.split(spec, "-", parts: 2),
         {first, last} <- range(a, b, size),
         true <- first <= last and last < size do
      {:ok, fd} = :file.open(path(), [:read, :binary, :raw])
      {:ok, data} = :file.pread(fd, first, last - first + 1)
      :file.close(fd)

      conn
      |> put_resp_header("accept-ranges", "bytes")
      |> put_resp_header("content-range", "bytes #{first}-#{last}/#{size}")
      |> put_resp_content_type("application/octet-stream")
      |> send_resp(206, data)
    else
      _ -> conn |> put_resp_header("content-range", "bytes */#{size}") |> send_resp(416, "")
    end
  end

  defp serve(conn, _size, _) do
    conn
    |> put_resp_header("accept-ranges", "bytes")
    |> put_resp_content_type("application/octet-stream")
    |> send_file(200, path())
  end

  defp range("", suffix, size), do: {max(size - String.to_integer(suffix), 0), size - 1}
  defp range(a, "", size), do: {String.to_integer(a), size - 1}
  defp range(a, b, size), do: {String.to_integer(a), min(String.to_integer(b), size - 1)}
end
