// The station's sound until the M8 GPIO alarm (spec 14.2, 14.4, ADR 0085):
// a soft chime for a new WATCH, and for ALERT / SOS a pattern that repeats
// while the server's alarm level (#alarm-sound, rendered by every page) says
// so. Web Audio oscillators only: nothing to fetch.

type Beep = [freq: number, at: number, dur: number]

const PATTERNS: Record<string, Beep[]> = {
  watch: [[660, 0, 0.25]],
  alert: [
    [1200, 0, 0.15],
    [1200, 0.25, 0.15],
    [1200, 0.5, 0.15],
  ],
  // A two-tone siren, so SOS is told from ALERT by ear.
  sos: [0, 1, 2, 3, 4, 5].map((i): Beep => [i % 2 === 0 ? 1400 : 1000, i * 0.2, 0.18]),
}
const RANK: Record<string, number> = { alert: 1, sos: 2 }
// A sound this recent (the new-alert chime pushed with the same change) is not doubled.
const DEDUP_MS = 2000

let audio: AudioContext | null = null
let lastAt = -Infinity

function context(): AudioContext | null {
  try {
    if (!audio) {
      audio = new AudioContext()
      audio.onstatechange = showBanner
    }
    return audio
  } catch (_e) {
    return null
  }
}

export function chime(level: string): void {
  const ctx = context()
  const beeps = PATTERNS[level]
  if (!ctx || !beeps) return
  lastAt = performance.now()
  // A context made before any user gesture starts suspended; resume each time,
  // so a chime after the first tap sounds.
  if (ctx.state === "suspended") void ctx.resume()
  try {
    const gain = level === "watch" ? 0.15 : 0.4
    for (const [freq, at, dur] of beeps) {
      const o = ctx.createOscillator()
      const g = ctx.createGain()
      o.frequency.value = freq
      g.gain.setValueAtTime(gain, ctx.currentTime + at)
      g.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + at + dur)
      o.connect(g).connect(ctx.destination)
      o.start(ctx.currentTime + at)
      o.stop(ctx.currentTime + at + dur)
    }
  } catch (_e) {
    // Audio unavailable: visual cues remain.
  }
}

// The banner says sound is off while the browser blocks it (no tap yet).
function showBanner(): void {
  const banner = document.getElementById("sound-banner")
  if (banner) banner.hidden = audio?.state === "running"
}

function unlock(): void {
  void context()?.resume().then(showBanner, showBanner)
}

let lastLevel = ""

function tick(): void {
  // Live navigation renders a fresh banner, hidden: say again whether sound is off.
  showBanner()
  const el = document.getElementById("alarm-sound")
  const level = el?.dataset.level ?? ""
  const period = Number(el?.dataset.repeatMs ?? "5000")
  const rising = (RANK[level] ?? 0) > (RANK[lastLevel] ?? 0)
  lastLevel = level
  if (!RANK[level]) return
  const since = performance.now() - lastAt
  if (since >= period || (rising && since >= DEDUP_MS)) chime(level)
}

export function startAlarm(): void {
  context()
  showBanner()
  // Any tap counts as the gesture the browser waits for, the banner's too.
  document.addEventListener("pointerdown", unlock, { capture: true })
  document.addEventListener("keydown", unlock, { capture: true })
  setInterval(tick, 1000)
}
