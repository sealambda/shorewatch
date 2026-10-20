// The map's key (spec 14.4, ADR 0128): only the symbols on the map now, with
// how many riders are behind each rider mark; "All symbols" lists the rest.
// Built by the map hook inside #map, which LiveView never patches.

import { isLevel, type Marks } from "./map_marks"

// What the hook counted on its last render.
export interface KeyCounts {
  riding: number
  stopped: number
  unheard: number
  idle: number
  info: number
  watch: number
  alert: number
  sos: number
  rescue: number
  drift: number
  search: number
  via: number
}

export interface KeyStatic {
  station: boolean
  zones: boolean
  rings: boolean
  ferry: boolean
  marina: boolean
  slipway: boolean
}

interface Entry {
  icon: string
  label: string
  count?: number
  // Shown only while present on the map; static entries carry a boolean.
  present: boolean
  // The chart's fixed furniture, learnt once: listed under All symbols.
  place?: true
}

const STORE = "shorewatch.key"
const css = (name: string) => `var(--color-${name})`

// A level shape from the shared set, with the SOS letters; the same geometry
// as LiveCommon.level_mark/1 and the canvas markers.
function levelIcon(marks: Marks, level: string, hollow = false): string {
  const shapeName = level === "ok" ? "chevron" : level === "stopped" ? "dot" : marks.levels[level]
  const d = shapeName === undefined ? "" : (marks.shapes[shapeName] ?? "")
  const fill = level === "ok" || level === "stopped" ? (hollow ? css("paper") : css("ink")) : fillOf(level)
  const stroke =
    level === "ok" || level === "stopped"
      ? hollow
        ? css("ink")
        : css("paper")
      : level === "idle"
        ? css("muted")
        : css("ink")
  const width = level === "idle" ? 3 : hollow ? 2.5 : 2
  const sos =
    level === "sos"
      ? `<text x="16" y="19.4" text-anchor="middle" font-size="9.5" font-weight="800" fill="${css("paper")}">SOS</text>`
      : ""
  const rotate = level === "ok" ? ' transform="rotate(45 16 16)"' : ""
  return `<svg viewBox="0 0 32 32" aria-hidden="true"><path d="${d}" fill="${fill}" stroke="${stroke}" stroke-width="${width}" stroke-linejoin="round"${rotate}/>${sos}</svg>`
}

function fillOf(level: string): string {
  if (level === "idle") return css("paper")
  return isLevel(level) ? css(`lvl-${level}`) : css("ink")
}

function glyphIcon(marks: Marks, name: string, color: string): string {
  const d = marks.glyphs[name] ?? ""
  return `<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="${color}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`
}

// Line symbols drawn as on the map.
const LINES = {
  drift: `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 13 11 5" stroke="${css("ink")}" stroke-width="2" stroke-dasharray="2 2"/><path d="M14 2 12.5 8.5 7.5 3.5z" fill="${css("ink")}"/></svg>`,
  search: `<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6.5" fill="none" stroke="${css("ink")}" stroke-width="1.2"/><path d="M8 8 15 1" stroke="${css("ink")}" stroke-width="2" stroke-linecap="round" stroke-dasharray="0.1 3"/></svg>`,
  via: `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 13 12 4" stroke="${css("ink")}" stroke-width="2" stroke-linecap="round" stroke-dasharray="0.1 3"/><circle cx="12.5" cy="3.5" r="2.5" fill="${css("paper")}" stroke="${css("ink")}" stroke-width="1.5"/></svg>`,
  zone: `<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" fill="${css("ink")}" fill-opacity="0.06" stroke="${css("ink")}" stroke-width="1.5" stroke-dasharray="2 2"/></svg>`,
  rings: `<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6.5" fill="none" stroke="${css("ink")}" stroke-opacity="0.45" stroke-dasharray="3 2"/><circle cx="8" cy="8" r="3" fill="none" stroke="${css("ink")}" stroke-opacity="0.45" stroke-dasharray="3 2"/></svg>`,
  ferry: `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M1 12 15 4" stroke="${css("route")}" stroke-width="2" stroke-dasharray="3 1.5"/></svg>`,
}

