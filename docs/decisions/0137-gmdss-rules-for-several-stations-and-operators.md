# 0137 — Several stations and operators on one lake, after GMDSS: areas of responsibility, then closed and open distress

Date: 2026-11-06 · Status: Accepted, 2026-11-07: the two-station gate passed (Giorgio: accept if it passes). Implemented within one operator; the open distress type waits for the v1 key scheme, and the online link between stations is a follow-up. Keys per operator decided by Giorgio, 2026-11-06 · Spec 6.4, 7.6, 11.2, 11.4, 14.10, 16, 19, 25.7, 25.9

## Context

A lake can hold several stations: one operator with stations at several sites, and several operators (schools, clubs) side by side. A tag may be heard by more than one station, and sometimes not by its own. Most stations will have internet, but not all, and the safety path must never depend on it (spec 1).

Giorgio decided that **each operator has its own community key** (6.4). That shapes everything below:
- a station can read, and answer, only its own operator's tags;
- a tag trusts a SEEN only under its own key.

Two problems follow:
1. **Within one operator, SEENs collide.** Every station that hears an SOS answers it at + 400 ms ± 50 ms (7.6). Two stations at similar strength at the tag cancel each other out on every frame until capture happens to favour one.
2. **Between operators, distress is invisible.** Another operator's station hears the tag but cannot read it.

Maritime radio solved both problems for DSC, the digital calling of the Global Maritime Distress and Safety System (GMDSS). Its rules, from the primary texts:

- **Only the coast station acknowledges.** "Distress alerts should normally be acknowledged by DSC only by appropriate coast stations" (ITU-R M.541-11, A1-3.3.1). A ship hearing a VHF alert listens for 5 minutes. It acknowledges by DSC only "if directed to do so by a coast station or RCC" (IMO MSC.1/Circ.1657/Rev.1, 6 July 2026, flow diagram 1, note 1).
- **No relaying to everyone.** "In no case is a ship permitted to transmit an all ships DSC distress alert relay on receipt of a DSC distress alert on either VHF or MF channels" (Circ.1657/Rev.1, 2.4). Relays go "preferably … to an individual coast station or rescue coordination centre" (2.3.2).
- **Areas of responsibility** (IMO MSC/Circ.959, 2000, *interim* procedures for rescue centres and coast stations):
  - **Position inside the station's own search and rescue region:** acknowledge.
  - **Outside it:** "Defer acknowledgement for a short period to allow appropriate MRCC/CS to acknowledge. If no acknowledgement, relay the alert to appropriate MRCC."
  - **No position, on VHF:** acknowledge and "Assume co-ordination".
  - **Who coordinates:** the "Acknowledging MRCC/CS will be responsible for the co-ordination".
- **Man-overboard devices: closed loop or open loop.** A closed-loop device addresses its alert "to a specific station or group of stations – normally the parent vessel". An open-loop device addresses it to all stations (M.541-11, A6-1; M.2135-1, A2-1.1). Neither recommendation sets a timer for switching from closed to open:
  - M.493-16 §16.5 defines only the message sent "when the MOB device is switched from closed loop to open loop";
  - a footnote to its table A1-4.3 implies that a coast station hears a closed-loop device "only after 12 minutes", once it goes open;
  - secondary sources report 5 or 10 minutes as national practice.
- **Against false alerts:**
  - two independent actions to activate;
  - a cancellable delay of at most 30 s, with audible and visual warning, before the first transmission (M.2135-1, A2-1.4);
  - switching off an unacknowledged device sends a self-cancel (A2-1.5).
- **After an acknowledgement**, DSC alerting stops, "However, the AIS function of the MOB device should keep transmitting" (A2-1.6).
- **Identity by kind.** The device's ID comes from the manufacturer, cannot be changed by the user, and its range shows what kind of device it is (M.2135-1, A2-1.3; M.585).

## Decision

**Keys.** One community key per operator, as 6.4 already reads with "deployment" meaning one operator's (Giorgio, 2026-11-06).

**Within one operator: areas of responsibility (25.9).** Every rule reads only the frame, never a station's own history. So two stations that cannot reach each other still decide the same way.
- **Areas.** Each station has an area, a configured polygon with no default. Every station holds all of its operator's areas, and areas do not overlap.
  - An operator gives areas to all its stations or to none, and a partial set is rejected when it loads. Otherwise a station without an area would answer at + 400 ms inside another station's area.
  - With no areas, every station answers as for "no position" below. For a single station that is today's behaviour.
