#!/usr/bin/env python3
"""Builds and signs the apt repository for Linux (docs/adr/0055-linux-apt-repository.md).

Uses only the Python 3.11+ standard library and the commands `gpg`, `gpgv`, `dpkg-deb` and `curl`.

Subcommands:
  build --index <signed update.ini> [--assets <dir>] --out <dir>   Packages, Packages.gz, Release
  sign --release <file> --out <InRelease>    the private key, armored, is in $APT_SIGNING_KEY
  new-keys --out <new dir>                   the main and the backup key, and te-ime.sources
  self-test                                  needs apt too, so it only runs on Debian or Ubuntu

The packages come from the update index: every version that is not paused, checked against the
SHA-256 there. Files that are not in --assets are downloaded from their release.
"""

from __future__ import annotations

import argparse
import contextlib
import datetime
import functools
import gzip
import hashlib
import http.server
import importlib.util
import itertools
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

ROOT = Path(__file__).resolve().parent.parent
SOURCES = ROOT / "frontends" / "linux" / "te-ime.sources"
KEY_NAMES = ("te.ime apt main", "te.ime apt backup")
TARGETS = ("linux-x64-ibus", "linux-x64-fcitx5")

spec = importlib.util.spec_from_file_location("update_index", ROOT / "scripts" / "update-index.py")
update_index = importlib.util.module_from_spec(spec)
spec.loader.exec_module(update_index)

DOWNLOADS = f"{update_index.RELEASES}/download/"
SOURCES_HEAD = f"""\
Types: deb
URIs: {DOWNLOADS.removesuffix("/")}
Suites: apt/
Architectures: amd64
Signed-By:
"""


class RepositoryProblem(Exception):
    pass


def command(*args: str, data: bytes | None = None, cwd: Path | None = None) -> bytes:
    done = subprocess.run(args, input=data, cwd=cwd, capture_output=True, check=False)
    if done.returncode != 0:
        raise RepositoryProblem(f"{args[0]}: {done.stderr.decode(errors='replace').strip()}")
    return done.stdout


@contextlib.contextmanager
def gpg_home():
    with tempfile.TemporaryDirectory(prefix="te-apt-", ignore_cleanup_errors=True) as tmp:
        home = Path(tmp)
        home.chmod(0o700)

        # The folder is the working directory: the gpg of Git Bash does not take Windows paths.
        def gpg(*args: str, data: bytes | None = None) -> bytes:
            flags = ("--homedir", ".", "--batch", "--quiet")
            return command("gpg", *flags, *args, data=data, cwd=home)

        try:
            yield gpg, home
        finally:
            subprocess.run(
                ["gpgconf", "--homedir", ".", "--kill", "all"],
                cwd=home, capture_output=True, check=False,
            )  # fmt: skip


def stanza(control: str, filename: str, data: bytes) -> str:
    lines = [line.rstrip() for line in control.strip().splitlines()]
    if not all(lines):
        raise RepositoryProblem(f"{filename}: an empty line in the control file")
    lines += [
        f"Filename: {filename}",
        f"Size: {len(data)}",
        f"SHA256: {hashlib.sha256(data).hexdigest()}",
    ]
    return "\n".join(lines) + "\n"


def package_file(release: dict[str, str], target: str, assets: Path | None, tmp: Path) -> Path:
    url = release[f"url.{target}"]
    if not url.startswith(DOWNLOADS):
        raise RepositoryProblem(f"not a file of a release: {url}")
    name = url.rsplit("/", 1)[1]
    if assets and (assets / name).is_file():
        file = assets / name
    else:
        file = tmp / name
        command("curl", "-fsSL", "--proto", "=https", "--retry", "3", "-o", str(file), url)
    if hashlib.sha256(file.read_bytes()).hexdigest() != release[f"sha256.{target}"]:
        raise RepositoryProblem(f"{name} is not the file in the update index")
    return file


def packages(releases: dict[str, dict[str, str]], assets: Path | None) -> str:
    stanzas = []
    with tempfile.TemporaryDirectory(prefix="te-apt-debs-") as tmp:
        for release in releases.values():
            if release["paused"] == "yes":
                continue
            for target in TARGETS:
                file = package_file(release, target, assets, Path(tmp))
                control = command("dpkg-deb", "--field", str(file)).decode("utf-8")
                path = release[f"url.{target}"].removeprefix(DOWNLOADS)
                stanzas.append(stanza(control, path, file.read_bytes()))
    return "\n".join(stanzas)


def release_file(files: dict[str, bytes], now: datetime.datetime) -> str:
    lines = [
        "Origin: te.ime",
        "Label: te.ime",
        "Suite: apt",
        f"Date: {now:%a, %d %b %Y %H:%M:%S} UTC",
        "Architectures: amd64",
        "SHA256:",
    ]
    lines += [
        f" {hashlib.sha256(data).hexdigest()} {len(data)} {name}" for name, data in files.items()
    ]
    return "\n".join(lines) + "\n"