function entries(marks: Marks, c: KeyCounts, s: KeyStatic): Entry[] {
  const g = glyphIcon
  return [
    { icon: levelIcon(marks, "ok"), label: "Riding", count: c.riding, present: c.riding > 0 },
    { icon: levelIcon(marks, "stopped"), label: "Stopped", count: c.stopped, present: c.stopped > 0 },
    { icon: levelIcon(marks, "ok", true), label: "Not heard lately", count: c.unheard, present: c.unheard > 0 },
    { icon: levelIcon(marks, "idle"), label: "Idle", count: c.idle, present: c.idle > 0 },
    { icon: levelIcon(marks, "info"), label: "Info", count: c.info, present: c.info > 0 },
    { icon: levelIcon(marks, "watch"), label: "Watch", count: c.watch, present: c.watch > 0 },
    { icon: levelIcon(marks, "alert"), label: "Alert", count: c.alert, present: c.alert > 0 },
    { icon: levelIcon(marks, "sos"), label: "SOS", count: c.sos, present: c.sos > 0 },
    { icon: g(marks, "lifebuoy", css("help")), label: "Help coming", count: c.rescue, present: c.rescue > 0 },
    { icon: LINES.drift, label: "Drift, next 5 min", count: c.drift, present: c.drift > 0 },
    { icon: LINES.search, label: "Silent: if drifting, if riding", count: c.search, present: c.search > 0 },
    { icon: LINES.via, label: "Heard via another rider", count: c.via, present: c.via > 0 },
    { icon: stationIcon(marks), label: "Station", present: s.station, place: true },
    { icon: LINES.zone, label: "Launch zone", present: s.zones, place: true },
    { icon: LINES.rings, label: "Distance from the station", present: s.rings, place: true },
    { icon: LINES.ferry, label: "Ferry route", present: s.ferry, place: true },
    { icon: g(marks, "anchor", css("ink-2")), label: "Marina", present: s.marina, place: true },
    { icon: g(marks, "slipway", css("ink-2")), label: "Slipway", present: s.slipway, place: true },
  ]
}

function stationIcon(marks: Marks): string {
  return `<svg viewBox="0 0 28 28" aria-hidden="true"><rect x="1" y="1" width="26" height="26" rx="5" fill="${css("ink")}"/><g transform="translate(4 4) scale(0.833)" fill="none" stroke="${css("paper")}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="${marks.glyphs.tower ?? ""}"/></g></svg>`
}

const row = (e: Entry) =>
  `<li><span class="sw-key-icon">${e.icon}</span><span>${e.label}</span>${
    e.count === undefined ? "" : `<span class="sw-key-n">${e.count}</span>`
  }</li>`

export class MapKey {
  readonly el: HTMLElement
  private open: boolean
  private all = false
  private last = ""

  constructor(
    private marks: Marks,
    wide: boolean,
  ) {
    this.el = document.createElement("div")
    this.el.className = "maplibregl-ctrl sw-key"
    this.open = readOpen() ?? wide
    this.el.addEventListener("click", (e) => this.onClick(e))
  }

  private onClick(e: MouseEvent): void {
    const t = (e.target as Element).closest("button")
    if (!t) return
    if (t.dataset.key === "toggle") {
      this.open = !this.open
      writeOpen(this.open)
    } else if (t.dataset.key === "all") this.all = !this.all
    this.last = ""
    this.draw(this.counts, this.statics)
    this.el.querySelector<HTMLButtonElement>(`button[data-key=${t.dataset.key}]`)?.focus()
  }

  private counts: KeyCounts | null = null
  private statics: KeyStatic | null = null

  // Redraws only when what it says changes: the hook calls this on every render.
  draw(counts: KeyCounts | null, statics: KeyStatic | null): void {
    this.counts = counts
    this.statics = statics
    if (!counts || !statics) return
    const list = entries(this.marks, counts, statics)
    const sig = JSON.stringify([this.open, this.all, list.map((e) => [e.present, e.count])])
    if (sig === this.last) return
    this.last = sig
    this.el.innerHTML = this.open ? this.panel(list) : SHUT
    this.el.classList.toggle("sw-key-open", this.open)
  }

  private panel(list: Entry[]): string {
    const here = list.filter((e) => e.present && !e.place)
    const places = list.filter((e) => e.present && e.place)
    const rest = list.filter((e) => !e.present && !e.place)
    const section = (title: string, es: Entry[], cls = "") =>
      es.length ? `<p class="sw-key-sub">${title}</p><ul class="${cls}">${es.map(row).join("")}</ul>` : ""
    const more = this.all ? section("The chart", places) + section("Not on the map now", rest, "sw-key-rest") : ""
    const all = `<button type="button" data-key="all" class="sw-key-all" aria-expanded="${this.all}">${
      this.all ? "Fewer symbols" : "All symbols"
    }</button>`
    return `<div class="sw-key-head"><span>On the map</span>${HIDE}</div><ul>${here.map(row).join("")}</ul>${more}${all}`
  }
}

// Shut, the key is one button with the three trouble shapes on it.
const SHUT = `<button type="button" data-key="toggle" class="sw-key-toggle" aria-expanded="false"><svg viewBox="0 0 30 12" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><path d="M5 1.5 9.5 10.5h-9z"/><path d="M15 1 20 6l-5 5-5-5z"/><circle cx="25" cy="6" r="4.3"/></svg>Key</button>`
const HIDE = `<button type="button" data-key="toggle" class="sw-key-x" aria-expanded="true" aria-label="Hide the key"><svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg></button>`

// Remembered per browser; storage can be missing or refuse (private mode).
function readOpen(): boolean | null {
  try {
    const v = localStorage.getItem(STORE)
    return v === null ? null : v === "1"
  } catch (_e) {
    return null
  }
}

function writeOpen(open: boolean): void {
  try {
    localStorage.setItem(STORE, open ? "1" : "0")
  } catch (_e) {
    // Not remembered: the key still works.
  }
}
