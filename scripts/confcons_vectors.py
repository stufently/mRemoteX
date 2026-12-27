#!/usr/bin/env python3
"""Makes the encrypted files in crates/mrx-import/tests/data.

They check the program against another implementation: this script knows only the facts about
the format, and shares no code with mRemoteX or mRemoteNG. All names and passwords are made
up. It gives the same bytes every time. From the root of the repository:

docker run --rm --name mrx-confcons-vectors --user "$(id -u):$(id -g)" --env HOME=/tmp \
    --volume "$PWD:/work" --workdir /work python:3.15.3-slim-trixie sh -euc '
    pip install --quiet --no-cache-dir --only-binary :all: cryptography==51.0.1
    python3 -B scripts/confcons_vectors.py'
"""

import base64
import hashlib
from pathlib import Path
from xml.sax.saxutils import quoteattr

from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from cryptography.hazmat.primitives.hashes import SHA1
from cryptography.hazmat.primitives.kdf.pbkdf2 import PBKDF2HMAC

DATA = Path(__file__).parent.parent / "crates/mrx-import/tests/data"
STANDARD = "mR3m"
# Of the folder, of a server in it and of a connection of RDP.
PASSWORDS = ("Test-Pass-1", "Пароль<&>2", "Rdp-Pass-1")
# The test `no_secret_leaves_the_program` of mrx-app looks for this one.
LEAK = "hunter2-Щука"


class Sealer:
    """Encrypts the texts of one file."""

    def __init__(self, file: str, password: str, iterations: int) -> None:
        self.file = file
        self.password = password.encode("latin-1")
        self.iterations = iterations
        self.count = 0

    def seal(self, text: str) -> str:
        # Random in a real file. Here nothing is secret, and a second run changes nothing.
        self.count += 1
        random = hashlib.sha256(f"{self.file} {self.count}".encode()).digest()
        salt, nonce = random[:16], random[16:]
        kdf = PBKDF2HMAC(SHA1(), length=32, salt=salt, iterations=self.iterations)
        cipher = AESGCM(kdf.derive(self.password))
        # The tag is at the end.
        sealed = cipher.encrypt(nonce, text.encode(), salt)
        return base64.b64encode(salt + nonce + sealed).decode()


def element(name: str, attributes: dict[str, str], content: str) -> str:
    text = "".join(f" {key}={quoteattr(value)}" for key, value in attributes.items())
    return f"<{name}{text}>{content}</{name}>"


def node(kind: str, name: str, content: str = "", **attributes: str) -> str:
    common = {"Name": name, "Type": kind, "Descr": "", "Id": f"id-{name}"}
    return element("Node", common | attributes, content) + "\n"


def connections(sealer: Sealer, passwords: tuple[str, str, str]) -> str:
    def seal(password: str) -> str:
        return sealer.seal(password) if password else ""

    of_folder, of_server, of_rdp = passwords
    heir = node(
        "Connection",
        "web-01",
        Protocol="SSH2",
        Hostname="192.0.2.10",
        Port="2222",
        Username="admin",
        Password="",
        InheritPort="true",
        InheritUsername="true",
        InheritPassword="true",
    )
    own = node(
        "Connection",
        "web-02",
        Protocol="SSH2",
        Hostname="192.0.2.11",
        Port="22",
        Username="root",
        Password=seal(of_server),
    )
    prod = node(
        "Container",
        "Prod",
        "\n" + heir + own,
        Protocol="RDP",
        Hostname="",
        Port="2222",
        Username="admin",
        Password=seal(of_folder),
    )
    rdp = node(
        "Connection",
        "win-01",
        Protocol="RDP",
        Hostname="192.0.2.30",
        Port="3389",
        Username="tester",
        Password=seal(of_rdp),
    )
    return prod + rdp


def damaged(sealer: Sealer, password: str) -> str:
    """Servers whose password no program can take: not encrypted, cut, and of two lines."""

    def server(name: str, value: str) -> str:
        return node(
            "Connection",
            name,
            Protocol="SSH2",
            Hostname="192.0.2.40",
            Port="22",
            Username="tester",
            Password=value,
        )

    return (
        server("open", password)
        + server("cut", sealer.seal(password)[:-8])
        + server("lines", sealer.seal(f"{password}\n{password}"))
    )


def write(
    file: str,
    *,
    version: str = "2.9",
    master: str | None = None,
    iterations: int = 1000,
    full: bool = False,
    passwords: tuple[str, str, str] = PASSWORDS,
    damage: str | None = None,
) -> None:
    sealer = Sealer(file, STANDARD if master is None else master, iterations)
    protected = "ThisIsNotProtected" if master is None else "ThisIsProtected"
    content = connections(sealer, passwords)
    if damage is not None:
        content += damaged(sealer, damage)
    root = {
        "xmlns:mrng": "http://mremoteng.org",
        "Name": "Connections",
        "Export": "false",
        "EncryptionEngine": "AES",
        "BlockCipherMode": "GCM",
        "KdfIterations": str(iterations),
        "FullFileEncryption": str(full).lower(),
        "Protected": sealer.seal(protected),
        "ConfVersion": version,
    }
    content = sealer.seal(content) if full else "\n" + content
    xml = '<?xml version="1.0" encoding="utf-8"?>\n'
    xml += element("mrng:Connections", root, content) + "\n"
    (DATA / file).write_text(xml, encoding="utf-8", newline="\n")


def main() -> None:
    DATA.mkdir(exist_ok=True)
    write("standard.xml", version="2.6")
    write("master.xml", master="Test-Master-1")
    # The password is one byte for each letter, not UTF-8.
    write("latin1.xml", master="Geheim-ß1")
    write("full.xml", master="Test-Master-1", full=True)
    write("full-bare.xml", master="Test-Master-1", full=True, passwords=("", "", ""))
    write("iterations.xml", iterations=50_000)
    write("leak.xml", master="hunter2-Master", passwords=(LEAK,) * 3, damage=LEAK)


if __name__ == "__main__":
    main()
