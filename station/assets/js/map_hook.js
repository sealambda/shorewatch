// Live map (spec 14.4, ADR 0074). MapLibre GL, pmtiles and the Protomaps style are
// bundled by esbuild; the only files ever loaded are the local basemap assets
// under /basemap (ADR 0028), and the map still works (plain land + spot water)
// without any of them.
import * as maplibregl from "maplibre-gl"
import {Protocol} from "pmtiles"
import {layers as protomapsLayers, namedFlavor} from "@protomaps/basemaps"
import "maplibre-gl/dist/maplibre-gl.css"

let protocolAdded = false

// The worker is bundled separately (config :esbuild, :maplibre_worker) and
// served locally; MapLibre's default URL points at a file esbuild never emits.
maplibregl.setWorkerUrl("/assets/js/maplibre-gl-worker.js")

const RANK = {idle: 0, ok: 1, info: 2, watch: 3, alert: 4, sos: 5}
const SIZE = {idle: 16, ok: 22, info: 24, watch: 32, alert: 32, sos: 36}
const FONT = '"Atkinson Hyperlegible Next", system-ui, sans-serif'
const SHADOW = "rgba(15, 34, 51, 0.35)"

// Colours live in app.css only; read them from its custom properties.
function palette() {
  const css = getComputedStyle(document.documentElement)
  const c = name => css.getPropertyValue(`--color-${name}`).trim()
  const p = {ink: c("ink"), ink2: c("ink-2"), muted: c("muted"), paper: c("paper"),
    water: c("water"), land: c("land"), help: c("help")}
  p.fill = {idle: p.paper, ok: p.ink, info: c("lvl-info"), watch: c("lvl-watch"),
    alert: c("lvl-alert"), sos: c("lvl-sos")}
  // What reads on each fill: glyphs, the SOS letters.
  p.on = {idle: p.muted, ok: p.paper, info: p.paper, watch: p.ink, alert: p.ink, sos: p.paper}
  // Tails and tracks: yellow vanishes on light water, so WATCH stays ink.
  p.line = {idle: p.muted, ok: p.ink, info: p.ink, watch: p.ink, alert: p.fill.alert, sos: p.fill.sos}
  return p
}

// Protomaps light flavour retinted for sunlight: sea-glass water, pale land and
// quiet vegetation, so riders are the strongest marks on the map.
function flavor(p) {
  // Pale sand throughout; vegetation only a shade apart.
  const quiet = "#e4e3d2"
  return {...namedFlavor("light"), background: p.land, earth: p.land, water: p.water,
    park_a: quiet, park_b: quiet, wood_a: quiet, wood_b: quiet, scrub_a: quiet, scrub_b: quiet,
    beach: "#f1eadb", sand: "#efe8d8", buildings: "#dcd4c4", pedestrian: p.land, school: p.land,
    hospital: p.land, industrial: "#e6e0d3", military: p.land, zoo: quiet, aerodrome: p.land,
    landcover: {...namedFlavor("light").landcover, forest: quiet, grassland: quiet, farmland: "#e8e5d4",
      scrub: quiet, barren: p.land, urban_area: "#e8e2d5", glacier: "#ffffff"}}
}

function style({basemap, glyphs}, p) {
  const origin = location.origin
  const s = {version: 8, sources: {}, layers: [{id: "background", type: "background", paint: {"background-color": p.land}}]}
  if (glyphs) s.glyphs = `${origin}${glyphs}/{fontstack}/{range}.pbf`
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
    s.layers = protomapsLayers("basemap", flavor(p), {lang: "it"})
      .filter(l => glyphs || l.type !== "symbol")
      .filter(l => l.id === "places_locality" || !(l.layout && l.layout["icon-image"]))
      .map(l => {
        if (l.id !== "places_locality") return l
        const {"icon-image": _, ...layout} = l.layout
        return {...l, layout}
      })
  }
  return s
}

