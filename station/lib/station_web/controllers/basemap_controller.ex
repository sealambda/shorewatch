defmodule StationWeb.BasemapController do
  @moduledoc """
  Serves the local PMTiles basemap (`priv/basemap/spot.pmtiles`) with
  HTTP Range support, which the pmtiles client needs, and the glyphs and
  sprites next to it under `/basemap/assets/` (ADR 0028). Every
  file is optional and produced at build time by `scripts/fetch_basemap.sh`;
  nothing is fetched at runtime.
  """
  use StationWeb, :controller

  @types %{
    ".pbf" => "application/x-protobuf",
    ".json" => "application/json",
    ".png" => "image/png"
  }

  def path,
    do:
      Application.get_env(:station, :basemap_path) ||
        Application.app_dir(:station, "priv/basemap/spot.pmtiles")

  def available?, do: File.regular?(path())

  @doc "URLs of the map assets that exist, `nil` for the missing ones."
  def assets do
    dir = Path.dirname(path())
    url = fn rel, present? -> if present?, do: "/basemap/assets/" <> rel end

    %{
      basemap: if(available?(), do: "/basemap/spot.pmtiles"),
      glyphs: url.("fonts", File.dir?(Path.join(dir, "fonts/Noto Sans Regular"))),
      sprite: url.("sprites/dark", File.regular?(Path.join(dir, "sprites/dark.json")))
    }
  end

  # `Path.safe_relative/1` confines the file to the basemap directory, and the
  # content type comes from @types.
  # sobelow_skip ["Traversal.SendFile", "XSS.ContentType"]
  def asset(conn, %{"path" => parts}) do
    with {:ok, rel} <- Path.safe_relative(Path.join(parts)),
         type when is_binary(type) <- @types[Path.extname(rel)],
         file = Path.join(Path.dirname(path()), rel),
         true <- File.regular?(file) do
      conn
      |> put_resp_content_type(type, nil)
      |> put_resp_header("cache-control", "public, max-age=86400")
      |> send_file(200, file)
    else
      _ -> send_resp(conn, 404, "not found")
    end
  end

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
      # Read-only: the data is already in hand, so a failed close loses nothing.
      _ = :file.close(fd)

      conn
      |> put_resp_header("accept-ranges", "bytes")
      |> put_resp_header("content-range", "bytes #{first}-#{last}/#{size}")
      |> put_resp_content_type("application/octet-stream")
      |> send_resp(206, data)
    else
      _ -> conn |> put_resp_header("content-range", "bytes */#{size}") |> send_resp(416, "")
    end
  end

  # The path is the configured basemap, never a request parameter.
  # sobelow_skip ["Traversal.SendFile"]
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