- **The position** is the frame's own. A frame with `fix_valid` = 0 still carries the last known position (6.2).
- **Position in its own area:** the station answers at + 400 ms, as today.
- **Position in another station's area:** the station defers, as Circ.959 does outside its region.
  - It answers only a frame without `seen_received` whose `state_age` (ADR 0136) is at least `seen_defer_s` (10 s, initial guess), and then at + 650 ms ± 50 ms.
  - That slot ends by about 752 ms, before the mobile slot opens at + 850 ms. So a deferring station never collides with the owner, who keeps answering at + 400 ms.
  - Because the timing comes from `state_age`, a station that first hears the tag a minute into an unanswered ALERT steps in at once.
  - Operator levels 2 and 3 from a station outside its area are never held back, and go in the deferred slot, so they never collide with the owner's level 1 (Giorgio, 2026-11-07).
- **No position, or outside every area:** the frame carries no position at all (`lat` = `lon` = 0 with `fix_valid` = 0, 6.2), or its position falls in no area. Every station that hears the frame answers at once, as Circ.959 does for a VHF alert without a position. Each answers in its configured `no_position_slot` (+ 400 or + 650 ms).
- **Coordination.** The station that acknowledges coordinates (Circ.959): the owner, or a deferring station that had to step in.
- **Online.** With a link, an operator's stations share the frames they verify, plus receive metadata, and drop duplicates by (`src_id`, `seq`). Each dashboard shows which stations hear the tag and which one coordinates. Without the link nothing changes.

**Between operators: closed loop, then open loop.**
- **Closed loop.** A tag in ALERT or SOS first sends under its operator's key.
- **Open loop.** If `seen_received` is still 0 after `open_distress_after_s` (60 s, initial guess), the tag sends its distress frames as the open distress type (25.7), which any receiver can read. The value is our own: ITU sets no timer, and 5–10 minutes is too slow for a rider in cold water. It stays open until the tag leaves ALERT or SOS. The first frame after that is also open, so every station that raised an alarm sees it end, as DSC's self-cancel does.
- **Receivers of another operator** show an open distress as unverified and sound their alarm. They never answer it over the air: they hold no key the tag trusts. Their help is a boat.
- **No relaying between operators.** A tag cannot verify another operator's inner MIC (7.9).
- **The type's bytes** are decided with the v1 key scheme (ADR 0051), as 25.7 already says. No frame byte changes now.
- **The layout must keep** the operator's MIC and the flags (`seen_received`, `responder_coming`, `resolved_remotely`). The tag's own stations then still verify it, answer it with SEENs and coordinate through it, so going open never cuts the tag off from its operator.

## What already matches GMDSS

- **False-alert protection.** PRE_ALERT warns with the buzzer and can be cancelled before the tag transmits. SOS needs a 3 s hold (7.5).
- **Self-cancel.** The tag transmits at once on every cancel (7.6).
- **Tracking continues after an acknowledgement.** A SEEN sets `seen_received` and the tag keeps its ALERT or SOS rate (7.6), just as a MOB device's AIS keeps transmitting.
- **No relaying by shore stations** (ADR 0112).
- **IDs by kind.** IDs come from the manufacturer, last for life, and their range tells the kind of device (6.1, ADR 0051).

## Where we differ, and why

- **SEEN level 1 is automatic.** M.541-11 says distress acknowledgements "should be initiated manually" (A1-3.3). For MOB devices it gives the reason: an acknowledgement "causes the … MOB device to stop transmitting DSC alerts", so it "should only be sent when … prudent" (A6-4). A SEEN stops nothing: the tag keeps its rate and only reports what it heard. The one acknowledgement that ends an episode, level 3, is manual and comes only from a shore station (ADR 0122).
- **Tags relay to everyone, automatically.** DSC forbids relaying to all ships because of the confusion it caused. Our relay is bounded:
  - only while the source is unacknowledged;
  - one hop;
  - suppressed when another relay or a SEEN is heard;
  - encrypted for the operator, so in effect addressed to it (7.9, ADR 0112).
- **Fixed slots, not minutes.** DSC waits 5 minutes. A tag repeats every 5 s, and its receive window is 1.3 s long, so the deferral happens in a slot within that window and over a few seconds of the episode.

- **The cancellable delay is longer after a long stop.** M.2135 caps the warning before the first transmission at 30 s. Our `t_cancel_impact` is 30 s, but `t_cancel` after a long stop is 60 s (`beacon_core::params`). A MOB device starts on contact with water, a stronger sign than stillness. Flagged, not changed here.

## Alternatives

