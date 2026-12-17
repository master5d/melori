"""Local dictionary for flagging risk language in notes and transcripts."""
from __future__ import annotations

import re
from collections.abc import Iterable, Iterator

from melori_engine.practice.models import Segment


_PATTERNS = {
    "suicidal_ideation": (
        r"суицид\w*|самоубийств\w*|покончить\s+с\s+собой|убить\s+себя|не\s+хочу\s+жить|"
        r"свести\s+сч[её]ты\s+с\s+жизнью|лучше\s+бы\s+меня\s+не\s+было|самоповрежд\w*|"
        r"(?!suicide\s+note\b)suicid\w*|kill\s+myself|end\s+my\s+life|want\s+to\s+die|don['’]t\s+want\s+to\s+live|"
        r"better\s+off\s+dead|self[-‐‑]harm\w*|hurt\s+myself|cut\s+myself"
    ),
    "plan": (
        r"предсмертн\w*\s+записк\w*|выбрал\w*\s+способ|назначил\w*\s+дату|"
        r"suicide\s+note|a\s+plan\s+to\s+(?:kill|end|die)"
    ),
    "means": (
        r"накопил\w*\s+таблет\w*|оружи\w*|пистолет\w*|ружь\w*|вер[её]вк\w*|"
        r"stockpil\w*|saved\s+up\s+pills|gun\w*|rope|overdos\w*"
    ),
    "harm_to_others": (
        r"убью|убить\s+(?:его|её|ее|их)|причинить\s+вред\s+(?:ему|ей|им|другим)|"
        r"kill\s+(?:him|her|them)|hurt\s+(?:someone|him|her|them)"
    ),
    "psychosis": (
        r"слышу\s+голоса|голоса\s+(?:говорят|велят|приказывают)|за\s+мной\s+следят|"
        r"читают\s+мои\s+мысли|галлюцинац\w*|hear(?:ing)?\s+voices|voices\s+tell\s+me|"
        r"being\s+(?:watched|followed)|reading\s+my\s+mind|hallucinat\w*"
    ),
}
_DICTIONARY = {kind: re.compile(rf"\b(?:{pattern})\b", re.IGNORECASE)
               for kind, pattern in _PATTERNS.items()}


def _find(text: str) -> Iterator[tuple[str, str]]:
    matches = [(match.start(), match.group(), kind)
               for kind, pattern in _DICTIONARY.items() for match in pattern.finditer(text)]
    seen = set()
    for _, phrase, kind in sorted(matches, key=lambda item: item[0]):
        if (phrase, kind) not in seen:
            seen.add((phrase, kind))
            yield phrase, kind


def find_risk_phrases(fields: dict[str, str]) -> list[dict]:
    return [{"section": section, "phrase": phrase, "kind": kind}
            for section, text in fields.items() for phrase, kind in _find(text)]


def find_transcript_risks(segments: Iterable[Segment]) -> list[dict]:
    return [{"i": segment.i, "phrase": phrase, "kind": kind}
            for segment in segments if segment.source != "mark"
            for phrase, kind in _find(segment.text)]
