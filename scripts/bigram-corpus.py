#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Runs of Han characters to count word pairs from (docs/adr/0031-word-bigram.md), stdlib only.

Reads the snapshots the maintainer downloaded (data/bigram/README lists them) and writes one
file per source to the output directory, one run a line, for `te-dict count-pairs`. A number
right before or after a run, spaces aside, is `<NUM>` at that end of its line
(docs/adr/0045-number-word-pairs.md). It does not go online. Write the output outside the
repository: the text itself is not committed.

  uv run scripts/bigram-corpus.py -o <dir> --tatoeba <dir> --common-voice <file>
      --wikinews <file> --ey <file>

  --tatoeba       directory with cmn_sentences.tsv.bz2 and cmn_transcriptions.tsv.bz2
  --common-voice  server/data/zh-TW/sentence-collector.txt of common-voice/common-voice
  --wikinews      zhwikinews-<date>-pages-articles.xml.bz2
  --ey            the Executive Yuan's instant news, open data ID 154, as JSON
  --eval          evaluation set whose sentences are left out (default: the repository's)
"""

from __future__ import annotations

import argparse
import bz2
import json
import re
import sys
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path

# CJK Unified Ideographs, Extension A and Compatibility Ideographs.
HAN = re.compile(r"[㐀-䶿一-鿿豈-﫿]+")
# Articles with this share of simplified-only characters are mostly simplified.
SIMPLIFIED_SHARE = 0.002
# Shorter evaluation sentences are single words; leaving out every run that has them would
# leave out those words' contexts, not copies of the sentences.
EVAL_MIN_CHARS = 5


# What the engine takes for a number next to Chinese: digits, maybe joined by these marks, not
# part of English such as `win10` or `A4`.
DIGITS = frozenset("0123456789０１２３４５６７８９")
JOINERS = frozenset(".,:/-．：")
SPACES = frozenset(" 　")
NUMBER = "<NUM>"


def number_at(text: str, i: int, step: int) -> bool:
    """Whether a number, maybe after spaces, starts at `text[i]` going by `step`."""
    n = len(text)
    while 0 <= i < n and text[i] in SPACES:
        i += step
    if not (0 <= i < n) or text[i] not in DIGITS:
        return False
    while 0 <= i < n and (text[i] in DIGITS or text[i] in JOINERS):
        i += step
    return not (0 <= i < n and text[i].isascii() and text[i].isalpha())


def runs_of(text: str) -> list[tuple[str, bool, bool]]:
    """Runs of Han characters, with whether a number comes right before and after each: those
    next to a number, and the others of two characters or more. Zhuyin ㄧ written for 一 counts
    as 一."""
    text = text.replace("ㄧ", "一")
    runs = []
    for match in HAN.finditer(text):
        before = number_at(text, match.start() - 1, -1)
        after = number_at(text, match.end(), 1)
        if before or after or len(match.group()) >= 2:
            runs.append((match.group(), before, after))
    return runs


def tatoeba(directory: Path) -> tuple[list[str], set[str]]:
    """Traditional sentences, and the characters that only simplified text uses."""
    sentences: dict[str, str] = {}
    with bz2.open(directory / "cmn_sentences.tsv.bz2", "rt", encoding="utf-8") as f:
        for line in f:
            fields = line.rstrip("\n").split("\t")
            if len(fields) >= 3:
                sentences[fields[0]] = fields[2]
    # Sentence ID to (the script of the transcription, the transcription).
    other: dict[str, tuple[str, str]] = {}
    with bz2.open(directory / "cmn_transcriptions.tsv.bz2", "rt", encoding="utf-8") as f:
        for line in f:
            fields = line.rstrip("\n").split("\t")
            if len(fields) >= 5 and fields[2] in ("Hans", "Hant"):
                other[fields[0]] = (fields[2], fields[4])
    # The simplified side of aligned pairs that differ, minus anything traditional text uses.
    simplified_side: Counter[str] = Counter()
    traditional_seen: set[str] = set()
    for sid, text in sentences.items():
        if sid not in other:
            continue
        script, transcription = other[sid]
        traditional, simplified = (text, transcription) if script == "Hans" else (transcription, text)
        traditional_seen.update(traditional)
        if len(traditional) == len(simplified):
            for a, b in zip(traditional, simplified):
                if a != b:
                    simplified_side[b] += 1
    simplified_only = {c for c in simplified_side if c not in traditional_seen}
    texts = []
    for sid, text in sentences.items():
        # A sentence transcribed into simplified is written in traditional itself.
        written_traditional = sid in other and other[sid][0] == "Hans"
        untranscribed = sid not in other and not (set(text) & simplified_only)
        if written_traditional or untranscribed:
            texts.append(text)
    return texts, simplified_only


def common_voice(path: Path) -> list[str]:
    return [line.strip() for line in path.read_text(encoding="utf-8").splitlines()]


def executive_yuan(path: Path) -> list[str]:
    items = json.loads(path.read_text(encoding="utf-8"))
    return [item["標題"] + "\n" + item["內容"] for item in items]


TEMPLATE = re.compile(r"\{\{[^{}]*\}\}")
TABLE = re.compile(r"\{\|.*?\|\}", re.S)
REF = re.compile(r"<ref[^>/]*/>|<ref[^>]*>.*?</ref>", re.S)
TAG = re.compile(r"<[^>]+>")
FILE_LINK = re.compile(
    r"\[\[(?:File|Image|檔案|文件|图像|圖像|Category|分類|分类):[^\]]*\]\]", re.I
)
LINK = re.compile(r"\[\[(?:[^|\]]*\|)?([^\]]*)\]\]")
EXTERNAL = re.compile(r"\[https?://\S+\s*([^\]]*)\]")
VARIANT = re.compile(r"-\{(.*?)\}-", re.S)


def variant(match: re.Match[str]) -> str:
    """The Taiwan, traditional or Hong Kong text of a `-{...}-` conversion; nothing without."""
    body = match.group(1)
    if ":" not in body:
        return body
    options = {}
    for part in body.split(";"):
        if ":" in part:
            key, value = part.split(":", 1)
            options[key.strip()] = value
    for key in ("zh-tw", "zh-hant", "zh-hk"):
        if key in options:
            return options[key]
    return ""


def clean_wikitext(text: str) -> str:
    text = REF.sub("", text)
    text = VARIANT.sub(variant, text)
    # Templates nest; inner ones go first.
    for _ in range(5):
        text, removed = TEMPLATE.subn("", text)
        if removed == 0:
            break
    text = TABLE.sub("", text)
    text = FILE_LINK.sub("", text)
    text = LINK.sub(r"\1", text)
    text = EXTERNAL.sub(r"\1", text)
    return TAG.sub("", text)


def wikinews(path: Path, simplified_only: set[str]) -> tuple[list[str], int, int]:
    """Article text (namespace 0, no redirects) that is not mostly simplified."""
    texts, kept, dropped = [], 0, 0
    with bz2.open(path, "rb") as f:
        namespace = None
        for _, elem in ET.iterparse(f, events=("end",)):
            tag = elem.tag.rsplit("}", 1)[-1]
            if tag == "ns":
                namespace = elem.text
            elif tag == "page":
                namespace = None
                elem.clear()
            elif tag == "text" and namespace == "0" and elem.text:
                raw = elem.text
                redirect = raw.lstrip().lower().startswith("#redirect") or "#重定向" in raw[:20]
                if not redirect:
                    body = clean_wikitext(raw)
                    han = "".join(HAN.findall(body))
                    share = sum(c in simplified_only for c in han) / len(han) if han else 1.0
                    if share < SIMPLIFIED_SHARE:
                        texts.append(body)
                        kept += 1
                    else:
                        dropped += 1
                elem.clear()
    return texts, kept, dropped


def eval_sentences(path: Path) -> list[str]:
    sentences = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            sentence = line.split("\t", 1)[0]
            if len(sentence) >= EVAL_MIN_CHARS:
                sentences.append(sentence)
    return sentences


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("-o", "--output", type=Path, required=True)
    parser.add_argument("--tatoeba", type=Path, required=True)
    parser.add_argument("--common-voice", type=Path, required=True)
    parser.add_argument("--wikinews", type=Path, required=True)
    parser.add_argument("--ey", type=Path, required=True)
    parser.add_argument("--eval", type=Path, default=repo / "core/te-data/eval/sentences.tsv")
    args = parser.parse_args()

    evals = eval_sentences(args.eval)
    tatoeba_texts, simplified_only = tatoeba(args.tatoeba)
    news, kept, dropped = wikinews(args.wikinews, simplified_only)
    print(
        f"simplified-only characters: {len(simplified_only)}; "
        f"wikinews articles kept {kept}, left out as simplified {dropped}"
    )
    sources = {
        "tatoeba": tatoeba_texts,
        "commonvoice": common_voice(args.common_voice),
        "wikinews": news,
        "ey": executive_yuan(args.ey),
    }
    args.output.mkdir(parents=True, exist_ok=True)
    for name, texts in sources.items():
        lines, characters, numbers, left_out = [], 0, 0, 0
        for text in texts:
            for run, before, after in runs_of(text):
                if any(sentence in run for sentence in evals):
                    left_out += 1
                    continue
                lines.append((NUMBER if before else "") + run + (NUMBER if after else ""))
                characters += len(run)
                numbers += before + after
        path = args.output / f"{name}.txt"
        path.write_text("".join(line + "\n" for line in lines), encoding="utf-8", newline="\n")
        print(
            f"{path}: {len(texts)} texts, {len(lines)} runs, {characters} characters, "
            f"{numbers} numbers next to them; {left_out} runs left out for containing an "
            "evaluation sentence"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
