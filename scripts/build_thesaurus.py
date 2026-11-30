#!/usr/bin/env python3
"""Build a thesaurus export from a local WordNet dict directory.

Reads ``index.*`` and ``data.*`` for nouns, verbs, adjectives, and adverbs.
This script does not download WordNet, and the app installer does not run it.

``--out`` is a JSON object of headword to senses in that headword's
``index.*`` order (SPEC.md §8.4):

    {"happy": [{"rank": 1, "label": "adjective", "lemmas": ["glad", "happy"], "gloss": "..."}]}

Lemmas are single-token lowercase ``a``–``z``. A manifest with counts,
sha256, source name, and WordNet version is written beside ``--out``.

The v1 install file is a different document. ``lexicon::load`` writes
``{"senses":[...]}``, and ``ThesaurusIndex::from_json_str`` reads that shape.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from pathlib import Path

PAIRS = (
    ("noun", "index.noun", "data.noun"),
    ("verb", "index.verb", "data.verb"),
    ("adj", "index.adj", "data.adj"),
    ("adv", "index.adv", "data.adv"),
)
INDEX_POS = {"n", "v", "a", "r", "s"}
LABELS = {
    "n": "noun",
    "v": "verb",
    "a": "adjective",
    "s": "adjective",
    "r": "adverb",
}
VERSION_RE = re.compile(r"WordNet\s+(\d+\.\d+)")


def parse_args(argv: list[str] | None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Build a thesaurus JSON file from a local WordNet dict. "
            "Does not download WordNet."
        )
    )
    parser.add_argument(
        "--wn-dir",
        required=True,
        help="Local WordNet dict directory containing index.* and data.*",
    )
    parser.add_argument("--out", required=True, help="Output JSON path")
    return parser.parse_args(argv)


def wordnet_version(wn_dir: Path) -> str:
    for _pos, _index_name, data_name in PAIRS:
        path = wn_dir / data_name
        if not path.is_file():
            continue
        with path.open(encoding="utf-8", errors="replace") as handle:
            for count, line in enumerate(handle):
                if count >= 40:
                    break
                match = VERSION_RE.search(line)
                if match:
                    return match.group(1)
    return "unknown"


def index_sense_token(line: str) -> tuple[int, str] | None:
    """Return ``(synset_cnt, sense_cnt token)`` for one index body line."""
    if not line or line[0].isspace():
        return None
    fields = line.split()
    if len(fields) < 6 or fields[1] not in INDEX_POS:
        return None
    try:
        synset_cnt = int(fields[2], 10)
        pointer_cnt = int(fields[3], 10)
    except ValueError:
        return None
    base = 4 + pointer_cnt
    if base >= len(fields) or synset_cnt < 0:
        return None
    return synset_cnt, fields[base]


def _equals(token: str, base: int, expected: int) -> bool:
    try:
        return int(token, base) == expected
    except ValueError:
        return False


def choose_sense_base(path: Path) -> tuple[int, int]:
    """Pick 16 or 10 by checking polysemous lines.

    WordNet writes ``sense_cnt`` in hexadecimal. A line whose ``synset_cnt``
    is at least 10 distinguishes that from a decimal read. Returns
    ``(base, lines_checked)``.
    """
    hex_hits = 0
    dec_hits = 0
    checked = 0
    with path.open(encoding="utf-8", errors="replace") as handle:
        for line in handle:
            parsed = index_sense_token(line)
            if parsed is None:
                continue
            count, token = parsed
            if count < 10:
                continue
            checked += 1
            if _equals(token, 16, count):
                hex_hits += 1
            if _equals(token, 10, count):
                dec_hits += 1
            if checked >= 8:
                break
    if checked and hex_hits == 0 and dec_hits == 0:
        raise ValueError(f"{path.name}: sense count matched neither decimal nor hex")
    if dec_hits > hex_hits:
        return 10, checked
    return 16, checked


def parse_index_line(line: str, sense_base: int) -> tuple[str, list[int]] | None:
    parsed = index_sense_token(line)
    if parsed is None:
        return None
    synset_cnt, token = parsed
    if not _equals(token, sense_base, synset_cnt):
        return None
    fields = line.split()
    pointer_cnt = int(fields[3], 10)
    base = 4 + pointer_cnt
    try:
        offsets = [int(fields[base + 2 + index], 10) for index in range(synset_cnt)]
    except (ValueError, IndexError):
        return None
    return fields[0], offsets


def advance_words(fields: list[str], index: int, word_cnt: int) -> tuple[int, list[str]] | None:
    """Step over ``word lex_id [syntactic_marker]`` repeated ``word_cnt`` times.

    Adjective markers are parenthesized tokens such as ``(p)``. They sit after
    ``lex_id`` and are not part of the word count.
    """
    words: list[str] = []
    for _ in range(word_cnt):
        if index + 1 >= len(fields):
            return None
        words.append(fields[index])
        index += 2
        if index < len(fields) and fields[index].startswith("(") and fields[index].endswith(")"):
            index += 1
    return index, words


def data_consistent(fields: list[str], base: int) -> bool:
    """True when ``w_cnt`` in ``base`` consumes this ``data.*`` line exactly.

    ``w_cnt`` is the hex word-count field. A decimal read of ``0a`` fails, and
    a decimal read of ``10`` consumes the wrong number of words. Verb frames
    are ``+ f_num w_num`` after the pointer block.
    """
    if len(fields) < 5 or fields[2] not in INDEX_POS:
        return False
    try:
        word_cnt = int(fields[3], base)
    except ValueError:
        return False
    if word_cnt <= 0:
        return False
    advanced = advance_words(fields, 4, word_cnt)
    if advanced is None:
        return False
    index, _words = advanced
    if index >= len(fields):
        return False
    try:
        pointer_cnt = int(fields[index], 10)
    except ValueError:
        return False
    index += 1 + 4 * pointer_cnt
    if index > len(fields):
        return False
    if fields[2] == "v":
        if index >= len(fields):
            return False
        try:
            frame_cnt = int(fields[index], 10)
        except ValueError:
            return False
        index += 1
        for _ in range(frame_cnt):
            if index + 2 >= len(fields) or fields[index] != "+":
                return False
            index += 3
    return index == len(fields)


def choose_word_base(path: Path) -> int:
    """Pick the base of ``data.*`` ``w_cnt``.

    That field is a two-digit hex word count. A token containing ``a``–``f``,
    or a line that is consistent only in base 16, selects hex.
    """
    saw_hex_digit = False
    hex_ok = 0
    dec_ok = 0
    checked = 0
    with path.open(encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if not line or line[0].isspace() or "|" not in line:
                continue
            fields = line.split("|", 1)[0].split()
            if len(fields) < 5:
                continue
            token = fields[3]
            if any(ch in "abcdefABCDEF" for ch in token):
                saw_hex_digit = True
            if data_consistent(fields, 16):
                hex_ok += 1
            if data_consistent(fields, 10):
                dec_ok += 1
            checked += 1
            if checked >= 40:
                break
    if saw_hex_digit or hex_ok >= dec_ok:
        return 16
    return 10


def parse_data_file(path: Path, word_base: int) -> dict[int, tuple[str, list[str], str]]:
    found: dict[int, tuple[str, list[str], str]] = {}
    with path.open(encoding="utf-8", errors="replace") as handle:
        for line in handle:
            if not line or line[0].isspace() or "|" not in line:
                continue
            head, gloss = line.split("|", 1)
            fields = head.split()
            if len(fields) < 6:
                continue
            try:
                offset = int(fields[0], 10)
                word_cnt = int(fields[3], word_base)
            except ValueError:
                continue
            if word_cnt <= 0:
                continue
            advanced = advance_words(fields, 4, word_cnt)
            if advanced is None:
                continue
            _index, words = advanced
            if not words:
                continue
            clause = gloss.split(";", 1)[0].strip()
            if not clause:
                continue
            found[offset] = (fields[2], words, clause)
    return found


def normalize_lemma(raw: str) -> str | None:
    if any(ch in raw for ch in " _-\t"):
        return None
    lowered = raw.lower()
    if not lowered or any(not ("a" <= ch <= "z") for ch in lowered):
        return None
    return lowered


def build(wn_dir: Path) -> tuple[dict[str, list[dict[str, object]]], list[str]]:
    synsets: dict[str, dict[int, tuple[str, list[str], str]]] = {}
    notes: list[str] = []
    for pos, _index_name, data_name in PAIRS:
        data_path = wn_dir / data_name
        word_base = choose_word_base(data_path)
        notes.append(f"{data_name}: w_cnt base {word_base}")
        synsets[pos] = parse_data_file(data_path, word_base)

    headwords: dict[str, list[dict[str, object]]] = {}
    for pos, index_name, _data_name in PAIRS:
        index_path = wn_dir / index_name
        sense_base, checked = choose_sense_base(index_path)
        notes.append(f"{index_name}: sense_cnt base {sense_base}, polysemous lines checked {checked}")
        with index_path.open(encoding="utf-8", errors="replace") as handle:
            for line in handle:
                parsed = parse_index_line(line, sense_base)
                if parsed is None:
                    continue
                lemma, offsets = parsed
                head = normalize_lemma(lemma)
                if head is None:
                    continue
                bucket = headwords.setdefault(head, [])
                seen = {
                    int(item["_offset"])
                    for item in bucket
                    if item.get("_pos") == pos
                }
                for offset in offsets:
                    if offset in seen:
                        continue
                    seen.add(offset)
                    synset = synsets[pos].get(offset)
                    if synset is None:
                        continue
                    ss_type, words, gloss = synset
                    lemmas = sorted({normalized for word in words if (normalized := normalize_lemma(word))})
                    if head not in lemmas:
                        lemmas.append(head)
                        lemmas.sort()
                    if not lemmas:
                        continue
                    bucket.append(
                        {
                            "label": LABELS.get(ss_type, ""),
                            "lemmas": lemmas,
                            "gloss": gloss,
                            "_offset": offset,
                            "_pos": pos,
                        }
                    )

    exported: dict[str, list[dict[str, object]]] = {}
    for head in sorted(headwords):
        senses = []
        for rank, item in enumerate(headwords[head], start=1):
            senses.append(
                {
                    "rank": rank,
                    "label": item["label"],
                    "lemmas": item["lemmas"],
                    "gloss": item["gloss"],
                }
            )
        if senses:
            exported[head] = senses
    return exported, notes


def write_output(path: Path, exported: dict[str, list[dict[str, object]]], wn_dir: Path, version: str) -> None:
    payload = json.dumps(exported, ensure_ascii=False, separators=(",", ":")).encode("utf-8") + b"\n"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(payload)
    sense_count = sum(len(senses) for senses in exported.values())
    manifest = {
        "source_name": "wordnet",
        "wordnet_version": version,
        "wn_dir": str(wn_dir),
        "headword_count": len(exported),
        "sense_count": sense_count,
        "sha256": hashlib.sha256(payload).hexdigest(),
        "output_path": str(path),
    }
    manifest_path = path.with_name(f"{path.stem}.manifest.json")
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    wn_dir = Path(args.wn_dir)
    required = [name for _pos, index_name, data_name in PAIRS for name in (index_name, data_name)]
    if not wn_dir.is_dir():
        print(f"WordNet dict directory not found: {wn_dir}", file=sys.stderr)
        print("This script does not download WordNet.", file=sys.stderr)
        return 1
    missing = [name for name in required if not (wn_dir / name).is_file()]
    if missing:
        print("WordNet dict is missing: " + ", ".join(missing), file=sys.stderr)
        print("This script does not download WordNet.", file=sys.stderr)
        return 1
    try:
        exported, notes = build(wn_dir)
    except ValueError as err:
        print(str(err), file=sys.stderr)
        return 1
    for note in notes:
        print(note, file=sys.stderr)
    out = Path(args.out)
    write_output(out, exported, wn_dir, wordnet_version(wn_dir))
    print(f"wrote {len(exported)} headwords to {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
