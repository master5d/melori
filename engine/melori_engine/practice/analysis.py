"""Structured Brief/SOAP analysis for the meeting copilot."""
from __future__ import annotations

import inspect
import json

from melori_engine.council.language import NAMES


PROMPTS = {
    "business": (
        "You analyze a meeting transcript labeled by speaker side (me / others). "
        "Produce a concise business meeting brief STRICTLY from what was said — do not invent facts. "
        "Reply ONLY with JSON matching the provided schema. Write in the same language as the transcript."
    ),
    "session": (
        "You are documenting a practitioner session from a transcript labeled by speaker side "
        "(me = practitioner, others = client). Produce a SOAP note (Subjective, Objective, "
        "Assessment, Plan) as DESCRIPTIVE documentation drawn ONLY from what was actually said — do not "
        "invent findings, diagnoses, or measurements that are not present. Reply ONLY with JSON matching "
        "the provided schema. Write in the same language as the transcript."
    ),
}

SCHEMAS = {
    "business": {
        "type": "object", "additionalProperties": False,
        "required": ["summary", "key_points", "action_items", "open_questions"],
        "properties": {
            "summary": {"type": "string"},
            "key_points": {"type": "array", "items": {"type": "string"}},
            "action_items": {"type": "array", "items": {"type": "string"}},
            "open_questions": {"type": "array", "items": {"type": "string"}},
        },
    },
    "session": {
        "type": "object", "additionalProperties": False,
        "required": ["subjective", "objective", "assessment", "plan"],
        "properties": {
            "subjective": {"type": "string"},
            "objective": {"type": "string"},
            "assessment": {"type": "string"},
            "plan": {"type": "string"},
        },
    },
}


class AnalysisFailed(ValueError):
    pass


def _complete(llm, messages, schema):
    response_format = {"type": "json_schema", "json_schema": {
        "name": "meeting_analysis", "strict": True, "schema": schema,
    }}
    try:
        supports_format = "response_format" in inspect.signature(llm.complete).parameters
    except (TypeError, ValueError):
        supports_format = False
    return (llm.complete(messages, response_format=response_format)
            if supports_format else llm.complete(messages))


def _parse(raw: str):
    try:
        return json.loads(raw)
    except (TypeError, ValueError, json.JSONDecodeError):
        start, end = str(raw).find("{"), str(raw).rfind("}")
        if start < 0 or end <= start:
            raise AnalysisFailed("invalid analysis response")
        try:
            return json.loads(str(raw)[start:end + 1])
        except json.JSONDecodeError as exc:
            raise AnalysisFailed("invalid analysis response") from exc


def run(llm, mode: str, segments: list[dict], language: str) -> dict:
    if mode not in PROMPTS:
        raise AnalysisFailed("unknown analysis mode")
    transcript = "\n".join(f"{segment['source']}: {segment['text']}" for segment in segments)
    language_name = NAMES.get(language, "English")
    messages = [
        {"role": "system", "content": f"{PROMPTS[mode]}\n\nWrite every field in {language_name}."},
        {"role": "user", "content": transcript},
    ]
    required = SCHEMAS[mode]["required"]
    last_error = AnalysisFailed("empty analysis response")
    for _ in range(3):
        raw = _complete(llm, messages, SCHEMAS[mode])
        if not raw or not str(raw).strip():
            continue
        try:
            value = _parse(raw)
            if not isinstance(value, dict) or any(key not in value for key in required):
                raise AnalysisFailed("analysis fields do not match schema")
            if any(not isinstance(value[key], str) for key in required if mode == "session"):
                raise AnalysisFailed("analysis fields do not match schema")
            if mode == "business" and (
                not isinstance(value["summary"], str)
                or any(not isinstance(value[key], list) or any(not isinstance(item, str) for item in value[key])
                       for key in ("key_points", "action_items", "open_questions"))
            ):
                raise AnalysisFailed("analysis fields do not match schema")
            return {key: value[key] for key in required}
        except AnalysisFailed as exc:
            last_error = exc
    raise last_error
