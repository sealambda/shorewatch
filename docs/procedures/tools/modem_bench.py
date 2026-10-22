# /// script
# requires-python = ">=3.12"
# dependencies = ["pyserial==3.5", "cryptography==46.0.3"]
# ///
"""Bench tool for the M6 hardware procedures: talks to a real fw-modem over
USB (spec 8), decodes tag frames with the community key (spec 6) and can
answer SOS/ALERT frames with SEEN, like the station's responder.

It is a stand-alone procedure aid, independent of the station app.

    uv run docs/procedures/tools/modem_bench.py listen --port /dev/tty.usbmodem1101 \
        --key 000102030405060708090a0b0c0d0e0f [--csv out.csv] [--auto-seen 1|2|3]
    uv run docs/procedures/tools/modem_bench.py status --port /dev/tty.usbmodem1101
    uv run docs/procedures/tools/modem_bench.py check   # against spec/test-vectors/v0.json
    uv run docs/procedures/tools/modem_bench.py capture --port RX --tx-a A --tx-b B --label dp6  # procedure 15
"""

import argparse
import csv
import json
import pathlib
import struct
import sys
import time

import serial
from cryptography.hazmat.primitives import cmac
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

STATES = ["IDLE", "RIDING", "STOPPED", "PRE_ALERT", "ALERT", "SOS"]
# High nibble of the state byte (6.2, ADR 0114); 6-15 are reserved.
REASONS = ["none", "stopped_timeout", "impact", "capsize", "submersion", "manual"]
TYPES = {1: "BEACON", 2: "SOS", 3: "SEEN", 4: "RELAY", 5: "SHORE"}
FLAGS = [
    "fix_valid",
    "low_battery",
    "impact",
    "seen",
    "responder_coming",
    "test_mode",
    "resolved_remotely",
    "sensor_fault",
]
REJECT = {1: "duty cycle", 2: "too late", 3: "busy", 4: "bad config"}
STATION_ID = 0xF0000F  # bench responder ID, distinct from real stations

# ---------------------------------------------------------------- modem protocol


def crc16(data: bytes) -> int:
    crc = 0xFFFF
    for byte in data:
        crc ^= byte << 8
        for _ in range(8):
            crc = ((crc << 1) ^ 0x1021) if crc & 0x8000 else (crc << 1)
            crc &= 0xFFFF
    return crc


def cobs_encode(data: bytes) -> bytes:
    out, block = bytearray(), bytearray()
    for b in data:
        if b == 0:
            out += bytes([len(block) + 1]) + block
            block = bytearray()
        else:
            block.append(b)
            if len(block) == 254:
                out += b"\xff" + block
                block = bytearray()
    out += bytes([len(block) + 1]) + block
    return bytes(out)


def cobs_decode(b: bytes) -> bytes:
    out, i = bytearray(), 0
    while i < len(b):
        code = b[i]
        if code == 0:
            raise ValueError("zero in COBS block")
        i += 1
        out += b[i : i + code - 1]
        i += code - 1
        if code != 0xFF and i < len(b):
            out.append(0)
    return bytes(out)


def frame(raw: bytes) -> bytes:
    return cobs_encode(raw + struct.pack("<H", crc16(raw))) + b"\x00"


def config_msg(freq=869_525_000, sf=7, bw=125, cr=5, preamble=8, sync=0x12, power=14) -> bytes:
    return frame(struct.pack("<BIBHBHBb", 0x01, freq, sf, bw, cr, preamble, sync, power))


def tx_msg(tx_at_us: int, payload: bytes) -> bytes:
    return frame(struct.pack("<BQB", 0x02, tx_at_us, len(payload)) + payload)


def ping_msg(token: int) -> bytes:
    return frame(struct.pack("<BI", 0x03, token))


STATUS_MSG = frame(b"\x04")

# ---------------------------------------------------------------- frame codec


def aes_ecb(key: bytes, block: bytes) -> bytes:
    e = Cipher(algorithms.AES(key), modes.ECB()).encryptor()
    return e.update(block) + e.finalize()


