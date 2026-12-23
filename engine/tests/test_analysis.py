import json

from fastapi.testclient import TestClient

from melori_engine.app import create_app
from melori_engine.config import Settings
from melori_engine.practice.analysis import PROMPTS, SCHEMAS


TOKEN = "t" * 32
SEGMENTS = [
    {"i": 1, "source": "others", "start_ms": 0, "end_ms": 1, "text": "Анна рассказала о плане."},
    {"i": 2, "source": "me", "start_ms": 1, "end_ms": 2, "text": "Запишем следующий шаг."},
]


class Recorder:
    def __init__(self, replies):
        self.replies = list(replies)
        self.calls = []

    def complete(self, messages, response_format=None):
        self.calls.append((messages, response_format))
        return self.replies.pop(0)


def make(tmp_path, recorder):
    settings = Settings(token=TOKEN, port=0, data_dir=tmp_path / "data",
                        llm_base_url="http://127.0.0.1:1/v1", llm_model="local",
                        corpus_dir=None, embed_model=None, names_key=None)
    client = TestClient(create_app(settings, llm=recorder))
    client.headers.update({"X-Melori-Token": TOKEN})
    return client


def setup_client(client, permissions=("transcript", "council")):
    cid = client.post("/api/clients", json={
        "alias": "Анна", "permissions": list(permissions), "consent_date": "2026-09-27"
    }).json()["id"]
    sid = client.post(f"/api/clients/{cid}/sessions", json={"meeting_type": "session"}).json()["id"]
    return cid, sid


def test_prompts_and_schemas_are_the_rust_contract():
    assert PROMPTS["business"] == (
        "You analyze a meeting transcript labeled by speaker side (me / others). "
        "Produce a concise business meeting brief STRICTLY from what was said — do not invent facts. "
        "Reply ONLY with JSON matching the provided schema. Write in the same language as the transcript."
    )
    assert PROMPTS["session"].startswith("You are documenting a practitioner session")
    assert SCHEMAS["business"]["required"] == ["summary", "key_points", "action_items", "open_questions"]
    assert SCHEMAS["session"]["required"] == ["subjective", "objective", "assessment", "plan"]


def test_analysis_fenced_json_and_language(tmp_path):
    recorder = Recorder(['```json\n{"summary":"итог","key_points":[],"action_items":[],"open_questions":[]}\n```'])
    client = make(tmp_path, recorder)
    with client:
        cid, sid = setup_client(client)
        response = client.post(f"/api/clients/{cid}/sessions/{sid}/analysis",
                               json={"mode": "business", "segments": SEGMENTS})
    assert response.status_code == 200, response.text
    assert response.json() == {"fields": {"summary": "итог", "key_points": [], "action_items": [], "open_questions": []}}
    messages, response_format = recorder.calls[0]
    assert "Write every field in Russian" in messages[0]["content"]
    assert "me: Запишем" in messages[1]["content"]
    assert response_format["json_schema"]["schema"] == SCHEMAS["business"]


def test_empty_response_retries_three_times_and_returns_502(tmp_path):
    recorder = Recorder(["", "", ""])
    client = make(tmp_path, recorder)
    with client:
        cid, sid = setup_client(client)
        response = client.post(f"/api/clients/{cid}/sessions/{sid}/analysis",
                               json={"mode": "session", "segments": SEGMENTS})
    assert response.status_code == 502
    assert len(recorder.calls) == 3


def test_analysis_needs_council_before_calling_model(tmp_path):
    recorder = Recorder([json.dumps({})])
    client = make(tmp_path, recorder)
    with client:
        cid, sid = setup_client(client, ("transcript",))
        response = client.post(f"/api/clients/{cid}/sessions/{sid}/analysis",
                               json={"mode": "business", "segments": SEGMENTS})
    assert response.status_code == 403
    assert recorder.calls == []
