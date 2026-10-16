// Live map (spec 14.4, ADR 0074). MapLibre GL, pmtiles and the Protomaps style are
// bundled by esbuild; the only files ever loaded are the local basemap assets
// under /basemap (ADR 0028), and the map still works (plain land + spot water)
// without any of them.

import { type Flavor, namedFlavor, layers as protomapsLayers } from "@protomaps/basemaps"
import type { Feature, FeatureCollection, Geometry, LineString, Point, Polygon } from "geojson"
import * as maplibregl from "maplibre-gl"
import { ViewHook } from "phoenix_live_view"
import { Protocol } from "pmtiles"
import "maplibre-gl/dist/maplibre-gl.css"

// Payloads from the server. JSON.parse and handleEvent hand them over untyped;
// these types mirror the Elixir that builds them.
type LngLat = [number, number]

// StationWeb.Present.spot_for_map/1.
interface Spot {
  center: LngLat
  zoom: number
  features: FeatureCollection
}

// StationWeb.Present.marks/0: SVG path data by name, and the shape per level.
interface Marks {
  shapes: Record<string, string>
  glyphs: Record<string, string>
  levels: Record<string, string>
}

// StationWeb.BasemapController.assets/0: URL paths, nil when not installed.
interface Assets {
  basemap: string | null
  glyphs: string | null
}

// StationWeb.Present.tag_vm/5. `drift` is `drifting? && drift(track)`: false,
// nil or the arrow. A tag without a fix has neither lat nor lon. A stale tag
// carries its real silence as `ago`, and a searched one where to look
// (ADR 0091): the line it rode on to, if still riding, and the drift circle.
type TagVM = {
  id: number
  name: string
  level: string
  glyph: string | null
  heading: number | null
  pulse: boolean
  rescue: boolean
  tail: LngLat[]
  drift: { to: LngLat; bearing: number } | false | null
  stale: boolean
  ago: string | false
  search: { riding: { to: LngLat; m: number } | null; drift: { at: LngLat; r: number } } | false | null
  // The relayer's last position when the newest frame came inside a RELAY (spec 14.9).
  via: { at: LngLat; name: string } | null
} & ({ lat: number; lon: number } | { lat: null; lon: null })

// StationWeb.MapLive push_event/3 payloads.
interface TagsEvent {
  tags: TagVM[]
  replace?: boolean
}
interface SelectEvent {
  id: number | null
  fly?: boolean
}
interface TrackEvent {
  id: number
  coords: LngLat[]
}

let protocolAdded = false

// The worker is bundled separately (config :esbuild, :maplibre_worker) and
// served locally; MapLibre's default URL points at a file esbuild never emits.
maplibregl.setWorkerUrl("/assets/js/maplibre-gl-worker.js")

const RANK = { idle: 0, ok: 1, info: 2, watch: 3, alert: 4, sos: 5 }
type Level = keyof typeof RANK
const isLevel = (l: string | undefined): l is Level => l !== undefined && Object.hasOwn(RANK, l)
const SIZE: Record<Level, number> = { idle: 16, ok: 22, info: 24, watch: 32, alert: 32, sos: 36 }
const FONT = '"Atkinson Hyperlegible Next", system-ui, sans-serif'
const SHADOW = "rgba(15, 34, 51, 0.35)"

interface Palette {
  ink: string
  ink2: string
  muted: string
  paper: string
  water: string
  land: string
  help: string
  route: string
  fill: Record<Level, string>
  on: Record<Level, string>
  line: Record<Level, string>
}

// Colours live in app.css only; read them from its custom properties.
function palette(): Palette {
  const css = getComputedStyle(document.documentElement)
  const c = (name: string) => css.getPropertyValue(`--color-${name}`).trim()
  const ink = c("ink")
  const muted = c("muted")
  const paper = c("paper")
  const fill = {
    idle: paper,
    ok: ink,
    info: c("lvl-info"),
    watch: c("lvl-watch"),
    alert: c("lvl-alert"),
    sos: c("lvl-sos"),
  }
  return {
    ink,
    ink2: c("ink-2"),
    muted,
    paper,
    water: c("water"),
    land: c("land"),
    help: c("help"),
    route: c("route"),
    fill,
    // What reads on each fill: glyphs, the SOS letters.
    on: { idle: muted, ok: paper, info: paper, watch: ink, alert: ink, sos: paper },
    // Tails and tracks: yellow vanishes on light water, so WATCH stays ink.
    line: { idle: muted, ok: ink, info: ink, watch: ink, alert: fill.alert, sos: fill.sos },
  }
}

