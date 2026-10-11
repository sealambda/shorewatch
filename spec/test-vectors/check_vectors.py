# /// script
# requires-python = ">=3.12"
# dependencies = ["cryptography==46.0.3"]
# ///
"""Independent check of the v0 test vectors (spec 6.6).

A third implementation of the frame codec, the modem framing and the signed
firmware image check (spec 10.7), written from the spec text with the
`cryptography` package, so the vectors produced by `beacon-core` are not only
validated by `beacon-core` itself.

    uv run spec/test-vectors/check_vectors.py
"""

import hashlib
import json
import math
import struct
import sys
from pathlib import Path

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import cmac
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

HERE = Path(__file__).parent


def aes_ecb(key: bytes, block: bytes) -> bytes:
    enc = Cipher(algorithms.AES(key), modes.ECB()).encryptor()
    return enc.update(block) + enc.finalize()


def derive(k: bytes) -> tuple[bytes, bytes]:
    return aes_ecb(k, b"\x01" + b"\x00" * 15), aes_ecb(k, b"\x02" + b"\x00" * 15)


def ctr(k_enc: bytes, header: bytes, data: bytes) -> bytes:
    iv = b"\x01" + header + b"\x00" * 7 + b"\x01"
    c = Cipher(algorithms.AES(k_enc), modes.CTR(iv)).encryptor()
    return c.update(data) + c.finalize()


def mic(k_mic: bytes, data: bytes) -> bytes:
    c = cmac.CMAC(algorithms.AES(k_mic))
    c.update(data)
    return c.finalize()[:4]


def round_half_away(x: float) -> int:
    a = abs(x)
    r = math.floor(a)
    if a - r >= 0.5:
        r += 1
    return int(math.copysign(r, x)) if r else 0


def clamp24(v: int) -> int:
    return max(-(1 << 23), min((1 << 23) - 1, v))


def lat_i24(d: float) -> int:
    return clamp24(round_half_away(d * 8388608 / 90))


def lon_i24(d: float) -> int:
    return clamp24(round_half_away(d * 8388608 / 180))


def u24(v: int) -> bytes:
    return (v & 0xFFFFFF).to_bytes(3, "little")


def s24(b: bytes) -> int:
    v = int.from_bytes(b, "little")
    return v - (1 << 24) if v & 0x800000 else v


TYPES = {"BEACON": 1, "SOS": 2, "SEEN": 3}


def body_bytes(case: dict) -> bytes:
    f = case["fields"]
    if case["type"] == "SEEN":
        return u24(f["target_id"]) + u24(f["target_seq"]) + bytes([f["level"], f["responder_kind"]])
    return (
        u24(f["lat"])
        + u24(f["lon"])
        + bytes(
            [f["speed"], f["course"], f["state"], f["flags"], f["battery"], f["fix_age"], f["h_acc"], f["state_age"]]
        )
    )


def fields_from_input(i: dict) -> dict:
    sat = lambda v: min(255, v)  # noqa: E731
    course = i["course_deg"] % 360.0
    return {
        "lat": lat_i24(i["lat_deg"]),
        "lon": lon_i24(i["lon_deg"]),
        "speed": max(0, min(255, round_half_away(i["speed_mps"] * 10.0))),
        "course": round_half_away(course * 256.0 / 360.0) % 256,
        "state": i["state"],
        "flags": i["flags"],
        "battery": i["battery"],
        "fix_age": sat(i["fix_age_s"]),
        "h_acc": sat(i["h_acc_m"]),
        "state_age": sat(i["state_age_s"] // 10),
    }


def decode(k_enc: bytes, k_mic: bytes, b: bytes) -> dict | str:
    if len(b) < 11:
        return "too_short"
    if b[0] >> 4 != 0:
        return "unsupported_version"
    t = b[0] & 0x0F
    if t not in (1, 2, 3):
        return "unknown_type"
    body_len = 8 if t == 3 else 14
    if len(b) != 7 + body_len + 4:
        return "bad_length"
    header, ct, tag = b[:7], b[7 : 7 + body_len], b[7 + body_len :]
    if mic(k_mic, header + ct) != tag:
        return "bad_mic"
    src = int.from_bytes(header[1:4], "little")
    if src in (0, 0xFFFFFF):
        return "reserved_id"
    pt = ctr(k_enc, header, ct)
    if t == 3:
        return {
            "target_id": int.from_bytes(pt[0:3], "little"),
            "target_seq": int.from_bytes(pt[3:6], "little"),
            "level": pt[6],
            "responder_kind": pt[7],
        }
    keys = ["speed", "course", "state", "flags", "battery", "fix_age", "h_acc", "state_age"]
    return {"lat": s24(pt[0:3]), "lon": s24(pt[3:6]), **dict(zip(keys, pt[6:14]))}


def crc16(data: bytes) -> int:
    crc = 0xFFFF
    for byte in data:
        crc ^= byte << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x1021) if crc & 0x8000 else (crc << 1)
            crc &= 0xFFFF
    return crc


