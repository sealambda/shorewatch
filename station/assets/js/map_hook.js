// Live map (spec 14.4). MapLibre GL, pmtiles and the Protomaps style are
// bundled by esbuild; the only files ever loaded are the local basemap assets
// under /basemap (ADR 0028), and the map still works (plain background + spot
// polygons) without any of them.
import * as maplibregl from "maplibre-gl"
import {Protocol} from "pmtiles"
import {layers as protomapsLayers, namedFlavor} from "@protomaps/basemaps"
import "maplibre-gl/dist/maplibre-gl.css"

let protocolAdded = false

// The worker is bundled separately (config :esbuild, :maplibre_worker) and
// served locally; MapLibre's default URL points at a file esbuild never emits.
maplibregl.setWorkerUrl("/assets/js/maplibre-gl-worker.js")

const LEVEL_COLORS = {
  sos: "#ff1744",
  alert: "#ff9100",
  watch: "#ffea00",
  info: "#40c4ff",
  ok: "#00e676",
  idle: "#9e9e9e",
}

// Protomaps dark flavour; its water is grey, so tint it navy to read as water.
const FLAVOR = {...namedFlavor("dark"), water: "#0d2a4a"}

function style({basemap, glyphs, sprite}) {
  const origin = location.origin
  const s = {version: 8, sources: {}, layers: [{id: "background", type: "background", paint: {"background-color": "#111"}}]}
  if (glyphs) s.glyphs = `${origin}${glyphs}/{fontstack}/{range}.pbf`
  if (sprite) s.sprite = `${origin}${sprite}`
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
    // No points of interest (marinas, shops…): only riders should catch the eye.
    // Drop the layers that would request glyphs or sprites we do not have.
    s.layers = protomapsLayers("basemap", FLAVOR, {lang: "it"}).filter(l => l.id !== "pois" &&
      (glyphs || l.type !== "symbol") && (sprite || !(l.layout && l.layout["icon-image"])))
  }
  return s
}

const emptyFC = () => ({type: "FeatureCollection", features: []})