// Protomaps light flavour retinted for sunlight: sea-glass water, pale land and
// quiet vegetation, so riders are the strongest marks on the map.
function flavor(p: Palette): Flavor {
  // Pale sand throughout; vegetation only a shade apart.
  const quiet = "#e4e3d2"
  const light = namedFlavor("light")
  return {
    ...light,
    background: p.land,
    earth: p.land,
    water: p.water,
    park_a: quiet,
    park_b: quiet,
    wood_a: quiet,
    wood_b: quiet,
    scrub_a: quiet,
    scrub_b: quiet,
    beach: "#f1eadb",
    sand: "#efe8d8",
    buildings: "#dcd4c4",
    pedestrian: p.land,
    school: p.land,
    hospital: p.land,
    industrial: "#e6e0d3",
    military: p.land,
    zoo: quiet,
    aerodrome: p.land,
    landcover: {
      ...light.landcover,
      forest: quiet,
      grassland: quiet,
      farmland: "#e8e5d4",
      scrub: quiet,
      barren: p.land,
      urban_area: "#e8e2d5",
      glacier: "#ffffff",
    },
  }
}

function style({ basemap, glyphs }: Assets, p: Palette): maplibregl.StyleSpecification {
  const origin = location.origin
  const s: maplibregl.StyleSpecification = {
    version: 8,
    sources: {},
    layers: [{ id: "background", type: "background", paint: { "background-color": p.land } }],
    ...(glyphs ? { glyphs: `${origin}${glyphs}/{fontstack}/{range}.pbf` } : {}),
  }
  if (basemap) {
    if (!protocolAdded) {
      maplibregl.addProtocol("pmtiles", new Protocol().tile)
      protocolAdded = true
    }
    s.sources.basemap = {
      type: "vector",
      url: `pmtiles://${origin}${basemap}`,
      attribution: "© OpenStreetMap contributors, Protomaps",
    }
    // Only riders should catch the eye: no points of interest, shields or
    // one-way arrows (they also need sprites). Town names keep their text.
    // No boundaries: across the water they read as routes (ADR 0086).
    s.layers = protomapsLayers("basemap", flavor(p), { lang: "it" })
      .filter((l) => !l.id.startsWith("boundaries"))
      .filter((l) => glyphs || l.type !== "symbol")
      .filter((l) => l.id === "places_locality" || !(l.type === "symbol" && l.layout?.["icon-image"]))
      .map((l) => {
        if (l.id !== "places_locality" || l.type !== "symbol" || !l.layout) return l
        const { "icon-image": _, ...layout } = l.layout
        return { ...l, layout }
      })
  }
  return s
}

