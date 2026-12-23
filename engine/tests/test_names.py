import pytest
from melori_engine.practice import names as N


def test_encrypted_map_round_trip_and_fail_closed(tmp_path):
    path = tmp_path / "names.enc"
    entries = [N.NameEntry("Анна", "client", "⟦Клиент⟧", N.word_forms("Анна"), "confirmed")]
    key = b"k" * 32
    N.save(path, entries, key)
    assert N.load(path, key) == entries
    with pytest.raises(N.NamesUnavailable):
        N.load(path, b"x" * 32)
    path.write_bytes(path.read_bytes()[:-1] + b"x")
    with pytest.raises(N.NamesUnavailable):
        N.load(path, key)
    with pytest.raises(N.NamesUnavailable):
        N.load(path, None)
    assert N.load(tmp_path / "missing.enc", key) == []


def test_labels_and_client_are_stable():
    entries = N.ensure_client([], "Анна")
    assert entries[0].kind == "client" and entries[0].label == "⟦Клиент⟧"
    assert N.ensure_client(entries, "Анна") == entries
    assert N.next_label(entries, "person") == "⟦Человек-1⟧"
    assert N.next_label(entries, "place") == "⟦Место-1⟧"


def test_scan_finds_repeated_capitalized_names_but_not_sentence_start():
    found = N.scan(["Вчера Анна говорила с Борисом. Борис уехал в Тверь."], N.ensure_client([], "Анна"))
    assert {item.real for item in found} == {"Борис", "Тверь"}
    assert all(item.status == "candidate" for item in found)