- **A fixed offset per station, with no areas.** It avoids the collision, but every station answers every frame, and the tag hears whichever arrives. No station owns the incident. It remains as the rule when there is no position.
- **Choosing the answering station over the internet.** Too slow for a slot 400 ms after receipt, and it fails offline.
- **Listen before answering:** a station that hears another's SEEN stays quiet. Two stations that cannot hear each other while the tag hears both still collide. It could be added later.
- **One key for every operator on a lake.** It would let every station read every tag. Rejected by Giorgio: each operator keeps its riders' positions to itself.
- **Open distress from the first frame.** It gives up the operator's privacy and authenticity even when the operator is listening. A closed loop first, as for MOB devices, costs one minute only when the own operator is deaf.

## Consequences

- **Effect on ADR 0051** ("a tag works at every station"). Across operators, a tag's routine traffic never works at another operator's station; its distress does, once the open type exists. Until then, another operator's station drops the frame when its MIC fails (6.4). With station work, and no format change, it could show that an SOS-type frame arrived, from the cleartext type nibble: no position, and ALERT not at all (spec 19).
- **The gate** is `scenarios/regression/two-stations.toml` in `sim regress` (spec 16): two stations 3 km apart that both hear the upper lake, 4 SOS per run, 100 runs, the same seeds three ways. At acceptance:

  | | SEENs lost to collision at the tag, per SOS | SEENs sent | SEEN round trip, p95 / p99 | SEEN within 30 s |
  | --- | --- | --- | --- | --- |
  | Every station at + 400 ms | 1.40 | 1161 | 12.6 s / 18.8 s | 99.5% |
  | Per-station slots, no areas | 0.16 | 820 | 2.6 s / 3.2 s | 100% |
  | Areas with deferral | 0.085 | 465 | 3.0 s / 7.5 s | 100% |

  Areas lose a sixteenth as many SEENs as all-answer, and send 43% fewer than per-station slots. Their tail is longer than per-station slots' when the owner cannot reach the tag, since the other station waits `seen_defer_s`; `state_age`'s 10 s step is the least that wait can be. Per-station slots stop at two stations and name no coordinator, so they stay the rule only for a frame without a position.
- **Where it lives:** `beacon_core::areas` for the simulator, `Station.Areas` in the station, both checked against `spec/test-vectors/areas-v0.json`; `SchedParams` gains `deferred_slot` and `seen_defer`; `no_position_slot` is per station (scenario, `Station.Responder` setting, `BEACON_NO_POSITION_SLOT`). The twin runs one modem per station, and `just twin-stations` serves a dashboard per station (11.4).
- **Not yet:** `open_distress_after_s` and the open type, which need bytes (25.7); the online link between stations and the dashboard view across them; showing another operator's SOS from the cleartext type nibble.
- **Open questions** (spec 19):
  - who draws the polygons;
  - the escalation delay;
  - whether another operator may acknowledge;
  - relaying open distress;
  - a directory from tag ID to operator for forwarding over the internet.

## Sources

Read on 2026-11-06:
- [IMO MSC.1/Circ.1657/Rev.1](https://wwwcdn.imo.org/localresources/en/OurWork/Safety/Documents/Documents%20relevant%20to%20SAR/MSC.1-Circ.1657-Rev.1.pdf) (6 July 2026), "Procedure for responding to DSC distress alerts by ships". It supersedes MSC.1/Circ.1657.
- [IMO MSC/Circ.959](https://wwwcdn.imo.org/localresources/en/OurWork/Safety/Documents/Documents%20relevant%20to%20SAR/MSC-Circ.959%20Interim%20procedures%20for%20MRCCs%20on%20receipt%20of%20distress%20alert.pdf) (20 June 2000), "Interim procedures for MRCCs on receipt of distress alerts", annex 1.
- [ITU-R M.541-11](https://www.itu.int/dms_pubrec/itu-r/rec/m/R-REC-M.541-11-202311-I!!MSW-E.docx) (11/2023), A1-3.3, A1-3.4, A6.
- [ITU-R M.493-16](https://www.itu.int/dms_pubrec/itu-r/rec/m/R-REC-M.493-16-202312-I!!PDF-E.pdf) (12/2023), §16 and table A1-4.3.
- [ITU-R M.2135-1](https://www.itu.int/dms_pubrec/itu-r/rec/m/R-REC-M.2135-1-202302-I!!PDF-E.pdf) (02/2023), annex 2, A2-1.

## History

- 2026-11-06: proposed, docs only.
- 2026-11-07: accepted after the two-station gate; implemented within one operator, with operator levels from outside the area in the deferred slot.