// Marker images are drawn on demand from the server's shapes and glyphs
// (StationWeb.Present.marks/0), so the map and the lists share one icon set.
// Ids: "m:<level>:<glyph>" ("m:ok:moving", "m:ok:still"), "rescue", "station".
function drawImage(id: string, marks: Marks, p: Palette): { image: ImageData; ratio: number } | null {
  const ratio = Math.max(2, Math.ceil(window.devicePixelRatio || 1))
  const [kind, level, glyph, hollow] = id.split(":")
  let size: number | undefined
  if (kind === "m") size = isLevel(level) ? SIZE[level] : undefined
  else if (kind === "rescue") size = 18
  else if (kind === "station") size = 28
  else if (kind === "arrow") size = 16
  else if (kind === "place") size = 20
  if (!size) return null

  const pad = 4
  const px = Math.ceil((size + 2 * pad) * ratio)
  const canvas = document.createElement("canvas")
  canvas.width = canvas.height = px
  const ctx = canvas.getContext("2d")
  if (!ctx) return null
  ctx.scale(ratio, ratio)
  ctx.translate(pad, pad)
  ctx.lineJoin = "round"
  ctx.lineCap = "round"
  ctx.shadowColor = SHADOW
  ctx.shadowBlur = 3 * ratio
  ctx.shadowOffsetY = 1 * ratio

  const stroked = (d: string | undefined, color: string, width: number) => {
    if (d === undefined) return
    ctx.shadowColor = "transparent"
    ctx.strokeStyle = color
    ctx.lineWidth = width
    ctx.stroke(new Path2D(d))
  }

  if (kind === "m" && isLevel(level)) {
    const k = size / 32
    ctx.scale(k, k)
    const shape = level === "ok" ? (glyph === "moving" ? "chevron" : "dot") : marks.levels[level]
    const d = shape === undefined ? undefined : marks.shapes[shape]
    if (d === undefined) return null
    const path = new Path2D(d)
    // A stale rider without an alert is hollow: unheard, not a level (ADR 0091).
    const empty = level === "ok" && hollow === "hollow"
    ctx.fillStyle = empty ? p.paper : p.fill[level]
    ctx.fill(path)
    ctx.shadowColor = "transparent"
    ctx.lineWidth = level === "idle" ? 3 : empty ? 2.5 : 2
    ctx.strokeStyle = level === "ok" && !empty ? p.paper : level === "idle" ? p.muted : p.ink
    ctx.stroke(path)
    const g = glyph === undefined ? undefined : marks.glyphs[glyph]
    if (glyph === "sos") {
      ctx.fillStyle = p.on.sos
      ctx.font = `800 9.5px ${FONT}`
      ctx.textAlign = "center"
      ctx.fillText("SOS", 16, 19.4)
    } else if (g && level !== "ok" && level !== "idle") {
      // Same placement as LiveCommon.level_mark/1.
      const [tx, ty, s]: [number, number, number] =
        level === "watch" ? [10.25, 13.25, 0.48] : level === "alert" ? [9.5, 9.5, 0.54] : [8.8, 8.8, 0.6]
      ctx.translate(tx, ty)
      ctx.scale(s, s)
      stroked(g, p.on[level], 2.75)
    }
  } else if (kind === "rescue") {
    // A lifebuoy on a white disc: help is on its way.
    ctx.beginPath()
    ctx.arc(9, 9, 8, 0, 2 * Math.PI)
    ctx.fillStyle = p.paper
    ctx.fill()
    stroked("M9 1a8 8 0 1 0 0 16a8 8 0 1 0 0-16z", p.help, 1.8)
    ctx.translate(1.5, 1.5)
    ctx.scale(15 / 24, 15 / 24)
    stroked(marks.glyphs.lifebuoy, p.help, 2.6)
  } else if (kind === "place") {
    // A shore place: its glyph on a white disc; ferry piers in route magenta.
    const color = level === "ferry_pier" ? p.route : p.ink2
    const g = marks.glyphs[level === "marina" ? "anchor" : level === "slipway" ? "slipway" : "ferry"]
    ctx.beginPath()
    ctx.arc(10, 10, 9.5, 0, 2 * Math.PI)
    ctx.fillStyle = p.paper
    ctx.fill()
    stroked("M10 .75a9.25 9.25 0 1 0 0 18.5a9.25 9.25 0 1 0 0-18.5z", color, 1.5)
    ctx.translate(3, 3)
    ctx.scale(14 / 24, 14 / 24)
    stroked(g, color, 2.6)
  } else if (kind === "arrow") {
    // Drift arrowhead, pointing up; the layer turns it to the drift bearing.
    const d = "M8 1 15 15 8 11.5 1 15z"
    ctx.fillStyle = p.ink
    ctx.fill(new Path2D(d))
    stroked(d, p.paper, 1.5)
  } else {
    // The station: the lifeguard tower.
    const d = "M6 1h16a5 5 0 0 1 5 5v16a5 5 0 0 1-5 5H6a5 5 0 0 1-5-5V6a5 5 0 0 1 5-5z"
    ctx.fillStyle = p.ink
    ctx.fill(new Path2D(d))
    stroked(d, p.paper, 2)
    ctx.translate(4, 4)
    ctx.scale(20 / 24, 20 / 24)
    stroked(marks.glyphs.tower, p.paper, 2.2)
  }
  return { image: ctx.getImageData(0, 0, px, px), ratio }
}

// A circle of `r` metres around `at` as a ring, first point due north.
// ponytail: equirectangular, fine at the few kilometres a search reaches.
function circle([lon, lat]: LngLat, r: number): LngLat[] {
  const dLat = r / 111_320
  const dLon = dLat / Math.cos((lat * Math.PI) / 180)
  return Array.from({ length: 49 }, (_, i) => {
    const a = (i / 48) * 2 * Math.PI
    return [lon + dLon * Math.sin(a), lat + dLat * Math.cos(a)] as LngLat
  })
}

const distance = (m: number) => (m < 1000 ? `${Math.round(m)} m` : `${(m / 1000).toFixed(1)} km`)

const emptyFC = <G extends Geometry>(): FeatureCollection<G> => ({ type: "FeatureCollection", features: [] })
const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches

// Names go ahead of the rider, on the side away from its tail: the feature's
// "side" is n/e/s/w from its heading, "!" for the larger marks.
type Anchor = "left" | "right" | "top" | "bottom"
const ORDER: Record<"e" | "w" | "n" | "s", Anchor[]> = {
  e: ["left", "top", "bottom", "right"],
  w: ["right", "top", "bottom", "left"],
  n: ["bottom", "left", "right", "top"],
  s: ["top", "left", "right", "bottom"],
}
const OFFSET: Record<Anchor, LngLat> = { left: [1, 0], right: [-1, 0], top: [0, 1], bottom: [0, -1] }
const anchorOffsets = (side: keyof typeof ORDER, d: number): maplibregl.ExpressionSpecification => [
  "literal",
  ORDER[side].flatMap((a) => [a, OFFSET[a].map((v) => v * d)]),
]

