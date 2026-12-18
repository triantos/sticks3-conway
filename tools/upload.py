"""Send a checked ESP32-S3 application image to a nearby StickS3 in update mode."""

import argparse
import hashlib
from pathlib import Path
import socket
import struct

ADDRESS = ("192.168.4.1", 4242)
SLOT_SIZE = 0x280000


def fingerprint(image):
    if not (4096 <= len(image) <= SLOT_SIZE and len(image) % 16 == 0):
        raise ValueError("Invalid application size")
    if not (
        image[0] == 0xE9
        and image[12:14] == b"\x09\x00"
        and image[23] == 1
        and image[32:36] == b"\x32\x54\xcd\xab"
        and image[80:95] == b"sticks3-conway\0"
    ):
        raise ValueError("Expected a StickS3 Conway ESP32-S3 application")
    digest = hashlib.sha256(image[:-32]).digest()
    if digest != image[-32:]:
        raise ValueError("Invalid application SHA-256")
    return digest[:8].hex().upper()


def send(image, address=ADDRESS):
    code = fingerprint(image)
    with socket.create_connection(address, timeout=10) as device:
        device.settimeout(310)
        device.sendall(struct.pack(">4sI", b"S3C1", len(image)))
        device.sendall(image)
        print(f"Compare {code} with the StickS3 screen.", flush=True)
        print("Press KEY1 only if every digit matches. KEY2 cancels.", flush=True)
        with device.makefile("rb") as stream:
            if stream.read(2) != b"OK":
                raise OSError("No activation confirmation. Check the device screen.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", type=Path)
    parser.add_argument("--check", action="store_true", help="Validate offline and exit")
    args = parser.parse_args()
    try:
        image = args.image.read_bytes()
        if args.check:
            print(f"Verified {len(image)} bytes, fingerprint {fingerprint(image)}")
        else:
            send(image)
            print("Activation confirmed. The StickS3 will restart.")
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