export const MapHook = {
  mounted() {
    const spot = JSON.parse(this.el.dataset.spot)
    const assets = {
      basemap: this.el.dataset.basemap || null,
      glyphs: this.el.dataset.glyphs || null,
      sprite: this.el.dataset.sprite || null,
    }
    const basemap = assets.basemap
    this.tags = new Map()
    this.selected = null

    this.map = new maplibregl.Map({
      container: this.el,
      style: style(assets),
      center: spot.center,
      zoom: spot.zoom || 13,
      attributionControl: basemap ? {compact: false} : false,
    })
    this.map.addControl(new maplibregl.NavigationControl({showCompass: true}), "top-right")
    this.map.addControl(new maplibregl.ScaleControl({unit: "metric"}), "bottom-left")

    this.map.on("load", () => {
      // Spot layers go under the basemap labels so place names stay readable.
      const labels = this.map.getStyle().layers.find(l => l.type === "symbol")
      const under = layer => this.map.addLayer(layer, labels && labels.id)
      this.map.addSource("spot", {type: "geojson", data: spot.features})
      // The basemap already shows the water; draw the spot's own only without it.
      if (!basemap) under({id: "spot-water", type: "fill", source: "spot", filter: ["==", ["get", "role"], "water"],
        paint: {"fill-color": "#0b3d6e", "fill-opacity": 0.9}})
      under({id: "spot-zones", type: "fill", source: "spot", filter: ["==", ["get", "role"], "launch_zone"],
        paint: {"fill-color": "#00e676", "fill-opacity": 0.18}})
      under({id: "spot-zones-outline", type: "line", source: "spot", filter: ["==", ["get", "role"], "launch_zone"],
        paint: {"line-color": "#00e676", "line-width": 2}})

      this.map.addLayer({id: "station", type: "circle", source: "spot", filter: ["==", ["get", "role"], "station"],
        paint: {"circle-radius": 9, "circle-color": "#ffffff", "circle-stroke-color": "#000", "circle-stroke-width": 3}})

      this.map.addSource("tails", {type: "geojson", data: emptyFC()})
      this.map.addLayer({id: "tails", type: "line", source: "tails",
        paint: {"line-color": ["get", "color"], "line-width": 2, "line-opacity": 0.7}})

      this.map.addSource("tags", {type: "geojson", data: emptyFC()})
      this.map.addLayer({id: "tag-halo", type: "circle", source: "tags",
        filter: ["in", ["get", "level"], ["literal", ["sos", "alert"]]],
        paint: {"circle-radius": 22, "circle-color": ["get", "color"], "circle-opacity": 0.35}})
      this.map.addLayer({id: "tags", type: "circle", source: "tags",
        paint: {
          "circle-radius": ["case", ["get", "selected"], 12, 9],
          "circle-color": ["get", "color"],
          "circle-stroke-color": ["case", ["get", "selected"], "#ffffff", "#000000"],
          "circle-stroke-width": 3,
        }})

      this.map.on("click", "tags", e => {
        const id = e.features[0].properties.id
        this.pushEvent("select", {id})
      })
      this.map.on("mouseenter", "tags", () => this.map.getCanvas().style.cursor = "pointer")
      this.map.on("mouseleave", "tags", () => this.map.getCanvas().style.cursor = "")

      // Flash SOS / ALERT markers.
      let on = true
      this.flash = setInterval(() => {
        on = !on
        if (this.map.getLayer("tag-halo")) this.map.setPaintProperty("tag-halo", "circle-opacity", on ? 0.45 : 0.05)
      }, 500)

      this.pushEvent("map_ready", {})
    })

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
      const t = this.tags.get(id)
      if (fly && t && t.lat != null) this.map.flyTo({center: [t.lon, t.lat], zoom: Math.max(this.map.getZoom(), 14)})
      this.render()
    })
    this.handleEvent("chime", ({level}) => chime(level))
  },

  render() {
    if (!this.map.getSource("tags")) return
    const points = emptyFC()
    const tails = emptyFC()
    for (const t of this.tags.values()) {
      if (t.lat == null) continue
      const color = LEVEL_COLORS[t.level] || LEVEL_COLORS.ok
      points.features.push({type: "Feature", geometry: {type: "Point", coordinates: [t.lon, t.lat]},
        properties: {id: t.id, level: t.level, color, selected: t.id === this.selected}})
      if (t.track && t.track.length > 1) {
        tails.features.push({type: "Feature", geometry: {type: "LineString", coordinates: t.track}, properties: {color}})
      }
    }
    this.map.getSource("tags").setData(points)
    this.map.getSource("tails").setData(tails)
  },

  destroyed() {
    clearInterval(this.flash)
    this.map && this.map.remove()
  },
}

// Soft chime for WATCH, a sharper triple beep for ALERT / SOS (spec 14.2).
// Browsers only allow audio after a user gesture; the physical alarm is primary.
let audio = null
function chime(level) {
  try {
    audio = audio || new (window.AudioContext || window.webkitAudioContext)()
    const beeps = level === "watch" ? [[660, 0, 0.25]] : [[1200, 0, 0.15], [1200, 0.25, 0.15], [1200, 0.5, 0.15]]
    for (const [freq, at, dur] of beeps) {
      const o = audio.createOscillator()
      const g = audio.createGain()
      o.frequency.value = freq
      g.gain.setValueAtTime(level === "watch" ? 0.15 : 0.4, audio.currentTime + at)
      g.gain.exponentialRampToValueAtTime(0.001, audio.currentTime + at + dur)
      o.connect(g).connect(audio.destination)
      o.start(audio.currentTime + at)
      o.stop(audio.currentTime + at + dur)
    }
  } catch (_e) {
    // Audio unavailable: visual cues remain.
  }
}