// Map layers, added in this order on load: it is their drawing order (bottom first).

// The spot: water (only without a basemap), launch zones and range rings,
// under the basemap's labels so place names stay readable.
function addSpotLayers(map: maplibregl.Map, spot: Spot, assets: Assets, p: Palette): void {
  const labels = map.getStyle().layers.find((l) => l.type === "symbol")
  const under = (layer: maplibregl.LayerSpecification) => map.addLayer(layer, labels?.id)
  map.addSource("spot", { type: "geojson", data: spot.features })
  // The basemap already shows the water; draw the spot's own only without it.
  if (!assets.basemap)
    under({
      id: "spot-water",
      type: "fill",
      source: "spot",
      filter: ["==", ["get", "role"], "water"],
      paint: { "fill-color": p.water },
    })
  under({
    id: "spot-zones",
    type: "fill",
    source: "spot",
    filter: ["==", ["get", "role"], "launch_zone"],
    paint: { "fill-color": p.ink, "fill-opacity": 0.06 },
  })
  under({
    id: "spot-zones-outline",
    type: "line",
    source: "spot",
    filter: ["==", ["get", "role"], "launch_zone"],
    paint: { "line-color": p.ink, "line-width": 1.5, "line-opacity": 0.55, "line-dasharray": [2, 2] },
  })
  under({
    id: "rings",
    type: "line",
    source: "spot",
    filter: ["==", ["get", "role"], "ring"],
    paint: { "line-color": p.ink, "line-width": 1, "line-opacity": 0.3, "line-dasharray": [4, 3] },
  })
}

const SHORE_ROLES = ["marina", "slipway", "ferry_pier"]

// What a RIB crew or the beach acts on (ADR 0086): ferry routes from the
// basemap, and the spot's marinas, slipways and ferry piers. All of it sits
// under the riders, and its names give way to theirs.
function addShoreLayers(map: maplibregl.Map, assets: Assets, p: Palette): void {
  const labels = map.getStyle().layers.find((l) => l.type === "symbol")
  if (assets.basemap) {
    map.addLayer(
      {
        id: "ferry",
        type: "line",
        source: "basemap",
        "source-layer": "roads",
        filter: ["==", ["get", "kind"], "ferry"],
        layout: { "line-cap": "round" },
        paint: {
          "line-color": p.route,
          "line-width": ["interpolate", ["linear"], ["zoom"], 11, 1, 15, 2],
          "line-dasharray": [4, 2],
          "line-opacity": 0.65,
        },
      },
      labels?.id,
    )
    if (assets.glyphs)
      map.addLayer({
        id: "ferry-labels",
        type: "symbol",
        source: "basemap",
        "source-layer": "roads",
        filter: ["==", ["get", "kind"], "ferry"],
        minzoom: 14,
        layout: {
          "text-field": ["get", "name"],
          "text-font": ["Noto Sans Italic"],
          "text-size": 11,
          "symbol-placement": "line",
          "symbol-spacing": 700,
        },
        paint: { "text-color": p.route, ...halo(p) },
      })
  }
  map.addLayer({
    id: "places",
    type: "symbol",
    source: "spot",
    filter: ["in", ["get", "role"], ["literal", SHORE_ROLES]],
    layout: {
      "icon-image": ["concat", "place:", ["get", "role"]],
      "icon-allow-overlap": true,
      "icon-ignore-placement": true,
      ...(assets.glyphs
        ? {
            "text-field": ["step", ["zoom"], "", 14, ["coalesce", ["get", "name"], ""]],
            "text-font": ["Noto Sans Italic"],
            "text-size": 11,
            "text-optional": true,
            "text-variable-anchor": ["left", "right", "top", "bottom"],
            "text-radial-offset": 1.1,
          }
        : {}),
    },
    paint: assets.glyphs ? { "text-color": p.ink2, ...halo(p) } : {},
  })
}

