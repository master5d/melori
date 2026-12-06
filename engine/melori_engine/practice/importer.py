"""Pure parsing helpers for importing archived consultation transcripts."""
from __future__ import annotations

import hashlib
import re
import zipfile
from dataclasses import dataclass, asdict
from datetime import date, datetime
from io import BytesIO
from pathlib import PurePath
from xml.etree import ElementTree

import yaml

from melori_engine.practice.models import Segment


class ImportFormatError(ValueError):
    """The supplied archive or transcript is not a supported import format."""


_DATE_PATTERNS = (
    re.compile(r"(?<!\d)(\d{4})[-_](\d{2})[-_](\d{2})(?!\d)"),
    re.compile(r"(?<!\d)(\d{4})(\d{2})(\d{2})(?!\d)"),
    re.compile(r"(?<!\d)(\d{2})[.-](\d{2})[.-](\d{4})(?!\d)"),
)
_TIME = r"(?P<time>\d{1,3}:\d{2}(?::\d{2})?)"
_NAME = r"(?P<speaker>[A-Za-zА-Яа-яЁё][A-Za-zА-Яа-яЁё'’\-]*(?:\s+[A-Za-zА-Яа-яЁё][A-Za-zА-Яа-яЁё'’\-]*){0,3})"
_SPEAKER_PATTERNS = (
    re.compile(rf"^\s*{_NAME}\s*:\s*(?P<text>.*)$"),
    re.compile(rf"^\s*{_NAME}\s*\(({_TIME})\)\s*:\s*(?P<text>.*)$"),
    re.compile(rf"^\s*\[{_TIME}\]\s*{_NAME}\s*:\s*(?P<text>.*)$"),
    re.compile(rf"^\s*{_TIME}\s+{_NAME}\s*:\s*(?P<text>.*)$"),
)
_TIME_ONLY = re.compile(r"^\s*(?:\[(?P<bracket_time>\d{1,3}:\d{2}(?::\d{2})?)\]|(?P<plain_time>\d{1,3}:\d{2}(?::\d{2})?))\s*(?P<text>.+?)\s*$")


def _iso_date(value: object) -> str | None:
    if value is None:
        return None
    text = str(value).strip()
    if not text:
        return None
    try:
        if "T" in text or " " in text:
            parsed = datetime.fromisoformat(text.replace("Z", "+00:00"))
            if parsed.tzinfo is not None:
                return parsed.astimezone().date().isoformat()
            return parsed.date().isoformat()
        return date.fromisoformat(text[:10]).isoformat()
    except ValueError:
        return None


def read_docx(data: bytes) -> tuple[list[str], str | None]:
    try:
        with zipfile.ZipFile(BytesIO(data)) as archive:
            root = ElementTree.fromstring(archive.read("word/document.xml"))
            created = None
            try:
                core = ElementTree.fromstring(archive.read("docProps/core.xml"))
                for node in core.iter():
                    if node.tag.rsplit("}", 1)[-1] == "created":
                        created = _iso_date(node.text)
                        break
            except (KeyError, ElementTree.ParseError):
                pass
            ns = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
            lines: list[str] = []
            for paragraph in root.iter(ns + "p"):
                current: list[str] = []
                for node in paragraph.iter():
                    if node.tag == ns + "t":
                        current.append(node.text or "")
                    elif node.tag == ns + "br":
                        lines.append("".join(current).strip())
                        current = []
                lines.append("".join(current).strip())
            return [line for line in lines if line], created
    except (zipfile.BadZipFile, KeyError, ElementTree.ParseError, OSError) as exc:
        raise ImportFormatError("invalid docx archive") from exc


