# 18 — Soldering rev B's last four parts by hand [HW]

Spec 21.6, ADR 0124. JLCPCB leaves U4, J3, BZ1 and J2 off the board: its reflow is too hot for the first three, and J2 is cheaper this way. This procedure fits them with a soldering iron. **No hot air:** u-blox says it can "severely damage the module" (integration manual p. 87). **Nothing here is marked passed until Giorgio has pasted the output back.**

Do **one board completely**, then run procedure 07 on it up to its GNSS fix (step 6) before you solder the other four. A mistake then costs one MAX-M10S, not five.

## What you need

- The boards from JLCPCB (procedure 09). Open the bag on the day you solder: on an OSP finish, bare pads solder worse the longer they sit in air.
- Per board: U4 MAX-M10S-00B, J3 Hirose U.FL-R-SMT-1(80), BZ1 MLT-8540H, J2 XUNPU WAFER-PH2.0-2PWB (spec 18). Keep U4 in its sealed bag until you need it.
- A temperature-controlled iron with a **grounded, ESD-safe tip**, a 1–2 mm chisel. Set it to **350 °C**.
- Solder wire with **no-clean** flux, 0.5 mm or thinner, lead-free. A no-clean flux pen, solder wick, fine tweezers, polyimide (Kapton) tape.
- A loupe or microscope (10× or more), a multimeter, an ESD wrist strap.
- A JST PHR-2 plug with wires, the kind the battery uses.

Where 350 °C comes from: u-blox allows it on the CAM-M8, a sibling module (its integration manual, "Hand soldering"; the MAX-M10S's manual says nothing about irons), and Hirose allows 350 °C for 5 seconds on the U.FL. The buzzer and J2 publish no limit for an iron: stay under 3 seconds per pad.

## 1. Before soldering

1. **Plug test for J2.** Push the PHR-2 plug into a loose J2. It must go in fully, keyed one way only, and hold against a light pull. XUNPU does not promise that it mates with JST's plug. If it does not, stop and tell Claude.
2. Wear the wrist strap. Check under the loupe that the pads of U4, J3, BZ1 and J2 are clean and flat, with no solder on them.
3. With the board unpowered, measure TP GNSS to TP GND and TP 3V3 to TP GND. Both must read well above 100 Ω. Write the values down, to compare in step 6.

## 2. J2, battery connector (the easiest, so first)

1. Place it on its outline, with the opening as the silkscreen shows.
2. Tack one of the two large tabs. Check that it sits flat and straight, then solder the other tab and the two pins.

## 3. BZ1, buzzer

1. The **+** mark goes on pad 1, the pad nearest the silkscreen dot.
2. Tack one corner, check the other three, then solder all four. Only about 0.5 mm of each pad shows beside the body: touch the pad and the part's terminal together.
3. Keep flux away from the sound hole. Do not wash it.

## 4. U4, GNSS module

The 18 joints are on the two long sides, about 0.8 mm of pad showing beyond the module.

1. **Cover the neighbours** with polyimide tape: FL1, C12, C14, R9 and R20 are only 0.6–0.7 mm from its pads.
2. Put a little flux on the pads. **No solder on them yet:** the module must lie flat.
3. Place it with its pin-1 mark on the footprint's, and line up both rows under the loupe.
4. Tack **pin 1**, then **pin 10**, the opposite corner. Both are GND, so the module is grounded before anything touches its RF input. Check the alignment again: it is the last chance to move it.
5. Solder the rest, with the tip on the pad and touching the module's metal edge, 2–3 seconds each. Do pin 11 (RF_IN) last.
6. If two pads bridge, add flux and draw the solder off with wick. Let the module cool between attempts.
7. **Do not clean it** with water, alcohol or ultrasound (integration manual, "Cleaning"): residues creep under the module, and ultrasound destroys it.

## 5. J3, GNSS antenna connector

1. Place it with the centre contact on the pad that the thin RF track reaches.
2. Tack one of the two side (ground) pads, check, then solder the other and the centre. **At most 5 seconds per joint.**
3. Keep solder and flux out of the ring: the plug must still click on.

## 6. Check before any power

Under the loupe: every joint wets both the pad and the part, and nothing bridges. Then with the multimeter, board unpowered and no battery. Touch the **part's own metal**, not the pad beside it, or you only test the board.

| From | To | Expected |
| --- | --- | --- |
| J2 pin 1 (+) | JP1 (`I BAT`, on the bottom) | beeps |
| J2 pin 2 | TP GND | beeps |
| J2 pin 1 | J2 pin 2 | no beep |
| BZ1 pad 1 (+) | TP VSYS | beeps |
| BZ1 pad 1 | BZ1 pad 2 | about 16 Ω, the coil |
| U4 pins 1, 10 and 12 | TP GND | beep |
| U4 pin 6 | TP 3V3 | beeps |
| U4 pins 7 and 8 | TP GNSS | beep (R20 joins them) |
| U4 pin 9 | TP7 (`GNSS RST`) | beeps |
| U4 pin 18 | TP8 (`GNSS BOOT`) | beeps |
| U4, each pin | the next pin along | no beep, except 7 to 8 |
| J3 centre | J3 ring | no beep |
| TP GNSS, TP 3V3 | TP GND | about as in step 1, never under 100 Ω |

**Any other result: stop.** Do not power the board. Pins 2, 3, 5 and 11 have no test pad: judge them by eye.

Then run procedure 07 from step 1. GNSS is only proven by its step 6.

## Paste back

- The table's results, and the two resistances from steps 1 and 6.
- Whether the PHR-2 plug fitted J2 and held.
- A close photo of U4's two sides and of J3.
- Iron temperature, anything that bridged or had to be redone, and the time per board.
- After procedure 07 step 6: time to first fix and satellite count.
