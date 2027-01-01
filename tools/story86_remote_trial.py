"""Linux loopback test for an empty, disposable rust86_trial_* schema only."""
import argparse
import contextlib
import json
import os
from pathlib import Path
import secrets
import signal
import socket
import ssl
import struct
import subprocess
import tempfile
import time
import zlib


def exact(s, n):
    buf = bytearray()
    while len(buf) < n:
        part = s.recv(n - len(buf))
        if not part:
            raise RuntimeError("unexpected EOF")
        buf.extend(part)
    return bytes(buf)



def check_game(s, account, create):
    """Use ordinary game messages with the disposable account bound by TLS."""
    def frame():
        head = exact(s, 16)
        kind, op, length = struct.unpack_from("<BHI", head)
        if not 16 <= length <= 1048576:
            raise RuntimeError("invalid game frame")
        return kind, op, exact(s, length - 16)

    seq = 0

    def send(op, body):
        nonlocal seq
        payload = struct.pack("<H", seq) + body
        seq += 1
        # Same ordinary frame CRC as crates/wire/src/transport.rs.
        crc = 0xffffffff
        for byte in payload:
            crc ^= byte
            for _ in range(8):
                crc = (crc >> 1) ^ (0x4db89129 if crc & 1 else 0)
        s.sendall(struct.pack("<BHII", 1, op, 11 + len(payload), crc ^ 0xffffffff) + payload)

    def exchange(op, body=b"", expected=None):
        send(op, body)
        send(637, b"")
        found = False
        for _ in range(512):
            kind, code, data = frame()
            if (kind, code) == (1, 637):
                if found:
                    return
                break
            if expected is None:
                found |= (kind, code) == (1, op) and data[:1] == b"\x01"
            else:
                found |= (kind, code) == expected
        raise RuntimeError(f"no successful result for C{op}")

    if frame()[:2] != (1, 1):
        raise RuntimeError("native welcome")
    send(585, bytes(8) + b"02" + secrets.token_hex(5).encode())
    exchange(1, struct.pack("<I", len(account)) + account.encode()
             + bytes(10) + struct.pack("<I", 512) + bytes(526))
    exchange(8, expected=(0, 2))
    if create:
        name = "新服验证".encode("gbk")
        exchange(5, struct.pack("<BI", 2, len(name)) + name + struct.pack("<HBBI", 0, 255, 0, 1))
    exchange(4, bytes(2))
    exchange(7)


class Trial:
    def __init__(self, host, folder):
        self.host = host
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            self.address = sock.getsockname()
        cert, key = folder / "cert.pem", folder / "key.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                        "-subj", "/CN=localhost", "-addext", "subjectAltName=DNS:localhost",
                        "-days", "1", "-keyout", key, "-out", cert], check=True, capture_output=True)
        self.ctx = ssl.create_default_context(cafile=cert)
        self.env = dict(os.environ, DNF100_TLS_CERT=str(cert), DNF100_TLS_KEY=str(key),
                        DNF100_REMOTE_BIND="127.0.0.1:%d" % self.address[1], DNF100_REGISTRATION="1")
        self.login = dict(account="trial" + secrets.token_hex(5), password=secrets.token_hex(16),
                          pvfSha256=self.env["DNF100_PVF_SHA256"])

    @contextlib.contextmanager
    def running(self, register=True):
        env = dict(self.env, DNF100_REGISTRATION=str(int(register)))
        proc = subprocess.Popen([self.host], env=env)
        try:
            for _ in range(200):
                if proc.poll() is not None:
                    raise RuntimeError("host exited")
                try:
                    socket.create_connection(self.address, 2).close()
                    break
                except ConnectionRefusedError:
                    time.sleep(.15)
            else:
                raise TimeoutError("host not ready")
            yield
        finally:
            proc.send_signal(signal.SIGINT)
            try:
                proc.wait(timeout=20)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
            if proc.returncode:
                raise RuntimeError("host failed to shut down cleanly")

    @contextlib.contextmanager
    def request(self, action, expected=True, **kw):
        with socket.create_connection(self.address, 12) as sock, self.ctx.wrap_socket(
                sock, server_hostname="localhost") as s:
            data = json.dumps(dict(version=1, action=action, **kw)).encode()
            s.sendall(struct.pack("<I", len(data)) + data)
            n, = struct.unpack("<I", exact(s, 4))
            if not 2 <= n <= 8192:
                raise RuntimeError("bad setup length")
            reply = json.loads(exact(s, n))
            if reply["version"] != 1 or reply["ok"] != expected:
                raise RuntimeError(f"{action} unexpected status")
            yield s, reply

    def check(self, *args, **kw):
        with self.request(*args, **kw) as (_, response):
            return response

    def exercise(self):
        self.check("register", **self.login)
        self.check("register", False, **self.login)
        self.check("login", False, **dict(self.login, pvfSha256="0"*64))
        self.check("login", False, **dict(self.login, password="wrong"))
        session = self.check("login", **self.login)
        ticket = session["ticket"]
        required = [7001, 10019, *range(20000, 20017), 20181]
        if session["ports"] != required or len(ticket) != 64:
            raise RuntimeError("launcher contract mismatch")
        self.check("open", False, ticket=ticket, port=20000)
        with self.request("open", ticket=ticket, port=7001) as (s, _):
            for op in (11, 9, 17):
                s.sendall(struct.pack("<BBI5x", 0, op, 11))
                h = exact(s, 11)
                n, = struct.unpack_from("<I", h, 2)
                if h[:2] != bytes([124, op+1]) or not 11 < n < 65536:
                    raise RuntimeError("bad channel reply")
                data = exact(s, n-11)
                if op == 11:
                    if len(data) != 36:
                        raise RuntimeError("bad channel handshake")
                elif not zlib.decompress(data):
                    raise RuntimeError("empty directory")
        with self.request("open", ticket=ticket, port=20181) as (s, _):
            s.sendall(struct.pack("<HHIIB", 0, 13, 0, 0, 0))
            if s.recv(1):
                raise RuntimeError("unbound relay accepted")
        with self.request("open", ticket=ticket, port=10019) as (s, _):
            check_game(s, self.login["account"], True)
            self.check("logout", ticket=ticket)
            if s.recv(1):
                raise RuntimeError("game stream survived logout")
        self.check("open", False, ticket=ticket, port=10019)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", type=Path, required=True)
    args = parser.parse_args()
    if not os.environ["DNF100_DATABASE"].startswith("rust86_trial_"):
        raise RuntimeError("use a new disposable rust86_trial_ database")
    with tempfile.TemporaryDirectory() as d:
        t = Trial(args.host.resolve(), Path(d))
        subprocess.run([t.host, "--initialize-empty"], env=t.env, check=True)
        with t.running():
            t.exercise()
        with t.running(register=False):
            t.check("register", False, **dict(t.login, account="second"))
            grant = t.check("login", **t.login)
            with t.request("open", ticket=grant["ticket"], port=10019) as (s, _):
                check_game(s, t.login["account"], False)
    print("TLS register/login, resource check, directory, create/select/reselect, relay rejection, logout and restart passed")


if __name__ == "__main__":
    main()
