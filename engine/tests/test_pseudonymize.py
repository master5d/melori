import pytest
from melori_engine.practice import names as N
from melori_engine import pseudonymize as P


def entry(real, kind, label, status="confirmed"):
    return N.NameEntry(real=real, kind=kind, label=label, forms=N.word_forms(real), status=status)


ENTRIES = [
    entry("Анна", "client", "⟦Клиент⟧"),
    entry("Борис", "person", "⟦Человек-1⟧"),
    entry("Тверь", "place", "⟦Место-1⟧", status="candidate"),
    entry("Роза", "person", "⟦Человек-2⟧", status="ignored"),
]


def test_mask_covers_word_forms_and_candidates():
    text = "Анна сказала, что у Анны с Борисом спор, они ездили в Тверь, а Роза молчит."
    masked = P.mask(text, ENTRIES)
    for real in ("Анна", "Анны", "Борисом", "Тверь"):
        assert real not in masked
    assert "⟦Клиент⟧" in masked and "⟦Человек-1⟧" in masked and "⟦Место-1⟧" in masked
    assert "Роза" in masked


def test_mask_whole_words_only():
    es = [entry("Иван", "person", "⟦Человек-1⟧"), entry("Ан", "person", "⟦Человек-2⟧")]
    masked = P.mask("Иванов и Анна пришли, Иван тоже.", es)
    assert "Иванов" in masked and "Анна" in masked
    assert masked.endswith("⟦Человек-1⟧ тоже.")


def test_common_word_names_need_capital_letter():
    es = [entry("Вера", "person", "⟦Человек-1⟧")]
    masked = P.mask("вера в себя растёт. Вера пришла позже.", es)
    assert masked.startswith("вера в себя")
    assert "⟦Человек-1⟧ пришла" in masked


def test_unmask_round_trip_and_punctuation():
    answer = 'Для «⟦Клиент⟧», как и для "⟦Человек-1⟧", поездка в ⟦Место-1⟧, важна.'
    restored = P.unmask(answer, ENTRIES)
    assert "Анна" in restored and "Борис" in restored and "Тверь" in restored
    assert "⟦" not in restored


def test_unknown_label_is_flagged_not_dropped():
    assert P.unmask("⟦Человек-9⟧ упомянут.", ENTRIES) == "⟦?Человек-9⟧ упомянут."


@pytest.mark.parametrize("real, kind, case, expected", [
    ("Анна", "client", "род", "Анны"), ("Анна", "client", "дат", "Анне"), ("Анна", "client", "вин", "Анну"),
    ("Анна", "client", "тв", "Анной"), ("Анна", "client", "пр", "Анне"),
    ("Ольга", "person", "род", "Ольги"), ("Маша", "person", "тв", "Машей"),
    ("Мария", "person", "род", "Марии"), ("Мария", "person", "вин", "Марию"), ("Мария", "person", "тв", "Марией"),
    ("Илья", "person", "род", "Ильи"), ("Илья", "person", "дат", "Илье"), ("Илья", "person", "тв", "Ильей"),
    ("Таня", "person", "вин", "Таню"),
    ("Борис", "person", "род", "Бориса"), ("Борис", "person", "вин", "Бориса"), ("Борис", "person", "тв", "Борисом"),
    ("Олег", "person", "дат", "Олегу"), ("Пётр", "person", "род", "Петра"), ("Павел", "person", "тв", "Павлом"),
    ("Лев", "person", "дат", "Льву"),
    ("Сергей", "person", "род", "Сергея"), ("Сергей", "person", "тв", "Сергеем"),
    ("Игорь", "person", "вин", "Игоря"), ("Игорь", "person", "тв", "Игорем"),
    ("Любовь", "person", "род", "Любви"), ("Любовь", "person", "тв", "Любовью"),
    ("Анна Петровна", "person", "дат", "Анне Петровне"),
    ("Сергей Петрович", "person", "тв", "Сергеем Петровичем"),
    ("Иван Иванов", "person", "тв", "Иваном Ивановым"), ("Мария Иванова", "person", "род", "Марии Ивановой"),
    ("Тверь", "place", "род", "Твери"), ("Тверь", "place", "вин", "Тверь"), ("Тверь", "place", "тв", "Тверью"),
    ("Москва", "place", "пр", "Москве"), ("Омск", "place", "вин", "Омск"), ("Омск", "place", "пр", "Омске"),
    ("Сочи", "place", "пр", "Сочи"), ("John", "person", "тв", "John"),
    ("Анна", "client", "им", "Анна"), ("Анна", "client", None, "Анна"), ("Анна", "client", "xx", "Анна"),
])
def test_inflect_regular_declensions(real, kind, case, expected):
    assert P.inflect(real, kind, case) == expected


def test_unmask_declines_by_the_case_the_model_marked():
    answer = "Обсудили ссору ⟦Клиент:род⟧ с ⟦Человек-1:тв⟧ после поездки в ⟦Место-1:вин⟧; ⟦Человек-1⟧ уехал."
    assert P.unmask(answer, ENTRIES) == "Обсудили ссору Анны с Борисом после поездки в Тверь; Борис уехал."


def test_unmask_keeps_unknown_labels_visible_even_with_a_case():
    assert P.unmask("⟦Человек-9:род⟧ здесь.", ENTRIES) == "⟦?Человек-9⟧ здесь."


def test_system_rule_asks_for_case_marks():
    assert ":тв" in P.SYSTEM_RULE and "им, род, дат, вин, тв, пр" in P.SYSTEM_RULE
