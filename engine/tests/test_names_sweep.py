"""Every engine route that reaches a model, against a recording CLOUD model: no real name may leave.
Without the name-map key every such route refuses (503) and the model is never called."""
import json
import os

import pytest
from fastapi.testclient import TestClient

from melori_engine.app import create_app
from melori_engine.config import Settings

TOKEN = "t" * 32
CLOUD = "http://api.example.com/v1"  # not loopback: is_local_url() is False
REAL_FORMS = ("Анна", "Анны", "Анне", "Борис", "Бориса", "Борисом", "Тверь", "Твери")


class Recorder:
    """Cloud chat model + embedder in one: records everything it is sent."""

    def __init__(self):
        self.sent: list[str] = []
        self.reply = "⟦Клиент⟧ и ⟦Человек-1⟧ обсуждали поездку в ⟦Место-1⟧."

    def complete(self, messages, response_format=None):
        self.sent.extend(str(m.get("content", "")) for m in messages)
        if response_format is not None or any("JSON" in str(m.get("content", "")) for m in messages):
            return json.dumps({"data": self.reply, "assessment": "a", "plan": "p",
                               "subject": "s", "body": self.reply}, ensure_ascii=False)
        return self.reply

    def embed(self, texts):
        self.sent.extend(texts)
        return [[0.1, 0.2, 0.3] for _ in texts]

    __call__ = embed


def leaked(sent):
    return sorted({form for text in sent for form in REAL_FORMS if form in text})


def make(tmp_path, key):
    settings = Settings(token=TOKEN, port=0, data_dir=tmp_path / "data", llm_base_url=CLOUD,
                        llm_model="cloud", corpus_dir=None, embed_model="embed", names_key=key)
    rec = Recorder()
    client = TestClient(create_app(settings, llm=rec, embed=rec))
    client.headers.update({"X-Melori-Token": TOKEN})
    return client, rec


SEGMENTS = [
    {"i": 1, "source": "others", "start_ms": 0, "end_ms": 3000,
     "text": "Анна рассказала, что Борис уехал в Тверь."},
    {"i": 2, "source": "me", "start_ms": 3000, "end_ms": 6000, "text": "Что Анне сказал Борис?"},
    {"i": 3, "source": "others", "start_ms": 6000, "end_ms": 9000,
     "text": "У Анны тревога, с Борисом они не говорят со времён Твери."},
]


def setup_client(c):
    cl = c.post("/api/clients", json={"alias": "Анна", "permissions": ["transcript", "council", "retain"],
                                      "consent_date": "2026-09-27"}).json()
    cid = cl["id"]
    s = c.post(f"/api/clients/{cid}/sessions", json={"meeting_type": "session"}).json()
    assert c.post(f"/api/clients/{cid}/sessions/{s['id']}/transcript",
                  json={"segments": SEGMENTS, "duration_ms": 9000}).status_code in (200, 204)
    return cid, s["id"]


def model_routes(c, cid, sid):
    """(name, response) for every route that calls the chat model or the embedder."""
    base = f"/api/clients/{cid}/sessions/{sid}"
    yield "notes", c.post(f"{base}/notes:generate", json={"template_id": "dap", "segments": SEGMENTS})
    yield "analysis-business", c.post(f"{base}/analysis", json={"mode": "business", "segments": SEGMENTS})
    yield "analysis-session", c.post(f"{base}/analysis", json={"mode": "session", "segments": SEGMENTS})
    yield "ask", c.post(f"{base}/asks", json={"question": "Что сказал Борис?", "segments": SEGMENTS,
                                              "elapsed_ms": 9000})
    yield "email", c.post(f"{base}/email:generate")
    yield "council", c.post("/api/psych-council/stream",
                            json={"situation": "Анна и Борис поссорились", "specialist_ids": ["cbt"],
                                  "client_id": cid, "session_id": sid})
    yield "chat", c.post(f"/api/clients/{cid}/chats", json={"question": "Как Анна ладит с Борисом?"})
    yield "search", c.get(f"/api/clients/{cid}/search", params={"q": "Борис", "mode": "meaning"})
    c.post(f"{base}/close", json={"note": ""})
    yield "recap", c.post(f"/api/clients/{cid}/recap")


def test_no_real_name_leaves_for_a_cloud_model(tmp_path):
    c, rec = make(tmp_path, os.urandom(32))
    with c:
        cid, sid = setup_client(c)
        # the practitioner confirms the people and places of this client's life
        r = c.put(f"/api/clients/{cid}/names", json={"entries": [
            {"real": "Анна", "kind": "client", "status": "confirmed"},
            {"real": "Борис", "kind": "person", "status": "confirmed"},
            {"real": "Тверь", "kind": "place", "status": "confirmed"},
        ]})
        assert r.status_code == 200, r.text
        seen = []
        for name, response in model_routes(c, cid, sid):
            # 502 = the fake model's reply did not parse for that route; the request still went out
            assert response.status_code in (200, 422, 502), (name, response.status_code, response.text[:200])
            seen.append(name)
            assert leaked(rec.sent) == [], (name, leaked(rec.sent))
        assert rec.sent, "the cloud model was never called — the sweep proves nothing"
        assert {"notes", "analysis-business", "analysis-session", "ask", "email", "council", "chat", "search", "recap"} <= set(seen)
        # the answer comes back with real names
        note = c.get(f"/api/clients/{cid}/sessions/{sid}/notes/1").json()
        assert "Анна" in json.dumps(note, ensure_ascii=False)


def test_without_the_key_every_model_route_refuses_and_nothing_is_sent(tmp_path):
    c, rec = make(tmp_path, None)
    with c:
        cid, sid = setup_client(c)
        for name, response in model_routes(c, cid, sid):
            if name == "recap" and response.status_code == 422:
                continue  # nothing to summarise: refused before any model call
            assert response.status_code == 503, (name, response.status_code, response.text[:200])
            assert response.json()["detail"] == "names_unavailable"
        assert rec.sent == []


def test_new_client_without_sessions_still_masks_the_client_name(tmp_path):
    c, rec = make(tmp_path, os.urandom(32))
    with c:
        cl = c.post("/api/clients", json={"alias": "Анна", "permissions": ["transcript", "council", "retain"],
                                          "consent_date": "2026-09-27"}).json()
        c.post("/api/psych-council/stream", json={"situation": "Анна переживает", "specialist_ids": ["cbt"],
                                                  "client_id": cl["id"]})
        assert rec.sent and leaked(rec.sent) == []


def test_cloud_council_without_a_client_is_refused(tmp_path):
    c, rec = make(tmp_path, os.urandom(32))
    with c:
        r = c.post("/api/psych-council/stream", json={"situation": "Анна переживает", "specialist_ids": ["cbt"]})
        assert r.status_code == 503
        assert rec.sent == []
