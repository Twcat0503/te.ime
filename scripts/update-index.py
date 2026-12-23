#!/usr/bin/env python3
"""Builds and signs the update index `update.ini` (docs/adr/0051-automatic-updates.md).

Uses only the Python 3.11+ standard library and the `openssl` command (3.0 or later).

Subcommands:
  add --version <v> --assets <dir> [--index <signed>] [--commit <sha>] --out <body>
  pause|resume --version <v> --index <signed> --out <body>
  sign --body <body> --out <signed>        the private key, PEM, is in $UPDATE_SIGNING_KEY
  public-key --key <pem>                   the line for core/te-plugin/update-keys*.txt
  dev-version --base <v> --run <n>         the version of a development build
  self-test [--te-plugin <path>]           a debug build of te-plugin reads the result too

add, pause, resume and sign take --channel release|dev (default release); --commit is for dev.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parent.parent
# A channel trusts only its own keys, so the unattended dev key cannot sign a release.
KEYS_FILES = {
    "release": ROOT / "core" / "te-plugin" / "update-keys.txt",
    "dev": ROOT / "core" / "te-plugin" / "update-keys-dev.txt",
}
RELEASES = "https://github.com/Twcat0503/te.ime/releases"
SIGNATURE_LINE = "signature = "
# Enough to fall back past a paused release.
KEPT_RELEASES = 5
FILES = {
    "windows-x64": "te.ime-{version}-windows.zip",
    "macos-arm64": "te.ime-{version}-macos.pkg",
    "linux-x64-ibus": "te-ime-ibus_{version}_amd64.deb",
    "linux-x64-fcitx5": "te-ime-fcitx5_{version}_amd64.deb",
}
DEV_TARGETS = ("windows-x64", "macos-arm64")
VERSION_RE = re.compile(r"(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*))?")
# What precedes the 32 bytes of an Ed25519 public key in DER.
DER_PREFIX = bytes.fromhex("302a300506032b6570032100")

Releases = dict[str, dict[str, str]]


class IndexProblem(Exception):
    pass


def version_order(version: str) -> tuple:
    match = VERSION_RE.fullmatch(version)
    if not match:
        raise IndexProblem(f"not a version: {version!r}")
    pre = match[4]
    parts = [
        (0, int(part), "") if part.isdigit() else (1, 0, part) for part in (pre or "").split(".")
    ]
    return (*(int(match[i]) for i in (1, 2, 3)), pre is None, parts)


def check_channel(version: str, channel: str) -> None:
    version_order(version)
    pre = VERSION_RE.fullmatch(version)[4] or ""
    if ("dev" in pre.split(".")) != (channel == "dev"):
        raise IndexProblem(f"{version} does not belong in the {channel} index")


def dev_version(base: str, run: int) -> str:
    version_order(base)
    if "-" in base:
        return f"{base}.dev.{run}"
    # Nothing sorts after a final version and still belongs to it.
    major, minor, patch = base.split(".")
    return f"{major}.{minor}.{int(patch) + 1}-0.dev.{run}"


def next_serial(previous: int) -> int:
    # The time keeps it growing even when the branch, and the previous serial with it, is lost.
    return max(previous + 1, int(time.time()))


def parse(body: str, channel: str) -> tuple[int, Releases]:
    serial: int | None = None
    releases: Releases = {}
    current: dict[str, str] | None = None
    for line in body.splitlines():
        if line.startswith("[release.") and line.endswith("]"):
            version = line[len("[release.") : -1]
            check_channel(version, channel)
            current = releases.setdefault(version, {})
        elif " = " in line and current is not None:
            key, value = line.split(" = ", 1)
            current[key] = value
        elif line.startswith("serial = ") and current is None:
            serial = int(line.removeprefix("serial = "))
        elif line and line != "format = 1":
            raise IndexProblem(f"unexpected line: {line!r}")
    if serial is None:
        raise IndexProblem("the index has no serial")
    return serial, releases


def render(releases: Releases, serial: int) -> str:
    lines = ["format = 1", f"serial = {serial}"]
    for version in sorted(releases, key=version_order, reverse=True)[:KEPT_RELEASES]:
        lines += ["", f"[release.{version}]"]
        lines += [f"{key} = {value}" for key, value in releases[version].items()]
    return "\n".join(lines) + "\n"


def new_release(
    version: str, assets: Path, date: str, channel: str = "release", commit: str | None = None
) -> dict[str, str]:
    check_channel(version, channel)
    tag = "dev" if channel == "dev" else f"v{version}"
    release = {"date": date, "page": f"{RELEASES}/tag/{tag}", "paused": "no"}
    if channel == "dev":
        # The next build is skipped when nothing it is made of changed since this commit.
        if not commit or not re.fullmatch(r"[0-9a-f]{40}", commit):
            raise IndexProblem("a development build needs --commit <sha>")
        release["commit"] = commit
    for target in DEV_TARGETS if channel == "dev" else FILES:
        name = FILES[target].format(version=version)
        file = assets / name
        if not file.is_file():
            raise IndexProblem(f"missing release file: {name}")
        data = file.read_bytes()
        release[f"url.{target}"] = f"{RELEASES}/download/{tag}/{name}"
        release[f"sha256.{target}"] = hashlib.sha256(data).hexdigest()
        release[f"size.{target}"] = str(len(data))
    return release


def set_paused(releases: Releases, version: str, paused: bool) -> None:
    if version not in releases:
        raise IndexProblem(f"{version} is not in the index")
    releases[version]["paused"] = "yes" if paused else "no"


def openssl(*args: str) -> bytes:
    done = subprocess.run(["openssl", *args], capture_output=True, check=False)
    if done.returncode != 0:
        raise IndexProblem(f"openssl {args[0]}: {done.stderr.decode(errors='replace').strip()}")
    return done.stdout


def read_keys(text: str) -> list[bytes]:
    lines = (line.strip() for line in text.splitlines())
    return [bytes.fromhex(line) for line in lines if line and not line.startswith("#")]


def public_key(pem: Path) -> bytes:
    der = openssl("pkey", "-in", str(pem), "-pubout", "-outform", "DER")
    if len(der) != len(DER_PREFIX) + 32 or not der.startswith(DER_PREFIX):
        raise IndexProblem("not an Ed25519 key")
    return der[len(DER_PREFIX) :]


def signed_by(body: bytes, signature: bytes, key: bytes) -> bool:
    with tempfile.TemporaryDirectory(prefix="te-update-index-") as tmp:
        files = {"body": body, "sig": signature, "key": DER_PREFIX + key}
        paths = {name: Path(tmp) / name for name in files}
        for name, data in files.items():
            paths[name].write_bytes(data)
        try:
            openssl(
                "pkeyutl", "-verify", "-pubin", "-keyform", "DER", "-inkey", str(paths["key"]),
                "-rawin", "-in", str(paths["body"]), "-sigfile", str(paths["sig"]),
            )  # fmt: skip
        except IndexProblem:
            return False
        return True


def verified_body(signed: bytes, keys: list[bytes]) -> bytes:
    first, _, body = signed.partition(b"\n")
    prefix = SIGNATURE_LINE.encode()
    if not first.startswith(prefix):
        raise IndexProblem("the index is not signed")
    signature = bytes.fromhex(first[len(prefix) :].decode("ascii"))
    if not any(signed_by(body, signature, key) for key in keys):
        raise IndexProblem("the signature matches none of the keys")
    return body


def sign(body: bytes, pem: Path, keys: list[bytes]) -> bytes:
    with tempfile.TemporaryDirectory(prefix="te-update-index-") as tmp:
        path = Path(tmp) / "body"
        path.write_bytes(body)
        signature = openssl("pkeyutl", "-sign", "-inkey", str(pem), "-rawin", "-in", str(path))
    signed = f"{SIGNATURE_LINE}{signature.hex()}\n".encode() + body
    # A key te-plugin does not list would publish an index no device accepts.
    verified_body(signed, keys)
    return signed


def sign_with_env(body: bytes, keys: list[bytes]) -> bytes:
    pem = os.environ.get("UPDATE_SIGNING_KEY", "")
    if not pem.strip():
        raise IndexProblem("UPDATE_SIGNING_KEY is empty")
    with tempfile.TemporaryDirectory(prefix="te-update-key-") as tmp:
        path = Path(tmp) / "key.pem"
        path.touch(mode=0o600)
        path.write_text(pem.strip() + "\n", encoding="ascii", newline="\n")
        return sign(body, path, keys)


def self_test(te_plugin: Path | None) -> None:
    def refused(call) -> None:
        try:
            call()
        except (IndexProblem, ValueError):
            return
        raise AssertionError("expected a refusal")

    order = ["0.1.0-beta.2", "0.1.0-beta.10", "0.1.0-rc.1", "0.1.0", "0.1.1-beta.1", "0.2.0"]
    assert sorted(reversed(order), key=version_order) == order
    for bad in ("1.0", "v1.0.0", "1.0.0-", "1.0.0\n", "1.0.0 ; x"):
        refused(lambda bad=bad: version_order(bad))
    for keys_file in KEYS_FILES.values():
        read_keys(keys_file.read_text(encoding="utf-8"))

    assert dev_version("0.1.0-beta.12", 45) == "0.1.0-beta.12.dev.45"
    assert dev_version("0.1.0", 7) == "0.1.1-0.dev.7"
    order = [
        "0.1.0-beta.12", "0.1.0-beta.12.dev.9", "0.1.0-beta.12.dev.45", "0.1.0-beta.13",
        "0.1.0", "0.1.1-0.dev.7", "0.1.1-beta.1", "0.1.1-beta.1.dev.8", "0.1.1",
    ]  # fmt: skip
    assert sorted(reversed(order), key=version_order) == order
    now = int(time.time())
    assert next_serial(0) >= now
    assert next_serial(now + 1000) == now + 1001
    refused(lambda: parse("format = 1\n", "release"))

    with tempfile.TemporaryDirectory(prefix="te-update-index-test-") as tmp:
        folder = Path(tmp)
        keys = []
        for name in ("key", "other"):
            openssl("genpkey", "-algorithm", "ed25519", "-out", str(folder / name))
            keys.append(public_key(folder / name))

        releases: Releases = {}
        for beta in range(1, 8):
            version = f"0.1.0-beta.{beta}"
            for pattern in FILES.values():
                (folder / pattern.format(version=version)).write_bytes(version.encode())
            releases[version] = new_release(version, folder, "2026-12-24")
            releases = parse(render(releases, beta), "release")[1]
        assert list(releases) == [f"0.1.0-beta.{beta}" for beta in range(7, 2, -1)]
        refused(lambda: new_release("0.1.0-beta.8", folder, "2026-12-24"))
        refused(lambda: set_paused(releases, "0.1.0-beta.1", True))
        set_paused(releases, "0.1.0-beta.7", True)

        body = render(releases, 8).encode()
        signed = sign(body, folder / "key", keys)
        assert verified_body(signed, [keys[1], keys[0]]) == body
        assert parse(body.decode(), "release") == (8, releases)
        refused(lambda: parse(body.decode(), "dev"))
        refused(lambda: verified_body(signed, [keys[1]]))
        refused(lambda: verified_body(signed + b"\n", keys))
        refused(lambda: verified_body(body, keys))
        refused(lambda: sign(body, folder / "key", [keys[1]]))

        dev = "0.1.0-beta.7.dev.45"
        for target in DEV_TARGETS:
            (folder / FILES[target].format(version=dev)).write_bytes(dev.encode())
        commit = "0123456789abcdef" * 2 + "01234567"
        release = new_release(dev, folder, "2026-12-24", "dev", commit)
        assert release["commit"] == commit and release["page"] == f"{RELEASES}/tag/dev"
        assert [key for key in release if key.startswith("url.")] == [
            f"url.{target}" for target in DEV_TARGETS
        ]
        assert release["url.macos-arm64"].startswith(f"{RELEASES}/download/dev/")
        dev_body = render({dev: release}, 9).encode()
        assert parse(dev_body.decode(), "dev") == (9, {dev: release})
        refused(lambda: parse(dev_body.decode(), "release"))
        refused(lambda: new_release(dev, folder, "2026-12-24"))
        refused(lambda: new_release("0.1.0-beta.7", folder, "2026-12-24", "dev", commit))
        refused(lambda: new_release(dev, folder, "2026-12-24", "dev"))

        if te_plugin:
            file = folder / "update.ini"

            def verify(key: bytes, *options: str) -> subprocess.CompletedProcess:
                return subprocess.run(
                    [str(te_plugin), "verify-update-index", str(file), *options],
                    env={**os.environ, "TE_PLUGIN_UPDATE_KEY": key.hex()},
                    capture_output=True,
                    check=False,
                )

            file.write_bytes(signed)
            for key, accepted in ((keys[0], True), (keys[1], False)):
                done = verify(key)
                assert (done.returncode == 0) == accepted, done.stderr.decode()
                if accepted:
                    text = done.stdout.decode()
                    assert "0.1.0-beta.7（暫停）" in text and "0.1.0-beta.3" in text, text
            file.write_bytes(sign(dev_body, folder / "key", keys))
            done = verify(keys[0], "--channel", "dev")
            assert done.returncode == 0 and dev in done.stdout.decode(), done.stderr.decode()
            assert verify(keys[0]).returncode != 0, "a dev index passed as a release index"
    print("update-index self-test: OK")


def run(args: argparse.Namespace) -> None:
    if args.cmd == "self-test":
        self_test(args.te_plugin)
    elif args.cmd == "public-key":
        print(public_key(args.key).hex())
    elif args.cmd == "dev-version":
        print(dev_version(args.base, args.run))
    else:
        keys = read_keys(KEYS_FILES[args.channel].read_text(encoding="utf-8"))
        if args.cmd == "sign":
            args.out.write_bytes(sign_with_env(args.body.read_bytes(), keys))
            return
        serial, releases = 0, {}
        if args.index:
            body = verified_body(args.index.read_bytes(), keys).decode("utf-8")
            serial, releases = parse(body, args.channel)
        if args.cmd == "add":
            today = datetime.datetime.now(datetime.UTC).date().isoformat()
            releases[args.version] = new_release(
                args.version, args.assets, today, args.channel, args.commit
            )
        else:
            set_paused(releases, args.version, args.cmd == "pause")
        body = render(releases, next_serial(serial))
        args.out.write_text(body, encoding="utf-8", newline="\n")


def main() -> int:
    parser = argparse.ArgumentParser(description="Build and sign the te.ime update index.")
    sub = parser.add_subparsers(dest="cmd", required=True)
    channel = argparse.ArgumentParser(add_help=False)
    channel.add_argument("--channel", choices=list(KEYS_FILES), default="release")
    for name in ("add", "pause", "resume"):
        command = sub.add_parser(name, parents=[channel])
        command.add_argument("--version", required=True)
        command.add_argument("--index", type=Path, required=name != "add")
        command.add_argument("--out", type=Path, required=True)
        if name == "add":
            command.add_argument("--assets", type=Path, required=True)
            command.add_argument("--commit")
    command = sub.add_parser("sign", parents=[channel])
    command.add_argument("--body", type=Path, required=True)
    command.add_argument("--out", type=Path, required=True)
    command = sub.add_parser("public-key")
    command.add_argument("--key", type=Path, required=True)
    command = sub.add_parser("dev-version")
    command.add_argument("--base", required=True)
    command.add_argument("--run", type=int, required=True)
    command = sub.add_parser("self-test")
    command.add_argument("--te-plugin", type=Path)
    try:
        run(parser.parse_args())
    except (IndexProblem, OSError, ValueError) as problem:
        print(f"update-index: {problem}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
