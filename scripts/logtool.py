#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""te.ime project log tool (stdlib only).

  new devlog [--date YYYY-MM-DD]           create a devlog entry (default: today)
  new adr <slug> [--title T] [--scope S]   create the next ADR
  new issue <slug> [--title T] [--scope S] create the next issue record
  index                                    rebuild index tables in docs/{adr,issues,devlog}/README.md
  check                                    verify indexes, metadata and docs/SITEMAP.md coverage (CI)

Run with: uv run scripts/logtool.py <command>    (without uv: python3 scripts/logtool.py <command>)
"""

from __future__ import annotations

import argparse
import datetime as dt
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"
SITEMAP = DOCS / "SITEMAP.md"
INDEX_START = "<!-- logtool:index:start -->"
INDEX_END = "<!-- logtool:index:end -->"

SCOPES = ("core", "dict", "macos", "ibus", "fcitx5", "windows", "infra", "docs")
NUMBERED_RE = re.compile(r"^(\d{4})-([a-z0-9]+(?:-[a-z0-9]+)*)\.md$")
DEVLOG_RE = re.compile(r"^(\d{4}-\d{2}-\d{2})\.md$")
SLUG_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
FIELD_RE = re.compile(r"^- ([^：:]+)[：:]\s*(.*)$")
TITLE_PREFIX_RE = re.compile(r"^[A-Z]+-\d{4}[:：]\s*")
RESERVED = {"README.md", "TEMPLATE.md"}


@dataclass(frozen=True)
class Kind:
    name: str
    directory: Path
    prefix: str | None
    statuses: tuple[str, ...]


KINDS = {
    "adr": Kind("adr", DOCS / "adr", "ADR", ("提議中", "已接受", "已取代", "已棄用")),
    "issue": Kind("issue", DOCS / "issues", "ISSUE", ("未處理", "處理中", "已解決", "不處理")),
    "devlog": Kind("devlog", DOCS / "devlog", None, ()),
}


@dataclass(frozen=True)
class Entry:
    path: Path
    title: str
    fields: dict[str, str]


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def write(path: Path, text: str) -> None:
    path.write_text(text, encoding="utf-8", newline="\n")


def rel(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def parse_entry(path: Path) -> Entry:
    title, fields = "", {}
    for line in read(path).splitlines():
        if line.startswith("## "):
            break
        if not title and line.startswith("# "):
            title = TITLE_PREFIX_RE.sub("", line[2:].strip())
        elif m := FIELD_RE.match(line):
            fields.setdefault(m[1].strip(), m[2].strip())
    return Entry(path, title, fields)


def pattern_for(kind: Kind) -> re.Pattern[str]:
    return DEVLOG_RE if kind.prefix is None else NUMBERED_RE


def entry_files(kind: Kind) -> list[Path]:
    return sorted(p for p in kind.directory.glob("*.md") if pattern_for(kind).match(p.name))


def stray_files(kind: Kind) -> list[Path]:
    return sorted(
        p
        for p in kind.directory.glob("*.md")
        if p.name not in RESERVED and not pattern_for(kind).match(p.name)
    )


def cell(text: str) -> str:
    return text.replace("|", "\\|") or "—"


def table_head(*columns: str) -> list[str]:
    return ["| " + " | ".join(columns) + " |", "|" + " --- |" * len(columns)]


def render_index(kind: Kind) -> str:
    entries = [parse_entry(p) for p in entry_files(kind)]
    if not entries:
        return "_尚無紀錄_"
    if kind.name == "devlog":
        rows = table_head("日期", "摘要")
        rows += [
            f"| [{e.path.stem}]({e.path.name}) | {cell(e.fields.get('摘要', ''))} |"
            for e in reversed(entries)
        ]
    elif kind.name == "adr":
        rows = table_head("編號", "標題", "狀態", "日期")
        rows += [
            f"| [ADR-{e.path.name[:4]}]({e.path.name}) | {cell(e.title)} "
            f"| {cell(e.fields.get('狀態', ''))} | {cell(e.fields.get('日期', ''))} |"
            for e in entries
        ]
    else:
        rows = table_head("編號", "標題", "狀態", "範圍", "嚴重度", "建立")
        rows += [
            f"| [ISSUE-{e.path.name[:4]}]({e.path.name}) | {cell(e.title)} "
            f"| {cell(e.fields.get('狀態', ''))} | {cell(e.fields.get('範圍', ''))} "
            f"| {cell(e.fields.get('嚴重度', ''))} | {cell(e.fields.get('建立', ''))} |"
            for e in entries
        ]
    return "\n".join(rows)


def with_index(readme_text: str, body: str) -> str:
    start = readme_text.index(INDEX_START) + len(INDEX_START)
    end = readme_text.index(INDEX_END)
    return f"{readme_text[:start]}\n{body}\n{readme_text[end:]}"


def rebuild_index(kind: Kind) -> None:
    readme = kind.directory / "README.md"
    updated = with_index(read(readme), render_index(kind))
    if updated != read(readme):
        write(readme, updated)


def cmd_new(args: argparse.Namespace) -> int:
    kind = KINDS[args.kind]
    date = args.date or dt.date.today().isoformat()
    dt.date.fromisoformat(date)
    template = read(kind.directory / "TEMPLATE.md")

    if kind.prefix is None:
        path = kind.directory / f"{date}.md"
        values = {"date": date}
    else:
        if not SLUG_RE.match(args.slug):
            print(f"error: slug must be lowercase-hyphenated ASCII: {args.slug!r}", file=sys.stderr)
            return 2
        numbers = [int(NUMBERED_RE.match(p.name)[1]) for p in entry_files(kind)]
        number = f"{max(numbers, default=0) + 1:04d}"
        path = kind.directory / f"{number}-{args.slug}.md"
        values = {"num": number, "title": args.title or args.slug, "date": date, "scope": args.scope}

    if path.exists():
        print(rel(path))
        return 0
    text = template
    for key, value in values.items():
        text = text.replace("{{" + key + "}}", value)
    write(path, text)
    rebuild_index(kind)
    print(rel(path))
    return 0


def cmd_index(_: argparse.Namespace) -> int:
    for kind in KINDS.values():
        rebuild_index(kind)
    print("indexes rebuilt")
    return 0


def tracked_files() -> list[str]:
    out = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"],
        cwd=ROOT,
        capture_output=True,
        check=True,
    ).stdout.decode("utf-8")
    return sorted(p for p in set(out.split("\0")) if p and (ROOT / p).is_file())


def sitemap_entries() -> list[str]:
    entries: list[str] = []
    for line in read(SITEMAP).splitlines():
        cells = line.split("|")
        if line.startswith("|") and len(cells) > 2:
            entries += re.findall(r"`([^`]+)`", cells[1])
    return entries


def sitemap_errors() -> list[str]:
    entries = sitemap_entries()
    directories = [e for e in entries if e.endswith("/")]
    files = {e for e in entries if not e.endswith("/")}
    errors = [
        f"docs/SITEMAP.md: no entry covers `{path}`"
        for path in tracked_files()
        if path not in files and not any(path.startswith(d) for d in directories)
    ]
    for entry in entries:
        target = ROOT / entry
        if not (target.is_dir() if entry.endswith("/") else target.is_file()):
            errors.append(f"docs/SITEMAP.md: `{entry}` does not exist")
    return errors


def entry_errors(kind: Kind) -> list[str]:
    errors = [f"{rel(p)}: unexpected file name" for p in stray_files(kind)]
    for entry in map(parse_entry, entry_files(kind)):
        where = rel(entry.path)
        if kind.prefix is None:
            try:
                dt.date.fromisoformat(entry.path.stem)
            except ValueError:
                errors.append(f"{where}: file name is not a valid date")
            if not entry.fields.get("摘要"):
                errors.append(f"{where}: missing '- 摘要：' line")
            continue
        if not entry.title:
            errors.append(f"{where}: missing '# {kind.prefix}-NNNN: title' heading")
        if entry.fields.get("狀態") not in kind.statuses:
            errors.append(f"{where}: '狀態' must be one of {', '.join(kind.statuses)}")
        for scope in re.split(r"[,、\s]+", entry.fields.get("範圍", "")):
            if scope and scope not in SCOPES:
                errors.append(f"{where}: unknown scope {scope!r} (allowed: {', '.join(SCOPES)})")
    return errors


def cmd_check(_: argparse.Namespace) -> int:
    errors: list[str] = []
    for kind in KINDS.values():
        readme = kind.directory / "README.md"
        try:
            if with_index(read(readme), render_index(kind)) != read(readme):
                errors.append(f"{rel(readme)}: index out of date (run: logtool.py index)")
        except (FileNotFoundError, ValueError):
            errors.append(f"{rel(readme)}: missing file or index markers")
        errors += entry_errors(kind)
    errors += sitemap_errors()
    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    print("logtool check: OK" if not errors else f"logtool check: {len(errors)} problem(s)")
    return 1 if errors else 0


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(
        prog="logtool", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    commands = parser.add_subparsers(dest="command", required=True)
    new = commands.add_parser("new", help="create a log entry").add_subparsers(dest="kind", required=True)
    for name in ("adr", "issue"):
        sub = new.add_parser(name)
        sub.add_argument("slug", help="file name part, lowercase-hyphenated, e.g. rust-core")
        sub.add_argument("--title", help="heading text (Chinese is fine); defaults to the slug")
        sub.add_argument("--scope", choices=SCOPES, default="core")
        sub.add_argument("--date", help="YYYY-MM-DD, default today")
    new.add_parser("devlog").add_argument("--date", help="YYYY-MM-DD, default today")
    commands.add_parser("index", help="rebuild index tables")
    commands.add_parser("check", help="verify indexes, metadata and sitemap coverage")
    args = parser.parse_args(argv)
    handlers = {"new": cmd_new, "index": cmd_index, "check": cmd_check}
    return handlers[args.command](args)


if __name__ == "__main__":
    sys.exit(main())
