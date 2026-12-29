# How the shipped HuatweniMenu.asi is made from the first build: seven features accept the game image as our renderer maps it.
"""Run with the original 0.13.5-alpha HuatweniMenu.asi as argument."""
import hashlib
from pathlib import Path
import sys

original = "eac972e5d0501e1705f101d81244a80b544cd366b9ae99e24e936fcc2ef041dd"
# File offset of second Jcc condition byte. Stamp JNE remains intact.
sites = {
    0x05ef10: ("bodyshape", "817c2468 d483f76a 0f85 09030000 817c2470 00d0060b 0f85 fb020000"),
    0x06ebf4: ("carry", "81fb d483f76a 0f85 28010000 817f50 00d0060b 0f85 1b010000"),
    0x092c6a: ("firstperson", "4181f8 d483f76a 0f85 75020000 817dff 00d0060b 0f85 68020000"),
    0x0ff566: ("looks", "817c0b08 d483f76a 0f85 34030000 817c0b50 00d0060b 0f85 26030000"),
    0x109536: ("metaped", "817c0308 d483f76a 0f85 d6020000 817c0350 00d0060b 0f85 c8020000"),
    0x2543f7: ("vehmods", "817c2424 d483f76a 0f85 96000000 817c2428 00d0060b 0f85 88000000"),
    0x28bc97: ("wallet", "81fb d483f76a 0f85 f8000000 817f50 00d0060b 0f85 eb000000"),
}

def patch(data):
    if hashlib.sha256(data).hexdigest() != original:
        raise ValueError("unexpected input SHA-256")
    out = bytearray(data)
    for pos, (name, pattern) in sites.items():
        expected = bytes.fromhex(pattern)
        end = pos + 5
        if data[end-len(expected):end] != expected or data[pos] != 0x85:
            raise ValueError(name)
        out[pos] = 0x82  # JNE -> JB (unsigned size < required size)
    return bytes(out)

if __name__ == "__main__":
    result = patch(Path(sys.argv[1]).read_bytes())
    with Path(__file__).with_name("HuatweniMenu.asi").open("xb") as f:
        f.write(result)
    print(hashlib.sha256(result).hexdigest())
