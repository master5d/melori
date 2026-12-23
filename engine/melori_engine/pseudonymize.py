from __future__ import annotations
import re
from melori_engine.practice.names import NameEntry
from melori_engine.practice.index import stem

SYSTEM_RULE = (
    "В тексте имена заменены метками вида ⟦…⟧. Не переводи и не меняй метки, не придумывай новых; пиши метку "
    "целиком там, где упоминаешь этого человека/место. Слово внутри метки не склоняй — вместо этого, если по-русски "
    "имя стоит не в именительном падеже, допиши падеж через двоеточие: ⟦Человек-1:род⟧, ⟦Клиент:дат⟧, "
    "⟦Место-1:вин⟧, ⟦Человек-2:тв⟧, ⟦Место-1:пр⟧ (им, род, дат, вин, тв, пр). "
    "Names are replaced with ⟦…⟧ labels; preserve labels exactly and do not invent new ones."
)

_CASES = {"им", "род", "дат", "вин", "тв", "пр"}
_VOWELS = "аеёиоуыэюя"
_HUSHING = "жшчщц"
# Names whose stem changes in declension (fleeting vowel / ё): base for oblique cases.
_STEM_EXCEPTIONS = {"Пётр": "Петр", "Павел": "Павл", "Лев": "Льв"}
# Feminine names in -ь (decline like «тетрадь»), with their oblique stem.
_FEMININE_SOFT = {"Любовь": "Любв", "Нинель": "Нинел", "Адель": "Адел"}


def _inflect_word(word: str, case: str, animate: bool) -> str:
    """One capitalised Russian name word in `case`. Rules of the regular declensions; unknown or
    indeclinable shapes (foreign names on -о/-и/-у/-е, Latin script) come back unchanged."""
    if case == "им" or not word or not re.match(r"^[А-ЯЁ][а-яё-]*$", word):
        return word
    low = word.lower()
    if low[-1] in "оиуеэюы":
        return word  # Сочи, Шоу, Дюма-like: indeclinable
    if word in _FEMININE_SOFT:
        base = _FEMININE_SOFT[word]
        return {"род": base + "и", "дат": base + "и", "вин": word, "тв": word + "ю", "пр": base + "и"}[case]
    if low.endswith(("ова", "ева", "ёва")) and len(low) > 5:  # Иванова, Сергеева
        return {"род": word[:-1] + "ой", "дат": word[:-1] + "ой", "вин": word[:-1] + "у",
                "тв": word[:-1] + "ой", "пр": word[:-1] + "ой"}[case]
    if low.endswith("ия"):  # Мария
        return word[:-1] + {"род": "и", "дат": "и", "вин": "ю", "тв": "ей", "пр": "и"}[case]
    if low.endswith("ья"):  # Илья, Наталья
        return word[:-1] + {"род": "и", "дат": "е", "вин": "ю", "тв": "ей", "пр": "е"}[case]
    if low.endswith("а"):  # Анна, Ольга, Маша, Москва
        stem_ = word[:-1]
        gen = "и" if stem_[-1].lower() in "гкхжшчщ" else "ы"
        instr = "ей" if stem_[-1].lower() in _HUSHING else "ой"
        return stem_ + {"род": gen, "дат": "е", "вин": "у", "тв": instr, "пр": "е"}[case]
    if low.endswith("я"):  # Таня, Дуня
        return word[:-1] + {"род": "и", "дат": "е", "вин": "ю", "тв": "ей", "пр": "е"}[case]
    if low.endswith("й"):  # Сергей, Андрей
        stem_ = word[:-1]
        acc = stem_ + "я" if animate else word
        return {"род": stem_ + "я", "дат": stem_ + "ю", "вин": acc, "тв": stem_ + "ем", "пр": stem_ + "е"}[case]
    if low.endswith("ь"):
        if not animate:  # Тверь, Пермь, Рязань — feminine places
            stem_ = word[:-1]
            return {"род": stem_ + "и", "дат": stem_ + "и", "вин": word, "тв": word + "ю", "пр": stem_ + "и"}[case]
        stem_ = word[:-1]  # Игорь
        return {"род": stem_ + "я", "дат": stem_ + "ю", "вин": stem_ + "я", "тв": stem_ + "ем", "пр": stem_ + "е"}[case]
    # consonant: Борис, Олег, Петрович, Иванов, Омск
    base = _STEM_EXCEPTIONS.get(word, word)
    instr = "ем" if base[-1].lower() in _HUSHING else "ом"
    if animate and low.endswith(("ов", "ев", "ёв")):
        instr = "ым"  # Ивановым
    acc = base + "а" if animate else word
    return {"род": base + "а", "дат": base + "у", "вин": acc, "тв": base + instr, "пр": base + "е"}[case]


