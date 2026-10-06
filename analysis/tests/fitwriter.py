"""Minimal FIT encoder for tests: one `record` message type (global 20)."""

import struct

FIT_EPOCH = 631_065_600
_CRC = [
    0x0000,
    0xCC01,
    0xD801,
    0x1400,
    0xF001,
    0x3C00,
    0x2800,
    0xE401,
    0xA001,
    0x6C00,
    0x7800,
    0xB401,
    0x5000,
    0x9C01,
    0x8801,
    0x4400,
]


def fit_crc(data: bytes, crc: int = 0) -> int:
    for byte in data:
        tmp = _CRC[crc & 0xF]
        crc = ((crc >> 4) & 0x0FFF) ^ tmp ^ _CRC[byte & 0xF]
        tmp = _CRC[crc & 0xF]
        crc = ((crc >> 4) & 0x0FFF) ^ tmp ^ _CRC[(byte >> 4) & 0xF]
    return crc


def write_fit(path, records):
    """records: iterable of (unix_seconds, lat_deg, lon_deg, speed_mps)."""
    body = bytearray()
    # Definition: local type 0 → global 20 (record): timestamp, lat, long, speed.
    fields = [(253, 4, 0x86), (0, 4, 0x85), (1, 4, 0x85), (6, 2, 0x84)]
    body += struct.pack("<BBBHB", 0x40, 0, 0, 20, len(fields))
    for num, size, base in fields:
        body += struct.pack("<BBB", num, size, base)
    for t, lat, lon, spd in records:
        body += struct.pack(
            "<BIiiH", 0x00, int(t - FIT_EPOCH), round(lat * 2**31 / 180), round(lon * 2**31 / 180), round(spd * 1000)
        )
    header = struct.pack("<BBHI4s", 14, 0x20, 2132, len(body), b".FIT")
    header += struct.pack("<H", fit_crc(header))
    data = header + bytes(body)
    with open(path, "wb") as f:
        f.write(data + struct.pack("<H", fit_crc(data)))
