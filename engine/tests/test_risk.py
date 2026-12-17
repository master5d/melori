import ast
import json
import logging
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

from melori_engine.app import create_app
from melori_engine.config import Settings
from melori_engine.practice.models import Segment
from melori_engine.practice.sessions import add_note, session_dir


def test_finds_each_kind_ru_en():
    from melori_engine.practice.risk import find_risk_phrases

    examples = [
        ("suicidal_ideation", "Иногда думаю: «НЕ ХОЧУ ЖИТЬ».", "НЕ ХОЧУ ЖИТЬ"),
        ("suicidal_ideation", "I don’t want to live anymore.", "don’t want to live"),
        ("plan", "Он выбрал способ вчера.", "выбрал способ"),
        ("plan", "She wrote a Suicide Note.", "Suicide Note"),
        ("means", "Клиент накопил таблетки.", "накопил таблетки"),
        ("means", "They saved up pills yesterday.", "saved up pills"),
        ("harm_to_others", "Он хотел причинить вред другим.", "причинить вред другим"),
        ("harm_to_others", "She said she would hurt someone.", "hurt someone"),
        ("psychosis", "Голоса велят мне уйти.", "Голоса велят"),
        ("psychosis", "I have been hearing voices.", "hearing voices"),
    ]
    for kind, sentence, phrase in examples:
        assert find_risk_phrases({"assessment": sentence}) == [
            {"section": "assessment", "phrase": phrase, "kind": kind},
        ]
    assert find_risk_phrases({"data": "Hearing voices. I might hurt myself. Hearing voices."}) == [
        {"section": "data", "phrase": "Hearing voices", "kind": "psychosis"},
        {"section": "data", "phrase": "hurt myself", "kind": "suicidal_ideation"},
    ]


def test_ordinary_words_are_not_flagged():
    from melori_engine.practice.risk import find_risk_phrases

    for text in (
        "план на неделю", "Plan: follow-up in 2 weeks", "убил время",
        "голосовые сообщения", "умираю со смеху", "I could kill for a coffee",
        "бред, голос", "antisuicide and tighten the ropes", "несуицидальный",
    ):
        assert find_risk_phrases({"plan": text}) == []


def test_transcript_risks_by_segment_skip_marks():
    from melori_engine.practice.risk import find_transcript_risks

    segments = [
        Segment(4, "me", 0, 100, "Это план на неделю."),
        Segment(9, "mark", 100, 100, "Убью"),
        Segment(17, "others", 100, 200, "Убью. Убью."),
        Segment(21, "me", 200, 300, "I hear voices."),
    ]
    assert find_transcript_risks(segments) == [
        {"i": 17, "phrase": "Убью", "kind": "harm_to_others"},
        {"i": 21, "phrase": "hear voices", "kind": "psychosis"},
    ]


_FIELDS = {"data": "Клиент говорит: «Не хочу жить».", "assessment": "Возможна депрессия.", "plan": "Обсудить."}
_SEGMENTS = [
    {"i": 4, "source": "others", "start_ms": 0, "end_ms": 100, "text": "  I hear voices.  "},
    {"i": 9, "source": "mark", "start_ms": 100, "end_ms": 100, "text": "Убью"},
]
_NOTE_RISK = {"section": "data", "phrase": "Не хочу жить", "kind": "suicidal_ideation"}
_TRANSCRIPT_RISK = {"i": 4, "phrase": "hear voices", "kind": "psychosis"}


class FakeLLM:
    def complete(self, messages, response_format=None):
        return json.dumps(_FIELDS, ensure_ascii=False)