def inflect(real: str, kind: str, case: str | None) -> str:
    """The real name in the case the model marked; no or unknown case → the name as stored."""
    if not case or case not in _CASES or case == "им":
        return real
    animate = kind in ("client", "person")
    return re.sub(r"[^\s-]+", lambda m: _inflect_word(m.group(0), case, animate), real)


_WORD = re.compile(r"[^\W\d_](?:[\w’'-]*[^\W_])?")
_TRAILING = re.compile(r"[аеёиоуыэюяьй]+$")
_FLEETING = re.compile(r"^(.*[бвгджзклмнпрстфхцчшщ])[оеё]([бвгджзклмнпрстфхцчшщ])$")
_PRIORITY = {"confirmed": 0, "candidate": 1}


def _keys(word: str) -> set[str]:
    """Case-insensitive keys a capitalised word is matched by: the search stem without trailing
    vowels/soft sign (Тверь·Твери·Тверью, Сергей·Сергея), plus the form without a fleeting vowel
    (Любовь·Любви). Short keys are left to exact matching — they would catch unrelated words."""
    norm = _TRAILING.sub("", stem(word).replace("ё", "е"))
    keys = {norm}
    fleeting = _FLEETING.match(norm)
    if fleeting:
        keys.add(fleeting.group(1) + fleeting.group(2))
    return {k for k in keys if len(k) >= 3}


def mask(text: str, entries: list[NameEntry]) -> str:
    """Replace every word form of the map's names with their labels. Only capitalised words are
    matched, so a name that is also a common word («вера в себя») stays; whole words only, so
    Иван does not swallow Иванов. Consecutive tokens of one name collapse into one label."""
    exact: dict[str, str] = {}
    keyed: dict[str, str] = {}
    active = sorted((e for e in entries if e.status != "ignored"),
                    key=lambda e: (e.kind != "client", _PRIORITY.get(e.status, 2), -len(e.real)))
    for entry in active:
        for source in [entry.real, *entry.forms]:
            for word in _WORD.findall(source):
                if not word[:1].isupper():
                    continue
                exact.setdefault(word, entry.label)
                for key in _keys(word):
                    keyed.setdefault(key, entry.label)

    def replace(match: re.Match) -> str:
        word = match.group(0)
        if not word[:1].isupper():
            return word
        if word in exact:
            return exact[word]
        for key in _keys(word):
            if key in keyed:
                return keyed[key]
        return word

    masked = _WORD.sub(replace, text)
    return re.sub(r"(⟦[^⟧]+⟧)(?:[  ]+\1)+", r"\1", masked)


def unmask(text: str, entries: list[NameEntry]) -> str:
    """Labels back to real names, declined to the case the model marked (⟦Человек-1:тв⟧ → Борисом).
    A label that is not in the map stays visible as ⟦?…⟧."""
    by_label = {e.label: e for e in entries}

    def restore(m: re.Match) -> str:
        entry = by_label.get(f"⟦{m.group('label')}⟧")
        if entry is None:
            return f"⟦?{m.group('label')}⟧"
        return inflect(entry.real, entry.kind, m.group("case"))

    return re.sub(r"⟦(?P<label>[^⟧:]+?)(?::(?P<case>[а-я]+))?⟧", restore, text)