class Keys:
    def __init__(self, k: bytes):
        self.enc = aes_ecb(k, b"\x01" + b"\x00" * 15)
        self.mic = aes_ecb(k, b"\x02" + b"\x00" * 15)

    def ctr(self, header: bytes, data: bytes) -> bytes:
        c = Cipher(algorithms.AES(self.enc), modes.CTR(b"\x01" + header + b"\x00" * 7 + b"\x01")).encryptor()
        return c.update(data) + c.finalize()

    def tag(self, data: bytes) -> bytes:
        c = cmac.CMAC(algorithms.AES(self.mic))
        c.update(data)
        return c.finalize()[:4]


def s24(b: bytes) -> int:
    v = int.from_bytes(b, "little")
    return v - (1 << 24) if v & 0x800000 else v


def decode(keys: Keys, b: bytes, inner: bool = False) -> dict | str:
    """Decodes a v0 frame (spec 6) into the raw field values the test vectors
    name, or returns why it was dropped."""
    if len(b) < 11:
        return "too short"
    if b[0] >> 4 != 0:
        return "unsupported version"
    t = b[0] & 0x0F
    if t not in TYPES:
        return "unknown type"
    kind = TYPES[t]
    body_len = len(b) - 11
    if kind in ("BEACON", "SOS") and body_len != 14 or kind == "SEEN" and body_len != 8:
        return "bad length"
    if kind == "SHORE" and body_len != 2 or kind == "RELAY" and body_len not in (3 + 19, 3 + 25):
        return "bad length"
    head, ct, mic = b[:7], b[7:-4], b[-4:]
    if keys.tag(head + ct) != mic:
        return "bad MIC (wrong key or corrupt)"
    src = int.from_bytes(head[1:4], "little")
    if src in (0, 0xFFFFFF):
        return "reserved src id"
    pt = keys.ctr(head, ct)
    d = {"type": kind, "src": src, "seq": int.from_bytes(head[4:7], "little")}
    if kind == "SEEN":
        d.update(
            target_id=int.from_bytes(pt[0:3], "little"),
            target_seq=int.from_bytes(pt[3:6], "little"),
            level=pt[6],
            responder_kind=pt[7],
        )
    elif kind == "SHORE":
        if pt[1] == 0:
            return "bad field: SHORE period 0"
        d.update(tx_power_dbm=int.from_bytes(pt[0:1], "little", signed=True), period_s=pt[1])
    elif kind == "RELAY":
        if inner:
            return "bad relay: nested"
        if pt[0] not in (1, 2):
            return "bad relay: hops"
        inside = decode(keys, pt[3:], inner=True)
        if isinstance(inside, str):
            return f"bad relay: inner {inside}"
        if not (inside["type"] in ("SOS", "SEEN") or inside.get("state") == 4):
            return "bad relay: not distress"
        d.update(
            hops=pt[0],
            rssi_dbm=int.from_bytes(pt[1:2], "little", signed=True),
            snr_db_x4=int.from_bytes(pt[2:3], "little", signed=True),
            inner=inside,
        )
    else:
        if pt[8] & 0x0F > 5:
            return "bad field: state"
        d.update(
            lat=s24(pt[0:3]),
            lon=s24(pt[3:6]),
            speed=pt[6],
            course=pt[7],
            state=pt[8] & 0x0F,
            reason=pt[8] >> 4,
            flags=pt[9],
            battery=pt[10],
            fix_age=pt[11],
            h_acc=pt[12],
            state_age=pt[13],
        )
    return d


def show(d: dict) -> dict:
    """Readable units for printing: degrees, m/s, names."""
    if "inner" in d:
        return {**d, "inner": show(d["inner"])}
    if "state" not in d:
        return d
    reason = REASONS[d["reason"]] if d["reason"] < len(REASONS) else d["reason"]
    return {
        **d,
        "lat": d["lat"] * 90 / 2**23,
        "lon": d["lon"] * 180 / 2**23,
        "speed": d["speed"] / 10,
        "course": d["course"] * 360 / 256,
        "state": STATES[d["state"]],
        "reason": reason,
        "flags": [n for i, n in enumerate(FLAGS) if d["flags"] >> i & 1],
        "state_age": d["state_age"] * 10,
    }


