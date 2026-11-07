## 7. Tag behaviour

The tag escalates from riding to stopped to a local pre-alert the rider can cancel, and only then to an ALERT broadcast; SOS is one 3-second press away from any state. The state machine lives in `core::state` and is pure: inputs plus time in, state and actions out.

### 7.1 States

| Value | State | Meaning | Beacon interval |
| --- | --- | --- | --- |
| 0 | IDLE | Powered, not yet riding, or inside a launch zone | 30 s |
| 1 | RIDING | Speed ≥ v\_ride sustained | 15 s |
| 2 | STOPPED | Speed < v\_stop sustained, outside launch zones | 15 s |
| 3 | PRE\_ALERT | Stopped too long; buzzer warns the rider, who can cancel | 15 s |
| 4 | ALERT | Pre-alert not cancelled, or impact followed by stillness | 5 s |
| 5 | SOS | Manual SOS | 5 s |

RIDING, STOPPED and PRE\_ALERT were 10 s in the first draft; the M2 capacity sweep moved them to 15 s (ADR 0010). Low battery is a flag, not a state. Below 5% battery every interval becomes at least 60 s, except SOS, which drops only to 10 s.

### 7.2 Transitions

| From | Trigger | To | Action |
| --- | --- | --- | --- |
| Any | Button held ≥ 3 s | SOS | SOS buzz; transmit immediately |
| SOS | Button held ≥ 10 s | RIDING or STOPPED by current speed | Cancel buzz; transmit BEACON immediately |
| SOS, ALERT | SEEN level 3 received | RIDING or STOPPED by current speed | Resolved chirp |
| IDLE, STOPPED | Speed ≥ v\_ride for t\_ride\_confirm | RIDING |  |
| RIDING | Speed < v\_stop for t\_stop\_confirm | STOPPED | Start stop timer |
| STOPPED | Stop timer ≥ T\_prealert | PRE\_ALERT | Pre-alert buzz every 5 s |
| PRE\_ALERT | Short press | STOPPED | Reset stop timer; confirmation chirp |
| PRE\_ALERT | Speed ≥ v\_ride for t\_ride\_confirm | RIDING |  |
| PRE\_ALERT | Time in state ≥ T\_cancel | ALERT | Transmit immediately; open RX windows |
| RIDING, STOPPED | Impact ≥ G\_impact, then speed < v\_stop within t\_impact\_window | PRE\_ALERT with T\_cancel\_impact | Set impact\_detected until next RIDING |
| ALERT | Button held 1–3 s, then released | STOPPED | Rider reports OK; transmit immediately |
| STOPPED, PRE\_ALERT | Inside a launch zone with speed < v\_stop | IDLE | Session ends quietly on the beach |

IDLE never escalates on its own. Hard landings at speed do not trigger: speed stays above v\_stop, so no transition follows the impact.

ALERT ends only by the rider's OK, a 3 s hold (SOS), or SEEN level 3. Motion never clears it: a dragging kite moves an unconscious rider, and a false ALERT costs an operator a look while a cleared real one can cost a life (ADR 0039, owner decisions).

### 7.3 Parameters per sport profile

The wing and kite parameters, and every other profile's, live in section 24 (24.3, ADR 0115).

### 7.4 Speed and fix handling

- Use u-blox NAV-PVT ground speed at 1 Hz, median of the last 5 samples.
- Ignore samples with speed accuracy worse than 1 m/s.
- No valid fix for more than 30 s while not IDLE counts as stopped: riding riders have sky view, submerged ones do not.
- **Launch zones** are circles (lat, lon, radius) provisioned per deployment, so a rider walking up the beach does not raise alerts.

### 7.5 Button and buzzer

