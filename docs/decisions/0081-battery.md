# 0081 — A standard 1000–1100 mAh LiPo pouch, replaceable by the end user

Date: 2026-10-08 · Status: Accepted (Giorgio, 2026-10-08)

## Context

Giorgio asked whether a flat battery or an 18650 is better: an 18650 is easier to buy and to replace. The options considered:
- **A ~1000 mAh pouch:** flat, about 20–25 g, and rev B charges it as built.
- **A ~2000 mAh pouch (103450):** 10 mm thick, about 40 g.
- **An 18650:** 3000+ mAh, but about 70 mm long with protection and about 48 g, which makes a long housing for a helmet.

Spec 10 targets an average session current of at most 40 mA, so 1000 mAh already gives about 25 h. Both larger cells exceed rev B's charging. The BQ24073's default fast-charge safety timer is 4–5 h (TMR open, TI SLUS810N), and rev B charges at 405 mA. Both would need a timer resistor that rev B does not have.

A spring holder, as an 18650 uses, can lose contact for milliseconds in an impact. The tag would reboot at the moment it matters most.

Regulation (EU) 2023/1542 Art. 11 applies from 18 February 2027. It requires portable batteries to be removable and replaceable by the end user with commercially available tools. A wet-appliance derogation allows replacement by professionals only, but it needs a documented safety case.

## Decision

- **The cell.**
  - One LiPo pouch, 1000–1100 mAh, in a standard size: 503450 or 603450.
  - Its own protection circuit.
  - A JST-PH 2.0 plug, pin 1 plus.
  - The vendor supplies UN 38.3 and IEC 62133-2 documents.
- **The end user replaces it** with the enclosure's one standard tool:
  - four A4 screws;
  - unplug and swap the cell;
  - check the O-ring;
  - a short immersion check (spec 23.5, 23.9).
- **No spring contacts.** The cell connects through its own leads and plug.

## Consequences

- Rev B's charger settings stay as built. A 1200 mAh cell needs R_ISET = 2.0 kΩ, which is a parameter change. Larger cells need an R_TMR, a rev C candidate.
- Art. 11 is met without the derogation. A standard size keeps spare cells available from many vendors.
- An enclosure that end users open needs a seal that survives being reassembled: a face-seal O-ring, screws outside the seal, and a check after every cell change (ADR 0083).
- Cell polarity on JST-PH varies by vendor. Buyers check it with a meter, and the board blocks a reversed cell only while undocked (spec 21.4).

## Prototype pick (2026-10-08)

- **Jauch LP523450JU + PCM** (Jauch no. 246513): 1000 mAh, 52.5 × 34.8 × 5.8 mm, 25 g, at DigiKey. It is the only cell found whose data sheet carries UN 38.3 and IEC 62133-2. A JST PHR-2 housing is crimped onto its 70 mm leads.
- The fallback is EEMB LP603449-PCM.
- **No cell data sheet allows charging above 45 °C,** while the board's NTC allows 50 °C. Rev C retunes the TS divider (spec 23.5, 23.10).