def check(vectors: pathlib.Path) -> int:
    """Decodes every frame and error vector; exits non-zero on a mismatch."""
    v = json.loads(vectors.read_text())
    keys = Keys(bytes.fromhex(v["key"]))
    bad = 0
    for f in v["frames"]:
        d = decode(keys, bytes.fromhex(f["frame_hex"]))
        want = {"type": f["type"], "src": f["src_id"], "seq": f["seq"]}
        fields = dict(f["fields"])
        if f["type"] == "RELAY":
            i = f["inner"]
            fields.pop("inner_hex")
            fields["inner"] = {"type": i["type"], "src": i["src_id"], "seq": i["seq"], **i["fields"]}
        if d != {**want, **fields}:
            print(f"FAIL {f['name']}: {d}")
            bad += 1
    for e in v["errors"]:
        d = decode(keys, bytes.fromhex(e["frame_hex"]))
        if not isinstance(d, str):
            print(f"FAIL {e['name']} decoded: {d}")
            bad += 1
    print(f"{len(v['frames'])} frames, {len(v['errors'])} errors, {bad} failures")
    return 1 if bad else 0


def seen_frame(keys: Keys, seq: int, target: int, target_seq: int, level: int, src: int = STATION_ID) -> bytes:
    head = bytes([0x03]) + src.to_bytes(3, "little") + seq.to_bytes(3, "little")
    body = target.to_bytes(3, "little") + target_seq.to_bytes(3, "little") + bytes([level, 1])
    ct = keys.ctr(head, body)
    return head + ct + keys.tag(head + ct)


# ---------------------------------------------------------------- main loop


def read_messages(port: serial.Serial):
    buf = bytearray()
    while True:
        chunk = port.read(256)
        if not chunk:
            yield None
            continue
        for b in chunk:
            if b == 0:
                if buf:
                    try:
                        raw = cobs_decode(bytes(buf))
                        if crc16(raw[:-2]) == struct.unpack("<H", raw[-2:])[0]:
                            yield raw[:-2]
                        else:
                            print("! CRC error from modem", file=sys.stderr)
                    except ValueError as e:
                        print(f"! {e}", file=sys.stderr)
                buf.clear()
            else:
                buf.append(b)


def describe(raw: bytes) -> tuple[str, dict]:
    t = raw[0]
    if t == 0x81:
        rx_done, rssi, snr, n = struct.unpack_from("<QhhB", raw, 1)
        return "RX", {"rx_done_us": rx_done, "rssi": rssi / 10, "snr": snr / 10, "frame": raw[14 : 14 + n]}
    if t == 0x82:
        end, air = struct.unpack_from("<QI", raw, 1)
        return "TX_DONE", {"tx_end_us": end, "airtime_us": air}
    if t == 0x83:
        return "TX_REJECTED", {"reason": REJECT.get(raw[1], raw[1])}
    if t == 0x84:
        tok, now = struct.unpack_from("<IQ", raw, 1)
        return "PONG", {"token": tok, "modem_now_us": now}
    if t == 0x85:
        fw, up, duty, rxc, crc = struct.unpack_from("<IIIII", raw, 1)
        freq, sf, bw, cr, pre, sync, pwr = struct.unpack_from("<IBHBHBb", raw, 21)
        return "STATUS", {
            "fw": hex(fw),
            "uptime_s": up,
            "duty_ms_last_hour": duty,
            "rx_count": rxc,
            "crc_errors": crc,
            "freq": freq,
            "sf": sf,
            "bw": bw,
            "cr": cr,
            "preamble": pre,
            "sync": hex(sync),
            "tx_power": pwr,
        }
    if t == 0x86:
        return "LOG", {"level": raw[1], "text": raw[2:].decode("utf-8", "replace")}
    if t == 0x87:
        pv, fw, chip = struct.unpack_from("<BIB", raw, 1)
        return "HELLO", {"protocol": pv, "fw": hex(fw), "radio_chip": chip}
    return f"UNKNOWN 0x{t:02x}", {}


# ---------------------------------------------------------------- capture bench

CAPTURE_SRC = {"a": 0xF0000E, "b": 0xF0000D}


def next_msg(msgs, until: float) -> tuple[str, dict] | None:
    """The next message from one modem, or None once `until` (monotonic) passes."""
    while time.monotonic() < until:
        raw = next(msgs)
        if raw is not None:
            return describe(raw)
    return None


def clock_offset_us(port: serial.Serial, msgs) -> int | None:
    """Modem clock minus host monotonic clock, in µs, from one PING. The USB
    latency biases both transmitters alike, so it cancels in their offset."""
    port.write(ping_msg(7))
    until = time.monotonic() + 1
    while (m := next_msg(msgs, until)) is not None:
        if m[0] == "PONG":
            return m[1]["modem_now_us"] - time.monotonic_ns() // 1000
    return None


