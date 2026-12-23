"""Find phone numbers written as digits or as Russian and English number words.

Secret scanners and digit patterns do not see a number that is spelled out for a speech engine.
Results never contain the number itself, only its place, kind and length. Numbers reserved for
fiction (555-0100 to 555-0199) are allowed: use them in tests and samples.
"""
from __future__ import annotations

import re

MIN_SPOKEN_DIGITS = 7
MAX_DIGITS = 15

_UNITS: dict[str, int] = {}
for _digit, _forms in enumerate((
        "ноль нуль ноля нуля zero oh", "один одна одно одного one", "два две двух two",
        "три трех three", "четыре четырех four", "пять пяти five", "шесть шести six",
        "семь семи seven", "восемь восьми eight", "девять девяти nine")):
    _UNITS.update(dict.fromkeys(_forms.split(), _digit))


def _series(first: int, step: int, *lists: str) -> dict[str, int]:
    return {w: first + step * i for words in lists for i, w in enumerate(words.split())}


_TEENS = _series(
    10, 1,
    "десять одиннадцать двенадцать тринадцать четырнадцать пятнадцать шестнадцать семнадцать "
    "восемнадцать девятнадцать",
    "ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen")
_TENS = _series(
    20, 10,
    "двадцать тридцать сорок пятьдесят шестьдесят семьдесят восемьдесят девяносто",
    "twenty thirty forty fifty sixty seventy eighty ninety")
_HUNDREDS = _series(
    100, 100, "сто двести триста четыреста пятьсот шестьсот семьсот восемьсот девятьсот")
_REPEAT = {"double": 2, "triple": 3, "дважды": 2, "трижды": 3}
_WORDS = {*_UNITS, *_TEENS, *_TENS, *_HUNDREDS, *_REPEAT, "hundred"}

_TOKEN = re.compile(r"[^\W\d_]+|\d+")
_SPOKEN_GAP = re.compile(r"""[\s,.;:/()+"'`\-\u2010-\u2015]{0,12}""")
_DIGIT_PHONES = (
    # international: + and 10 to 15 digits
    re.compile(r"(?<![\w+])\+\d(?:[ \t\u00a0().\-\u2010-\u2015]{0,2}\d){9,14}(?!\w)"),
    # North American: the area code and the exchange never start with 0 or 1
    re.compile(r"(?<![\w.+\-/=])(?:1[ .\-]?)?\(?[2-9]\d{2}\)?[ .\-\u00a0\u2010-\u2015]{0,2}[2-9]\d{2}"
               r"[ .\-\u00a0\u2010-\u2015]?\d{4}(?![\w\-/]|\.\d)"),
    # Russian domestic: 8 and 10 digits, written with separators
    re.compile(r"(?<![\w.+\-/])8[ (\-]{1,2}\d{3}[ )\-]{1,2}\d{3}[ \-]?\d{2}[ \-]?\d{2}(?!\w)"),
)


def _is_reserved(digits: str) -> bool:
    """555-01xx, with or without an area code and a country code."""
    return len(digits) in (7, 10, 11) and digits[-7:-2] == "55501"


def _dialled(words: list[str]) -> str:
    """The digits a run of number words stands for: 'двести два, сорок пять' -> '20245'."""
    out: list[str] = []
    repeat = 1
    room = 0  # how many trailing zeros of the last group the next word may still fill
    for word in words:
        if word in _REPEAT:
            repeat, room = _REPEAT[word], 0
            continue
        if word == "hundred":
            if out and len(out[-1]) == 1:
                out[-1] += "00"
                room = 2
            continue
        if word in _HUNDREDS:
            value, next_room = str(_HUNDREDS[word]), 2
        elif word in _TENS:
            value, next_room = str(_TENS[word]), 1
        elif word in _TEENS:
            value, next_room = str(_TEENS[word]), 0
        elif word in _UNITS:
            value, next_room = str(_UNITS[word]), 0
        else:
            value, next_room = word, 0  # a group written in digits inside the run
        if value != "0" and not word.isdigit() and len(value) <= room:
            out[-1] = out[-1][:-len(value)] + value
        else:
            out.extend([value] * repeat)
        repeat, room = 1, next_room
    return "".join(out)


def _is_counting(words: list[str]) -> bool:
    """One, two, three (up or down) is an exercise or a list, not a phone number."""
    values = [{**_UNITS, **_TEENS}.get(w) for w in words]
    if None in values:
        return False
    return {b - a for a, b in zip(values, values[1:])} in ({1}, {-1})


def find_phones(text: str) -> list[tuple[int, str, int]]:
    """(offset, kind, number of digits) for every phone number in the text."""
    found: list[tuple[int, str, int]] = []
    for rx in _DIGIT_PHONES:
        for m in rx.finditer(text):
            digits = re.sub(r"\D", "", m.group(0))
            if not _is_reserved(digits) and all(abs(m.start() - f[0]) > 3 for f in found):
                found.append((m.start(), "digits", len(digits)))

    run: list[tuple[int, str]] = []

    def close_run() -> None:
        words = [w for _, w in run]
        if sum(w in _WORDS for w in words) >= 3 and not _is_counting(words):
            digits = _dialled(words)
            if MIN_SPOKEN_DIGITS <= len(digits) <= MAX_DIGITS and not _is_reserved(digits):
                found.append((run[0][0], "number words", len(digits)))
        run.clear()

    end = 0
    for m in _TOKEN.finditer(text):
        word = m.group(0).lower().replace("ё", "е")
        # a group of digits may be part of the run; single digits are ordinary code and prose
        is_number = word in _WORDS or (word.isdigit() and 2 <= len(word) <= 4)
        if run and not (is_number and _SPOKEN_GAP.fullmatch(text, end, m.start())):
            close_run()
        if is_number:
            run.append((m.start(), word))
        end = m.end()
    close_run()
    return sorted(found)
