// Live map (spec 14.4, ADRs 0074, 0128). MapLibre GL, pmtiles and the Protomaps style are
// bundled by esbuild; the only files ever loaded are the local basemap assets
// under /basemap (ADR 0028), and the map still works (plain land + spot water)
// without any of them.

import { type Flavor, namedFlavor, layers as protomapsLayers } from "@protomaps/basemaps"
import type { Feature, FeatureCollection, Geometry, LineString, Point, Polygon } from "geojson"
import * as maplibregl from "maplibre-gl"
import { ViewHook } from "phoenix_live_view"
import { Protocol } from "pmtiles"
import "maplibre-gl/dist/maplibre-gl.css"
import { type KeyCounts, type KeyStatic, MapKey } from "./map_key"
import {
  type Cover,
  fmtDistance,
  glyphTransform,
  isLevel,
  type Level,
  type LngLat,
  type Marks,
  RANK,
} from "./map_marks"
import { type Corners, EdgePins, type PinTag } from "./map_pins"

// Payloads from the server. JSON.parse and handleEvent hand them over untyped;
// these types mirror the Elixir that builds them.

// StationWeb.Present.spot_for_map/1.
interface Spot {
  center: LngLat
  zoom: number
  features: FeatureCollection
}

// StationWeb.BasemapController.assets/0: URL paths, nil when not installed.
export interface Assets {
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
export function palette(): Palette {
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

export function style({ basemap, glyphs }: Assets, p: Palette): maplibregl.StyleSpecification {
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
      const [tx, ty, s] = glyphTransform(level)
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
        // Quieter than any rider: the crew needs the routes, the eye needs the riders.
        paint: {
          "line-color": p.route,
          "line-width": ["interpolate", ["linear"], ["zoom"], 11, 1, 15, 1.75],
          "line-dasharray": [4, 2],
          "line-opacity": 0.5,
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
    paint: { "line-color": ["get", "color"], "line-width": ["get", "w"], "line-opacity": ["get", "o"] },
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
    paint: { "fill-color": p.ink, "fill-opacity": ["interpolate", ["linear"], ["zoom"], 12, 0.02, 15, 0.05] },
  })
  map.addLayer({
    id: "search-area-line",
    type: "line",
    source: "search",
    filter: ["==", ["geometry-type"], "Polygon"],
    paint: {
      "line-color": p.ink,
      "line-width": 1.5,
      "line-opacity": ["interpolate", ["linear"], ["zoom"], 12, 0.3, 15, 0.6],
    },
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
function addTagLayers(map: maplibregl.Map, p: Palette, text: boolean, namesZoom: number): void {
  // Markers always show, SOS on top. Names sit in their own layer under the
  // marks, so they give way to marks and to each other, urgent names first.
  // A calm rider is named only from namesZoom (ADR 0128).
  const urgent: maplibregl.ExpressionSpecification = [">=", ["get", "rank"], RANK.watch]
  // MapLibre takes zoom only in a top-level step.
  const name: maplibregl.ExpressionSpecification = [
    "step",
    ["zoom"],
    ["case", ["get", "named"], ["get", "name"], ""],
    namesZoom,
    ["get", "name"],
  ]
  // In a layer of their own, names collide with their own rider's mark too:
  // offset them past it (a calm mark is 22 px, a level mark up to 36 px).
  const calm = 1.45
  const level = 1.7
  const anchors: maplibregl.ExpressionSpecification = [
    "match",
    ["get", "side"],
    "e",
    anchorOffsets("e", calm),
    "e!",
    anchorOffsets("e", level),
    "w",
    anchorOffsets("w", calm),
    "w!",
    anchorOffsets("w", level),
    "n",
    anchorOffsets("n", calm),
    "n!",
    anchorOffsets("n", level),
    "s",
    anchorOffsets("s", calm),
    "s!",
    anchorOffsets("s", level),
    anchorOffsets("e", calm),
  ]
  if (text)
    map.addLayer({
      id: "tag-names",
      type: "symbol",
      source: "tags",
      layout: {
        "text-field": name,
        "text-font": ["Noto Sans Medium"],
        "text-size": ["case", urgent, 14, 12],
        "text-justify": "auto",
        "text-variable-anchor-offset": anchors,
        "symbol-sort-key": ["-", 0, ["get", "rank"]],
      },
      paint: { "text-color": p.ink, ...halo(p), "text-opacity": ["case", ["get", "dim"], 0.35, 1] },
    })
  const scaled = (far: number): maplibregl.ExpressionSpecification => [
    "interpolate",
    ["linear"],
    ["zoom"],
    11,
    far,
    14,
    1,
  ]
  const tagLayer = (
    id: string,
    filter: maplibregl.FilterSpecification,
    far: number,
  ): maplibregl.SymbolLayerSpecification => ({
    id,
    type: "symbol",
    source: "tags",
    filter,
    layout: {
      "icon-image": ["get", "icon"],
      "icon-size": scaled(far),
      "icon-rotate": ["get", "heading"],
      "icon-rotation-alignment": "map",
      "icon-allow-overlap": true,
      "icon-padding": 0,
      "symbol-sort-key": ["get", "rank"],
    },
    paint: { "icon-opacity": ["case", ["get", "dim"], 0.3, 1] },
  })
  // The lifebuoy sits on its rider's shoulder, above its own level and below
  // any higher one: an ALERT's badge never covers an SOS.
  const rescue = (id: string, filter: maplibregl.ExpressionSpecification): maplibregl.SymbolLayerSpecification => ({
    id,
    type: "symbol",
    source: "tags",
    filter: ["all", ["==", ["get", "rescue"], true], filter],
    layout: {
      "icon-image": "rescue",
      "icon-size": scaled(0.75),
      "icon-allow-overlap": true,
      "icon-ignore-placement": true,
    },
    paint: {
      "icon-translate": ["interpolate", ["linear"], ["zoom"], 11, ["literal", [10, -10]], 14, ["literal", [13, -13]]],
    },
  })
  const sos: maplibregl.ExpressionSpecification = ["==", ["get", "rank"], RANK.sos]
  map.addLayer(tagLayer("tags-calm", ["<=", ["get", "rank"], RANK.ok], 0.75))
  map.addLayer(tagLayer("tags-level", ["all", [">", ["get", "rank"], RANK.ok], ["<", ["get", "rank"], RANK.sos]], 0.8))
  map.addLayer(rescue("rescue", ["<", ["get", "rank"], RANK.sos]))
  map.addLayer(tagLayer("tags-sos", sos, 0.92))
  map.addLayer(rescue("rescue-sos", sos))
}

// Frame riders (spec 14.4, ADR 0128): pressed while the map follows the
// fleet; pressing it frames everyone and follows again.
function frameControl(onClick: () => void): { control: maplibregl.IControl; button: HTMLButtonElement } {
  const div = document.createElement("div")
  div.className = "maplibregl-ctrl maplibregl-ctrl-group"
  const b = document.createElement("button")
  b.type = "button"
  b.className = "sw-frame"
  b.title = "Frame all riders and follow them"
  b.setAttribute("aria-label", "Frame all riders and follow them")
  b.setAttribute("aria-pressed", "true")
  b.innerHTML =
    '<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="margin:auto"><path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5M12 10.5v3M10.5 12h3"/></svg>'
  b.addEventListener("click", onClick)
  div.append(b)
  return { control: { onAdd: () => div, onRemove: () => div.remove() }, button: b }
}

// The key as a MapLibre control, so it sits in the map's corner with the others.
const keyControl = (key: MapKey): maplibregl.IControl => ({ onAdd: () => key.el, onRemove: () => key.el.remove() })

// Re-frame when a rider leaves the view or the fleet fills less than this
// share of it; never more often than FOLLOW_MS.
const FOLLOW_FILL = 0.5
const FOLLOW_MS = 1500
const FRAME_PAD = 32
// Room for a name beside a rider at the frame's left or right edge.
const LABEL_PAD = 12

// What the map draws for the tags, as GeoJSON for its sources.

interface TagFeatures {
  points: FeatureCollection<Point>
  tails: FeatureCollection<LineString>
  pulsing: boolean
  counts: KeyCounts
}

const noCounts = (): KeyCounts => ({
  riding: 0,
  stopped: 0,
  unheard: 0,
  idle: 0,
  info: 0,
  watch: 0,
  alert: 0,
  sos: 0,
  rescue: 0,
  drift: 0,
  search: 0,
  via: 0,
})

// Markers and tails, and what the key counts. A rider is named at every
// zoom when it has an open alert, is stale or is selected (ADR 0128).
function tagFeatures(tags: Iterable<TagVM>, selected: number | null, p: Palette): TagFeatures {
  const points = emptyFC<Point>()
  const tails = emptyFC<LineString>()
  const counts = noCounts()
  let pulsing = false
  for (const t of tags) {
    if (t.lat == null) continue
    const level = isLevel(t.level) ? t.level : undefined
    const rank = level ? RANK[level] : RANK.ok
    count(counts, t, level)
    // Only riders without an open alert dim (spec 14.4).
    const dim = selected != null && t.id !== selected && rank <= RANK.ok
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
        named: rank >= RANK.info || t.stale || t.id === selected,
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
    tails.features.push(...tail(t, rank, dim, (level && p.line[level]) || p.ink))
  }
  return { points, tails, pulsing, counts }
}

function count(c: KeyCounts, t: TagVM, level: Level | undefined): void {
  if (level === "ok") {
    if (t.stale) c.unheard++
    else if (t.heading == null) c.stopped++
    else c.riding++
  } else if (level) c[level]++
  if (t.rescue) c.rescue++
  if (t.drift) c.drift++
  if (t.search) c.search++
  if (t.via) c.via++
}

// The tail fades from the rider back over the last tail_s: a light wake for a
// calm rider, full weight for one with an open alert (spec 14.4).
function tail(t: TagVM, rank: number, dim: boolean, color: string): Feature<LineString>[] {
  const calm = rank <= RANK.ok
  const n = t.tail.length - 1
  const out: Feature<LineString>[] = []
  for (let i = 0; i < n; i++) {
    const a = t.tail[i]
    const b = t.tail[i + 1]
    if (!a || !b) continue
    const fade = 1 - i / n
    const o = (calm ? 0.05 + 0.4 * fade : 0.08 + 0.82 * fade) * (dim ? 0.3 : 1)
    out.push({
      type: "Feature",
      geometry: { type: "LineString", coordinates: [a, b] },
      properties: { color, o, w: calm ? 2 : 3 },
    })
  }
  return out
}

function driftFeatures(tags: Iterable<TagVM>): FeatureCollection<LineString | Point> {
  const drift = emptyFC<LineString | Point>()
  for (const t of tags) {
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
  return drift
}

const line = (coordinates: LngLat[]): Feature<LineString> => ({
  type: "Feature",
  geometry: { type: "LineString", coordinates },
  properties: {},
})
const labelled = (at: LngLat, label: string, dot: boolean): Feature<Point> => ({
  type: "Feature",
  geometry: { type: "Point", coordinates: at },
  properties: { label, dot },
})

// Where to look for a silent tag (ADR 0091), and a relayed tag's dotted line
// to its relayer's small ink mark (spec 14.9).
function searchFeatures(tags: Iterable<TagVM>): FeatureCollection<LineString | Point | Polygon> {
  const search = emptyFC<LineString | Point | Polygon>()
  for (const t of tags) {
    if (t.lat == null) continue
    if (t.search) {
      const { riding, drift: d } = t.search
      if (d.r > 0) {
        const ring = circle(d.at, d.r)
        search.features.push({ type: "Feature", geometry: { type: "Polygon", coordinates: [ring] }, properties: {} })
        if (ring[0]) search.features.push(labelled(ring[0], `if drifting: within ${fmtDistance(d.r)}`, false))
      }
      if (riding && riding.m > 0) {
        search.features.push(line([[t.lon, t.lat], riding.to]))
        search.features.push(labelled(riding.to, `if riding: ${fmtDistance(riding.m)}`, true))
      }
    }
    if (t.via) {
      search.features.push(line([[t.lon, t.lat], t.via.at]))
      search.features.push(labelled(t.via.at, `via ${t.via.name}`, true))
    }
  }
  return search
}

// Only the selected tag's own track: a stale one stays out until its "track" arrives.
function trackFeatures(track: TrackEvent | null, sel: TagVM | undefined, p: Palette): FeatureCollection<LineString> {
  const fc = emptyFC<LineString>()
  if (track && sel && track.id === sel.id && track.coords.length > 1) {
    const level = isLevel(sel.level) ? sel.level : undefined
    fc.features.push({ ...line(track.coords), properties: { color: (level && p.line[level]) || p.ink } })
  }
  return fc
}

// The spot's station point, and what the key can say about the spot.
function spotFacts(spot: Spot, assets: Assets): { station: LngLat | null; statics: KeyStatic } {
  const roles = new Set(spot.features.features.map((f) => f.properties?.role))
  const st = spot.features.features.find((f) => f.properties?.role === "station")
  const station = st?.geometry.type === "Point" ? (st.geometry.coordinates.slice(0, 2) as LngLat) : null
  return {
    station,
    statics: {
      station: station != null,
      zones: roles.has("launch_zone"),
      rings: roles.has("ring"),
      ferry: !!assets.basemap || roles.has("ferry_pier"),
      marina: roles.has("marina"),
      slipway: roles.has("slipway"),
    },
  }
}

export class MapHook extends ViewHook {
  private map: maplibregl.Map | null = null
  private marks: Marks | null = null
  private p: Palette | null = null
  private tags = new Map<number, TagVM>()
  private selected: number | null = null
  private track: TrackEvent | null = null
  private ready = false
  // The first data is framed outright; after that only when needed.
  private framed = false
  private raf: number | null = null
  // The map follows the fleet until the operator moves it (ADR 0128).
  private follow = true
  // Following was paused only to show a selected rider: resume on close.
  private resume = false
  private lastFrame = -Infinity
  private station: LngLat | null = null
  private statics: KeyStatic | null = null
  private key: MapKey | null = null
  private pins: EdgePins | null = null
  private pinsRaf: number | null = null
  private frameButton: HTMLButtonElement | null = null

  override mounted(): void {
    const { spot: spotJson, marks: marksJson } = this.el.dataset
    if (!spotJson || !marksJson) throw new Error("map hook: data-spot and data-marks are required")
    const spot: Spot = JSON.parse(spotJson)
    this.marks = JSON.parse(marksJson)
    const assets: Assets = { basemap: this.el.dataset.basemap || null, glyphs: this.el.dataset.glyphs || null }
    const facts = spotFacts(spot, assets)
    this.station = facts.station
    this.statics = facts.statics
    this.p = palette()

    this.handleEvent("tags", ({ tags, replace }: TagsEvent) => {
      if (replace) this.tags.clear()
      for (const t of tags) this.tags.set(t.id, t)
      this.render()
    })
    this.handleEvent("select", ({ id, fly }: SelectEvent) => this.onSelect(id, !!fly))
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
    // Wide, the key is open above the scale, clear of the rider panel at the
    // top-left; on a phone it is a button at the top-left, clear of the sheet.
    const wide = window.matchMedia("(min-width: 64rem)").matches
    map.addControl(new maplibregl.ScaleControl({ unit: "metric" }), "bottom-left")
    this.key = new MapKey(marks, wide)
    map.addControl(keyControl(this.key), wide ? "bottom-left" : "top-left")
    // A phone keeps the column short: two-finger turns are rare on the beach.
    map.addControl(new maplibregl.NavigationControl({ showCompass: wide }), "top-right")
    const frame = frameControl(() => this.followAgain())
    this.frameButton = frame.button
    map.addControl(frame.control, "top-right")
    const pinsMax = Number(this.el.dataset.pinsMax) || 6
    this.pins = new EdgePins(
      marks,
      pinsMax,
      (id) => this.pushEvent("focus", { id }),
      () => this.followAgain(),
    )
    map.getContainer().append(this.pins.el)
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
      addTagLayers(map, p, text, Number(this.el.dataset.namesZoom) || 15)
      this.bindTagHandlers(map)
      this.bindFollow(map)
      collapseAttribution(map)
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

  // A drag, zoom or turn by the operator stops following; the edge pins
  // track every move.
  private bindFollow(map: maplibregl.Map): void {
    for (const type of ["dragstart", "zoomstart", "rotatestart", "pitchstart"] as const) {
      map.on(type, (e) => {
        if (e.originalEvent) {
          this.resume = false
          this.setFollow(false)
        }
      })
    }
    map.on("move", () => this.schedulePins())
    map.on("moveend", () => this.schedulePins())
    map.on("resize", () => this.schedulePins())
  }

  private setFollow(on: boolean): void {
    this.follow = on
    this.frameButton?.setAttribute("aria-pressed", String(on))
    this.schedulePins()
  }

  private followAgain(): void {
    this.resume = false
    this.setFollow(true)
    this.frame(true)
  }

  // Flying to a rider pauses following; closing the panel resumes it. The
  // flight waits a frame for the rider panel the same update opens, and
  // lands the rider in the part of the map the panel leaves free.
  private onSelect(id: number | null, fly: boolean): void {
    this.selected = id
    if (id == null) {
      this.track = null
      if (this.resume) requestAnimationFrame(() => this.followAgain())
    }
    const t = id == null ? undefined : this.tags.get(id)
    if (fly && t && t.lat != null && this.map) {
      const map = this.map
      this.resume ||= this.follow
      this.setFollow(false)
      requestAnimationFrame(() => {
        const c = covers(this.el)
        const view = {
          center: [t.lon, t.lat] as LngLat,
          zoom: Math.max(map.getZoom(), 14.5),
          offset: [(c.left - c.right) / 2, (c.top - c.bottom) / 2] as [number, number],
        }
        if (reducedMotion()) map.easeTo({ ...view, duration: 0 })
        else map.flyTo(view)
      })
    }
    this.render()
  }

  // Unacknowledged ALERT and SOS markers pulse; a static ring when the
  // browser asks for reduced motion (spec 14.4).
  private animate(map: maplibregl.Map, on: boolean): void {
    if (!on || reducedMotion()) {
      if (this.raf != null) cancelAnimationFrame(this.raf)
      this.raf = null
      if (map.getLayer("pulse")) {
        map.setPaintProperty("pulse", "circle-radius", ["interpolate", ["linear"], ["zoom"], 11, 12, 13, 16, 15, 22])
        map.setPaintProperty("pulse", "circle-opacity", 0.25)
        map.setPaintProperty("pulse", "circle-stroke-opacity", 0.8)
      }
      return
    }
    if (this.raf != null) return
    const step = (now: number) => {
      const t = (now % 1600) / 1600
      const ease = 1 - (1 - t) ** 3
      const k = Math.min(1, Math.max(0.55, (map.getZoom() - 10) / 5))
      map.setPaintProperty("pulse", "circle-radius", (14 + 14 * ease) * k)
      map.setPaintProperty("pulse", "circle-opacity", 0.5 * (1 - t))
      map.setPaintProperty("pulse", "circle-stroke-opacity", 0.9 * (1 - t))
      this.raf = requestAnimationFrame(step)
    }
    this.raf = requestAnimationFrame(step)
  }

  private render(): void {
    const { map, p } = this
    if (!this.ready || !map || !p) return
    const tags = [...this.tags.values()]
    const sel = this.selected == null ? undefined : this.tags.get(this.selected)
    const { points, tails, pulsing, counts } = tagFeatures(tags, this.selected, p)
    map.getSource<maplibregl.GeoJSONSource>("drift")?.setData(driftFeatures(tags))
    map.getSource<maplibregl.GeoJSONSource>("search")?.setData(searchFeatures(tags))
    map.getSource<maplibregl.GeoJSONSource>("tags")?.setData(points)
    map.getSource<maplibregl.GeoJSONSource>("tails")?.setData(tails)
    map.getSource<maplibregl.GeoJSONSource>("track")?.setData(trackFeatures(this.track, sel, p))
    this.animate(map, pulsing)
    this.key?.draw(counts, this.statics)
    if (this.follow) this.frame(!this.framed)
    this.schedulePins()
  }

  // Every rider with a fix and the station, framed in the part of the map
  // nothing covers, when one has left it or the fleet has drawn together
  // (spec 14.4, ADR 0128).
  private frame(force: boolean): void {
    const map = this.map
    if (!map) return
    const bounds = new maplibregl.LngLatBounds()
    for (const t of this.tags.values()) if (t.lat != null) bounds.extend([t.lon, t.lat])
    if (bounds.isEmpty()) return
    if (this.station) bounds.extend(this.station)
    const c = covers(this.el)
    if (!force && !this.needsFrame(map, bounds, c)) return
    this.lastFrame = performance.now()
    const first = !this.framed
    this.framed = true
    const camera = fitCamera(map, bounds, c)
    if (!camera?.center || camera.zoom == null) return
    const duration = force && !first && !reducedMotion() ? 600 : 0
    map.easeTo({ center: camera.center, zoom: camera.zoom, bearing: 0, duration })
  }

  private needsFrame(map: maplibregl.Map, bounds: maplibregl.LngLatBounds, c: Cover): boolean {
    if (map.isMoving() || performance.now() - this.lastFrame < FOLLOW_MS) return false
    const box = map.getContainer()
    const w = box.clientWidth - c.left - c.right
    const h = box.clientHeight - c.top - c.bottom
    const a = map.project(bounds.getSouthWest())
    const b = map.project(bounds.getNorthEast())
    const m = 16
    const inside = (q: maplibregl.Point) =>
      q.x >= c.left + m && q.x <= c.left + w - m && q.y >= c.top + m && q.y <= c.top + h - m
    if (!inside(a) || !inside(b)) return true
    const fill = Math.max(Math.abs(b.x - a.x) / w, Math.abs(b.y - a.y) / h)
    return fill < FOLLOW_FILL && map.getZoom() < 14.9
  }

  private schedulePins(): void {
    if (this.pinsRaf != null) return
    this.pinsRaf = requestAnimationFrame(() => {
      this.pinsRaf = null
      this.updatePins()
    })
  }

  // Trouble outside the view, pinned to the edge; none while a fit is
  // bringing everyone in.
  private updatePins(): void {
    const { map, pins } = this
    if (!map || !pins) return
    const list: PinTag[] = []
    if (!(this.follow && map.isMoving())) {
      for (const t of this.tags.values()) {
        if (t.lat == null || !isLevel(t.level) || RANK[t.level] < RANK.watch) continue
        list.push({ id: t.id, name: t.name, level: t.level, glyph: t.glyph, rank: RANK[t.level], at: [t.lon, t.lat] })
      }
    }
    pins.update((at) => map.project(at), list, this.station, covers(this.el), corners(map.getContainer()))
  }

  override destroyed(): void {
    if (this.raf != null) cancelAnimationFrame(this.raf)
    if (this.pinsRaf != null) cancelAnimationFrame(this.pinsRaf)
    this.map?.remove()
  }
}

// What the page lays over the map (`[data-cover]` in the map's pane: the
// docked plate, the rider panel). A sheet across the foot covers the
// bottom; a card in a corner covers its side. Hidden ones measure 0.
function covers(map: HTMLElement): Cover {
  const c = { top: 0, right: 0, bottom: 0, left: 0 }
  const r = map.getBoundingClientRect()
  for (const el of map.parentElement?.querySelectorAll<HTMLElement>("[data-cover]") ?? []) {
    const e = el.getBoundingClientRect()
    if (e.width === 0 || e.height === 0) continue
    if (e.width >= 0.7 * r.width) c.bottom = Math.max(c.bottom, r.bottom - e.top)
    else if (e.left - r.left < r.right - e.right) c.left = Math.max(c.left, e.right - r.left)
    else c.right = Math.max(c.right, r.right - e.left)
  }
  return c
}

// The camera that frames `bounds` in the part of the map nothing covers,
// clearing the corner controls above and below the fleet or beside it,
// whichever leaves the fleet more of the view.
function fitCamera(map: maplibregl.Map, bounds: maplibregl.LngLatBounds, c: Cover) {
  const k = corners(map.getContainer())
  // A sheet across the foot already hides the bottom corners.
  const bl = c.bottom > 0 ? { w: 0, h: 0 } : k.bl
  const br = c.bottom > 0 ? { w: 0, h: 0 } : k.br
  const base = {
    top: FRAME_PAD + c.top,
    right: FRAME_PAD + LABEL_PAD + c.right,
    bottom: FRAME_PAD + c.bottom,
    left: FRAME_PAD + LABEL_PAD + c.left,
  }
  const rows = {
    ...base,
    top: base.top + Math.max(k.tl.h, k.tr.h),
    bottom: base.bottom + Math.max(bl.h, br.h),
  }
  const cols = {
    ...base,
    left: base.left + Math.max(k.tl.w, bl.w),
    right: base.right + Math.max(k.tr.w, br.w),
  }
  const a = map.cameraForBounds(bounds, { padding: rows, maxZoom: 15 })
  const b = map.cameraForBounds(bounds, { padding: cols, maxZoom: 15 })
  if (!a || !b) return a ?? b
  return (a.zoom ?? 0) >= (b.zoom ?? 0) ? a : b
}

// The map's own controls in its four corners, for the pins to keep clear of.
function corners(box: HTMLElement): Corners {
  const size = (pos: string) => {
    const el = box.querySelector<HTMLElement>(`.maplibregl-ctrl-${pos}`)
    return { w: el?.offsetWidth ?? 0, h: el?.offsetHeight ?? 0 }
  }
  return { tl: size("top-left"), tr: size("top-right"), bl: size("bottom-left"), br: size("bottom-right") }
}

// MapLibre opens its compact attribution over the map once a source reports
// one, which can be after the first idle; the board carries the same line,
// so close it the first time it opens (as after a first drag).
function collapseAttribution(map: maplibregl.Map): void {
  const el = map.getContainer().querySelector(".maplibregl-ctrl-attrib")
  if (!el) return
  const close = () => {
    if (!el.classList.contains("maplibregl-compact-show")) return false
    el.classList.remove("maplibregl-compact-show")
    el.setAttribute("open", "")
    return true
  }
  if (close()) return
  const watch = new MutationObserver(() => close() && watch.disconnect())
  watch.observe(el, { attributes: true, attributeFilter: ["class"] })
}
