"""Import Freerouting's session, add outer ground pours, fill zones, save. Runs under KiCad's Python.

Usage: pcb_finish.py input.json unrouted.kicad_pcb routes.ses out.kicad_pcb
"""

import json
import sys

import pcbnew

mm = pcbnew.FromMM


def main(inp_path, unrouted, ses, out):
    inp = json.load(open(inp_path))
    b = pcbnew.LoadBoard(unrouted)
    if not pcbnew.ImportSpecctraSES(b, ses):
        raise SystemExit("SES import failed")
    w, h = inp["board"]["w"], inp["board"]["h"]
    for lyr in (pcbnew.F_Cu, pcbnew.B_Cu):
        z = pcbnew.ZONE(b)
        z.SetLayer(lyr)
        z.SetNet(b.FindNet("GND"))
        z.SetLocalClearance(mm(0.25))
        z.SetMinThickness(mm(0.2))
        z.SetAssignedPriority(0)
        z.SetPadConnection(pcbnew.ZONE_CONNECTION_FULL)
        z.SetIslandRemovalMode(pcbnew.ISLAND_REMOVAL_MODE_ALWAYS)
        outline = z.Outline()
        outline.NewOutline()
        for x, y in ((0.3, 0.3), (w - 0.3, 0.3), (w - 0.3, h - 0.3), (0.3, h - 0.3)):
            outline.Append(mm(x), mm(y))
        b.Add(z)
    pcbnew.ZONE_FILLER(b).Fill(b.Zones())
    pcbnew.SaveBoard(out, b)


if __name__ == "__main__":
    main(*sys.argv[1:5])