def capture(a: argparse.Namespace, keys: Keys) -> int:
    """Procedure 15: pairs of SEENs from modems A and B, B shifted by each
    offset, into the receiving modem. Records which one it decoded."""
    ports = {n: serial.Serial(p, 115200, timeout=0.02) for n, p in (("rx", a.port), ("a", a.tx_a), ("b", a.tx_b))}
    msgs = {n: read_messages(p) for n, p in ports.items()}
    ports["rx"].write(config_msg())
    for n in ("a", "b"):
        ports[n].write(config_msg(power=a.tx_power))
    time.sleep(0.5)
    offsets = [int(x) for x in a.offsets.split(",")]
    tally = {o: {"a": 0, "b": 0, "both": 0, "none": 0} for o in offsets}
    seq = int(time.time()) & 0xFFFFF
    with open(a.csv, "a", newline="", buffering=1) as f:
        w = csv.writer(f)
        if f.tell() == 0:
            w.writerow(["label", "offset_ms", "pair", "decoded", "rssi", "snr", "measured_offset_ms"])
        for offset in offsets:
            for pair in range(a.pairs):
                clocks = {n: clock_offset_us(ports[n], msgs[n]) for n in ("a", "b")}
                if None in clocks.values():
                    print("! no PONG from a transmitter", file=sys.stderr)
                    return 1
                t0 = time.monotonic_ns() // 1000 + 300_000
                for n, shift in (("a", 0), ("b", offset * 1000)):
                    seq += 1
                    frame_ = seen_frame(keys, seq, 0x000042, pair, 1, src=CAPTURE_SRC[n])
                    ports[n].write(tx_msg(t0 + shift + clocks[n], frame_))
                until = time.monotonic() + 0.6 + max(offset, 0) / 1000
                heard, starts = {}, {}
                for n in ("rx", "a", "b"):
                    # The transmitters' TX_DONE waits in their buffers meanwhile.
                    if n != "rx":
                        until = time.monotonic() + 0.3
                    while (m := next_msg(msgs[n], until)) is not None:
                        kind, info = m
                        if n == "rx" and kind == "RX":
                            d = decode(keys, info["frame"])
                            if isinstance(d, dict) and d["src"] in CAPTURE_SRC.values():
                                heard["a" if d["src"] == CAPTURE_SRC["a"] else "b"] = (info["rssi"], info["snr"])
                        elif n != "rx" and kind == "TX_DONE":
                            starts[n] = info["tx_end_us"] - info["airtime_us"] - clocks[n]
                            break
                        elif n != "rx" and kind == "TX_REJECTED":
                            print(f"! {n} rejected: {info['reason']}", file=sys.stderr)
                            break
                measured = (starts["b"] - starts["a"]) / 1000 if len(starts) == 2 else ""
                won = "both" if len(heard) == 2 else next(iter(heard), "none")
                tally[offset][won] += 1
                rssi, snr = heard.get(won, ("", ""))
                w.writerow([a.label, offset, pair, won, rssi, snr, measured])
                time.sleep(a.spacing)
    print(f"{a.label}: B starts OFFSET ms after A; share of pairs decoded")
    for o, t in tally.items():
        n = sum(t.values())
        print(f"  {o:+5d} ms  " + "  ".join(f"{k} {v / n:4.0%}" for k, v in t.items()))
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["listen", "status", "check", "capture"])
    ap.add_argument("--port")
    ap.add_argument("--key", default="000102030405060708090a0b0c0d0e0f")
    ap.add_argument("--csv", help="append decoded position frames to this CSV")
    ap.add_argument(
        "--auto-seen",
        type=int,
        choices=[1, 2, 3],
        help="answer every SOS/ALERT frame with SEEN of this level at rx_done + 400 ms",
    )
    ap.add_argument("--seconds", type=float, default=0, help="stop after this long (0 = forever)")
    ap.add_argument(
        "--cancel-every",
        type=float,
        metavar="MS",
        help="send a TX already too late every MS ms: each cancels the modem's rx() and is rejected (ADR 0034)",
    )
    ap.add_argument("--tx-a", help="capture: modem A, always first on the offset scale")
    ap.add_argument("--tx-b", help="capture: modem B, shifted by each offset")
    ap.add_argument("--tx-power", type=int, default=0, help="capture: conducted power of A and B, dBm")
    ap.add_argument("--offsets", default="-40,-20,-10,-5,0,5,10,20,40", help="capture: B's start minus A's, ms")
    ap.add_argument("--pairs", type=int, default=50, help="capture: pairs per offset")
    ap.add_argument("--spacing", type=float, default=1.0, help="capture: seconds between pairs")
    ap.add_argument("--label", default="", help="capture: written to every CSV row, e.g. the power step")
    a = ap.parse_args()
    if a.command == "check":
        return check(pathlib.Path(__file__).resolve().parents[3] / "spec/test-vectors/v0.json")
    if not a.port:
        ap.error("--port is required")

    keys = Keys(bytes.fromhex(a.key))
    if a.command == "capture":
        if not (a.tx_a and a.tx_b and a.csv):
            ap.error("capture needs --tx-a, --tx-b and --csv")
        return capture(a, keys)
    # The loop wakes at least once per read timeout: short enough for --cancel-every.
    port = serial.Serial(a.port, 115200, timeout=min(0.2, (a.cancel_every or 200) / 2000))
    port.write(config_msg() + ping_msg(1) + STATUS_MSG)
    writer = None
    if a.csv:
        # Line-buffered so every row is on disk when the run ends with Ctrl-C or a
        # pulled cable; the file stays open until the process exits.
        f = open(a.csv, "a", newline="", buffering=1)  # noqa: SIM115
        writer = csv.writer(f)
        writer.writerow(
            [
                "host_time",
                "src",
                "seq",
                "type",
                "state",
                "lat",
                "lon",
                "speed",
                "fix_age",
                "h_acc",
                "battery",
                "flags",
                "rssi",
                "snr",
            ]
        )
    seen_seq = int(time.time()) & 0xFFFFF  # bench only: monotonic enough across runs
    start = time.time()
    seqs: dict[int, list[int]] = {}
    late, next_cancel = 0, start
    for raw in read_messages(port):
        now = time.time()
        if a.seconds and now - start > a.seconds:
            break
        if a.cancel_every and now >= next_cancel:
            port.write(tx_msg(1, bytes(13)))
            next_cancel = now + a.cancel_every / 1000
        if raw is None:
            continue
        kind, info = describe(raw)
        if a.cancel_every and kind == "TX_REJECTED" and info["reason"] == "too late":
            late += 1
            continue
        if kind != "RX":
            print(kind, info, flush=True)
            if a.command == "status" and kind == "STATUS":
                return 0
            continue
        d = decode(keys, info["frame"])
        if isinstance(d, dict):
            d = show(d)
        print(f"RX rssi {info['rssi']:6.1f} dBm snr {info['snr']:5.1f} dB  {d}", flush=True)
        if not isinstance(d, dict) or d["type"] not in ("BEACON", "SOS"):
            continue
        seqs.setdefault(d["src"], []).append(d["seq"])
        if writer:
            writer.writerow(
                [
                    time.time(),
                    d["src"],
                    d["seq"],
                    d["type"],
                    d["state"],
                    d["lat"],
                    d["lon"],
                    d["speed"],
                    d["fix_age"],
                    d["h_acc"],
                    d["battery"],
                    "|".join(d["flags"]),
                    info["rssi"],
                    info["snr"],
                ]
            )
        if a.auto_seen and (d["type"] == "SOS" or d["state"] == "ALERT"):
            seen_seq += 1
            payload = seen_frame(keys, seen_seq, d["src"], d["seq"], a.auto_seen)
            port.write(tx_msg(info["rx_done_us"] + 400_000, payload))
            print(f"  -> SEEN level {a.auto_seen} scheduled at rx_done + 400 ms", flush=True)
    if a.cancel_every:
        print(f"{late} late TX rejected: rx() cancelled at least that often")
    for line in seq_summary(seqs):
        print(line)
    return 0


def seq_summary(seqs: dict[int, list[int]]) -> list[str]:
    """Per tag: frames heard against the seq span, so missing frames show."""
    out = []
    for src, s in sorted(seqs.items()):
        span = max(s) - min(s) + 1
        missing = span - len(set(s))
        out.append(f"src {src}: {len(s)} frames, seq {min(s)}..{max(s)}, {missing} missing ({missing / span:.1%})")
    return out


if __name__ == "__main__":
    sys.exit(main())
