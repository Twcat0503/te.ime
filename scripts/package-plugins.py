#!/usr/bin/env python3
"""Packages and verifies standard te.ime plugin .zip archives (ADR-0043 Phase 1).

Uses only the Python 3.11+ standard library.

Subcommands:
  sync --target <windows-x64|linux-x64|macos-arm64> [--bin <path>] [--out-dir dist/plugins]
  data <plugin_dir> [--out-dir dist/plugins]
  verify <zip_path> [--expect-os <windows|linux|macos>]
  self-test
"""

from __future__ import annotations

import argparse
from pathlib import Path
import re
import stat
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parent.parent
MAX_DATA_BYTES = 4 * 1024 * 1024
MAX_PROGRAM_BYTES = 64 * 1024 * 1024
MAX_TOTAL_UNCOMPRESSED = 128 * 1024 * 1024
ZIP_DATE_TIME = (2026, 1, 1, 0, 0, 0)
OPTIONAL_DOCS = (
    "LICENSE",
    "LICENSE.txt",
    "LICENSE.md",
    "NOTICE",
    "NOTICE.txt",
    "COPYING",
    "README.md",
    "README.txt",
)
VALID_ID_RE = re.compile(r"^[a-z0-9][a-z0-9_-]{0,63}$")


def workspace_version() -> str:
    cargo_toml = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', cargo_toml, re.MULTILINE)
    if not match:
        raise ValueError("Cannot find workspace version in Cargo.toml")
    return match.group(1)


def parse_descriptor(text: str) -> dict[str, str]:
    values: dict[str, str] = {}
    for raw_line in text.splitlines():
        line = raw_line.rstrip("\r").strip()
        if not line or line.startswith("#"):
            continue
        if "=" not in line:
            raise ValueError(f"Malformed descriptor line: {line!r}")
        key, value = line.split("=", 1)
        values[key.strip()] = value.strip()
    return values


def valid_id(plugin_id: str) -> bool:
    return bool(VALID_ID_RE.match(plugin_id))


def valid_rel_filename(name: str) -> bool:
    if not name or name in (".", ".."):
        return False
    return not any(ch in name for ch in ("/", "\\", ":"))


def rewrite_program_key(descriptor_text: str, new_program: str) -> str:
    lines = []
    replaced = False
    for raw_line in descriptor_text.splitlines():
        line = raw_line.rstrip("\r")
        stripped = line.strip()
        if not stripped.startswith("#") and "=" in stripped:
            key, _ = stripped.split("=", 1)
            if key.strip() == "program":
                lines.append(f"program = {new_program}")
                replaced = True
                continue
        lines.append(line)
    if not replaced:
        lines.append(f"program = {new_program}")
    return "\n".join(lines) + "\n"


def write_zip_entry(
    archive: zipfile.ZipFile,
    arcname: str,
    data: bytes,
    executable: bool = False,
) -> None:
    info = zipfile.ZipInfo(arcname, date_time=ZIP_DATE_TIME)
    info.compress_type = zipfile.ZIP_DEFLATED
    info.create_system = 3  # Unix permissions in external_attr
    mode = 0o100755 if executable else 0o100644
    info.external_attr = mode << 16
    archive.writestr(info, data)


