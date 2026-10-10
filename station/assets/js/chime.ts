// Soft chime for WATCH, a sharper triple beep for ALERT / SOS (spec 14.2).
// Browsers only allow audio after a user gesture; the physical alarm is primary.
let audio: AudioContext | null = null
export function chime(level: string): void {
  try {
    audio = audio ?? new AudioContext()
    // A context made before any user gesture starts suspended, and this one is
    // reused: resume it each time, so a chime after the first click sounds.
    if (audio.state === "suspended") void audio.resume()
    const beeps: [number, number, number][] =
      level === "watch"
        ? [[660, 0, 0.25]]
        : [
            [1200, 0, 0.15],
            [1200, 0.25, 0.15],
            [1200, 0.5, 0.15],
          ]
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