- **Button:** short press < 1 s = cancel a pre-alert; hold 1–3 s and release = OK in ALERT; hold 3 s = SOS; hold 10 s while in SOS = cancel SOS.
- **Buzzer patterns** (initial, to be validated for audibility in wind):
  - Pre-alert: 3 short beeps every 5 s.
  - SOS sent: 1 long beep.
  - SEEN level 1: 2 short beeps.
  - SEEN level 2: 4 short beeps.
  - Cancel or resolved: 1 short chirp.
  - Low battery: 1 short beep every 60 s.
  - Rider nearby in distress: 2 long beeps when the tag first relays a distressed tag, then at most every 60 s while it keeps relaying it (7.9, ADR 0112).
  - Not ready: 3 long beeps every 10 s while the tag cannot beacon (not provisioned, or its storage, config or seq record is unreadable; ADR 0039 #5). An unprovisioned tag on the bench beeps too, until it is provisioned.

### 7.6 Transmit scheduling and RX windows

- Interval by state (7.1) with uniform jitter of ±10% to avoid synchronised collisions.
- Transmit immediately on entering ALERT or SOS and on every cancel.
- **Repeat the first emergency frame (ADR 0122).** After a frame sent at once on entering or resuming ALERT or SOS, the tag sends one repeat after that frame's RX window has closed: at its start + airtime + `rx_close_after` + a uniform delay of up to `emergency_repeat_spread` (1 s, initial guess). It never falls inside the RX window, so it cannot cut off a SEEN. It is skipped once the tag holds `seen_received`, and it follows the duty ledger. The normal interval follows it.
- The scheduler enforces the duty-cycle ledger (360 s of airtime per rolling hour). In normal operation tags stay below 1.5%.
- **Continuous reception (ADR 0112):** the tag receives whenever it is not transmitting, in every state, while its battery is at or above `critical_battery_pct`. Below it, the tag listens only in RX windows.
- **RX window:** after every transmission in ALERT or SOS, the tag listens from TX end + 200 ms to TX end + 1500 ms. With continuous reception the window is already open, but its timing still defines the responder slots.
- **Responder slots:** the shore station transmits SEEN at its RX timestamp + 400 ms, mobile responders at + 900 ms, and a relaying tag at + 1300 ms (7.9), each with ±50 ms jitter, so all three fit in one window without colliding. A shore station that defers to another station's area answers in the **deferred slot**, + 650 ms ± 50 ms (`deferred_slot`), which ends before the mobile slot opens (14.10, ADR 0137).
- On receiving SEEN, the tag sets `seen_received` (level ≥ 1) or `responder_coming` (level 2) in its following frames, which tells the station the loop is closed: responders stop repeating a level once the tag's frames acknowledge it (14.3, ADR 0009). It keeps transmitting at the SOS or ALERT rate so rescuers keep getting positions.
- GNSS runs continuously at 1 Hz during a session; power-save modes come after M6 measurements.

### 7.8 Clarifications (v0 decisions, ADR 0003)

The 7.2 table leaves some behaviour open. These rules are normative for v0 and are covered by named tests in `rust/core/tests/transitions.rs`.

- **"RIDING or STOPPED by current speed"** means RIDING when the filtered speed is ≥ v\_ride, otherwise STOPPED. A rider between v\_stop and v\_ride lands in STOPPED, the safer side: the stop timer runs, and RIDING follows after t\_ride\_confirm if they really ride.
- **SOS cancel hold.** The button task emits `Hold3s` after 3 s and `Hold10s` after 10 s of one continuous hold. `Hold10s` cancels SOS only if SOS was entered at least 10 s before it, i.e. the hold began while already in SOS. One long press therefore cannot raise and immediately cancel SOS. `Hold3s` while in SOS does nothing.
- **Short press** acts only in PRE\_ALERT (cancel). Elsewhere it is ignored.
- **Rider OK in ALERT** takes a hold of 1–3 s, released before 3 s (`Hold1s`). A knock on the button or a wave of an unconscious rider's arm is short, and a hold past 3 s raises SOS instead. The button task emits `Hold1s` only on a release between 1 s and 3 s, so one continuous press emits exactly one of `Short`, `Hold1s` or `Hold3s` (then possibly `Hold10s`). `Hold1s` outside ALERT is ignored.
- **SEEN handling.** The tag accepts a SEEN, sent directly or carried inside a RELAY (6.7), only if it decodes under the community key, is addressed to the tag's own ID, comes from a shore-station or mobile-responder ID (the inner sender, for a relayed SEEN), acknowledges one of the tag's last 64 transmitted seqs, and passes a per-sender replay window. Levels 1 and 2 count only in SOS or ALERT; level 3 resolves only SOS or ALERT. SEEN in other states is ignored.
- **SEEN buzz.** The level-1 or level-2 buzz plays only when the acknowledged level rises within the current emergency. Responders repeat a level until the tag's frames acknowledge it (14.3), so repeating the buzz each time would be noise.
- **`seen_received` / `responder_coming` lifetime.** Set on SEEN level ≥ 1 / level 2 while in SOS or ALERT. They survive ALERT → SOS, and are cleared on entering IDLE, RIDING or STOPPED. Level 2 implies `seen_received`.
- **Resolved** (SEEN level 3) plays the chirp but does not force an immediate transmission; the next scheduled beacon reports the new state.
- **`resolved_remotely` (ADR 0122)** is set when a SEEN level 3 ends SOS or ALERT, and cleared on entering ALERT, SOS or IDLE. It survives RIDING and STOPPED, where the resolution lands, so frames after the next state change still carry it. It is not retained across a reset. The station latches it (14.2).
- **Impact.** An `Impact` with g ≥ G\_impact arms a t\_impact\_window window only in RIDING or STOPPED. If, at any step inside the window, the filtered speed is < v\_stop **or no usable speed sample has arrived for more than `speed_stale_after` (3 s, initial guess)**, the tag enters PRE\_ALERT with T\_cancel\_impact and sets `impact_detected` until it next enters RIDING. A tag already STOPPED therefore goes to PRE\_ALERT at once. Losing the fix right after an impact usually means the rider went under, so it counts as stillness (ADR 0008): without this, a submerged crash only alarmed through the stop timer after about 6 minutes.
- **Stale speed never confirms riding.** The median filter keeps reporting the last speed for up to 30 s without a fix (7.4). A speed sample older than `speed_stale_after` (3 s) does not count towards "speed ≥ v\_ride for t\_ride\_confirm", so a submerged rider cannot be confirmed as riding by their last known speed (ADR 0008).
- **Launch zones** use the last fix only while it is fresher than the 30 s fix timeout. Without a fresh fix the zone rule does not apply. In STOPPED and PRE\_ALERT the zone rule takes precedence over the stop timer and impact rules.
- **Alert reason (ADR 0114).** The high nibble of the `state` byte (6.2) says what started the current escalation. Entering PRE_ALERT sets it from the cause: `stopped_timeout` for the stop timer, `impact` for impact then stillness or loss of fix. ALERT keeps it. SOS sends `manual`. IDLE, RIDING and STOPPED send 0. It is retained with the state (10.6). It is separate from `impact_detected`, which stays set until the next RIDING whatever started a later escalation.
- **`sensor_fault` flag** (ADR 0129) is set while a sensor the profile needs is missing or stalled (10.6), and cleared when it works again. It changes no state and no interval: the tag beacons and takes SOS as before, without the detector that sensor feeds.
- **`low_battery` flag** is set at or below 15% (`low_battery_pct`, initial guess), separate from the 5% interval-stretch rule (`critical_battery_pct`). The low-battery beep plays every 60 s while the flag is set. Battery 255 (unknown) never sets the flag or stretches intervals. A reading below `BATTERY_FLOOR_MV` (2500 mV, initial guess) is sent as 255: the board cannot run there, so it is a fault in the measurement, not an empty battery (ADR 0039).
- **Test mode** overrides the interval to 2 s in every state; the critical-battery floor still applies.
- **`fix_valid`** is 1 while the last fix is at most 3 s old (`fix_valid_max_age`). Before the first fix, the tag sends lat = lon = 0, `fix_age` = 255 and `h_acc` = 255.
- **Transmitted speed** is the same median-filtered speed the state machine uses; `h_acc` rounds up to whole metres.
- **First transmission** after boot happens at a uniformly random time within the first interval, so tags powered on together do not stay synchronised.
- **Duty cycle.** When the ledger refuses a transmission, including an immediate one, it is deferred to the earliest time it fits. The tag never exceeds the budget, even in SOS.
- **Resume after a reset (ADR 0039 #1).** The tag keeps a retained state in flash (10.6): ALERT and SOS as they are, RIDING, STOPPED and PRE\_ALERT as STOPPED, and the SEEN level and `impact_detected` with them. It is written whenever it changes, before the transmission that follows. At boot:
  - ALERT and SOS resume after any start except a wake by docking (VBUS) or the first boot of a new firmware image on the dock (a trial boot, 10.7), with the SEEN level and `impact_detected`, and transmit at once. A tag whose battery died in SOS therefore comes back in SOS at the next power-on; the rider or the operator cancels it.
  - STOPPED resumes only after a fault reset (watchdog, lockup, or a soft reset from the panic handler): the stop timer restarts, so a pre-alert comes at most `T_prealert` later than it would have. After a power-on the tag cannot tell a brownout from a fresh battery, and starts in IDLE.
  - The resumed state starts its clock at boot: `state_age` restarts, and the 10 s SOS cancel hold counts from the boot.

### 7.9 Relay (ADR 0112)

A tag that hears another tag in distress, unanswered, passes the frame on, so that a rider out of the station's range is heard through a rider still in it. Parameters are initial guesses in `beacon_core::params`.

- **What.** Only SOS frames and BEACON frames with `state` = ALERT, received directly, from a tag ID other than the tag's own. Never other BEACONs, never PRE_ALERT, never station or mobile frames, apart from the SEENs below.
- **Who.** Any tag that is not in ALERT or SOS itself and whose battery is at or above `critical_battery_pct`.
- **Only while unacknowledged.** The source X counts as acknowledged while its frames carry `seen_received`, and for `relay_ack_hold` (30 s) after the tag hears a SEEN for X, direct or relayed. An acknowledged X is not relayed.
- **When.** After X's RX window has closed (`rx_done` + 1500 ms), plus a uniform random backoff in [0, `relay_backoff_max`) (2 s). A covered tag (below) draws from the first half of that range, any other from the second half.
- **Suppression.** The pending relay is cancelled when, before its time, the tag hears a RELAY of the same (`src_id`, `seq`), a SEEN for X, or a frame of X with `seen_received`. A transmission refused by the duty ledger is dropped, not deferred.
- **Rate.** At most one relay of X per `relay_min_interval` (15 s).
- **Hops.** Tags relay only at `hops` = 1: `relay_hop_limit` is 1. The format allows `hops` = 2 (6.7), but a second hop has no acknowledgement path yet: the second relayer never hears X, so it cannot time the relay slot, and the first relayer hears the station's SEEN only inside a RELAY. The limit stays 1 until that path is specified.
- **Acknowledgement back.** A tag that hears a shore or mobile SEEN for X whose `target_seq` is the seq of X's frame it last relayed relays that SEEN once, in the relay slot after X's next frame: its `rx_done` + 1300 ms ± 50 ms. The responder answered that tag's RELAY. Suppression usually leaves one relayer per frame of X, so usually one tag passes the SEEN back. Other relayers of X send nothing: in a fixed slot their copies would collide at X. In a dense crowd several tags can relay the same frame, and then several pass the SEEN back (ADR 0112, open). It sends nothing either if that frame already carries `seen_received`, or if X stays silent for `relay_ack_hold`.
- **Buzz.** The relaying tag plays "rider nearby in distress" (7.5). It never changes its own state or flags.
- **Pending relays** are bounded: at most `relay_max_sources` (4) sources tracked at once. A new source beyond that is ignored, which is the safe side: the other relayers in range still answer.

### 7.10 Covered (ADR 0113)

A tag is **covered** while it has heard a SHORE (6.8) within 3 × the `period_s` that SHORE carried. It keeps the last SHORE's RSSI and `tx_power_dbm`, from which it can estimate its own uplink margin. In v0 covered only ranks relayers (7.9). It has no buzz and no on-air flag: whether to tell the rider is open (spec 19).
