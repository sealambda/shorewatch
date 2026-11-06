defmodule StationWeb.CoverageController do
  @moduledoc "Serves a cached coverage layer, a PNG named by its inputs (spec 12.2)."
  use StationWeb, :controller

  # `Station.Coverage.file/1` accepts only a 64-digit hex key inside the cache directory.
  # sobelow_skip ["Traversal.SendFile"]
  def show(conn, %{"key" => key}) do
    with path when is_binary(path) <- Station.Coverage.file(key),
         true <- File.regular?(path) do
      conn
      |> put_resp_content_type("image/png", nil)
      |> put_resp_header("cache-control", "public, max-age=31536000, immutable")
      |> send_file(200, path)
    else
      _ -> send_resp(conn, 404, "not found")
    end
  end
end
