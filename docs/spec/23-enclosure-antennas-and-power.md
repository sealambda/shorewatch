## 23. Enclosure, antennas, battery and connectors

The tag is a sealed unit, worn on a helmet or a vest. Anyone can open, repair and modify it with ordinary tools and with parts sold by many vendors. This section covers the housing and everything that crosses it or plugs in inside it. The board is section 21.

The mount location (helmet, vest shoulder or board) is still decided by the M8 float test (section 17, ADR 0055). This section fixes everything that does not depend on that choice, and 23.11 lists what does.

Values marked *initial guess* are parameters to revise after the first prints and M8.

### 23.1 Requirements

| # | Requirement | Value |
| --- | --- | --- |
| E1 | Water and dust | IP68: declared for 2 m and 1 h (IEC 60529 leaves the depth to the manufacturer), plus a 1 bar pressure-pot test (about 10 m). A crash at 15 m/s (about 30 kn) briefly loads the shell with ½ρv² ≈ 112 kPa, about 11 m of water. Dust-tight because of beach sand. *Initial guess* |
| E2 | Buoyancy | A tag that comes off its mount floats, antenna side up: the cell sits low as ballast |
| E3 | Size and mass | At most 85 × 55 × 25 mm and 100 g with the mount (*initial guess*). The first model is 95.8 × 57.5 × 33 mm and about 117 g (23.12): the plinth under the flat bottom adds 7 mm (23.8). The LoRa antenna sets the length and the SOS button the height. E2 bounds it: a sealed tag floats only if its mass in grams is below its outside volume in cm³ (fresh water). For example, an 80 × 50 × 22 mm shell with 4 mm rounded edges displaces 86 cm³, so a 100 g tag in it sinks. The float check (23.2) decides |
| E4 | Snag-free | No external antenna, no protrusion, edges rounded to a radius of at least 3 mm, so nothing a kite line can hook |
| E5 | Visibility | A high-visibility colour, in a translucent material so the status LED shows through without a window |
| E6 | Temperature | Operates from −10 to 50 °C (*initial guess*). Charges from 0 to 50 °C (the board's NTC, 21.4) |
| E7 | Environment | Fresh and salt water, sun: UV-stable plastics, EPDM seals and A4 (316) stainless screws |
| E8 | Service | Opened with one commercially available tool. Every part inside is a standard part that can be replaced (23.7) |
| E9 | Open design | CAD and part choices published in the repository, like the board (ADR 0061) |

### 23.2 Construction (ADR 0083)

- **A lid and a base, joined by four M3 ISO 7380 A4 button-head screws (2 mm key) into captive A4 M3 hex nuts** (ISO 4032). The nuts sit in hex pockets at the bottom of bosses that hang from the base's corners above the board and the cell. The screws pass down through the lid's corners, outside the seal.
  - No inserts: heat-set inserts do not work in SLA resin, no 316 heat-set insert is sold in M2.5, and no A4 thread-forming screw for plastic exists (`hw/research/2026-10-08-enclosure-parts.md`, 10).
  - No brass: it dezincifies in sea water and corrodes against stainless.
  - For an MJF PA12 shell, PEM IUTC-M3 stainless heat-set inserts can replace the nuts.
- **One face-seal O-ring** sits in a groove in the base.
  - A moulded EPDM 70 O-ring, 2.0 mm cross-section. A 1.5 mm cord would see ±20 % squeeze from the ±0.3 mm print tolerance.
  - Gland from Parker's metric face-seal table: depth 1.50 mm (25 % squeeze), width 2.6 mm.
  - The groove's inner wall sizes the O-ring, because the pressure comes from outside. Stretch is 1–5 %; the model reports the inside diameter for 2 % (23.12).
  - The O-ring land and the lid's face are sanded to Ra ≤ 0.8 µm. As-printed SLA is 3–10 µm (`hw/research/2026-10-08-enclosure-manufacturing.md`).
  - EPDM 70 Shore A resists water, ozone and UV.
  - The screws sit outside the O-ring, so the screw holes are never leak paths.
  - The O-ring is greased with silicone grease and replaced whenever it is nicked.
- **The board sits on standoffs at rev B's three M2 holes:** H1 (2.75, 2.75), H2 (39.25, 2.75) and H3 (2.5, 40.5) mm from the top-left corner of the 42 × 43 mm outline. The fourth corner holds the buzzer.
- **The cell lies in a foam-lined pocket.**
  - It is held by light foam compression, never by adhesive, so it comes out by hand.
  - The pocket is 1 mm deeper than the cell, leaving room for a pouch to swell as it ages.
  - No screw, board edge or standoff presses on the cell.
- **No potting and no conformal coating by default.** Both get in the way of repair and rework, so the seal and the vent (23.3) do that job. Coating stays an option if M8 units show corrosion or condensation.
- **Prototypes** (`hw/research/2026-10-08-enclosure-manufacturing.md`):
  - fit checks: JLC3DP SLA, 8228 or 9600 resin;
  - field prototypes for M8: JLC3DP 8001 resin, transparent grade dyed yellow or red. It is the only translucent high-visibility option at either vendor. JLC calls its resins unsuitable for outdoor UV, and 8001 softens at 53 °C, so it is fit for trials only;
  - MJF PA12 is watertight from about 0.7 mm walls but only grey or black, so it fails E5;
  - FDM for fit checks only, because FDM walls leak;
  - a 20–50 unit pilot: PCBWay vacuum casting, ±0.3 mm. Ask PCBWay for a UV-stabilised, tinted translucent PU;
  - injection moulding only once the design is stable.
- **Design rules the model keeps:**
  - walls of at least 2.0 mm, 1.5 mm locally;
  - holes of at least 2.0 mm, or drilled to size after printing;
  - 0.5 mm clearance from the contents to the walls, and 0.5 mm between placed parts, the board included (checked by `enclosure.interference`);
  - no printed threads below M6.
- **The CAD is code** (ADR 0061, 0084).
  - A parametric model lives in `hw/beacon_hw/enclosure.py` (build123d 0.13.0). The purchased parts' dimensions and masses are in `hw/parts/enclosure.toml`.
  - `just hw-enclosure` exports STEP and STL to `hw/out/enclosure/`.
  - The board outline, mounting holes and every footprint's courtyard and height are read from `hw/tag/tag-rev-b.kicad_pcb`. `just hw-check` fails if any of them intersects the shell.
  - **Float check from the CAD.** Each part gets a mass, from its data sheet or by weighing. The script then finds the waterline where the tag's mass equals the water it displaces, the stable floating orientations, and the righting moment, and reports which side the antennas face. It runs in CI against E2, and the real float test (23.9) calibrates it.

### 23.3 Openings

The shell has three openings, each made watertight by a standard part. Nothing else crosses the wall.

| Opening | Part | Seal | Notes |
| --- | --- | --- | --- |
| USB-C | GCT USB4730 on a port board, its silicone gasket pressed against the inside of the −y wall | Its gasket | 23.6. An outer pocket thins the wall to 1.0 mm at the port so the plug reaches the receptacle (UNVERIFIED: check on the fit print) |
| SOS button | E-Switch PV0H240SS: 12 mm stainless, M12 × 0.75, 18 mm behind the panel | Its flange seal | In a 22 mm well 3 mm deep, with the actuator flush with the lid top. The well is the strap guard: a strap or a crash cannot hold the button for the 3 s an SOS takes (spec 7). The data sheet says IP65 and the web page IP67; 23.9 tests it |
| Vent and buzzer port | Gore VE70308 adhesive ePTFE vent over a 2 mm hole in the lid | The membrane | One membrane equalises pressure (for the barometer, the seal, and to stop condensation being pumped in) and passes sound. No membrane publishes both a water-entry pressure of 100 kPa or more and a low acoustic loss. Gore GAW331 (30 m for 10 min, < 4 dB) is the candidate after the prototypes, from Gore samples |

The status LED (D5, bottom edge) shows through the translucent shell (E5).

### 23.4 Antennas (ADR 0082)

All three antennas are internal and plug into U.FL / IPEX MHF1 connectors: two on the RAK4630 (LoRa and BLE) and J3 for GNSS near rev B's left edge (2.4, 33.38 mm, turned 270°, clear of the lower-left corner boss; ADR 0124). Any antenna with that plug fits.
- U.FL is rated for about 30 matings, enough for service but not for daily plugging.
- Cables are held with Kapton tape, not glue, so they come off.

**LoRa, 868 MHz**
- **A flexible dipole that works without a ground plane** (863–870 MHz), on a 1.13 mm cable with an MHF1 plug, stuck to the inside of the shell. A monopole needs a ground plane about λ/4 = 86 mm across, and rev B is 42 mm.
  - **Prototype: Molex 206764-0100**, an 87.4 × 12.4 mm strip. It runs the length of the lid's roof in the band clear of the corner screw tubes.
  - Taoglas FXP280 (75.4 × 45.4 mm, 868 MHz only) would cover most of the roof and leave no room for the GNSS patch.
  - M8 compares candidates in the enclosure, worn.
- **Keep it away from the cell, the board and the wearer's side.** A pouch's aluminium laminate and the body both detune and absorb.
  - In the model it sits 18 mm above the board and 15 mm above the cell.
  - Molex's application note asks for 20 mm from a parallel ground plane (AS-2067640100 §7). That is not met: M8's S11 and RSSI checks decide.
- **ERP stays within the limit.** ERP = 22 dBm + G_ant − L_cable − 2.15 must be ≤ 27 dBm (spec 5, hardware fact H8). Flexible antennas have peak gains around 2 dBi, so they pass.
- **Polarisation is the open problem.** The station antenna is a vertical whip (spec 18). An antenna lying flat on a helmet is horizontal, which makes it cross-polarised to the station. Over a mostly line-of-sight water path that can cost 10 dB or more (unmeasured). The options M8 compares:
  - a mount that keeps the antenna's long side vertical (helmet side, vest shoulder strap);
  - a second, horizontal station antenna on a second modem, for polarisation diversity on the station side. That changes nothing on the tag.

**BLE, 2.4 GHz.** Molex 206994-0100, 15.4 × 6.4 mm with an MHF1 plug, on the roof at right angles to the LoRa strip. Idle in v0 (ADR 0052).

**GNSS, L1**
- **A passive ceramic patch, Quectel YFGA018E3BM**: 18 × 18 × 7.5 mm, 7.7 g, 1575.42 MHz, right-hand circular polarisation, with a 1.13 mm cable to J3. The band choice is in 21.5.
  - It sits on the roof over the cell, beside the LoRa strip.
  - The 25 mm Taoglas CGGBP254 receives better, but its 35 × 35 mm plate does not fit beside the LoRa strip and the button, and it weighs 15 g on the sky side, which works against the tag floating lid-up.
- **It must face the sky when worn.** It sits behind a thin wall with 1–2 mm of air (*initial guess*): a film of water on the shell detunes a patch.
- **An active patch is the fallback.** It uses rev B's unfitted bias-T (21.4) and costs the LNA's current, so it is used only if M8 shows the passive patch is too weak.
- **The patch and the LoRa antenna want different things.** A flat tag on top of a helmet suits the patch but makes the LoRa antenna horizontal. An upright tag (helmet side, vest shoulder) suits the LoRa antenna but tilts the patch away from the sky. M8 measures both before the form factor is chosen.

**Coexistence.**
- 868 MHz and its second harmonic (1737 MHz) lie outside L1, and the MAX-M10S has a SAW filter and an LNA at its input.
- M8 still checks the GNSS signal level (C/N0) with LoRa transmitting and with it silent.

### 23.5 Battery (ADR 0081)

- **The cell:**
  - one LiPo pouch, 3.7 V nominal, charged to 4.2 V;
  - 1000–1100 mAh, in a standard size: 503450 (5 × 34 × 50 mm) or 603450 (6 × 34 × 50 mm). The name gives thickness × width × length;
  - its own protection circuit, which the board relies on (ADR 0056);
  - 50–80 mm leads to a JST-PH 2.0 plug.
- **Prototype pick: Jauch LP523450JU + PCM** (Jauch no. 246513): 1000 mAh, 52.5 × 34.8 × 5.8 mm with the protection board, 25 g, at DigiKey.
  - It is the only cell found whose data sheet carries UN 38.3 and IEC 62133-2.
  - It comes with 70 mm leads, so a JST PHR-2 housing is crimped on.
  - The fallback is EEMB LP603449-PCM, 1100 mAh with the plug fitted, quoted on request.
- **Polarity.**
  - JST-PH polarity is not standardised between LiPo vendors. Buy pin 1 = plus, as Adafruit cells are wired.
  - Check with a meter before plugging in. The board blocks a reversed cell only while undocked (21.4).
- **Capacity.**
  - Spec 10 targets an average session current of at most 40 mA, which gives about 25 h on 1000 mAh.
  - That leaves margin over the 12 h target for cold and ageing.
  - Revised with the M6 current measurements.
- **Charging (rev B, unchanged).**
  - The charge current is 405 mA (R_ISET 2.2 kΩ), about 0.4 C.
  - The BQ24073's default fast-charge safety timer (TMR open) is 14 400–18 000 s, 4–5 h (TI SLUS810N, electrical characteristics).
  - The timer slows only while DPPM, the input limit or thermal regulation cuts the current. It does not slow during the constant-voltage taper. A tag in soft off on the dock draws almost nothing from VSYS, so the timer runs at full speed.
  - Estimate, unverified: 1000–1100 mAh needs about 2.5–2.7 h at constant current plus about 1 h of taper. That is under the 4 h minimum but not by much, and the check in 23.9 confirms it with the real cell.
  - A 1200 mAh cell needs R_ISET = 2.0 kΩ (445 mA): the same footprint and still under the USB500 input limit. It is a parameter (`charge_iset`), not a layout change.
  - Larger cells, or a timer fault on the bench, need an R_TMR, which is a rev C candidate (23.10).
- **Charging temperature.**
  - The board's NTC allows 0–50 °C (21.4), but every cell data sheet read stops at 45 °C (Jauch, EEMB, PKCELL).
  - The fix is a TS divider retuned to 45 °C in rev C (23.10). Until then, keep docked tags out of the sun.
  - The NTC measures the board, not the cell.
- **Plugged in, never sprung.** The cell's own leads and plug connect it.
  - A spring holder, as an 18650 would use, can lose contact for milliseconds in an impact. The tag would reboot at the moment it matters most.
- **Paperwork.**
  - The cell vendor must supply the UN 38.3 test summary and an IEC 62133-2 report (section 22).
  - Generic cells without them cannot go into a tag that is sold.
  - Standard sizes mean many vendors can supply them.
- **Replacement by the end user** (ADR 0081):
  1. Open the four screws.
  2. Unplug the JST-PH.
  3. Swap the cell.
  4. Check the O-ring and close.
  5. Do the short dunk check (23.9).

  Regulation (EU) 2023/1542 Art. 11 applies from 18 February 2027. It requires portable batteries to be removable and replaceable by the end user with commercially available tools. This design meets that requirement without the wet-appliance derogation, which needs a documented safety case.
  - A delegated act adopted in July 2026 widens the derogations. Its status is unverified (only secondary sources were found), and the design does not rely on it.
  - The spare-cell availability duty is easy to meet with a standard size; check the duration in the Regulation's text.
- **Shipping.**
  - A lithium-ion cell inside equipment ships as UN 3481. 1.1 Ah × 3.7 V ≈ 4 Wh, far under 100 Wh.
  - Soft off (ADR 0057) provides the protection against accidental activation.

### 23.6 Charging and data: sealed USB-C (ADR 0080)

- **The connector: GCT USB4730-GF-A-KIT on a small port board** (`hw/research/2026-10-08-enclosure-parts.md`, 2c):
  - rated "IP67 whether mated or unmated", tested at 1 m for 30 min;
  - CC1 and CC2 on separate pads;
  - a silicone gasket, pressed against the inside of the −y wall;
  - about €2, stocked at DigiKey.
- **The port board.**
  - 13 × 13 × 1.2 mm, 2 layers (GCT asks for a 1.2 mm board).
  - It carries the receptacle, joins A6/B6 (D+) and A7/B7 (D−) so data works either way round, and puts 5.1 kΩ Rd from CC1 and from CC2 to GND.
  - Four wires (VBUS, D−, D+, GND) go to rev B's dock pads (J1). Rev B is unchanged.
  - Two M2 screws fix it to standoffs on the base's floor.
  - It is a second small board in the JLC order, designed as code like the tag (21.2). Not designed yet.
- **Sink only.** Without Rd, a USB-C source behind a C-to-C cable supplies no VBUS. With Rd, it gives default USB power at 5 V. There is no Power Delivery, so VBUS stays within the 5.5 V net limit of 21.3.
- **Why not a panel-mount part with leads.**
  - No compact one with a drawing brings out CC1 and CC2. The common 2-wire and 4-wire screw-flange parts presumably carry Rd inside, which is unverified.
  - The 19 mm flange of those parts does not fit the gap between the board and the cell.
  - A 4-wire flange part with internal Rd is still a drop-in fallback for rev B, as it is also four wires; measure CC to GND on a sample first.
- **Why not on rev B.** The IPX8 board-mount receptacles need 0.8–1.2 mm boards, and rev B is 1.6 mm. On its own board the receptacle, the part most likely to wear or corrode, is a cheap swap.
- **Corrosion.** Undocked, the tag biases no contact:
  - VBUS sits behind the TVS, the charger's input and the 10 Ω to the module;
  - D+ and D− are nRF USB pins, with the pull-up off without VBUS;
  - CC1 and CC2 are resistors to GND, on the port board.

  So a wet port sees no voltage from the tag, and 23.9 checks it. Docking while wet does put 5 V across water. The care instructions (rinse in fresh water after the sea, dry before docking) and a replaceable receptacle cover that.
- **Unchanged from the magnetic dock:**
  - charging;
  - the console and provisioning (spec 10);
  - field updates (ADR 0053);
  - session upload (ADR 0050);
  - wake from soft off on VBUS (ADR 0057).
- **Riders** charge with any USB charger and any C cable.
- **The school rack** is ordinary powered hubs with data and at least 500 mA per port, plus USB-C cables. 30 tags at 0.5 A is 15 A at 5 V (75 W), so several hubs are needed (spec 18).

### 23.7 Debug and service access

**With the tag closed.**
- USB CDC console over the USB-C: logs, provisioning, soft off and commands (spec 10). Everyday debugging never opens the tag.
- Firmware updates through the field-update bootloader over USB DFU (ADR 0053, spec 10.7). A tag whose application is broken enters DFU mode when SOS is held while USB is plugged in.

**With the tag open.**
- **SWD on rev B's TC2030-NL pads (J6).** Use the Tag-Connect TC2030-IDC-NL cable with any CMSIS-DAP probe, such as the Raspberry Pi Debug Probe (spec 18). Without that cable, 30 AWG wires or pogo pins on the pads work. The VCC pin is VDD_NRF, a reference and not a supply.
- **Test pads and solder jumpers** are on the bottom of the board (21.4): undo three standoff screws.
- **Hackable without giving up keys.**
  - The production bootloader (`debug-lock`, ADR 0102) locks SWD. It also accepts only signed images, so a tag cannot be reflashed over USB with someone else's firmware.
  - The nRF52840's CTRL-AP ERASEALL still erases flash and UICR, the keys included, after which a probe flashes a new image (probe-rs `--allow-erase-all`).
  - An owner can always turn a tag back into a blank, open board, and a lost tag still keeps its key.
  - The bootloader trusts a list of keys fixed when it is built. Whether that list also holds an owner's key, so owners can sign their own images, is deferred to the licence decision (ADR 0002, 23.11).
  - The ERASEALL also removes our bootloader. An owner who wants it back flashes the published `fw-boot` image over SWD.

**Internal connections**

| Link | Rev B | Standard |
| --- | --- | --- |
| Battery | JST-PH 2.0, 2-pin (J2) | De-facto standard for small LiPos |
| LoRa, BLE, GNSS antennas | U.FL / IPEX MHF1 (module, J3) | De-facto standard |
| USB-C port board, SOS button, vibration motor | Solder pads (J1, J4, J5) | Rev C candidate: JST-SH 1.0 mm (the Qwiic / STEMMA QT connector), so these swap without soldering |
| SWD | TC2030-NL pads (J6) | Tag-Connect |

### 23.8 Mounting (ADR 0083)

The tag is a flat box with nothing hanging below it (Giorgio, 2026-10-13). Three attachment points, all outside the seal, can be used alone or together.

- **A flat bottom over a plinth.** The base is 7 mm deeper than its contents need (`plinth`). Everything but the cell sits 7 mm higher, so the cell stays on the floor as ballast. The band this frees over the floor holds the socket and the strap bars, inside the outline. The extra sealed air raises the reserve buoyancy (23.12).
- **A camera-style 1/4"-20 UNC socket** (ISO 1222, the tripod thread), flush in the bottom face, on the tag's centre line and 13 mm towards the board from the middle. It sits there because the button column stands over the middle.
  - The thread is a **captive A4 (316) hex nut**: ASME B18.2.2, 7/16" (11.1 mm) across flats, 7/32" (5.6 mm) thick, sold by several fastener vendors (`hw/research/2026-10-08-enclosure-parts.md`, 15).
  - **Drop and slide.** The nut drops in through a hex opening in the bottom face, 13.8 mm towards −x from the socket. It then slides along the pocket, over a 0.3 mm detent, onto a 2.0 mm shelf with a Ø6.8 mm hole. Above it is a 2.0 mm cap.
    - Its flats bear on the pocket walls, so it cannot turn.
    - A tightened screw pulls the nut onto the shelf, never out of the pocket. The shelf under the seated nut is whole; the opening lies beside it.
    - The detent keeps the nut seated without a screw. Its height (`detent`) and the pocket width (`pocket_af`) are set on the fit coupon (23.9). To replace a galled or worn nut (E8), push it back over the detent with a screwdriver.
    - The pocket is 13.8 mm long and open downwards, so it drains and rinses. A mounted plate covers the opening.
    - A housing walls the pocket off from the cavity. `just hw-check` keeps every outside cut at least 1.5 mm from the cavity (it is 2.0), so a screw can never become a leak path.
  - **Screw length:** the socket is 8.1 mm deep to the cap. Camera sockets are 6–6.7 mm deep, so mount screws that work on cameras fit, and `screw_reach` is 6.5 mm. A longer screw bottoms on the cap, so 23.9 checks it.
  - **The pilot and production cast the thread in.** Vacuum casting (the 20–50 unit pilot, 23.2) and injection moulding can set a knurled 316 1/4"-20 insert into the base, as cameras do. That replaces the opening, the detent and the loose nut with a solid blind socket. It keeps the same band, outside the seal, 2 mm from the cavity.
  - **Ecosystem:** tripod and phone clamps, suction cups, ball heads, board and kayak track mounts, and 1/4"-to-GoPro adapters. The adapter keeps every GoPro-style helmet, chest and board mount usable.
  - **One screw does not stop rotation.** Only clamping friction resists a twist, as on any camera. The rope loop is the backup for that failure. A mount that must hold the tag's attitude (the dinghy hull, spec 24.4) needs a plate that keys against the tag, or a second fixing. That is decided at M8 and in the hull float test.
- **Strap bars on the long sides**, one on each, in line with the socket. Each is a 3 × 3 mm bar left at the bottom edge, with a 26 × 3 mm window in the side wall above it and a 3 mm slot behind it in the bottom face.
  - A 25 mm (1") hook-and-loop arm strap goes up behind one bar, out of its window, round the forearm and back through the other. The tag's long side then lies along the arm.
  - **Rope loop:** a cord or stainless camera tether lark's-headed round either bar, so a broken mount does not lose the tag.
  - Housings wall both paths off from the cavity, as for the socket.
  - Whether a kite line can catch in an empty window is an M8 check (23.9, 11), with E4 in mind.
- **Floating with a mount left on (E2).** `just hw-check` gates on 12 g below the socket: a plastic 1/4"-to-GoPro adapter and its thumbscrew. On a GoPro helmet mount, an adhesive base that lets go leaves the adapter, the thumbscrew and the buckle on the tag, about 21 g (estimate). The float report gives that case on its own line. Both cases float lid up with at least 20 % reserve (23.12).
- **Open: a flat tag also floats lid down.** The float model finds two stable attitudes for the bare tag.
  - Lid up is the deeper one: potential 2.1 against 7.6 (arbitrary units, `hydro.attitudes`).
  - Lid down is still a stable rest. The fingers that hung below the old base made it unstable.
  - Ballast in the floor (up to 10 g tested) and a larger lid edge radius (up to 8 mm tested) do not remove it.
  - A tag that comes off its mount lid down has its antennas facing the water. The real float test (23.9, 4) shows whether waves right it. Otherwise the options are a crowned lid, or accepting it as a limit of the flat shape.
- **The tag can be set at any angle** round the socket's axis. That turns the LoRa antenna's polarisation, once worn, into a setting chosen per mount (23.4), not a fixed property of the shell. M8 measures it.
- **No weak link** (Giorgio, 2026-10-08). The tag is as flat as it can be, and a camera has none either.
- **Open:** the mount location (M8).

### 23.9 Checks \[HW\]

These become procedures once the enclosure exists. Giorgio runs them and pastes the results; none is marked passed without that.

1. **No bias at the port.** With a cell fitted and nothing docked, measure every USB-C contact to GND, with the tag awake and in soft off. Expect about 0 V (< 0.1 V).
2. **Charging from USB-C.**
   - A USB-C charger with a C-to-C cable charges the tag (CHG goes low), and so does an A-to-C cable.
   - The USB console enumerates with the plug either way round.
   - **Full charge:** the real cell, from about 3.3 V, docked in soft off. It reaches termination in under 4 h with no timer fault. Record the time.
3. **Seal.**
   - Immerse at 1 m for 30 min. Then 1 bar in a pressure pot for 30 min.
   - Open the tag, with paper tissue inside as an indicator.
   - After every battery change: the 1 m immersion only.
4. **Float.** A loose tag floats. Record which side faces up. Drop it in lid down, in still water and in waves, and record whether it rights itself (23.8).
5. **LoRa in the enclosure.**
   - Station RSSI and SNR for a bare board, the tag closed, and the tag worn, in each orientation.
   - The antenna's S11 with a NanoVNA: in free space, closed, worn.
6. **GNSS in the enclosure.**
   - Time to first fix and C/N0, with the shell dry and wet.
   - With LoRa transmitting and with it silent.
7. **Buzzer.** Sound level at 1 m through the membrane against the bare board. A phone sound meter is enough.
8. **LED.** Visible through the shell in daylight.
9. **Button.**
   - Can be pressed with cold, wet hands and with gloves.
   - Cannot be held down by a harness strap.
10. **Barometer under water (ADR 0119).** Log the SPA06-003 at its fastest rate while the closed tag is dipped to 10 cm and to 50 cm for 30 s each, and lifted out. Record the pressure step and its time constant. A step of at least 0.5 kPa at 10 cm within 2 s means the vent-coupled barometer can drive the `submersion` detector. Otherwise rev C needs a sealed gel sensor on its own port, a fourth opening.
11. **Socket, strap bars and rope loop** (23.8), first on a fit coupon of the base's bottom band, then on the shell.
    - The A4 nut drops into its opening and slides over the detent by hand or with a screwdriver. Seated, it stays there with the tag shaken upside down. Pushed back, it comes out. Record the pocket width and detent height that work, and set `pocket_af` and `detent` to them.
    - A tripod screw tightened by hand, then to 2 N·m (*initial guess*): no crack in the shelf or the cap, and the tag does not turn on the plate under a firm twist by hand. Repeat with a screw 1 mm longer than the socket is deep, tightened by hand only: the cap holds.
    - Pull test: hang 10 kg (*initial guess*) from a 1/4"-20 eye screw in the socket for 1 min, then from a cord lark's-headed round each strap bar, then from a 25 mm strap through both bars. Nothing cracks.
    - After all three, repeat the 1 m seal test (check 3).
    - Kite line: drag a kite line across a helmet-mounted tag with the strap windows empty, in every direction. Record whether it catches.

### 23.10 Board changes

**Rev B is unchanged** (ADR 0080, amended 2026-10-08).
- The CC pull-downs live on the USB-C port board (23.6), so J1 keeps its four pads.
- A 1000–1100 mAh cell works with rev B's charger settings (23.5).

**New: the USB-C port board** (23.6). To design, before the enclosure prototypes are ordered.

**Rev C candidates:**
- JST-SH connectors for the USB-C leads, the button and the motor (23.7);
- an R_TMR footprint, for larger cells;
- a TS divider matched to the cell's charging temperature limit;
- antenna positions and the board outline, once M8 has chosen the form factor.

### 23.11 Open

- **Form factor and mount location:** a flat tag or an upright one; helmet, vest shoulder or board (M8, 23.4).
- **LoRa antenna part:** after the M8 comparison.
- **Mechanical details:** shell material and colour, the O-ring's squeeze on real prints, the USB-C gasket's outline (USBTJ-04, not read yet) and the wall thickness at the port. Initial guesses until the first prints.
- **Mass:** about 117 g against E3's 100 g. The shell is about 54 g of it (47 cm³ of SLA at 1.15 g/cm³), and the plinth, the socket and the strap bars add about 9 g. MJF PA12 at about 1.01 g/cm³ would save about 7 g but fails E5 (23.2).
- **A flat tag also floats lid down** (23.8).
- **Owner-signed firmware.** Giorgio leans towards yes (2026-10-08). Deferred, and decided with the licence (ADR 0002).

### 23.12 First model (2026-10-08)

`just hw-enclosure` builds it from `hw/parts/enclosure.toml` and rev B's board file, and writes STEP, STL, renders, `report.json` and an engineering drawing to `hw/out/enclosure/`. `drawing.svg` is one A3 sheet in first-angle projection: bottom, front, top and end views, section A–A through the socket and its nut entry with a 2:1 detail of the drop-and-slide pocket, section B–B across the strap bars with a 2:1 detail of the mount, an isometric view from below, and a title block.

**Layout**
- **Base:**
  - rev B on its three standoffs;
  - the cell beside it;
  - a 14 mm gap between them for J2's plug, the USB-C port board (against the −y wall) and the button column.
- **Lid:**
  - the LoRa strip across the −y half of the roof;
  - the button well above the gap;
  - the GNSS patch over the cell;
  - the BLE antenna, the vibration motor and the vent on the roof over the board.
- **Plinth:** everything but the cell sits 7 mm over the floor band that holds the socket pocket and the strap bars (23.8).
- **Seal:** the parting plane is 20.5 mm above the bottom, above every board part near the walls.

| Quantity | Value |
| --- | --- |
| Outside | 95.8 × 57.5 × 33.0 mm with a flat bottom; the 7 mm plinth holds the socket and the strap bars (23.8) |
| Shell | base 27.3 cm³, lid 19.8 cm³ |
| Mass | 117 g alone, 129 g with a 12 g mount adapter left on (estimates: weigh the parts) |
| O-ring | 2.0 mm EPDM, inside diameter about 81 mm (2 % stretch on a 275.7 mm seal path) |
| Float, alone | floats, 32 % reserve buoyancy, lid up and tilted 8°; lid down is also stable (23.8) |
| Float, with a 12 g adapter on the socket | floats, 25 % reserve, lid up and tilted 8° |
| Float, with a 21 g GoPro chain on the socket | floats, 20 % reserve, lid up and tilted 8° (reported, not gated: 23.8) |
| Interference | none: no part overlaps a shell, and every part keeps 0.5 mm from every other part and from the board |

**Bill of materials (prototype)**

| Item | Part | Source |
| --- | --- | --- |
| Cell | Jauch LP523450JU + PCM, 1000 mAh, crimp a JST PHR-2 | DigiKey |
| USB-C | GCT USB4730-GF-A-KIT on the port board | DigiKey |
| SOS button | E-Switch PV0H240SS | DigiKey |
| Vent | Gore VE70308 (prototypes), Gore GAW331 later | RS; Gore samples |
| LoRa antenna | Molex 206764-0100 (M8 alternative: Taoglas FXP280) | DigiKey |
| BLE antenna | Molex 206994-0100 | DigiKey |
| GNSS antenna | Quectel YFGA018E3BM | DigiKey |
| Vibration motor | LEADER LCM1027A2445F (C2759984) | LCSC |
| O-ring | EPDM 70, 2.0 mm, inside diameter about 81 mm | O-ring stockists |
| Screws | 4 × M3 × 8 ISO 7380 A4, 4 × M3 ISO 4032 A4 nuts; M2 thread-forming screws for the board and the port board | Fastener stockists |
| Socket nut | 1/4"-20 UNC finished hex nut, 316 stainless, ASME B18.2.2 (7/16" AF, 7/32" thick), dropped in beside the socket and slid onto its shelf | Fastener stockists |
| Shell | lid and base, JLC3DP SLA (23.2) | JLC3DP |

**Known limits of the model**
- Parts are boxes and cylinders from data-sheet dimensions, and a board part without a listed height gets 1.5 mm.
- The cell and antenna leads are not modelled.
- The USB-C gasket's outline and the 1.0 mm wall at the port are unverified; the fit print checks both.
- The corner counterbores break through the lid's top edge rounding (cosmetic).
- The strap bars' window edges are sharp; the bar's outer edge has the base's 2 mm bottom fillet.
