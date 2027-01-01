"""Prepare one NEW Linux deployment without changing running services or a client."""
import argparse
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import secrets
import socket
import ssl
import subprocess


def prepare(root, name, bind, port):
    if os.geteuid() != 0:
        raise SystemExit("Run as root on the new Linux host to set file owners for UID 10001")
    if not (1024 <= port <= 65535) or port in {3306, 7001, 10019, 20181, *range(20000, 20019)}:
        raise SystemExit("Choose a dedicated TCP port")
    address = str(ipaddress.IPv4Address(bind))
    with socket.socket() as check:
        check.bind((address, port))
    try:
        ip = ipaddress.IPv4Address(name)
    except ValueError:
        import re
        if len(name) > 253 or not all(re.fullmatch(
                r"[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?", p) for p in name.split(".")):
            raise SystemExit("Expected one DNS name or IPv4 address")
        alt = "DNS:" + name
    else:
        if ip.is_unspecified or ip.is_multicast:
            raise SystemExit("Use the actual client-facing IP or DNS name")
        alt = "IP:" + str(ip)
    os.chdir(root)
    for path in ("private", "remote100.json", ".env"):
        if os.path.lexists(path):
            raise SystemExit(f"Existing {path}, use a fresh installation directory")
    subprocess.run(["sha256sum", "-c", "SHA256SUMS"], check=True)
    os.umask(0o077)
    private = Path("private")
    private.mkdir(mode=0o700)
    for path in ("admin-db", "game-db"):
        with (private / path).open("x") as f:
            f.write(secrets.token_hex(32))
    cert = private / "tls.crt"
    key = private / "tls.key"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:3072", "-nodes", "-days", "365",
                    "-subj", "/CN=rust86", "-addext", "subjectAltName=" + alt,
                    "-keyout", key, "-out", cert], check=True, capture_output=True)
    for path in (key, private / "game-db"):
        os.chown(path, 10001, 10001)
        path.chmod(0o400)
    cert.chmod(0o444)
    Path("index").chmod(0o755)
    Path("index/story86.json").chmod(0o444)
    Path("dof100-remote-host").chmod(0o555)
    data = {"host": name, "port": port,
            "certificateSha256": hashlib.sha256(ssl.PEM_cert_to_DER_cert(cert.read_text())).hexdigest().upper(),
            "pvfSha256": "D174AEB07627D7F8A012E4E32D57169586E4624A754C87E033E899B7B9CB164C"}
    with open("remote100.json", "x") as f:
        json.dump(data, f, indent=2)
    with open(".env", "x") as f:
        f.write(f"COMPOSE_PROJECT_NAME=rust86-preview-{secrets.token_hex(6)}\n")
        f.write(f"RUST86_IP={address}\nRUST86_PORT={port}\nRUST86_REGISTRATION=0\n")
    print("Prepared dedicated database passwords, TLS identity, .env and remote100.json")
    print("Registration disabled. No services started.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", required=True, help="IPv4 or DNS name used by the launcher")
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    args = parser.parse_args()
    prepare(Path(__file__).resolve().parent, args.host, args.bind, args.port)
