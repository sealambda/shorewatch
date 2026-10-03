# Architecture decision records

One short record per decision, numbered in order. Format: context, decision, consequences. Change the spec in `docs/spec/` first, then the code, then add or supersede an ADR here.

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-core-crate-name.md) | `core` crate is packaged as `beacon-core` | Accepted |
| [0002](0002-project-metadata.md) | Licence, repository host, first profile, codename | Accepted |
| [0003](0003-tag-state-machine-clarifications.md) | Tag state machine clarifications | Accepted |
| [0004](0004-bucketed-duty-ledger.md) | Bucketed, conservative duty-cycle ledger | Accepted |
| [0005](0005-core-api-and-dependencies.md) | Core API shape, time base and pinned crates | Accepted |
| [0006](0006-twin-interface-contract.md) | Digital-twin interface contract | Accepted |
| [0007](0007-coverage-raster-contract.md) | Coverage raster contract | Accepted |

ADR number ranges while workstreams run in parallel: 0010–0019 simulator and twin, 0020–0029 station, 0030–0039 firmware, 0040–0049 analysis (coverage, replay tooling, calibration).
