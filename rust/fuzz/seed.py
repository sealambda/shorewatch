"""Seed corpora for `just fuzz` (ADR 0060): valid inputs the fuzzer mutates.

Frames, modem messages and signed firmware images come from the committed
test vectors; UBX and NMEA
get one valid message each. Writes rust/fuzz/corpus/<target>/seed-*, next to
whatever the fuzzer has already found there.
"""

import functools
import json
import operator
from pathlib import Path

HERE = Path(__file__).resolve().parent
VECTORS = HERE.parents[1] / "spec" / "test-vectors"


NMEA = [
    "GNGGA,071556.000,3149.29103,N,11706.92916,E,1,21,0.7,75.7,M,-5.0,M,,",
    "GNRMC,120000.000,A,4609.00000,N,00921.00000,E,1.00,90.00,091026,,,A,V",
]


def ubx_frame(cls: int, msg_id: int, payload: bytes) -> bytes:
    body = bytes([cls, msg_id]) + len(payload).to_bytes(2, "little") + payload
    a = b = 0
    for x in body:
        a = (a + x) & 0xFF
        b = (b + a) & 0xFF
    return b"\xb5\x62" + body + bytes([a, b])


def nmea_line(body: str) -> bytes:
    ck = functools.reduce(operator.xor, body.encode(), 0)
    return f"${body}*{ck:02X}\r\n".encode()


def seeds() -> dict[str, list[bytes]]:
    ota = json.loads((VECTORS / "v0.json").read_text())
    modem = json.loads((VECTORS / "modem-v0.json").read_text())
    fw = json.loads((VECTORS / "fwimage-v1.json").read_text())
    # NAV-PVT with a 3D fix flag set (fixType 3 at offset 20, gnssFixOK in flags at 21).
    pvt = bytearray(92)
    pvt[20], pvt[21] = 3, 0x01
    return {
        "frame": [bytes.fromhex(f["frame_hex"]) for f in ota["frames"] + ota["errors"]],
        "modem": [bytes.fromhex(m[k]) for m in modem["messages"] for k in ("raw_hex", "wire_hex")],
        "fwimage": [bytes.fromhex(c["file_hex"]) for c in fw["cases"]],
        "ubx": [ubx_frame(0x01, 0x07, bytes(pvt)), ubx_frame(0x05, 0x01, bytes([0x06, 0x8A]))],
        # Framed lines for the raw stream; bare bodies, one per line, which the
        # target frames itself with a valid checksum.
        "nmea": [b"".join(map(nmea_line, NMEA)), "\n".join(NMEA).encode()],
    }


def main() -> None:
    for target, inputs in seeds().items():
        out = HERE / "corpus" / target
        out.mkdir(parents=True, exist_ok=True)
        for i, data in enumerate(inputs):
            (out / f"seed-{i:02}").write_bytes(data)


if __name__ == "__main__":
    main()
