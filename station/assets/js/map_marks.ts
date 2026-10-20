// Levels and marks shared by the map hook, its key and its edge pins.

export type LngLat = [number, number]

// Pixels of the map hidden under the page's own panels, per side.
export interface Cover {
  top: number
  right: number
  bottom: number
  left: number
}

// StationWeb.Present.marks/0: SVG path data by name, and the shape per level.
export interface Marks {
  shapes: Record<string, string>
  glyphs: Record<string, string>
  levels: Record<string, string>
}

export const RANK = { idle: 0, ok: 1, info: 2, watch: 3, alert: 4, sos: 5 }
export type Level = keyof typeof RANK
export const isLevel = (l: string | undefined): l is Level => l !== undefined && Object.hasOwn(RANK, l)

// Centre a 24-unit glyph in the 32-unit shape, as LiveCommon.level_mark/1
// does; the triangle's centre sits low.
export function glyphTransform(level: string): [number, number, number] {
  if (level === "watch") return [10.25, 13.25, 0.48]
  if (level === "alert") return [9.5, 9.5, 0.54]
  return [8.8, 8.8, 0.6]
}

// Great-circle metres between two points.
export function metres([lon1, lat1]: LngLat, [lon2, lat2]: LngLat): number {
  const r = Math.PI / 180
  const a =
    Math.sin(((lat2 - lat1) * r) / 2) ** 2 +
    Math.cos(lat1 * r) * Math.cos(lat2 * r) * Math.sin(((lon2 - lon1) * r) / 2) ** 2
  return 2 * 6_371_000 * Math.asin(Math.sqrt(a))
}

export const fmtDistance = (m: number) => (m < 1000 ? `${Math.round(m)} m` : `${(m / 1000).toFixed(1)} km`)
