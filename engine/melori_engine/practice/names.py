"""Encrypted per-client name maps and conservative candidate discovery."""
from __future__ import annotations

import json
import re
from dataclasses import dataclass, asdict
from pathlib import Path
from fastapi import HTTPException

from cryptography.hazmat.primitives.ciphers.aead import AESGCM
from cryptography.exceptions import InvalidTag
from melori_engine.practice.index import stem


class NamesUnavailable(HTTPException):
    def __init__(self, _reason: str = "name map unavailable"):
        super().__init__(status_code=503, detail="names_unavailable")


@dataclass(frozen=True)
class NameEntry:
    real: str
    kind: str
    label: str
    forms: list[str]
    status: str = "candidate"


_KINDS = {"client": "Клиент", "person": "Человек", "place": "Место", "org": "Организация"}
_CAPITAL = re.compile(r"(?<![\w-])[А-ЯЁA-Z][А-ЯЁа-яёA-Za-z-]*")


def word_forms(word: str) -> list[str]:
    value = word.strip()
    if not value:
        return []
    base = stem(value)
    return list(dict.fromkeys([value, base] if base and base != value.lower() else [value]))


def _decode(raw: dict) -> list[NameEntry]:
    try:
        return [NameEntry(str(e["real"]), str(e["kind"]), str(e["label"]), list(e.get("forms") or []), str(e.get("status", "candidate"))) for e in raw["entries"]]
    except (KeyError, TypeError, ValueError) as exc:
        raise NamesUnavailable("name map is invalid") from exc


def save(path: Path, entries: list[NameEntry], key: bytes | None) -> None:
    if key is None or len(key) != 32:
        raise NamesUnavailable("name map key unavailable")
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = json.dumps({"version": 1, "entries": [asdict(e) for e in entries]}, ensure_ascii=False, separators=(",", ":")).encode()
    import os
    nonce = os.urandom(12)
    path.write_bytes(nonce + AESGCM(key).encrypt(nonce, payload, None))


def load(path: Path, key: bytes | None) -> list[NameEntry]:
    path = Path(path)
    if not path.exists():
        return []
    if key is None or len(key) != 32:
        raise NamesUnavailable("name map key unavailable")
    try:
        raw = path.read_bytes()
        if len(raw) < 13:
            raise ValueError
        return _decode(json.loads(AESGCM(key).decrypt(raw[:12], raw[12:], None).decode("utf-8")))
    except (OSError, ValueError, TypeError, InvalidTag, json.JSONDecodeError) as exc:
        raise NamesUnavailable("name map unavailable") from exc


def next_label(entries: list[NameEntry], kind: str) -> str:
    if kind == "client":
        return "⟦Клиент⟧"
    prefix = _KINDS.get(kind, "Человек")
    used = {e.label for e in entries if e.kind == kind}
    n = 1
    while f"⟦{prefix}-{n}⟧" in used:
        n += 1
    return f"⟦{prefix}-{n}⟧"


def ensure_client(entries: list[NameEntry], alias: str) -> list[NameEntry]:
    if any(e.kind == "client" for e in entries):
        return list(entries)
    return [NameEntry(alias, "client", "⟦Клиент⟧", word_forms(alias), "confirmed"), *entries]


def scan(texts: list[str], entries: list[NameEntry]) -> list[NameEntry]:
    known = {form.casefold() for e in entries for form in [e.real, *e.forms]}
    known_stems = {stem(form) for e in entries for form in [e.real, *e.forms]}
    counts: dict[str, int] = {}
    for text in texts:
        for match in _CAPITAL.finditer(text):
            word = match.group(0)
            before = text[:match.start()]
            if not before or before.rstrip().endswith((".", "!", "?")):
                continue
            if word.casefold() in known or stem(word) in known_stems or len(word) < 2:
                continue
            canonical = stem(word).capitalize() if word.endswith(("ом", "ем", "ами", "ями", "ой", "ей")) else word
            counts[canonical] = counts.get(canonical, 0) + 1
    result = list(entries)
    for real in sorted((w for w, count in counts.items() if count >= 1)):
        kind = "person" if real not in {"Тверь", "Москва", "Париж"} else "place"
        result.append(NameEntry(real, kind, next_label(result, kind), word_forms(real), "candidate"))
    return result[len(entries):]
