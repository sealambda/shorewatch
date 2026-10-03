# /// script
# requires-python = ">=3.12"
# dependencies = ["cryptography==46.0.3"]
# ///
"""Minimal stand-in for `sim twin` (ADR 0006) used by the station's
`:fake_twin` tests: one station receiver on a real pseudo-terminal speaking
the spec 8 modem protocol, a control HTTP port, and an SOS injector.

Usage (as the twin command): fake_twin.py twin <scenario> --speed 20
"""

import json
import os
import pty
import struct
import sys
import threading
import time
import tty
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "spec" / "test-vectors"))
from check_vectors import crc16, cobs_decode, ctr, derive, mic  # noqa: E402

KEY = bytes.fromhex("000102030405060708090a0b0c0d0e0f")
K_ENC, K_MIC = derive(KEY)
STATION_ID = 0xF00001
speed = float(sys.argv[sys.argv.index("--speed") + 1]) if "--speed" in sys.argv else 1.0
t0 = time.monotonic()
lock = threading.Lock()
txs, rejected = [], []
seqs = {}


def now_us() -> int:
    return int((time.monotonic() - t0) * speed * 1e6)


def cobs_encode(data: bytes) -> bytes:
    out = bytearray()
    for seg in data.split(b"\x00"):
        while len(seg) >= 254:
            out += b"\xff" + seg[:254]
            seg = seg[254:]
        out += bytes([len(seg) + 1]) + seg
    return bytes(out)


def wire(raw: bytes) -> bytes:
    return cobs_encode(raw + struct.pack("<H", crc16(raw))) + b"\x00"


def i24(v: int) -> bytes:
    return (v & 0xFFFFFF).to_bytes(3, "little")


def sos_frame(tag: int, seq: int) -> bytes:
    lat, lon = round(46.14 * 8388608 / 90), round(9.34 * 8388608 / 180)
    body = i24(lat) + i24(lon) + bytes([3, 0, 5, 1, 80, 0, 3, 0])
    header = bytes([0x02]) + i24(tag) + i24(seq)
    ct = ctr(K_ENC, header, body)
    return header + ct + mic(K_MIC, header + ct)


master, slave = pty.openpty()
tty.setraw(slave)
slave_path = os.ttyname(slave)


def send(raw: bytes):
    os.write(master, wire(raw))


def reader():
    buf = b""
    while True:
        try:
            data = os.read(master, 4096)
        except OSError:
            return
        buf += data
        while b"\x00" in buf:
            block, buf = buf.split(b"\x00", 1)
            if not block:
                continue
            raw_crc = cobs_decode(block)
            raw = raw_crc[:-2]
            if struct.unpack("<H", raw_crc[-2:])[0] != crc16(raw):
                continue
            t = raw[0]
            if t == 0x03:  # PING
                (token,) = struct.unpack("<I", raw[1:5])
                send(b"\x84" + struct.pack("<IQ", token, now_us()))
            elif t == 0x02:  # TX
                (at,) = struct.unpack("<Q", raw[1:9])
                frame = raw[10:10 + raw[9]]
                n = now_us()
                with lock:
                    if at and at < n:
                        rejected.append({"tx_at_us": at, "now_us": n})
                        send(b"\x83\x02")
                    else:
                        tgt = int.from_bytes(frame[7:10], "little")
                        txs.append({"tx_at_us": at, "now_us": n, "len": len(frame)})
                        send(b"\x82" + struct.pack("<QI", max(at, n) + 51456, 51456))


class Control(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def reply(self, code, obj):
        body = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        cmd = self.rfile.read(int(self.headers.get("content-length", 0))).decode().split()
        if self.path == "/cmd" and len(cmd) == 2 and cmd[0] == "sos":
            tag = int(cmd[1])
            seqs[tag] = seqs.get(tag, 0) + 1
            send(b"\x81" + struct.pack("<Qhh", now_us(), -950, 70) + bytes([25]) + sos_frame(tag, seqs[tag]))
            return self.reply(200, {"ok": True})
        self.reply(400, {"ok": False, "error": "unsupported"})

    def do_GET(self):
        if self.path == "/state":
            with lock:
                return self.reply(200, {"t_ms": now_us() // 1000, "seen_txs": txs, "rejected": rejected, "tags": [], "ribs": []})
        self.reply(404, {})


server = ThreadingHTTPServer(("127.0.0.1", 0), Control)
threading.Thread(target=reader, daemon=True).start()
threading.Thread(target=server.serve_forever, daemon=True).start()
send(b"\x87" + bytes([0]) + struct.pack("<I", 1) + bytes([0xF0]))  # HELLO (lost if nobody listens yet)
print(json.dumps({"event": "receiver", "kind": "station", "id": STATION_ID, "pty": slave_path}), flush=True)
print(json.dumps({"event": "ready", "control": f"http://127.0.0.1:{server.server_port}", "speed": speed, "key": KEY.hex()}), flush=True)
try:
    while True:
        time.sleep(1)
except KeyboardInterrupt:
    pass
