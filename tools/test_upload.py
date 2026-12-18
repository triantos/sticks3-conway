import hashlib
import socket
import struct
import unittest
from concurrent.futures import ThreadPoolExecutor

from upload import SLOT_SIZE, fingerprint, send


def sample():
    data = bytearray(4096)
    data[0] = 0xE9
    data[12] = 9
    data[23] = 1
    data[32:36] = bytes.fromhex("3254cdab")
    data[80:95] = b"sticks3-conway\0"
    data[-32:] = hashlib.sha256(data[:-32]).digest()
    return bytes(data)


class Upload(unittest.TestCase):
    def test_invalid_images(self):
        good = sample()
        for invalid in (good[:-1], bytes(SLOT_SIZE + 16), bytes(4096),
                        good[:1024] + b"x" + good[1025:]):
            with self.assertRaises(ValueError):
                fingerprint(invalid)

    def exchange(self, confirm):
        image = sample()
        with socket.create_server(("127.0.0.1", 0)) as server, ThreadPoolExecutor(1) as pool:
            server.settimeout(3)
            result = pool.submit(send, image, server.getsockname())
            with server.accept()[0] as client, client.makefile("rb") as stream:
                client.settimeout(3)
                self.assertEqual(stream.read(8), struct.pack(">4sI", b"S3C1", len(image)))
                self.assertEqual(stream.read(len(image)), image)
                if confirm:
                    client.sendall(b"O")
                    client.sendall(b"K")
            result.result(timeout=3)

    def test_complete(self):
        self.exchange(True)

    def test_disconnect_before_activation(self):
        with self.assertRaises(OSError):
            self.exchange(False)