def build(
    releases: dict[str, dict[str, str]],
    assets: Path | None,
    out: Path,
    now: datetime.datetime | None = None,
) -> None:
    plain = packages(releases, assets).encode()
    files = {"Packages": plain, "Packages.gz": gzip.compress(plain, mtime=0)}
    out.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (out / name).write_bytes(data)
    release = release_file(files, now or datetime.datetime.now(datetime.UTC))
    (out / "Release").write_text(release, encoding="utf-8", newline="\n")


def sources_file(armored: str) -> str:
    # In a deb822 field an empty line is written as " .".
    return SOURCES_HEAD + "".join(f" {line or '.'}\n" for line in armored.strip().splitlines())


def keys_in(sources: str) -> bytes:
    if not sources.startswith(SOURCES_HEAD):
        raise RepositoryProblem("te-ime.sources does not start as expected")
    lines = (line[1:] for line in sources.removeprefix(SOURCES_HEAD).splitlines())
    return "".join(f"{'' if line == '.' else line}\n" for line in lines).encode()


def sign(release: bytes, private_key: str, sources: str) -> bytes:
    if not private_key.strip():
        raise RepositoryProblem("APT_SIGNING_KEY is empty")
    with gpg_home() as (gpg, _):
        gpg("--import", data=private_key.strip().encode() + b"\n")
        signed = gpg("--digest-algo", "SHA512", "--clearsign", data=release)
    # A key that te-ime.sources does not hold would publish an index no device accepts.
    with gpg_home() as (gpg, home):
        (home / "keys.gpg").write_bytes(gpg("--dearmor", data=keys_in(sources)))
        (home / "InRelease").write_bytes(signed)
        command("gpgv", "--homedir", ".", "--keyring", "./keys.gpg", "InRelease", cwd=home)
    return signed


def new_keys() -> tuple[list[str], str]:
    """The armored private keys, main first, and te-ime.sources with both public keys."""
    with gpg_home() as (gpg, _):
        for name in KEY_NAMES:
            gpg("--passphrase", "", "--quick-generate-key", name, "ed25519", "sign", "never")
        private = [
            gpg("--armor", "--export-secret-keys", f"={name}").decode("ascii") for name in KEY_NAMES
        ]
        public = gpg("--armor", "--export", *(f"={name}" for name in KEY_NAMES)).decode("ascii")
    return [key.replace("\r\n", "\n") for key in private], sources_file(public)


class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_args) -> None:
        pass

    def send_head(self):
        # The test publishes several times a second, which file times cannot tell apart.
        del self.headers["If-Modified-Since"]
        return super().send_head()