// Tails, the drift arrow's line and the selected rider's track.
function addTrackLayers(map: maplibregl.Map, p: Palette): void {
  map.addSource("tails", { type: "geojson", data: emptyFC() })
  map.addLayer({
    id: "tails",
    type: "line",
    source: "tails",
    layout: { "line-cap": "round", "line-join": "round" },
    paint: { "line-color": ["get", "color"], "line-width": 3, "line-opacity": ["get", "o"] },
  })

  // Drift: where the last drift window's drift would take the rider next.
  map.addSource("drift", { type: "geojson", data: emptyFC() })
  map.addLayer({
    id: "drift",
    type: "line",
    source: "drift",
    filter: ["==", ["geometry-type"], "LineString"],
    layout: { "line-cap": "round" },
    paint: { "line-color": p.ink, "line-width": 2.5, "line-dasharray": [1.5, 1.5], "line-opacity": 0.9 },
  })

  // Where to look for a silent tag (ADR 0091): the drift circle, and the
  // dotted line it would have ridden. Ink, never a level colour.
  map.addSource("search", { type: "geojson", data: emptyFC() })
  map.addLayer({
    id: "search-area",
    type: "fill",
    source: "search",
    filter: ["==", ["geometry-type"], "Polygon"],
    paint: { "fill-color": p.ink, "fill-opacity": 0.05 },
  })
  map.addLayer({
    id: "search-area-line",
    type: "line",
    source: "search",
    filter: ["==", ["geometry-type"], "Polygon"],
    paint: { "line-color": p.ink, "line-width": 1.5, "line-opacity": 0.6 },
  })
  map.addLayer({
    id: "search-path",
    type: "line",
    source: "search",
    filter: ["==", ["geometry-type"], "LineString"],
    layout: { "line-cap": "round" },
    paint: { "line-color": p.ink, "line-width": 2.5, "line-dasharray": [0.1, 2], "line-opacity": 0.8 },
  })
  map.addLayer({
    id: "search-end",
    type: "circle",
    source: "search",
    filter: ["==", ["get", "dot"], true],
    paint: { "circle-radius": 5, "circle-color": p.paper, "circle-stroke-color": p.ink, "circle-stroke-width": 2 },
  })

  map.addSource("track", { type: "geojson", data: emptyFC() })
  map.addLayer({
    id: "track-casing",
    type: "line",
    source: "track",
    layout: { "line-cap": "round", "line-join": "round" },
    paint: { "line-color": p.paper, "line-width": 7, "line-opacity": 0.85 },
  })
  map.addLayer({
    id: "track",
    type: "line",
    source: "track",
    layout: { "line-cap": "round", "line-join": "round" },
    paint: { "line-color": ["get", "color"], "line-width": 3.5 },
  })
}

// The pulse under alerting markers, the station and the drift arrow's head.
function addMarkerUnderlays(map: maplibregl.Map): void {
  map.addSource("tags", { type: "geojson", data: emptyFC() })
  map.addLayer({
    id: "pulse",
    type: "circle",
    source: "tags",
    filter: ["==", ["get", "pulse"], true],
    paint: {
      "circle-color": ["get", "fill"],
      "circle-radius": 22,
      "circle-opacity": 0.25,
      "circle-stroke-color": ["get", "fill"],
      "circle-stroke-width": 2,
      "circle-stroke-opacity": 0.8,
    },
  })

  map.addLayer({
    id: "station",
    type: "symbol",
    source: "spot",
    filter: ["==", ["get", "role"], "station"],
    layout: { "icon-image": "station", "icon-allow-overlap": true, "icon-ignore-placement": true },
  })

  map.addLayer({
    id: "drift-head",
    type: "symbol",
    source: "drift",
    filter: ["==", ["geometry-type"], "Point"],
    layout: {
      "icon-image": "arrow",
      "icon-rotate": ["get", "bearing"],
      "icon-rotation-alignment": "map",
      "icon-allow-overlap": true,
      "icon-ignore-placement": true,
    },
  })
}

const halo = (p: Palette) => ({ "text-halo-color": p.paper, "text-halo-width": 2.5 })

// Ring distances, spot names and search labels; only with glyphs.
function addLabelLayers(map: maplibregl.Map, p: Palette): void {
  map.addLayer({
    id: "search-labels",
    type: "symbol",
    source: "search",
    filter: ["has", "label"],
    layout: {
      "text-field": ["get", "label"],
      "text-font": ["Noto Sans Italic"],
      "text-size": 12,
      "text-variable-anchor": ["top", "bottom", "left", "right"],
      "text-radial-offset": 0.9,
    },
    paint: { "text-color": p.ink2, ...halo(p) },
  })
  // Ring distances along the rings, sparse and quiet; this layer sits
  // below the riders, so a ring label gives way to any rider or name.
  map.addLayer({
    id: "ring-labels",
    type: "symbol",
    source: "spot",
    filter: ["==", ["get", "role"], "ring"],
    layout: {
      "text-field": ["get", "name"],
      "text-font": ["Noto Sans Italic"],
      "text-size": 11,
      "symbol-placement": "line",
      "symbol-spacing": 900,
      "text-keep-upright": true,
    },
    paint: { "text-color": p.muted, ...halo(p) },
  })
  map.addLayer({
    id: "spot-labels",
    type: "symbol",
    source: "spot",
    filter: ["in", ["get", "role"], ["literal", ["station", "launch_zone"]]],
    layout: {
      "text-field": ["get", "name"],
      "text-font": ["Noto Sans Italic"],
      "text-size": 12,
      "text-variable-anchor": ["top", "bottom", "left", "right"],
      "text-radial-offset": 1.5,
    },
    paint: { "text-color": p.ink2, ...halo(p) },
  })
}

