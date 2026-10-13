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
"""

import argparse
import csv
import struct
import sys
import time

import serial
from cryptography.hazmat.primitives import cmac
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

STATES = ["IDLE", "RIDING", "STOPPED", "PRE_ALERT", "ALERT", "SOS"]
FLAGS = ["fix_valid", "low_battery", "impact", "seen", "responder_coming", "test_mode", "resolved_remotely"]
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


def decode(keys: Keys, b: bytes) -> dict | str:
    if len(b) < 11 or b[0] >> 4 != 0:
        return "foreign/short"
    t = b[0] & 0x0F
    body_len = {1: 14, 2: 14, 3: 8}.get(t)
    if body_len is None or len(b) != 11 + body_len:
        return "foreign/bad length"
    head, ct, mic = b[:7], b[7 : 7 + body_len], b[7 + body_len :]
    if keys.tag(head + ct) != mic:
        return "bad MIC (wrong key or corrupt)"
    if int.from_bytes(head[1:4], "little") in (0, 0xFFFFFF):
        return "reserved src id"
    pt = keys.ctr(head, ct)
    d = {
        "type": {1: "BEACON", 2: "SOS", 3: "SEEN"}[t],
        "src": int.from_bytes(head[1:4], "little"),
        "seq": int.from_bytes(head[4:7], "little"),
    }
    if t == 3:
        d.update(
            target=int.from_bytes(pt[0:3], "little"),
            target_seq=int.from_bytes(pt[3:6], "little"),
            level=pt[6],
            kind=pt[7],
        )
        return d
    flags = pt[9]
    d.update(
        lat=s24(pt[0:3]) * 90 / 2**23,
        lon=s24(pt[3:6]) * 180 / 2**23,
        speed=pt[6] / 10,
        course=pt[7] * 360 / 256,
        state=STATES[pt[8]] if pt[8] < 6 else pt[8],
        flags=[n for i, n in enumerate(FLAGS) if flags >> i & 1],
        battery=pt[10],
        fix_age=pt[11],
        h_acc=pt[12],
        state_age=pt[13] * 10,
    )
    return d


def seen_frame(keys: Keys, seq: int, target: int, target_seq: int, level: int) -> bytes:
    head = bytes([0x03]) + STATION_ID.to_bytes(3, "little") + seq.to_bytes(3, "little")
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


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["listen", "status"])
    ap.add_argument("--port", required=True)
    ap.add_argument("--key", default="000102030405060708090a0b0c0d0e0f")
    ap.add_argument("--csv", help="append decoded position frames to this CSV")
    ap.add_argument(
        "--auto-seen",
        type=int,
        choices=[1, 2, 3],
        help="answer every SOS/ALERT frame with SEEN of this level at rx_done + 400 ms",
    )
    ap.add_argument("--seconds", type=float, default=0, help="stop after this long (0 = forever)")
    a = ap.parse_args()

    keys = Keys(bytes.fromhex(a.key))
    port = serial.Serial(a.port, 115200, timeout=0.2)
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
    for raw in read_messages(port):
        if a.seconds and time.time() - start > a.seconds:
            break
        if raw is None:
            continue
        kind, info = describe(raw)
        if kind != "RX":
            print(kind, info, flush=True)
            if a.command == "status" and kind == "STATUS":
                return 0
            continue
        d = decode(keys, info["frame"])
        print(f"RX rssi {info['rssi']:6.1f} dBm snr {info['snr']:5.1f} dB  {d}", flush=True)
        if not isinstance(d, dict) or d["type"] == "SEEN":
            continue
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
    return 0


if __name__ == "__main__":
    sys.exit(main())