def self_test() -> None:
    def refused(call) -> None:
        try:
            call()
        except RepositoryProblem:
            return
        raise AssertionError("expected a refusal")

    (main_key, backup_key), sources = new_keys()
    (other_key, _), other_sources = new_keys()
    assert sources_file(keys_in(sources).decode()) == sources
    refused(lambda: sign(b"x\n", "", sources))
    refused(lambda: sign(b"x\n", other_key, sources))
    refused(lambda: sign(b"x\n", main_key, other_sources))

    with tempfile.TemporaryDirectory(prefix="te-apt-test-") as tmp:
        folder = Path(tmp)
        assets = folder / "assets"
        served = folder / "releases" / "download"
        assets.mkdir()
        releases = {}
        for beta in (9, 10, 11):
            version = f"0.1.0-beta.{beta}"
            for target in update_index.FILES:
                name = update_index.FILES[target].format(version=version)
                if target not in TARGETS:
                    (assets / name).write_bytes(b"")
                    continue
                tree = folder / f"{target}-{beta}"
                (tree / "DEBIAN").mkdir(parents=True)
                (tree / "DEBIAN" / "control").write_text(
                    f"Package: {name.split('_')[0]}\nVersion: {version.replace('-', '~')}\n"
                    "Architecture: amd64\nMaintainer: The te.ime Authors\n"
                    f"Description: test\n A second line for {target}.\n",
                    encoding="utf-8",
                )
                command("dpkg-deb", "--root-owner-group", "--build", str(tree), str(assets / name))
                (served / f"v{version}").mkdir(parents=True, exist_ok=True)
                (served / f"v{version}" / name).write_bytes((assets / name).read_bytes())
            releases[version] = update_index.new_release(version, assets, "2026-12-25")

        handler = functools.partial(Handler, directory=str(folder))
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()

        apt_root = folder / "apt-root"
        for sub in ("etc/sources", "state/lists/partial", "cache/archives/partial"):
            (apt_root / sub).mkdir(parents=True)
        (apt_root / "status").touch()
        local = f"http://127.0.0.1:{server.server_port}/releases/download"
        (apt_root / "etc/sources/te-ime.sources").write_text(
            sources.replace(DOWNLOADS.removesuffix("/"), local), encoding="ascii", newline="\n"
        )

        def apt(tool: str, *args: str) -> str:
            options = {
                "Dir::Etc::sourcelist": "/dev/null",
                "Dir::Etc::sourceparts": f"{apt_root}/etc/sources",
                "Dir::State": f"{apt_root}/state",
                "Dir::State::status": f"{apt_root}/status",
                "Dir::Cache": f"{apt_root}/cache",
                "APT::Architecture": "amd64",
                "APT::Sandbox::User": "",
                "APT::Update::Error-Mode": "any",
                "Acquire::Languages": "none",
            }
            flags = [flag for key, value in options.items() for flag in ("-o", f"{key}={value}")]
            return command(tool, *flags, *args, cwd=folder).decode()

        now = datetime.datetime.now(datetime.UTC) - datetime.timedelta(hours=1)
        times = (now + datetime.timedelta(seconds=second) for second in itertools.count())

        def publish(key: str) -> None:
            build(releases, assets, served / "apt", next(times))
            release = (served / "apt" / "Release").read_bytes()
            (served / "apt" / "InRelease").write_bytes(sign(release, key, sources))

        def offered(package: str) -> list[str]:
            apt("apt-get", "update")
            rows = apt("apt-cache", "madison", package).splitlines()
            return [row.split("|")[1].strip() for row in rows]

        for package in ("te-ime-ibus", "te-ime-fcitx5"):
            publish(main_key)
            assert offered(package) == ["0.1.0~beta.11", "0.1.0~beta.10", "0.1.0~beta.9"]
        apt("apt-get", "download", "te-ime-ibus")
        name = "te-ime-ibus_0.1.0-beta.11_amd64.deb"
        (download,) = folder.glob("*.deb")
        assert download.read_bytes() == (assets / name).read_bytes()

        update_index.set_paused(releases, "0.1.0-beta.11", True)
        publish(backup_key)
        assert offered("te-ime-ibus") == ["0.1.0~beta.10", "0.1.0~beta.9"]
        update_index.set_paused(releases, "0.1.0-beta.11", False)
        publish(main_key)
        assert offered("te-ime-ibus")[0] == "0.1.0~beta.11"
        for version in releases:
            update_index.set_paused(releases, version, True)
        publish(main_key)
        assert offered("te-ime-ibus") == []

        in_release = served / "apt" / "InRelease"
        signed = in_release.read_bytes()
        in_release.write_bytes(signed.replace(b"Label: te.ime", b"Label: te.imx"))
        refused(lambda: apt("apt-get", "update"))
        release = (served / "apt" / "Release").read_bytes()
        in_release.write_bytes(sign(release, other_key, other_sources))
        refused(lambda: apt("apt-get", "update"))

        update_index.set_paused(releases, "0.1.0-beta.11", False)
        (assets / name).write_bytes(b"changed")
        refused(lambda: build(releases, assets, folder / "out"))
        server.shutdown()
    if SOURCES.exists():
        keys_in(SOURCES.read_text(encoding="ascii"))
    print("apt-repository self-test: OK")


def run(args: argparse.Namespace) -> None:
    if args.cmd == "self-test":
        self_test()
    elif args.cmd == "build":
        keys = update_index.read_keys(update_index.KEYS_FILES["release"].read_text("utf-8"))
        body = update_index.verified_body(args.index.read_bytes(), keys).decode("utf-8")
        build(update_index.parse(body, "release")[1], args.assets, args.out)
    elif args.cmd == "sign":
        key = os.environ.get("APT_SIGNING_KEY", "")
        sources = SOURCES.read_text(encoding="ascii")
        args.out.write_bytes(sign(args.release.read_bytes(), key, sources))
    else:
        args.out.mkdir(parents=True)
        private, sources = new_keys()
        for name, text in zip(("main", "backup"), private, strict=True):
            path = args.out / f"te-ime-apt-{name}.asc"
            path.touch(mode=0o600)
            path.write_text(text, encoding="ascii", newline="\n")
        (args.out / "te-ime.sources").write_text(sources, encoding="ascii", newline="\n")


def main() -> int:
    parser = argparse.ArgumentParser(description="Build and sign the te.ime apt repository.")
    sub = parser.add_subparsers(dest="cmd", required=True)
    command = sub.add_parser("build")
    command.add_argument("--index", type=Path, required=True)
    command.add_argument("--assets", type=Path)
    command.add_argument("--out", type=Path, required=True)
    command = sub.add_parser("sign")
    command.add_argument("--release", type=Path, required=True)
    command.add_argument("--out", type=Path, required=True)
    command = sub.add_parser("new-keys")
    command.add_argument("--out", type=Path, required=True)
    sub.add_parser("self-test")
    try:
        run(parser.parse_args())
    except (RepositoryProblem, update_index.IndexProblem, OSError, ValueError) as problem:
        print(f"apt-repository: {problem}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
