import subprocess
from pathlib import Path

import pytest

import prepublish_audit as pa
from phone_numbers import find_phones


def _git(repo: Path, *args: str) -> None:
    subprocess.run(["git", "-C", str(repo), *args], check=True, capture_output=True)


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    r = tmp_path / "r"
    r.mkdir()
    _git(r, "init", "-q")
    _git(r, "config", "user.email", "t@example.com")
    _git(r, "config", "user.name", "t")
    (r / "a.txt").write_text("hello\n", encoding="utf-8")
    _git(r, "add", "a.txt")
    _git(r, "commit", "-qm", "init")
    return r


def test_internal_leak_found_in_old_commit_even_if_deleted_now(repo: Path) -> None:
    # assembled at runtime so this file does not itself trip the audit it tests
    leak = "host node.example." + "ts" + ".net\n"
    (repo / "b.txt").write_text(leak, encoding="utf-8")
    _git(repo, "add", "b.txt"); _git(repo, "commit", "-qm", "leak")
    _git(repo, "rm", "-q", "b.txt"); _git(repo, "commit", "-qm", "remove")
    res = pa.check_internal_leaks(repo, [r"\.ts\.net\b"])
    assert res.status == "findings"
    assert all(f.endswith(": pattern 1, 7 characters") for f in res.findings)


def test_internal_leak_clean_twin(repo: Path) -> None:
    res = pa.check_internal_leaks(repo, [r"\.ts\.net\b"])
    assert res.status == "clean" and res.findings == []


def test_tracked_junk_flags_logs_dir(repo: Path) -> None:
    (repo / "logs").mkdir()
    (repo / "logs" / "desops.log").write_text("x\n", encoding="utf-8")
    _git(repo, "add", "logs/desops.log"); _git(repo, "commit", "-qm", "log")
    res = pa.check_tracked_junk(repo)
    assert res.status == "findings"
    assert "logs/desops.log" in res.findings


def test_tracked_junk_clean_twin(repo: Path) -> None:
    assert pa.check_tracked_junk(repo).status == "clean"


def test_missing_gitleaks_is_unavailable_not_clean(repo: Path, monkeypatch) -> None:
    monkeypatch.setattr(pa.shutil, "which", lambda name: None)
    res = pa.check_history_secrets(repo)
    assert res.status == "unavailable"


def test_exit_code_unavailable_blocks(monkeypatch, repo: Path) -> None:
    monkeypatch.setattr(pa, "run_all", lambda repo, patterns: [
        pa.CheckResult("x", "clean", []), pa.CheckResult("y", "unavailable", [])])
    assert pa.main(["--repo", str(repo)]) == 2


def test_local_patterns_file_is_merged(tmp_path: Path) -> None:
    shipped = tmp_path / "shipped.txt"
    local = tmp_path / "local.txt"
    shipped.write_text("# comment\n\\.ts\\.net\\b\n", encoding="utf-8")
    local.write_text("secret-host\n", encoding="utf-8")
    pats = pa.patterns_from([shipped, local, tmp_path / "missing.txt"])
    assert "secret-host" in pats and any("ts" in p for p in pats)


# --- phone numbers. The samples are assembled at runtime so that this file passes the audit it
# tests; area code 999 is not assigned to anyone. ---

RU = "ноль один два три четыре пять шесть семь восемь девять".split()
EN = "zero one two three four five six seven eight nine".split()
FAKE = "999" + "867" + "5399"
RESERVED = "202" + "555" + "0142"


def _say(digits: str, words: list[str], sep: str = " ") -> str:
    return sep.join(words[int(d)] for d in digits)


@pytest.mark.parametrize("text", [
    f"({FAKE[:3]}) {FAKE[3:6]}-{FAKE[6:]}",
    f"{FAKE[:3]}.{FAKE[3:6]}.{FAKE[6:]}",
    f"tel {FAKE}",
    f"+1 {FAKE[:3]} {FAKE[3:6]} {FAKE[6:]}",
    "+7 " + "999 " + "123-" + "45-67",
    "8 (" + "999) " + "123-" + "45-67",
])
def test_phone_in_digits_is_found(text: str) -> None:
    assert [kind for _, kind, _ in find_phones(text)] == ["digits"]


@pytest.mark.parametrize("text", [
    "Позвони: " + _say(FAKE, RU, "-") + " до обеда",
    "call " + _say(FAKE, EN) + " now",
    _say(FAKE[:5], EN) + "\n" + _say(FAKE[5:], EN),
    # grouped the way people dictate
    "девятьсот девяносто девять, " + "восемьсот шестьдесят семь, " + "пятьдесят три, девяносто девять",
    "nine hundred ninety nine, " + "eight hundred sixty seven, " + "fifty three, ninety nine",
    "triple nine " + _say(FAKE[3:], EN),
    "999 " + _say(FAKE[3:], RU),
])
def test_phone_in_number_words_is_found(text: str) -> None:
    assert [(kind, n) for _, kind, n in find_phones(text)] == [("number words", 10)]


@pytest.mark.parametrize("text", [
    f"{RESERVED[:3]}-{RESERVED[3:6]}-{RESERVED[6:]}",
    _say(RESERVED, RU, ", "),
    _say(RESERVED, EN),
    "раз два три четыре пять шесть семь восемь девять десять",
    " ".join(EN[1:]) + " ten",
    "все сорок два теста прошли, сто двадцать км/ч, 15% и 17:45",
    "две тысячи двадцать шестого года",
    'seg(0.0, 4.0, "one two three")',
    "sha 8f14e45fceea167a5a36dedd4bea2543, size 1624555275, 2026-12-22 10:15:30, v1.2.3",
])
def test_reserved_numbers_counting_and_plain_numbers_pass(text: str) -> None:
    assert find_phones(text) == []


def test_phone_check_reads_history_and_never_prints_the_number(repo: Path) -> None:
    spoken = _say(FAKE, RU, "-")
    (repo / "s.txt").write_text("a\nb\n" + spoken + "\n", encoding="utf-8")
    _git(repo, "add", "s.txt"); _git(repo, "commit", "-qm", "add")
    _git(repo, "rm", "-q", "s.txt"); _git(repo, "commit", "-qm", "remove")
    res = pa.check_phone_numbers(repo)
    assert res.status == "findings" and len(res.findings) == 1
    assert "s.txt:3: phone number, number words, 10 digits" in res.findings[0]
    assert spoken not in res.findings[0] and FAKE not in res.findings[0]


def test_phone_check_reads_commit_messages(repo: Path) -> None:
    (repo / "c.txt").write_text("x\n", encoding="utf-8")
    _git(repo, "add", "c.txt"); _git(repo, "commit", "-qm", "call " + _say(FAKE, EN))
    assert any("message:1" in f for f in pa.check_phone_numbers(repo).findings)


def test_phone_check_clean_twin(repo: Path) -> None:
    assert pa.check_phone_numbers(repo).status == "clean"


def test_phone_check_that_cannot_run_is_unavailable(tmp_path: Path) -> None:
    assert pa.check_phone_numbers(tmp_path / "absent").status == "unavailable"


def test_phone_check_is_part_of_the_audit(repo: Path, monkeypatch) -> None:
    monkeypatch.setattr(pa.shutil, "which", lambda name: None)
    assert "phone-numbers" in [r.name for r in pa.run_all(repo, [])]