def build_zip(
    out_path: Path,
    entries: list[tuple[str, bytes, bool]],
) -> Path:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = out_path.with_suffix(".zip.tmp")
    try:
        with zipfile.ZipFile(tmp_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            for arcname, data, executable in sorted(entries, key=lambda item: item[0]):
                write_zip_entry(zf, arcname, data, executable=executable)
        tmp_path.replace(out_path)
    finally:
        if tmp_path.exists():
            tmp_path.unlink()
    return out_path


def verify_zip(zip_path: Path, expect_os: str | None = None) -> dict[str, str]:
    if not zip_path.is_file():
        raise ValueError(f"Zip file does not exist: {zip_path}")

    with zipfile.ZipFile(zip_path, "r") as zf:
        infos = zf.infolist()
        if not infos:
            raise ValueError("Archive is empty")

        seen: set[str] = set()
        total_size = 0
        root_dirs: set[str] = set()
        file_infos: dict[str, zipfile.ZipInfo] = {}

        for info in infos:
            name = info.filename
            if name in seen:
                raise ValueError(f"Duplicate archive entry: {name}")
            seen.add(name)

            if "\\" in name or name.startswith("/") or (len(name) >= 2 and name[1] == ":"):
                raise ValueError(f"Unsafe archive path: {name}")
            parts = name.split("/")
            if any(part == ".." for part in parts):
                raise ValueError(f"Path traversal entry: {name}")

            unix_mode = (info.external_attr >> 16) & 0o170000
            if unix_mode == stat.S_IFLNK:
                raise ValueError(f"Symlink entry is forbidden: {name}")

            total_size += info.file_size
            if total_size > MAX_TOTAL_UNCOMPRESSED:
                raise ValueError(f"Total uncompressed size exceeds {MAX_TOTAL_UNCOMPRESSED} bytes")

            if info.is_dir():
                if parts[0]:
                    root_dirs.add(parts[0])
                continue

            if len(parts) < 2 or not parts[0] or not parts[-1]:
                raise ValueError(f"Files must sit under <id>/ folder: {name}")
            root_dirs.add(parts[0])
            file_infos[name] = info

        if len(root_dirs) != 1:
            raise ValueError(f"Expected a single root <id>/ folder, found {sorted(root_dirs)}")

        folder_id = next(iter(root_dirs))
        if not valid_id(folder_id):
            raise ValueError(f"Invalid plugin root folder ID: {folder_id!r}")

        desc_entry = f"{folder_id}/plugin.ini"
        if desc_entry not in file_infos:
            raise ValueError(f"Missing {desc_entry}")
        desc_bytes = zf.read(desc_entry)
        if len(desc_bytes) > 64 * 1024:
            raise ValueError("plugin.ini exceeds 64 KiB")
        desc = parse_descriptor(desc_bytes.decode("utf-8"))

        if desc.get("format") != "1":
            raise ValueError(f"Unsupported plugin.ini format: {desc.get('format')!r}")
        if desc.get("id") != folder_id:
            raise ValueError(f"id {desc.get('id')!r} does not match folder {folder_id!r}")
        for key in ("name", "version", "kind", "license"):
            if not desc.get(key):
                raise ValueError(f"plugin.ini missing {key}")

        kind = desc["kind"]
        if kind == "data":
            payload_keys = [desc.get("phrases"), desc.get("english_phrases")]
            payloads = [p for p in payload_keys if p is not None]
            if not payloads:
                raise ValueError("Data pack must declare phrases or english_phrases")
            for payload in payloads:
                if not valid_rel_filename(payload):
                    raise ValueError(f"Invalid payload filename: {payload!r}")
                entry = f"{folder_id}/{payload}"
                info = file_infos.get(entry)
                if info is None:
                    raise ValueError(f"Missing declared data file: {entry}")
                if info.file_size > MAX_DATA_BYTES:
                    raise ValueError(f"{entry} exceeds {MAX_DATA_BYTES} bytes")
        elif kind == "program":
            program = desc.get("program")
            if not program or not valid_rel_filename(program):
                raise ValueError(f"Invalid program filename: {program!r}")
            entry = f"{folder_id}/{program}"
            info = file_infos.get(entry)
            if info is None:
                raise ValueError(f"Missing declared program binary: {entry}")
            if info.file_size > MAX_PROGRAM_BYTES:
                raise ValueError(f"{entry} exceeds {MAX_PROGRAM_BYTES} bytes")
            if expect_os == "windows":
                if not program.endswith(".exe"):
                    raise ValueError(f"Windows plugin must set program ending with .exe: {program!r}")
            elif expect_os in ("linux", "macos"):
                if program.endswith(".exe"):
                    raise ValueError(f"Unix plugin must not use .exe: {program!r}")
                mode = info.external_attr >> 16
                if mode & 0o111 == 0:
                    raise ValueError(f"Unix program entry lacks executable mode bits: {entry}")
        else:
            raise ValueError(f"Unsupported plugin kind: {kind!r}")

        return desc


def package_sync(
    target: str,
    bin_path: Path | None,
    out_dir: Path,
    source_dir: Path | None = None,
) -> Path:
    sync_dir = source_dir or (ROOT / "plugins" / "sync")
    is_windows = target.startswith("windows-")
    expected_os = "windows" if is_windows else target.split("-", 1)[0]
    if expected_os not in ("windows", "linux", "macos"):
        raise ValueError(f"Unsupported target: {target!r}")

    desc_raw = (sync_dir / "plugin.ini").read_text(encoding="utf-8")
    desc = parse_descriptor(desc_raw)
    ws_version = workspace_version()
    if desc.get("version") != ws_version:
        raise ValueError(
            f"plugins/sync/plugin.ini version ({desc.get('version')}) != Cargo.toml ({ws_version})"
        )
    plugin_id = desc["id"]
    if not valid_id(plugin_id):
        raise ValueError(f"Invalid plugin id: {plugin_id!r}")

    if bin_path is None:
        exe_name = "te-sync.exe" if is_windows else "te-sync"
        bin_path = ROOT / "target" / "release" / exe_name
    if not bin_path.is_file() or bin_path.is_symlink():
        raise ValueError(f"Missing te-sync binary: {bin_path}")
    bin_bytes = bin_path.read_bytes()
    if len(bin_bytes) > MAX_PROGRAM_BYTES:
        raise ValueError(f"Binary exceeds {MAX_PROGRAM_BYTES} bytes: {bin_path}")

    if is_windows:
        program_name = "te-sync.exe"
        packaged_desc = rewrite_program_key(desc_raw, program_name).encode("utf-8")
    else:
        program_name = "te-sync"
        packaged_desc = rewrite_program_key(desc_raw, program_name).encode("utf-8")

    entries: list[tuple[str, bytes, bool]] = [
        (f"{plugin_id}/plugin.ini", packaged_desc, False),
        (f"{plugin_id}/{program_name}", bin_bytes, not is_windows),
        (f"{plugin_id}/LICENSE", (ROOT / "LICENSE").read_bytes(), False),
        (f"{plugin_id}/NOTICE", (ROOT / "NOTICE").read_bytes(), False),
        (f"{plugin_id}/README.md", (sync_dir / "README.md").read_bytes(), False),
    ]

    zip_path = out_dir / f"te-plugin-{plugin_id}-{ws_version}-{target}.zip"
    build_zip(zip_path, entries)
    verify_zip(zip_path, expect_os=expected_os)
    return zip_path


def package_data(plugin_dir: Path, out_dir: Path) -> Path:
    if not plugin_dir.is_dir():
        raise ValueError(f"Plugin directory does not exist: {plugin_dir}")
    desc_path = plugin_dir / "plugin.ini"
    if not desc_path.is_file() or desc_path.is_symlink():
        raise ValueError(f"Missing plugin.ini in {plugin_dir}")
    desc_bytes = desc_path.read_bytes()
    desc = parse_descriptor(desc_bytes.decode("utf-8"))

    if desc.get("kind") != "data":
        raise ValueError(f"Expected kind = data in {desc_path}, got {desc.get('kind')!r}")
    plugin_id = desc.get("id", "")
    if not valid_id(plugin_id):
        raise ValueError(f"Invalid id in {desc_path}: {plugin_id!r}")
    version = desc.get("version", "")
    if not version:
        raise ValueError(f"Missing version in {desc_path}")

    entries: list[tuple[str, bytes, bool]] = [(f"{plugin_id}/plugin.ini", desc_bytes, False)]
    included = {"plugin.ini"}

    for key in ("phrases", "english_phrases"):
        filename = desc.get(key)
        if filename is None:
            continue
        if not valid_rel_filename(filename):
            raise ValueError(f"Invalid filename for {key}: {filename!r}")
        if filename in included:
            continue
        payload_path = plugin_dir / filename
        if not payload_path.is_file() or payload_path.is_symlink():
            raise ValueError(f"Missing or non-regular payload file: {payload_path}")
        data = payload_path.read_bytes()
        if len(data) > MAX_DATA_BYTES:
            raise ValueError(f"{payload_path} exceeds {MAX_DATA_BYTES} bytes")
        entries.append((f"{plugin_id}/{filename}", data, False))
        included.add(filename)

    if len(included) == 1:
        raise ValueError(f"{desc_path} must declare phrases or english_phrases")

    for doc in OPTIONAL_DOCS:
        doc_path = plugin_dir / doc
        if doc_path.is_file() and not doc_path.is_symlink():
            entries.append((f"{plugin_id}/{doc}", doc_path.read_bytes(), False))
            included.add(doc)

    if desc.get("license") == "Apache-2.0":
        if not any(name in included for name in ("LICENSE", "LICENSE.txt", "LICENSE.md")):
            entries.append((f"{plugin_id}/LICENSE", (ROOT / "LICENSE").read_bytes(), False))
            included.add("LICENSE")
        if not any(name in included for name in ("NOTICE", "NOTICE.txt")):
            entries.append((f"{plugin_id}/NOTICE", (ROOT / "NOTICE").read_bytes(), False))
            included.add("NOTICE")

    zip_path = out_dir / f"te-plugin-{plugin_id}-{version}.zip"
    build_zip(zip_path, entries)
    verify_zip(zip_path)
    return zip_path


def run_self_test() -> None:
    with tempfile.TemporaryDirectory(prefix="te-plugin-pkg-test-") as tmp:
        tmp_path = Path(tmp)
        out_dir = tmp_path / "dist"

        # 1. Cross-platform te-sync packaging checks (dummy binaries).
        win_bin = tmp_path / "te-sync.exe"
        win_bin.write_bytes(b"MZ-dummy")
        win_zip = package_sync("windows-x64", win_bin, out_dir)
        with zipfile.ZipFile(win_zip, "r") as zf:
            ini_text = zf.read("sync/plugin.ini").decode("utf-8")
            assert "program = te-sync.exe" in ini_text
            assert "sync/LICENSE" in zf.namelist()
            assert "sync/NOTICE" in zf.namelist()

        unix_bin = tmp_path / "te-sync"
        unix_bin.write_bytes(b"#!/bin/sh\necho te-sync\n")
        for target, expect_os in (("linux-x64", "linux"), ("macos-arm64", "macos")):
            unix_zip = package_sync(target, unix_bin, out_dir)
            desc = verify_zip(unix_zip, expect_os=expect_os)
            assert desc["program"] == "te-sync"
            with zipfile.ZipFile(unix_zip, "r") as zf:
                mode = zf.getinfo("sync/te-sync").external_attr >> 16
                assert mode & 0o111 == 0o111

        # 2. Data packs: repo example-pack + synthetic English-only data pack.
        example_zip = package_data(ROOT / "plugins" / "example-pack", out_dir)
        example_desc = verify_zip(example_zip)
        assert example_desc["id"] == "example-pack"
        with zipfile.ZipFile(example_zip, "r") as zf:
            assert "example-pack/LICENSE" in zf.namelist()
            assert "example-pack/NOTICE" in zf.namelist()

        en_pack = tmp_path / "tech-terms-src"
        en_pack.mkdir()
        (en_pack / "plugin.ini").write_text(
            "format = 1\nid = tech-terms\nname = Tech Terms\nversion = 0.2.0\n"
            "kind = data\nlicense = CC0-1.0\nenglish_phrases = en.txt\n",
            encoding="utf-8",
        )
        (en_pack / "en.txt").write_text("Kubernetes\ngRPC\n", encoding="utf-8")
        (en_pack / "LICENSE.txt").write_text("CC0 1.0", encoding="utf-8")
        en_zip = package_data(en_pack, out_dir)
        assert verify_zip(en_zip)["english_phrases"] == "en.txt"

        # 3. Malformed archive rejection tests.
        bad_cases: list[tuple[str, list[tuple[str, bytes, int]], str | None]] = [
            (
                "zip-slip.zip",
                [("../evil.txt", b"x", 0o100644 << 16)],
                None,
            ),
            (
                "symlink.zip",
                [
                    ("bad/plugin.ini", b"format = 1\nid = bad\nname = b\nversion = 1\nkind = data\nlicense = MIT\nphrases = p.txt\n", 0o100644 << 16),
                    ("bad/p.txt", b"/etc/passwd", stat.S_IFLNK << 16),
                ],
                None,
            ),
            (
                "missing-payload.zip",
                [
                    ("bad/plugin.ini", b"format = 1\nid = bad\nname = b\nversion = 1\nkind = data\nlicense = MIT\nphrases = absent.txt\n", 0o100644 << 16),
                ],
                None,
            ),
            (
                "non-exec-unix.zip",
                [
                    ("sync/plugin.ini", b"format = 1\nid = sync\nname = s\nversion = 1\nkind = program\nlicense = Apache-2.0\nprogram = te-sync\n", 0o100644 << 16),
                    ("sync/te-sync", b"bin", 0o100644 << 16),
                ],
                "linux",
            ),
            (
                "wrong-win-ext.zip",
                [
                    ("sync/plugin.ini", b"format = 1\nid = sync\nname = s\nversion = 1\nkind = program\nlicense = Apache-2.0\nprogram = te-sync\n", 0o100644 << 16),
                    ("sync/te-sync", b"bin", 0o100644 << 16),
                ],
                "windows",
            ),
        ]
        for filename, entries, expect_os in bad_cases:
            bad_zip = tmp_path / filename
            with zipfile.ZipFile(bad_zip, "w") as zf:
                for arcname, data, attr in entries:
                    info = zipfile.ZipInfo(arcname, date_time=ZIP_DATE_TIME)
                    info.external_attr = attr
                    zf.writestr(info, data)
            try:
                verify_zip(bad_zip, expect_os=expect_os)
            except ValueError:
                pass
            else:
                raise AssertionError(f"Expected verify_zip to reject {filename}")

    print("package-plugins self-test: OK")


def main() -> int:
    parser = argparse.ArgumentParser(description="Package and verify te.ime plugin .zip archives.")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_sync = sub.add_parser("sync", help="Package the te-sync plugin for a target platform")
    p_sync.add_argument("--target", required=True, help="e.g. windows-x64, linux-x64, macos-arm64")
    p_sync.add_argument("--bin", type=Path, help="Path to built te-sync binary")
    p_sync.add_argument("--out-dir", type=Path, default=ROOT / "dist" / "plugins")

    p_data = sub.add_parser("data", help="Package a data pack folder")
    p_data.add_argument("plugin_dir", type=Path, help="Path to data pack directory")
    p_data.add_argument("--out-dir", type=Path, default=ROOT / "dist" / "plugins")

    p_verify = sub.add_parser("verify", help="Verify a plugin .zip archive")
    p_verify.add_argument("zip_path", type=Path)
    p_verify.add_argument("--expect-os", choices=["windows", "linux", "macos"])

    sub.add_parser("self-test", help="Run offline self-tests")

    args = parser.parse_args()
    try:
        if args.cmd == "sync":
            out = package_sync(args.target, args.bin, args.out_dir)
            print(f"==> {out}")
        elif args.cmd == "data":
            out = package_data(args.plugin_dir, args.out_dir)
            print(f"==> {out}")
        elif args.cmd == "verify":
            desc = verify_zip(args.zip_path, expect_os=args.expect_os)
            print(f"verified {args.zip_path}: {desc['id']} {desc['version']} ({desc['kind']})")
        elif args.cmd == "self-test":
            run_self_test()
    except ValueError as err:
        print(f"error: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