// Marker images are drawn on demand from the server's shapes and glyphs
// (StationWeb.Present.marks/0), so the map and the lists share one icon set.
// Ids: "m:<level>:<glyph>" ("m:ok:moving", "m:ok:still"), "rescue", "station".
function drawImage(id, marks, p) {
  const ratio = Math.max(2, Math.ceil(window.devicePixelRatio || 1))
  const [kind, level, glyph] = id.split(":")
  const size = kind === "m" ? SIZE[level] : {rescue: 18, station: 28, arrow: 16}[kind]
  if (!size || (kind === "m" && !(level in RANK))) return null

  const pad = 4
  const px = Math.ceil((size + 2 * pad) * ratio)
  const canvas = document.createElement("canvas")
  canvas.width = canvas.height = px
  const ctx = canvas.getContext("2d")
  ctx.scale(ratio, ratio)
  ctx.translate(pad, pad)
  ctx.lineJoin = "round"
  ctx.lineCap = "round"
  ctx.shadowColor = SHADOW
  ctx.shadowBlur = 3 * ratio
  ctx.shadowOffsetY = 1 * ratio

  const stroked = (d, color, width) => {
    ctx.shadowColor = "transparent"
    ctx.strokeStyle = color
    ctx.lineWidth = width
    ctx.stroke(new Path2D(d))
  }

  if (kind === "m") {
    const k = size / 32
    ctx.scale(k, k)
    const shape = level === "ok" ? (glyph === "moving" ? "chevron" : "dot") : marks.levels[level]
    const path = new Path2D(marks.shapes[shape])
    ctx.fillStyle = p.fill[level]
    ctx.fill(path)
    ctx.shadowColor = "transparent"
    ctx.lineWidth = level === "idle" ? 3 : 2
    ctx.strokeStyle = level === "ok" ? p.paper : level === "idle" ? p.muted : p.ink
    ctx.stroke(path)
    if (glyph === "sos") {
      ctx.fillStyle = p.on.sos
      ctx.font = `800 9.5px ${FONT}`
      ctx.textAlign = "center"
      ctx.fillText("SOS", 16, 19.4)
    } else if (marks.glyphs[glyph] && level !== "ok" && level !== "idle") {
      // Same placement as LiveCommon.level_mark/1.
      const [t, s] = level === "watch" ? [[10.25, 13.25], 0.48] : level === "alert" ? [[9.5, 9.5], 0.54] : [[8.8, 8.8], 0.6]
      ctx.translate(t[0], t[1])
      ctx.scale(s, s)
      stroked(marks.glyphs[glyph], p.on[level], 2.75)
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
  return {image: ctx.getImageData(0, 0, px, px), ratio}
}

const emptyFC = () => ({type: "FeatureCollection", features: []})
const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches

export const MapHook = {
  mounted() {
    const spot = JSON.parse(this.el.dataset.spot)
    this.marks = JSON.parse(this.el.dataset.marks)
    this.assets = {basemap: this.el.dataset.basemap || null, glyphs: this.el.dataset.glyphs || null}
    this.tags = new Map()
    this.selected = null
    this.track = null
    this.framed = false
    this.p = palette()

    this.handleEvent("tags", ({tags, replace}) => {
      if (replace) this.tags.clear()
      for (const t of tags) {
        if (t.removed) this.tags.delete(t.id)
        else this.tags.set(t.id, t)
      }
      this.render()
    })
    this.handleEvent("select", ({id, fly}) => {
      this.selected = id
      if (id == null) this.track = null
      const t = this.tags.get(id)
      if (fly && t && t.lat != null && this.map) {
        this.map.flyTo({center: [t.lon, t.lat], zoom: Math.max(this.map.getZoom(), 14.5)})
      }
      this.render()
    })
    this.handleEvent("track", ({id, coords}) => {
      if (id === this.selected) this.track = {id, coords}
      this.render()
    })

    // The SOS letters are drawn into canvases: wait for the face, briefly.
    const font = document.fonts ? document.fonts.load(`800 10px ${FONT}`) : Promise.resolve()
    Promise.race([font, new Promise(r => setTimeout(r, 1500))]).finally(() => this.init(spot))
  },

  init(spot) {
    if (!this.el.isConnected) return
    const {p, assets} = this
    this.map = new maplibregl.Map({
      container: this.el,
      style: style(assets, p),
      center: spot.center,
      zoom: spot.zoom || 13,
      attributionControl: assets.basemap ? {compact: true} : false,
      // Tags update several times a second; fading names in on each update
      // leaves them half-drawn.
      fadeDuration: 0,
    })
    this.map.addControl(new maplibregl.NavigationControl({showCompass: true}), "top-right")
    this.map.addControl(new maplibregl.ScaleControl({unit: "metric"}), "bottom-left")
    this.map.setMissingStyleImageResolver(id => {
      const img = drawImage(id, this.marks, p)
      if (img && !this.map.hasImage(id)) this.map.addImage(id, img.image, {pixelRatio: img.ratio})
    })

    this.map.on("load", () => {
      const map = this.map
      const text = !!assets.glyphs
      // Spot layers go under the basemap labels so place names stay readable.
      const labels = map.getStyle().layers.find(l => l.type === "symbol")
      const under = layer => map.addLayer(layer, labels && labels.id)
      map.addSource("spot", {type: "geojson", data: spot.features})
      // The basemap already shows the water; draw the spot's own only without it.
      if (!assets.basemap) under({id: "spot-water", type: "fill", source: "spot", filter: ["==", ["get", "role"], "water"],
        paint: {"fill-color": p.water}})
      under({id: "spot-zones", type: "fill", source: "spot", filter: ["==", ["get", "role"], "launch_zone"],
        paint: {"fill-color": p.ink, "fill-opacity": 0.06}})
      under({id: "spot-zones-outline", type: "line", source: "spot", filter: ["==", ["get", "role"], "launch_zone"],
        paint: {"line-color": p.ink, "line-width": 1.5, "line-opacity": 0.55, "line-dasharray": [2, 2]}})
      under({id: "rings", type: "line", source: "spot", filter: ["==", ["get", "role"], "ring"],
        paint: {"line-color": p.ink, "line-width": 1, "line-opacity": 0.3, "line-dasharray": [4, 3]}})

      map.addSource("tails", {type: "geojson", data: emptyFC()})
      map.addLayer({id: "tails", type: "line", source: "tails", layout: {"line-cap": "round", "line-join": "round"},
        paint: {"line-color": ["get", "color"], "line-width": 3, "line-opacity": ["get", "o"]}})

      // Drift: where the last drift window's drift would take the rider next.
      map.addSource("drift", {type: "geojson", data: emptyFC()})
      map.addLayer({id: "drift", type: "line", source: "drift", filter: ["==", ["geometry-type"], "LineString"],
        layout: {"line-cap": "round"},
        paint: {"line-color": p.ink, "line-width": 2.5, "line-dasharray": [1.5, 1.5], "line-opacity": 0.9}})

      map.addSource("track", {type: "geojson", data: emptyFC()})
      map.addLayer({id: "track-casing", type: "line", source: "track", layout: {"line-cap": "round", "line-join": "round"},
        paint: {"line-color": p.paper, "line-width": 7, "line-opacity": 0.85}})
      map.addLayer({id: "track", type: "line", source: "track", layout: {"line-cap": "round", "line-join": "round"},
        paint: {"line-color": ["get", "color"], "line-width": 3.5}})

      map.addSource("tags", {type: "geojson", data: emptyFC()})
      map.addLayer({id: "pulse", type: "circle", source: "tags", filter: ["==", ["get", "pulse"], true],
        paint: {"circle-color": ["get", "fill"], "circle-radius": 22, "circle-opacity": 0.25,
          "circle-stroke-color": ["get", "fill"], "circle-stroke-width": 2, "circle-stroke-opacity": 0.8}})

      map.addLayer({id: "station", type: "symbol", source: "spot", filter: ["==", ["get", "role"], "station"],
        layout: {"icon-image": "station", "icon-allow-overlap": true, "icon-ignore-placement": true}})

      map.addLayer({id: "drift-head", type: "symbol", source: "drift", filter: ["==", ["geometry-type"], "Point"],
        layout: {"icon-image": "arrow", "icon-rotate": ["get", "bearing"], "icon-rotation-alignment": "map",
          "icon-allow-overlap": true, "icon-ignore-placement": true}})

      const halo = {"text-halo-color": p.paper, "text-halo-width": 2.5}
      if (text) {
        // Ring distances along the rings, sparse and quiet; this layer sits
        // below the riders, so a ring label gives way to any rider or name.
        map.addLayer({id: "ring-labels", type: "symbol", source: "spot", filter: ["==", ["get", "role"], "ring"],
          layout: {"text-field": ["get", "name"], "text-font": ["Noto Sans Italic"], "text-size": 11,
            "symbol-placement": "line", "symbol-spacing": 900, "text-keep-upright": true},
          paint: {"text-color": p.muted, ...halo}})
        map.addLayer({id: "spot-labels", type: "symbol", source: "spot",
          filter: ["in", ["get", "role"], ["literal", ["station", "launch_zone"]]],
          layout: {"text-field": ["get", "name"], "text-font": ["Noto Sans Italic"], "text-size": 12,
            "text-variable-anchor": ["top", "bottom", "left", "right"], "text-radial-offset": 1.5},
          paint: {"text-color": p.ink2, ...halo}})
      }

      // Markers always show; names give way to other markers and names. The
      // top layer is placed first: SOS, then other levels, then calm riders.
      const urgent = [">=", ["get", "rank"], RANK.watch]
      // Names go ahead of the rider, on the side away from its tail: the
      // feature's "side" is n/e/s/w from its heading, "!" for the larger marks.
      const order = {e: ["left", "top", "bottom", "right"], w: ["right", "top", "bottom", "left"],
        n: ["bottom", "left", "right", "top"], s: ["top", "left", "right", "bottom"]}
      const offset = {left: [1, 0], right: [-1, 0], top: [0, 1], bottom: [0, -1]}
      const anchors = ["match", ["get", "side"]]
      for (const side of Object.keys(order)) {
        for (const [key, d] of [[side, 1.1], [`${side}!`, 1.5]]) {
          anchors.push(key, ["literal", order[side].flatMap(a => [a, offset[a].map(v => v * d)])])
        }
      }
      anchors.push(["literal", order.e.flatMap(a => [a, offset[a].map(v => v * 1.1)])])
      const tagLayer = (id, filter) => ({id, type: "symbol", source: "tags", filter,
        layout: {"icon-image": ["get", "icon"], "icon-rotate": ["get", "heading"], "icon-rotation-alignment": "map",
          "icon-allow-overlap": true, "symbol-sort-key": ["get", "rank"],
          ...(text ? {"text-field": ["get", "name"], "text-font": ["Noto Sans Medium"],
            "text-size": ["case", urgent, 14, 12], "text-optional": true, "text-justify": "auto",
            "text-variable-anchor-offset": anchors} : {})},
        paint: {"icon-opacity": ["case", ["get", "dim"], 0.3, 1],
          ...(text ? {"text-color": p.ink, ...halo, "text-opacity": ["case", ["get", "dim"], 0.35, 1]} : {})}})
      map.addLayer(tagLayer("tags-calm", ["<=", ["get", "rank"], RANK.ok]))
      map.addLayer(tagLayer("tags-level", ["all", [">", ["get", "rank"], RANK.ok], ["<", ["get", "rank"], RANK.sos]]))
      map.addLayer(tagLayer("tags-sos", ["==", ["get", "rank"], RANK.sos]))
      map.addLayer({id: "rescue", type: "symbol", source: "tags", filter: ["==", ["get", "rescue"], true],
        layout: {"icon-image": "rescue", "icon-allow-overlap": true, "icon-ignore-placement": true},
        paint: {"icon-translate": [13, -13]}})

      const tagLayers = ["tags-calm", "tags-level", "tags-sos"]
      for (const l of tagLayers) {
        map.on("click", l, e => this.pushEvent("select", {id: e.features[0].properties.id}))
        map.on("mouseenter", l, () => map.getCanvas().style.cursor = "pointer")
        map.on("mouseleave", l, () => map.getCanvas().style.cursor = "")
      }
      // A tap on open water closes the drawer.
      map.on("click", e => {
        if (this.selected == null) return
        if (map.queryRenderedFeatures(e.point, {layers: tagLayers}).length === 0) this.pushEvent("close_drawer", {})
      })

      this.ready = true
      this.render()
      this.pushEvent("map_ready", {})
    })
  },

  // Unacknowledged ALERT and SOS markers pulse; a static ring when the
  // browser asks for reduced motion (spec 14.4).
  animate(on) {
    if (!on || reducedMotion()) {
      cancelAnimationFrame(this.raf)
      this.raf = null
      if (this.map.getLayer("pulse")) {
        this.map.setPaintProperty("pulse", "circle-radius", 22)
        this.map.setPaintProperty("pulse", "circle-opacity", 0.25)
        this.map.setPaintProperty("pulse", "circle-stroke-opacity", 0.8)
      }
      return
    }
    if (this.raf) return
    const step = now => {
      const t = (now % 1600) / 1600
      const ease = 1 - Math.pow(1 - t, 3)
      this.map.setPaintProperty("pulse", "circle-radius", 14 + 14 * ease)
      this.map.setPaintProperty("pulse", "circle-opacity", 0.5 * (1 - t))
      this.map.setPaintProperty("pulse", "circle-stroke-opacity", 0.9 * (1 - t))
      this.raf = requestAnimationFrame(step)
    }
    this.raf = requestAnimationFrame(step)
  },

  render() {
    if (!this.ready) return
    const {p} = this
    const points = emptyFC()
    const tails = emptyFC()
    const bounds = new maplibregl.LngLatBounds()
    let pulsing = false
    for (const t of this.tags.values()) {
      if (t.lat == null) continue
      const rank = RANK[t.level] ?? RANK.ok
      // Only riders without an open alert dim (spec 14.4).
      const dim = this.selected != null && t.id !== this.selected && rank <= RANK.ok
      const icon = t.level === "ok" ? `m:ok:${t.heading == null ? "still" : "moving"}` : `m:${t.level}:${t.glyph || "none"}`
      pulsing ||= t.pulse
      const ahead = t.heading == null ? "e" : "nesw"[Math.round(((t.heading % 360) + 360) % 360 / 90) % 4]
      bounds.extend([t.lon, t.lat])
      points.features.push({type: "Feature", geometry: {type: "Point", coordinates: [t.lon, t.lat]},
        properties: {id: t.id, name: t.name, rank, icon, dim, pulse: !!t.pulse, rescue: !!t.rescue,
          side: rank >= RANK.watch ? `${ahead}!` : ahead,
          heading: t.level === "ok" && t.heading != null ? t.heading : 0, fill: p.fill[t.level] || p.ink}})
      // The tail fades from the rider back over the last tail_s.
      const n = t.tail ? t.tail.length - 1 : 0
      for (let i = 0; i < n; i++) {
        const o = (0.08 + 0.82 * (1 - i / n)) * (dim ? 0.3 : 1)
        tails.features.push({type: "Feature", geometry: {type: "LineString", coordinates: [t.tail[i], t.tail[i + 1]]},
          properties: {color: p.line[t.level] || p.ink, o}})
      }
    }
    const drift = emptyFC()
    for (const t of this.tags.values()) {
      if (t.lat == null || !t.drift) continue
      drift.features.push({type: "Feature", geometry: {type: "LineString", coordinates: [[t.lon, t.lat], t.drift.to]}, properties: {}})
      drift.features.push({type: "Feature", geometry: {type: "Point", coordinates: t.drift.to}, properties: {bearing: t.drift.bearing}})
    }
    this.map.getSource("drift").setData(drift)
    const track = emptyFC()
    const sel = this.tags.get(this.selected)
    if (this.track && sel && this.track.coords.length > 1) {
      track.features.push({type: "Feature", geometry: {type: "LineString", coordinates: this.track.coords},
        properties: {color: p.line[sel.level] || p.ink}})
    }
    this.map.getSource("tags").setData(points)
    this.map.getSource("tails").setData(tails)
    this.map.getSource("track").setData(track)
    this.animate(pulsing)
    // Frame the riders once, on the first data, unless a tag was asked for.
    if (!this.framed && points.features.length > 1 && this.selected == null) {
      this.framed = true
      this.map.fitBounds(bounds, {padding: 64, maxZoom: 15, duration: 0})
    }
  },

  destroyed() {
    cancelAnimationFrame(this.raf)
    this.map && this.map.remove()
  },
}
