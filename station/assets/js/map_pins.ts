// Edge pins (spec 14.4, ADR 0128): a rider with an open WATCH, ALERT or SOS
// outside the view is pinned to the map's edge, in its direction, with its
// level mark, name and distance from the station. A tap selects the rider.

import { type Cover, fmtDistance, glyphTransform, type LngLat, type Marks, metres } from "./map_marks"

export interface PinTag {
  id: number
  name: string
  level: string
  glyph: string | null
  rank: number
  at: LngLat
}

type Side = "left" | "right" | "top" | "bottom"
interface Placed {
  t: PinTag
  x: number
  y: number
  side: Side
  angle: number
}

// The map's own controls, by corner, as the hook measured them.
export interface Corners {
  tl: Box
  tr: Box
  bl: Box
  br: Box
}
interface Box {
  w: number
  h: number
}

// The part of the map nothing covers: a rider in it is in view.
interface Free {
  l: number
  r: number
  t: number
  b: number
}

const M = 12
const GAP = 6

// Where the ray from the free area's centre to a rider out of view leaves
// it, or null while the rider is in view.
function place(t: PinTag, p: { x: number; y: number }, f: Free): Placed | null {
  if (p.x >= f.l && p.x <= f.r && p.y >= f.t && p.y <= f.b) return null
  const l = f.l + M
  const r = f.r - M
  const top = f.t + M
  const b = f.b - M
  const cx = (l + r) / 2
  const cy = (top + b) / 2
  const dx = p.x - cx
  const dy = p.y - cy
  const tx = dx > 0 ? (r - cx) / dx : dx < 0 ? (l - cx) / dx : Infinity
  const ty = dy > 0 ? (b - cy) / dy : dy < 0 ? (top - cy) / dy : Infinity
  const s = Math.min(tx, ty)
  const side: Side = tx < ty ? (dx > 0 ? "right" : "left") : dy > 0 ? "bottom" : "top"
  return { t, x: cx + dx * s, y: cy + dy * s, side, angle: (Math.atan2(dy, dx) * 180) / Math.PI }
}

// The stretch of each edge clear of the corner controls; a bottom corner
// under a covering sheet does not count.
function lanes(f: Free, k: Corners, covered: boolean): Record<Side, [number, number]> {
  const bl = covered ? 0 : k.bl.h
  const br = covered ? 0 : k.br.h
  return {
    left: [f.t + Math.max(M, k.tl.h + GAP), f.b - Math.max(M, bl + GAP)],
    right: [f.t + Math.max(M, k.tr.h + GAP), f.b - Math.max(M, br + GAP)],
    top: [f.l + Math.max(M, k.tl.w + GAP), f.r - Math.max(M, k.tr.w + GAP)],
    bottom: [f.l + Math.max(M, (covered ? 0 : k.bl.w) + GAP), f.r - Math.max(M, (covered ? 0 : k.br.w) + GAP)],
  }
}

const NS = "http://www.w3.org/2000/svg"
const css = (name: string) => `var(--color-${name})`

function mark(marks: Marks, t: PinTag): SVGSVGElement {
  const svg = document.createElementNS(NS, "svg")
  svg.setAttribute("viewBox", "0 0 32 32")
  svg.setAttribute("aria-hidden", "true")
  svg.classList.add("sw-pin-mark")
  const shape = document.createElementNS(NS, "path")
  shape.setAttribute("d", marks.shapes[marks.levels[t.level] ?? ""] ?? "")
  shape.setAttribute("fill", css(`lvl-${t.level}`))
  shape.setAttribute("stroke", css("ink"))
  shape.setAttribute("stroke-width", "2")
  shape.setAttribute("stroke-linejoin", "round")
  svg.append(shape)
  const on = t.level === "watch" || t.level === "alert" ? css("ink") : css("paper")
  if (t.glyph === "sos") {
    const text = document.createElementNS(NS, "text")
    for (const [k, v] of Object.entries({ x: "16", y: "19.4", "text-anchor": "middle", "font-size": "9.5" }))
      text.setAttribute(k, v)
    text.setAttribute("font-weight", "800")
    text.setAttribute("fill", on)
    text.textContent = "SOS"
    svg.append(text)
  } else if (t.glyph && marks.glyphs[t.glyph]) {
    const [tx, ty, s] = glyphTransform(t.level)
    const g = document.createElementNS(NS, "path")
    g.setAttribute("d", marks.glyphs[t.glyph] ?? "")
    g.setAttribute("transform", `translate(${tx} ${ty}) scale(${s})`)
    g.setAttribute("fill", "none")
    g.setAttribute("stroke", on)
    g.setAttribute("stroke-width", "2.75")
    g.setAttribute("stroke-linecap", "round")
    g.setAttribute("stroke-linejoin", "round")
    svg.append(g)
  }
  return svg
}