// Rider markers and names, and the rescue badge.
function addTagLayers(map: maplibregl.Map, p: Palette, text: boolean): void {
  // Markers always show; names give way to other markers and names. The
  // top layer is placed first: SOS, then other levels, then calm riders.
  const urgent: maplibregl.ExpressionSpecification = [">=", ["get", "rank"], RANK.watch]
  const anchors: maplibregl.ExpressionSpecification = [
    "match",
    ["get", "side"],
    "e",
    anchorOffsets("e", 1.1),
    "e!",
    anchorOffsets("e", 1.5),
    "w",
    anchorOffsets("w", 1.1),
    "w!",
    anchorOffsets("w", 1.5),
    "n",
    anchorOffsets("n", 1.1),
    "n!",
    anchorOffsets("n", 1.5),
    "s",
    anchorOffsets("s", 1.1),
    "s!",
    anchorOffsets("s", 1.5),
    anchorOffsets("e", 1.1),
  ]
  const tagLayer = (id: string, filter: maplibregl.FilterSpecification): maplibregl.SymbolLayerSpecification => ({
    id,
    type: "symbol",
    source: "tags",
    filter,
    layout: {
      "icon-image": ["get", "icon"],
      "icon-rotate": ["get", "heading"],
      "icon-rotation-alignment": "map",
      "icon-allow-overlap": true,
      "symbol-sort-key": ["get", "rank"],
      ...(text
        ? {
            "text-field": ["get", "name"],
            "text-font": ["Noto Sans Medium"],
            "text-size": ["case", urgent, 14, 12],
            "text-optional": true,
            "text-justify": "auto",
            "text-variable-anchor-offset": anchors,
          }
        : {}),
    },
    paint: {
      "icon-opacity": ["case", ["get", "dim"], 0.3, 1],
      ...(text ? { "text-color": p.ink, ...halo(p), "text-opacity": ["case", ["get", "dim"], 0.35, 1] } : {}),
    },
  })
  map.addLayer(tagLayer("tags-calm", ["<=", ["get", "rank"], RANK.ok]))
  map.addLayer(tagLayer("tags-level", ["all", [">", ["get", "rank"], RANK.ok], ["<", ["get", "rank"], RANK.sos]]))
  map.addLayer(tagLayer("tags-sos", ["==", ["get", "rank"], RANK.sos]))
  map.addLayer({
    id: "rescue",
    type: "symbol",
    source: "tags",
    filter: ["==", ["get", "rescue"], true],
    layout: { "icon-image": "rescue", "icon-allow-overlap": true, "icon-ignore-placement": true },
    paint: { "icon-translate": [13, -13] },
  })
}

// Frame riders (spec 14.4): back to everyone after panning away.
function frameControl(onClick: () => void): maplibregl.IControl {
  const div = document.createElement("div")
  div.className = "maplibregl-ctrl maplibregl-ctrl-group"
  const b = document.createElement("button")
  b.type = "button"
  b.title = "Frame all riders"
  b.setAttribute("aria-label", "Frame all riders")
  b.innerHTML =
    '<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="margin:auto"><path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5M12 10.5v3M10.5 12h3"/></svg>'
  b.addEventListener("click", onClick)
  div.append(b)
  return { onAdd: () => div, onRemove: () => div.remove() }
}

export class MapHook extends ViewHook {
  private map: maplibregl.Map | null = null
  private marks: Marks | null = null
  private p: Palette | null = null
  private tags = new Map<number, TagVM>()
  private selected: number | null = null
  private track: TrackEvent | null = null
  private framed = false
  private ready = false
  private raf: number | null = null

  override mounted(): void {
    const { spot: spotJson, marks: marksJson } = this.el.dataset
    if (!spotJson || !marksJson) throw new Error("map hook: data-spot and data-marks are required")
    const spot: Spot = JSON.parse(spotJson)
    this.marks = JSON.parse(marksJson)
    const assets: Assets = { basemap: this.el.dataset.basemap || null, glyphs: this.el.dataset.glyphs || null }
    this.p = palette()

    this.handleEvent("tags", ({ tags, replace }: TagsEvent) => {
      if (replace) this.tags.clear()
      for (const t of tags) this.tags.set(t.id, t)
      this.render()
    })
    this.handleEvent("select", ({ id, fly }: SelectEvent) => {
      this.selected = id
      if (id == null) this.track = null
      const t = id == null ? undefined : this.tags.get(id)
      if (fly && t && t.lat != null && this.map) {
        this.map.flyTo({ center: [t.lon, t.lat], zoom: Math.max(this.map.getZoom(), 14.5) })
      }
      this.render()
    })
    this.handleEvent("track", ({ id, coords }: TrackEvent) => {
      if (id === this.selected) this.track = { id, coords }
      this.render()
    })

    // The SOS letters are drawn into canvases: wait for the face, briefly.
    const font = document.fonts ? document.fonts.load(`800 10px ${FONT}`) : Promise.resolve()
    Promise.race([font, new Promise((r) => setTimeout(r, 1500))]).finally(() => this.init(spot, assets))
  }

