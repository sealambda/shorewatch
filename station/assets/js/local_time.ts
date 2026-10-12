// The viewer's local clock beside UTC (spec 14.4, ADR 0109). The browser
// knows where the phone is, so the station needs no time-zone setting.
// The server renders "HH:MM:SS UTC" after this element; a viewer whose zone
// is UTC gets that once, not twice.
import { ViewHook } from "phoenix_live_view"

export class LocalTimeHook extends ViewHook {
  override mounted() {
    const t = new Date((this.el as HTMLTimeElement).dateTime)
    if (Number.isNaN(t.getTime()) || t.getTimezoneOffset() === 0) return
    const local = t.toLocaleTimeString("en-GB", {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      timeZoneName: "short",
    })
    this.el.textContent = `${local} · `
  }
}
