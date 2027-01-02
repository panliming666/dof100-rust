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


BASE = "D174AEB07627D7F8A012E4E32D57169586E4624A754C87E033E899B7B9CB164C"
RADIO = "E3E50D5E769FC4363C5317002B6CA9535B139543A12A0A186EF7B14114C9FA04"
J_PVF = "9ED0EC04E15ACAC395CCC868A1AFFFA7EEB4663849DE44B3D586B33DCB39C2E1"
M_PVF = "C7D70DC238F65C58ADC81BE84C8BC364D931EE59781ACA9664D3A823F58341D3"
N_PVF = "A6C71A25C1D14866966CCF39CB26FD4F5E987991D71D130C8BA9EAFDC2666241"
T_PVF = "C3BA25B05C0B58A2C215EC91F8BBFDB1E0BAFFDFDAD9AC303453E6581E94906D"
S_PVF = "88C6B9DD0E685E7BD564265483230D98C2DD210F5798244660085D418D6EA8F3"
R_PVF = "AE338435FD91B680173369A5B8FA8786E2510D3D4CEE78852AC2F6EAED23794F"
Q_PVF = "9DF5544FEB1087736BDB7032500DB7BDCF2286FD3429C17EF7A6E86C9B0DC216"
P_PVF = "7634E34F9CA9DFB4426B73463D3864458117AC566646E349D6015CF16938676D"
O_PVF = "EC30D8B5777DEA97227204ACB372A3D8A5A826EF71071E542ECB9DD6F3ECAF4A"
L_PVF = "433C7E0BA26AE009C8ED2CDB7F17453BE9A2D0A442478021D6DDF1379FF0106E"
K_PVF = "C6DCA0B2B10E2CA803654BD198CE451FE68C3E667FDE4B5AB951E2DE40C6E427"


def prepare(root, name, bind, port, anton=False, j_profile=False, k_profile=False, l_profile=False, m_profile=False, n_profile=False, o_profile=False, p_profile=False, q_profile=False, r_profile=False, s_profile=False, t_profile=False):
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
    indexes = [Path("index") / name for name in
               ("story86.json", "story86-cubes.json", "collection95.json", "epic-wear86.json", "entry-routes.json", "hell-routes.json",
                "legacy-epic-pools.json", "starter-tree.json")]
    for item in indexes:
        if item.is_symlink() or not item.is_file():
            raise SystemExit(f"Missing regular index file: {item}")
    anton = anton or j_profile or k_profile or l_profile or m_profile or n_profile or o_profile or p_profile or q_profile or r_profile or s_profile or t_profile
    pvf = T_PVF if t_profile else S_PVF if s_profile else R_PVF if r_profile else Q_PVF if q_profile else P_PVF if p_profile else O_PVF if o_profile else N_PVF if n_profile else M_PVF if m_profile else L_PVF if l_profile else K_PVF if k_profile else J_PVF if j_profile else RADIO if anton else BASE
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
    for item in indexes:
        item.chmod(0o444)
    Path("dof100-remote-host").chmod(0o555)
    data = {"host": name, "port": port,
            "certificateSha256": hashlib.sha256(ssl.PEM_cert_to_DER_cert(cert.read_text())).hexdigest().upper(),
            "pvfSha256": pvf}
    with open("remote100.json", "x") as f:
        json.dump(data, f, indent=2)
    with open(".env", "x") as f:
        f.write(f"COMPOSE_PROJECT_NAME=rust86-preview-{secrets.token_hex(6)}\n")
        f.write(f"RUST86_STAGE=86\nRUST86_ANTON={int(anton)}\nRUST86_PVF={pvf}\n")
        f.write(f"RUST86_IP={address}\nRUST86_PORT={port}\nRUST86_REGISTRATION=0\n")
    print("Prepared dedicated database passwords, TLS identity, .env and remote100.json")
    print("Registration disabled. No services started.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", required=True, help="IPv4 or DNS name used by the launcher")
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--anton", action="store_true", help="Use radio I client, single-stage awakenings and Anton")
    profiles = parser.add_mutually_exclusive_group()
    profiles.add_argument("--j", action="store_true", help="Use radio J (includes Anton, first-room Hell and Operation Hope)")
    profiles.add_argument("--k", action="store_true", help="Use starter K (J campaign with native rentals, jars and raid shops)")
    profiles.add_argument("--l", action="store_true", help="Use shop L (K campaign with wedding outfit previews)")
    profiles.add_argument("--t", action="store_true", help="Growth T with power station and Anton cards, S indexes")
    profiles.add_argument("--s", action="store_true", help="Use growth S and matching shop index")
    profiles.add_argument("--r", action="store_true", help="Use growth R map, shop and avatar fixes")
    profiles.add_argument("--q", action="store_true", help="Use separate growth NPC exchanges")
    profiles.add_argument("--p", action="store_true", help="Use growth P with matching shop and custody index")
    profiles.add_argument("--o", action="store_true", help="Use growth O with matching shop index")
    profiles.add_argument("--n", action="store_true", help="Use growth N (M plus batch contracts and weapon previews)")
    profiles.add_argument("--m", action="store_true", help="Use growth M (L plus item and shop fixes)")
    args = parser.parse_args()
    prepare(Path(__file__).resolve().parent, args.host, args.bind, args.port, args.anton, args.j, args.k, args.l, args.m, args.n, args.o, args.p, args.q, args.r, args.s, args.t)