  private init(spot: Spot, assets: Assets): void {
    const { p, marks } = this
    if (!this.el.isConnected || !p || !marks) return
    const map = new maplibregl.Map({
      container: this.el,
      style: style(assets, p),
      center: spot.center,
      zoom: spot.zoom || 13,
      attributionControl: assets.basemap ? { compact: true } : false,
      // Tags update several times a second; fading names in on each update
      // leaves them half-drawn.
      fadeDuration: 0,
    })
    this.map = map
    map.addControl(new maplibregl.NavigationControl({ showCompass: true }), "top-right")
    map.addControl(
      frameControl(() => this.frame(400)),
      "top-right",
    )
    map.addControl(new maplibregl.ScaleControl({ unit: "metric" }), "bottom-left")
    map.setMissingStyleImageResolver((id) => {
      const img = drawImage(id, marks, p)
      if (img && !map.hasImage(id)) map.addImage(id, img.image, { pixelRatio: img.ratio })
    })

    map.on("load", () => {
      const text = !!assets.glyphs
      addSpotLayers(map, spot, assets, p)
      addShoreLayers(map, assets, p)
      addTrackLayers(map, p)
      addMarkerUnderlays(map)
      if (text) addLabelLayers(map, p)
      addTagLayers(map, p, text)
      this.bindTagHandlers(map)
      this.ready = true
      this.render()
      this.pushEvent("map_ready", {})
    })
  }

  // A tap on a rider selects it; a tap on open water closes the drawer.
  private bindTagHandlers(map: maplibregl.Map): void {
    const tagLayers = ["tags-calm", "tags-level", "tags-sos"]
    for (const l of tagLayers) {
      map.on("click", l, (e) => {
        const id = e.features?.[0]?.properties.id
        if (id != null) this.pushEvent("select", { id })
      })
      map.on("mouseenter", l, () => {
        map.getCanvas().style.cursor = "pointer"
      })
      map.on("mouseleave", l, () => {
        map.getCanvas().style.cursor = ""
      })
    }
    // A tap on open water closes the drawer.
    map.on("click", (e) => {
      if (this.selected == null) return
      if (map.queryRenderedFeatures(e.point, { layers: tagLayers }).length === 0) this.pushEvent("close_drawer", {})
    })
  }

  // Unacknowledged ALERT and SOS markers pulse; a static ring when the
  // browser asks for reduced motion (spec 14.4).
  private animate(map: maplibregl.Map, on: boolean): void {
    if (!on || reducedMotion()) {
      if (this.raf != null) cancelAnimationFrame(this.raf)
      this.raf = null
      if (map.getLayer("pulse")) {
        map.setPaintProperty("pulse", "circle-radius", 22)
        map.setPaintProperty("pulse", "circle-opacity", 0.25)
        map.setPaintProperty("pulse", "circle-stroke-opacity", 0.8)
      }
      return
    }
    if (this.raf != null) return
    const step = (now: number) => {
      const t = (now % 1600) / 1600
      const ease = 1 - (1 - t) ** 3
      map.setPaintProperty("pulse", "circle-radius", 14 + 14 * ease)
      map.setPaintProperty("pulse", "circle-opacity", 0.5 * (1 - t))
      map.setPaintProperty("pulse", "circle-stroke-opacity", 0.9 * (1 - t))
      this.raf = requestAnimationFrame(step)
    }
    this.raf = requestAnimationFrame(step)
  }