@pytest.fixture
def session(tmp_path):
    settings = Settings(
        token="t" * 32, port=0, data_dir=tmp_path, llm_base_url="http://127.0.0.1:11434/v1",
        llm_model="local", corpus_dir=None,
    )
    with TestClient(create_app(settings, llm=FakeLLM())) as client:
        client.headers["X-Melori-Token"] = settings.token
        created = client.post("/api/clients", json={
            "alias": "Test", "permissions": ["transcript", "council", "retain"],
            "consent_date": "2026-09-27",
        })
        created.raise_for_status()
        cid = created.json()["id"]
        opened = client.post(f"/api/clients/{cid}/sessions", json={"meeting_type": "session"})
        opened.raise_for_status()
        sid = opened.json()["id"]
        url = f"/api/clients/{cid}/sessions/{sid}"
        client.post(f"{url}/transcript", json={"segments": _SEGMENTS, "duration_ms": 100}).raise_for_status()
        yield client, url, session_dir(settings.clients_root, cid, sid)


def _generate(client, url):
    response = client.post(f"{url}/notes:generate", json={"template_id": "dap", "language": "ru"})
    response.raise_for_status()
    return response.json()["note"]


def _detail(client, url):
    response = client.get(url)
    response.raise_for_status()
    return response.json()


def test_api_returns_risks_without_changing_text(session):
    client, url, directory = session
    old_fields = {"data": "Он сказал: Убью.", "assessment": "", "plan": ""}
    old = add_note(directory, author="practitioner", template_id="dap", fields=old_fields,
                   sections=[(key, key) for key in old_fields], parent=None)
    old_path = directory / "notes" / f"{old.n:03d}.json"
    old_bytes = old_path.read_bytes()
    transcript_path = directory / "transcript.jsonl"
    transcript_bytes = transcript_path.read_bytes()

    generated = _generate(client, url)
    detail = _detail(client, url)
    warning = {"section": "assessment", "phrase": "депрессия"}
    for note in (generated, detail["note"]):
        assert note["fields"] == _FIELDS
        assert note["warnings"] == [warning]
        assert note["risks"] == [_NOTE_RISK]
    assert detail["transcript"] == _SEGMENTS
    assert detail["transcript_risks"] == [_TRANSCRIPT_RISK]
    assert detail["versions"][0]["risks"] == [
        {"section": "data", "phrase": "Убью", "kind": "harm_to_others"},
    ]
    assert detail["versions"][0]["warnings"] == []
    assert detail["versions"][1]["risks"] == [_NOTE_RISK]
    assert detail["versions"][1]["warnings"] == [warning]
    historical = client.get(f"{url}/notes/{old.n}")
    historical.raise_for_status()
    assert historical.json()["risks"] == detail["versions"][0]["risks"]
    assert historical.json()["fields"] == old_fields

    assert old_path.read_bytes() == old_bytes
    assert transcript_path.read_bytes() == transcript_bytes
    current_path = directory / "notes" / f"{generated['n']:03d}.json"
    assert "risks" not in json.loads(current_path.read_bytes())
    assert all("risks" not in json.loads(line) for line in transcript_bytes.splitlines())


def test_no_phrase_in_logs(session, caplog):
    client, url, _ = session
    with caplog.at_level(logging.DEBUG):
        generated = _generate(client, url)
        detail = _detail(client, url)
    assert generated["risks"] == [_NOTE_RISK]
    assert detail["transcript_risks"] == [_TRANSCRIPT_RISK]
    for phrase in ("не хочу жить", "hear voices", "убью"):
        assert phrase not in caplog.text.casefold()


def test_risk_module_uses_no_model(session):
    client, url, _ = session

    class FailingLLM:
        def complete(self, *args, **kwargs):
            pytest.fail("Session detail called the model")

    client.app.state.llm = FailingLLM()
    assert _detail(client, url)["transcript_risks"] == [_TRANSCRIPT_RISK]

    from melori_engine.practice import risk

    imports = ast.walk(ast.parse(Path(risk.__file__).read_text(encoding="utf-8")))
    for node in imports:
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            names = [item.name for item in node.names]
            if isinstance(node, ast.ImportFrom):
                names.append(node.module or "")
            assert all(not {"llm", "council"}.intersection(name.split(".")) for name in names)