function arrow(angle: number): SVGSVGElement {
  const svg = document.createElementNS(NS, "svg")
  svg.setAttribute("viewBox", "0 0 16 16")
  svg.setAttribute("aria-hidden", "true")
  svg.classList.add("sw-pin-arrow")
  svg.style.transform = `rotate(${Math.round(angle)}deg)`
  const p = document.createElementNS(NS, "path")
  p.setAttribute("d", "M3 8h9M8.5 4 12.5 8 8.5 12")
  p.setAttribute("fill", "none")
  p.setAttribute("stroke", "currentColor")
  p.setAttribute("stroke-width", "2.2")
  p.setAttribute("stroke-linecap", "round")
  p.setAttribute("stroke-linejoin", "round")
  svg.append(p)
  return svg
}

export class EdgePins {
  readonly el: HTMLDivElement

  constructor(
    private marks: Marks,
    private max: number,
    onPick: (id: number) => void,
    onMore: () => void,
  ) {
    this.el = document.createElement("div")
    this.el.className = "sw-pins"
    this.el.addEventListener("click", (e) => {
      const b = (e.target as Element).closest<HTMLButtonElement>("button")
      if (!b) return
      if (b.dataset.more) onMore()
      else if (b.dataset.id) onPick(Number(b.dataset.id))
    })
  }

  update(
    project: (at: LngLat) => { x: number; y: number },
    tags: PinTag[],
    station: LngLat | null,
    c: Cover,
    k: Corners,
  ): void {
    const w = this.el.clientWidth
    const h = this.el.clientHeight
    const f: Free = { l: c.left, r: w - c.right, t: c.top, b: h - c.bottom }
    const off: Placed[] = []
    for (const t of tags) {
      const p = place(t, project(t.at), f)
      if (p) off.push(p)
    }
    off.sort((a, b) => b.t.rank - a.t.rank || a.t.name.localeCompare(b.t.name))
    const shown = off.slice(0, this.max)
    this.el.replaceChildren()
    for (const p of shown) this.el.append(this.pin(p, station))
    this.spread(shown, f, lanes(f, k, c.bottom > 0), w, h)
    const rest = off.length - shown.length
    if (rest > 0) {
      const more = document.createElement("button")
      more.type = "button"
      more.className = "sw-pin sw-pin-more"
      more.dataset.more = "1"
      more.textContent = `+${rest} more off the map`
      more.style.bottom = `${h - f.b + M}px`
      this.el.append(more)
    }
  }

  private pin(p: Placed, station: LngLat | null): HTMLButtonElement {
    const b = document.createElement("button")
    b.type = "button"
    b.className = `sw-pin sw-pin-${p.side}`
    b.dataset.id = String(p.t.id)
    const name = document.createElement("span")
    name.className = "sw-pin-name"
    name.textContent = p.t.name
    b.append(mark(this.marks, p.t), name)
    if (station) {
      const d = document.createElement("span")
      d.className = "sw-pin-d"
      d.textContent = fmtDistance(metres(station, p.t.at))
      b.append(d)
    }
    b.append(arrow(p.angle))
    b.setAttribute("aria-label", `${p.t.name}, ${p.t.level.toUpperCase()}, off the map: show`)
    return b
  }

  // Pins on one edge are pushed apart along it, inside its lane.
  private spread(shown: Placed[], f: Free, lane: Record<Side, [number, number]>, w: number, h: number): void {
    const kids = [...this.el.children] as HTMLElement[]
    const items = shown.map((p, i) => ({ p, el: kids[i] as HTMLElement }))
    for (const side of ["left", "right", "top", "bottom"] as const) {
      const vertical = side === "left" || side === "right"
      const row = items.filter((i) => i.p.side === side)
      row.sort((a, b) => (vertical ? a.p.y - b.p.y : a.p.x - b.p.x))
      const [lo, hi] = lane[side]
      let next = lo
      for (const { p, el } of row) {
        const size = vertical ? el.offsetHeight : el.offsetWidth
        const at = Math.max(lo, Math.min(Math.max((vertical ? p.y : p.x) - size / 2, next), hi - size))
        next = at + size + GAP
        if (vertical) {
          el.style.top = `${at}px`
          if (side === "left") el.style.left = `${f.l + M}px`
          else el.style.right = `${w - f.r + M}px`
        } else {
          el.style.left = `${at}px`
          if (side === "top") el.style.top = `${f.t + M}px`
          else el.style.bottom = `${h - f.b + M}px`
        }
      }
    }
  }
}