  private render(): void {
    const { map, p } = this
    if (!this.ready || !map || !p) return
    const points = emptyFC<Point>()
    const tails = emptyFC<LineString>()
    let pulsing = false
    for (const t of this.tags.values()) {
      if (t.lat == null) continue
      const level = isLevel(t.level) ? t.level : undefined
      const rank = level ? RANK[level] : RANK.ok
      // Only riders without an open alert dim (spec 14.4).
      const dim = this.selected != null && t.id !== this.selected && rank <= RANK.ok
      const icon =
        t.level === "ok"
          ? `m:ok:${t.heading == null ? "still" : "moving"}${t.stale ? ":hollow" : ""}`
          : `m:${t.level}:${t.glyph || "none"}`
      pulsing ||= t.pulse
      const ahead = t.heading == null ? "e" : "nesw".charAt(Math.round((((t.heading % 360) + 360) % 360) / 90) % 4)
      points.features.push({
        type: "Feature",
        geometry: { type: "Point", coordinates: [t.lon, t.lat] },
        properties: {
          id: t.id,
          name: t.stale && t.ago ? `${t.name} · ${t.ago} ago` : t.name,
          rank,
          icon,
          dim,
          pulse: !!t.pulse,
          rescue: !!t.rescue,
          side: rank >= RANK.watch ? `${ahead}!` : ahead,
          heading: t.level === "ok" && t.heading != null ? t.heading : 0,
          fill: (level && p.fill[level]) || p.ink,
        },
      })
      // The tail fades from the rider back over the last tail_s.
      const n = t.tail.length - 1
      const color = (level && p.line[level]) || p.ink
      for (let i = 0; i < n; i++) {
        const a = t.tail[i]
        const b = t.tail[i + 1]
        if (!a || !b) continue
        const o = (0.08 + 0.82 * (1 - i / n)) * (dim ? 0.3 : 1)
        tails.features.push({
          type: "Feature",
          geometry: { type: "LineString", coordinates: [a, b] },
          properties: { color, o },
        })
      }
    }
    const drift = emptyFC<LineString | Point>()
    for (const t of this.tags.values()) {
      if (t.lat == null || !t.drift) continue
      drift.features.push({
        type: "Feature",
        geometry: { type: "LineString", coordinates: [[t.lon, t.lat], t.drift.to] },
        properties: {},
      })
      drift.features.push({
        type: "Feature",
        geometry: { type: "Point", coordinates: t.drift.to },
        properties: { bearing: t.drift.bearing },
      })
    }
    const search = emptyFC<LineString | Point | Polygon>()
    for (const t of this.tags.values()) {
      if (t.lat == null || !t.search) continue
      const { riding, drift: d } = t.search
      if (d.r > 0) {
        search.features.push({
          type: "Feature",
          geometry: { type: "Polygon", coordinates: [circle(d.at, d.r)] },
          properties: {},
        })
        const top = circle(d.at, d.r)[0]
        if (top) {
          search.features.push({
            type: "Feature",
            geometry: { type: "Point", coordinates: top },
            properties: { label: `if drifting: within ${distance(d.r)}`, dot: false },
          })
        }
      }
      if (riding && riding.m > 0) {
        search.features.push({
          type: "Feature",
          geometry: { type: "LineString", coordinates: [[t.lon, t.lat], riding.to] },
          properties: {},
        })
        search.features.push({
          type: "Feature",
          geometry: { type: "Point", coordinates: riding.to },
          properties: { label: `if riding: ${distance(riding.m)}`, dot: true },
        })
      }
    }
    // A relayed tag: a dotted line to its relayer's small ink mark (spec 14.9).
    for (const t of this.tags.values()) {
      if (t.lat == null || !t.via) continue
      search.features.push({
        type: "Feature",
        geometry: { type: "LineString", coordinates: [[t.lon, t.lat], t.via.at] },
        properties: {},
      })
      search.features.push({
        type: "Feature",
        geometry: { type: "Point", coordinates: t.via.at },
        properties: { label: `via ${t.via.name}`, dot: true },
      })
    }
    const track = emptyFC<LineString>()
    const sel = this.selected == null ? undefined : this.tags.get(this.selected)
    // Only the selected tag's own track: a stale one stays out until its "track" arrives.
    if (this.track && sel && this.track.id === sel.id && this.track.coords.length > 1) {
      const level = isLevel(sel.level) ? sel.level : undefined
      const feature: Feature<LineString> = {
        type: "Feature",
        geometry: { type: "LineString", coordinates: this.track.coords },
        properties: { color: (level && p.line[level]) || p.ink },
      }
      track.features.push(feature)
    }
    map.getSource<maplibregl.GeoJSONSource>("drift")?.setData(drift)
    map.getSource<maplibregl.GeoJSONSource>("search")?.setData(search)
    map.getSource<maplibregl.GeoJSONSource>("tags")?.setData(points)
    map.getSource<maplibregl.GeoJSONSource>("tails")?.setData(tails)
    map.getSource<maplibregl.GeoJSONSource>("track")?.setData(track)
    this.animate(map, pulsing)
    // Frame the riders once, on the first data, unless a tag was asked for.
    if (!this.framed && points.features.length > 1 && this.selected == null) {
      this.framed = true
      this.frame(0)
    }
  }

  // Fit every rider with a fix into view.
  private frame(duration: number): void {
    const bounds = new maplibregl.LngLatBounds()
    for (const t of this.tags.values()) if (t.lat != null) bounds.extend([t.lon, t.lat])
    if (!bounds.isEmpty()) this.map?.fitBounds(bounds, { padding: 64, maxZoom: 15, duration })
  }

  override destroyed(): void {
    if (this.raf != null) cancelAnimationFrame(this.raf)
    this.map?.remove()
  }
}