def read_md(text: str) -> tuple[list[str], dict]:
    meta: dict = {}
    body = text
    if text.startswith("---"):
        match = re.match(r"^---\s*\n(.*?)\n---\s*\n?(.*)\Z", text, re.DOTALL)
        if not match:
            raise ImportFormatError("malformed markdown frontmatter")
        try:
            parsed = yaml.safe_load(match.group(1)) or {}
        except yaml.YAMLError as exc:
            raise ImportFormatError("invalid markdown frontmatter") from exc
        if not isinstance(parsed, dict):
            raise ImportFormatError("markdown frontmatter is not a mapping")
        meta = parsed
        for key in ("source_created", "source_mtime"):
            if key in meta and meta[key] is not None:
                meta[key] = str(meta[key])
        body = match.group(2)
    return [line.strip() for line in body.splitlines() if line.strip()], meta


def date_from_name(name: str) -> str | None:
    basename = PurePath(name).name
    for pattern in _DATE_PATTERNS:
        match = pattern.search(basename)
        if not match:
            continue
        values = tuple(int(x) for x in match.groups())
        if len(values) == 3 and values[0] < 1000:
            values = (values[2], values[1], values[0])
        try:
            return date(*values).isoformat()
        except ValueError:
            return None
    return None


def pick_date(name, doc_created, media_created, file_mtime, today) -> tuple[str, str]:
    candidates = (("name", date_from_name(name)), ("document", _iso_date(doc_created)),
                  ("media", _iso_date(media_created)), ("mtime", _iso_date(file_mtime)))
    current = today if isinstance(today, date) else date.fromisoformat(str(today)[:10])
    for source, value in candidates:
        if value is None:
            continue
        parsed = date.fromisoformat(value)
        if parsed < date(2000, 1, 1) or parsed > current:
            continue
        return value, source
    raise ImportFormatError("no usable source date")


@dataclass(frozen=True)
class Line:
    speaker: str | None
    start_ms: int | None
    text: str


def _parse_time(value: str) -> int:
    parts = [int(part) for part in value.split(":")]
    if len(parts) == 2:
        minutes, seconds = parts
        return (minutes * 60 + seconds) * 1000
    hours, minutes, seconds = parts
    return (hours * 3600 + minutes * 60 + seconds) * 1000


def _candidate(text: str):
    for pattern in _SPEAKER_PATTERNS:
        match = pattern.match(text)
        if match:
            groups = match.groupdict()
            speaker = groups["speaker"].strip()
            if any(ch.isdigit() for ch in speaker) or len(speaker) > 40:
                return None
            return speaker, _parse_time(groups.get("time")) if groups.get("time") else None, groups["text"].strip()
    return None


def parse_speakers(lines) -> tuple[list[Line], dict[str, int]]:
    raw = [str(line).strip() for line in lines if str(line).strip()]
    candidates = [_candidate(line) for line in raw]
    counts: dict[str, int] = {}
    for candidate in candidates:
        if candidate:
            counts[candidate[0]] = counts.get(candidate[0], 0) + 1
    speakers = {name: count for name, count in counts.items() if count >= 2}
    out: list[Line] = []
    for raw_line, candidate in zip(raw, candidates):
        if candidate and candidate[0] in speakers:
            line = Line(candidate[0], candidate[1], candidate[2])
            out.append(line)
            continue
        timed = _TIME_ONLY.match(raw_line)
        if timed:
            text = timed.group("text").strip()
            start_ms = _parse_time(timed.group("bracket_time") or timed.group("plain_time"))
        else:
            text, start_ms = raw_line, None
        if out:
            previous = out[-1]
            out[-1] = Line(previous.speaker, previous.start_ms,
                            f"{previous.text} {text}".strip())
        else:
            out.append(Line(None, start_ms, text))
    return out, speakers


def segments_from_lines(lines, me: str | None) -> list[Segment]:
    segments = []
    for index, line in enumerate(lines):
        start = line.start_ms if line.start_ms is not None else index * 1000
        segments.append(Segment(index + 1, "me" if me and line.speaker == me else "others",
                                start, start, line.text))
    return segments


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def line_out(line: Line) -> dict:
    return asdict(line)
