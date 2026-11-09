# 0138 — The twin demo runs under process-compose, one terminal per component

Date: 2026-11-09 · Status: Proposed (Giorgio asked for it, 2026-11-09) · Spec 11.4 · Builds on [0006](0006-twin-interface-contract.md), [0137](0137-gmdss-rules-for-several-stations-and-operators.md)

## Context

`just twin` ran everything in one VM and one terminal: `mix station.twin` started `sim twin` as a port, logged its lines through `Logger`, relayed stdin to the twin's control interface and prefixed the extra stations' output. Phoenix's log, the twin's events and the control commands typed in all shared one screen. Nobody could open IEx on the station either, since the task owned stdin.

The parts were already separable: `sim twin` takes commands on its own stdin and a fixed `--control` address, and `mix station.twin --attach` joins a running twin (ADR 0137).

## Decision

- **process-compose runs the demo.** `process-compose.yaml` at the repo root has `twin`, `station`, a disabled `station-2` and a disabled `rib`. Every process is interactive, so each gets its own terminal in the TUI: Tab focuses one and Ctrl-A Esc leaves it. The stations start once the twin's `GET /discovery` answers. `just twin` builds first, so a first build or a compile error shows in the plain terminal, then runs `process-compose up` with its API on port 7701. `just twin-stations` names the processes, which starts `station-2` too.
- **Each component keeps its own stdin.** The twin's terminal takes control commands (`sos 7`) and shows its `--log` events. Each station runs `iex -S mix station.twin --attach … --watch`, so its terminal is IEx with Phoenix's log.
- **The task supports IEx in attach mode only.** IEx starts its shell once the task returns, so under IEx the task follows spot changes from a process of its own and returns. Starting a twin or `--all-stations` under IEx raises, since their ports belong to the task's process. `--watch` gives an attached VM the asset watchers, and `--station-id` defaults to the first station.
- **The tests are unchanged.** The e2e suite, the soak and `--all-stations` still start the twin from the station's VM: they need no TUI and stay deterministic.

## Alternatives

- **mprocs.** It is a TUI with a terminal per process, like process-compose's interactive mode. But it cannot start the station after a readiness probe, and it has no API or log files. Rejected.
- **overmind or a tmux/zellij layout.** Each needs tmux or zellij, and neither starts the station after a readiness probe. Rejected.
- **devenv, process-compose-flake or services-flake.** All three run process-compose underneath. They would replace the flake's dev shell or add a flake input to generate one YAML file. Rejected: the dev shell provides `process-compose`, and the YAML stays readable on its own.
- **Keep one terminal and split the output in the task.** Prefixing or filtering lines still leaves one stdin. Rejected.

## Consequences

- Spec 11.4. The dev shell gains `process-compose`, `curl` (the readiness probe) and `jq`, which reads the RIB's pty from `/discovery`.
- The twin gets the scenario's absolute path. Its `ready` line hands the spot file on as given, and the stations run in `station/`.
- An interactive process's output exists only in its TUI terminal: `process-compose process logs` has nothing for it, and process-compose writes no log file for it.
- The twin's control port is fixed at 7700 (`TWIN_PORT`) and process-compose's API at 7701, so two demos cannot run side by side without changing both.
- Restarting the twin alone gives a new world whose tags start their sequence numbers from zero, and the running stations reject them as replays (spec 6.5). Restart the stations too, or quit and run `just twin` again.
