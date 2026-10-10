// Minimal types for the untyped imports in app.ts: only what is used.

// deps/phoenix ships no types; LiveSocket takes the Socket class itself, and
// LiveView's own declarations name Channel (opaque here).
declare module "phoenix" {
  export class Socket {
    constructor(endPoint: string, opts?: object)
  }
  export class Channel {}
}

// Imported for its side effects (method=PUT/DELETE links).
declare module "phoenix_html" {}

// Written by the LiveView compiler to _build/<env>/phoenix-colocated/station.
declare module "phoenix-colocated/station" {
  import type { HooksOptions } from "phoenix_live_view"
  export const hooks: HooksOptions
}

// esbuild emits imported CSS next to the bundle (app.css).
declare module "*.css" {}

// esbuild defines process.env.NODE_ENV ("production" when minifying).
declare const process: { env: { NODE_ENV?: string } }