def cobs_decode(b: bytes) -> bytes:
    out, i = bytearray(), 0
    while i < len(b):
        code = b[i]
        i += 1
        out += b[i : i + code - 1]
        i += code - 1
        if code != 0xFF and i < len(b):
            out.append(0)
    return bytes(out)


def fw_check(f: bytes, target: int, min_version: int, key: bytes, layout: dict) -> dict | str:
    """Spec 10.7 checks 1-7, in order; the first failure's name."""
    if not 0x110 + 76 <= len(f) <= layout["active_len"]:
        return "length"
    n = len(f) - 76
    magic, fmt, res, image_len = struct.unpack("<4sB3sI", f[n : n + 12])
    if magic != b"RBSG" or fmt != 1 or res != b"\0\0\0" or image_len != n:
        return "header"
    magic, fmt, tgt, res1, version, res2 = struct.unpack("<4sBB2sI4s", f[0x100:0x110])
    if magic != b"RBIM" or fmt != 1 or tgt not in (1, 2, 3) or res1 != b"\0\0" or res2 != b"\0" * 4:
        return "info"
    if tgt != target:
        return "target"
    if version < min_version:
        return "downgrade"
    sp, reset = struct.unpack("<II", f[:8])
    entry = reset & ~1
    a = layout["active_start"]
    if not (layout["ram_start"] < sp <= layout["ram_end"] and reset & 1 and a + 0x110 <= entry < a + n):
        return "vectors"
    try:
        Ed25519PublicKey.from_public_bytes(key).verify(f[n + 12 :], hashlib.sha512(f[: n + 12]).digest())
    except InvalidSignature:
        return "signature"
    return {"ok": {"target": tgt, "version": version}}


def main() -> int:
    errors: list[str] = []
    v = json.loads((HERE / "v0.json").read_text())
    key = bytes.fromhex(v["key"])
    k_enc, k_mic = derive(key)
    if k_enc.hex() != v["k_enc"] or k_mic.hex() != v["k_mic"]:
        errors.append("key derivation mismatch")

    for g in v["geo"]:
        if lat_i24(g["deg"]) != g["lat_i24"] or lon_i24(g["deg"]) != g["lon_i24"]:
            errors.append(f"geo {g['deg']}")

    for case in v["frames"]:
        name = case["name"]
        header = bytes([TYPES[case["type"]]]) + u24(case["src_id"]) + u24(case["seq"])
        if "input" in case and fields_from_input(case["input"]) != case["fields"]:
            errors.append(f"{name}: input→fields {fields_from_input(case['input'])} != {case['fields']}")
        ct = ctr(k_enc, header, body_bytes(case))
        frame = header + ct + mic(k_mic, header + ct)
        if frame.hex() != case["frame_hex"]:
            errors.append(f"{name}: encode {frame.hex()} != {case['frame_hex']}")
        got = decode(k_enc, k_mic, bytes.fromhex(case["frame_hex"]))
        if got != case["fields"]:
            errors.append(f"{name}: decode {got} != {case['fields']}")

    for case in v["errors"]:
        got = decode(k_enc, k_mic, bytes.fromhex(case["frame_hex"]))
        if got != case["error"]:
            errors.append(f"{case['name']}: {got} != {case['error']}")

    m = json.loads((HERE / "modem-v0.json").read_text())
    if crc16(b"123456789") != m["crc16_check"]["crc"]:
        errors.append("crc16 check value")
    for case in m["messages"]:
        wire = bytes.fromhex(case["wire_hex"])
        if wire[-1] != 0 or 0 in wire[:-1]:
            errors.append(f"modem {case['name']}: delimiter")
        raw_crc = cobs_decode(wire[:-1])
        raw, crc = raw_crc[:-2], struct.unpack("<H", raw_crc[-2:])[0]
        if raw.hex() != case["raw_hex"] or crc16(raw) != crc:
            errors.append(f"modem {case['name']}: raw/crc")

    fw = json.loads((HERE / "fwimage-v1.json").read_text())
    fw_key = bytes.fromhex(fw["public_key_hex"])
    for case in fw["cases"]:
        got = fw_check(
            bytes.fromhex(case["file_hex"]),
            case["expect"]["target"],
            case["expect"]["min_version"],
            fw_key,
            fw["layout"],
        )
        want = case["result"].get("error", case["result"])
        if got != want:
            errors.append(f"fwimage {case['name']}: {got} != {want}")

    for e in errors:
        print("FAIL", e)
    n = len(v["frames"]) + len(v["errors"]) + len(m["messages"]) + len(fw["cases"])
    print(f"{n} vectors checked, {len(errors)} failures")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
