// Include phoenix_html to handle method=PUT/DELETE in forms and buttons.
import "phoenix_html"
// Establish Phoenix Socket and LiveView configuration.
import { Socket } from "phoenix"
import { LiveSocket } from "phoenix_live_view"
import { hooks as colocatedHooks } from "phoenix-colocated/station"
import topbar from "../vendor/topbar"
import { chime, startAlarm } from "./chime"
import { CoverageHook } from "./coverage_hook"
import { LocalTimeHook } from "./local_time"
import { MapHook } from "./map_hook"

// The development-only live reloader (phoenix_live_reload), as far as used here.
interface LiveReloader {
  enableServerLogs(): void
  enableEditorShortcuts(keys: { caller: string; definition: string }): void
}

declare global {
  interface Window {
    liveSocket: LiveSocket
    liveReloader?: LiveReloader
  }
  interface WindowEventMap {
    // StationWeb.LiveCommon.on_alert/2: push_event(socket, "chime", %{level: alert.level}).
    "phx:chime": CustomEvent<{ level: string }>
    "phx:live_reload:attached": CustomEvent<LiveReloader>
  }
}

// The root layout always renders this meta tag.
const csrfToken = document.querySelector("meta[name='csrf-token']")?.getAttribute("content") ?? ""
const liveSocket = new LiveSocket("/live", Socket, {
  longPollFallbackMs: 2500,
  params: { _csrf_token: csrfToken },
  hooks: { ...colocatedHooks, Map: MapHook, LocalTime: LocalTimeHook, CoverageMap: CoverageHook },
})

// Show progress bar on live navigation and form submits
topbar.config({ barColors: { 0: "#29d" }, shadowColor: "rgba(0, 0, 0, .3)" })
window.addEventListener("phx:page-loading-start", (_info) => topbar.show(300))
window.addEventListener("phx:page-loading-stop", (_info) => topbar.hide())

// The alert chime is pushed by every page (StationWeb.LiveCommon.on_alert/2).
window.addEventListener("phx:chime", ({ detail }) => chime(detail.level))
// ALERT and SOS repeat until acknowledged; a banner shows while sound is blocked (ADR 0085).
startAlarm()

// connect if there are any LiveViews on the page
liveSocket.connect()

// expose liveSocket on window for web console debug logs and latency simulation:
// >> liveSocket.enableDebug()
// >> liveSocket.enableLatencySim(1000)  // enabled for duration of browser session
// >> liveSocket.disableLatencySim()
window.liveSocket = liveSocket

// Development only: stream server logs to the browser console, and click with
// "c" (caller) or "d" (definition) held to open the HEEx source in PLUG_EDITOR.
if (process.env.NODE_ENV === "development") {
  window.addEventListener("phx:live_reload:attached", ({ detail: reloader }) => {
    reloader.enableServerLogs()
    reloader.enableEditorShortcuts({ caller: "c", definition: "d" })
    window.liveReloader = reloader
  })
}
