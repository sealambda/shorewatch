// Setup's coverage map (spec 12.2): the station pin, draggable, over the
// estimated coverage layer that the station computes and serves as a PNG.
// Only the station's own files are loaded (ADR 0028).

import * as maplibregl from "maplibre-gl"
import { ViewHook } from "phoenix_live_view"
import { type Assets, palette, style } from "./map_hook"
import type { LngLat } from "./map_marks"

// Station.Coverage.layer: corners from the north-west, clockwise.
interface Layer {
  url: string | null
  corners: [LngLat, LngLat, LngLat, LngLat] | null
}

export class CoverageHook extends ViewHook {
  private map: maplibregl.Map | null = null

  override mounted(): void {
    const { station, layer } = this.el.dataset
    if (!station) throw new Error("coverage hook: data-station is required")
    const at: LngLat = JSON.parse(station)
    const assets: Assets = { basemap: this.el.dataset.basemap || null, glyphs: this.el.dataset.glyphs || null }
    const map = new maplibregl.Map({
      container: this.el,
      style: style(assets, palette()),
      center: at,
      zoom: 12,
      attributionControl: assets.basemap ? { compact: true } : false,
    })
    this.map = map
    map.addControl(new maplibregl.NavigationControl({ showCompass: false }), "top-right")
    map.addControl(new maplibregl.ScaleControl({ unit: "metric" }), "bottom-left")
    const pin = new maplibregl.Marker({ draggable: true }).setLngLat(at).addTo(map)
    // Recompute when the pin is dropped, not while it moves (spec 12.2).
    pin.on("dragend", () => {
      const { lat, lng } = pin.getLngLat()
      this.pushEvent("coverage_move", { lat, lon: lng })
    })
    this.handleEvent("coverage_layer", (l: Layer) => this.show(l))
    if (layer) this.show(JSON.parse(layer))
  }

  override destroyed(): void {
    this.map?.remove()
    this.map = null
  }

  private show(l: Layer): void {
    const map = this.map
    if (!map) return
    const apply = () => {
      if (map.getLayer("coverage")) map.removeLayer("coverage")
      if (map.getSource("coverage")) map.removeSource("coverage")
      if (!l.url || !l.corners) return
      map.addSource("coverage", { type: "image", url: l.url, coordinates: l.corners })
      // Under the place names, over the land and water.
      const before = map.getStyle().layers.find((x) => x.type === "symbol")?.id
      map.addLayer(
        { id: "coverage", type: "raster", source: "coverage", paint: { "raster-resampling": "nearest" } },
        before,
      )
    }
    if (map.isStyleLoaded()) apply()
    else map.once("load", apply)
  }
}
