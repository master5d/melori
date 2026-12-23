from datetime import date, datetime
from io import BytesIO
import zipfile
import pytest
from melori_engine.practice import importer as I


def test_date_from_name_formats():
    assert I.date_from_name("Сессия 2024-03-14.docx") == "2024-03-14"
    assert I.date_from_name("14.03.2024 Анна.docx") == "2024-03-14"
    assert I.date_from_name("rec_20240314.m4a") == "2024-03-14"
    assert I.date_from_name("31.02.2024.docx") is None and I.date_from_name("notes.docx") is None


def test_pick_date_order_and_future():
    t = date(2026, 9, 30)
    assert I.pick_date("a.docx", "2024-03-14", None, "2025-01-01", t) == ("2024-03-14", "document")
    assert I.pick_date("2023-05-01 a.docx", "2024-03-14", None, "2025-01-01", t) == ("2023-05-01", "name")
    assert I.pick_date("a.docx", "2027-01-01", None, "2025-01-01", t) == ("2025-01-01", "mtime")


def test_speakers_and_single_colon_line_is_text():
    lines, speakers = I.parse_speakers(["Анна: мне плохо спится", "Я (01:05): давно?", "Анна: месяц", "Я: понятно",
                                        "Важно: обсудить сон", "и ещё дальше"])
    assert speakers == {"Анна": 2, "Я": 2}
    assert [line.speaker for line in lines] == ["Анна", "Я", "Анна", "Я"]
    assert lines[1].start_ms == 65_000 and lines[0].start_ms is None
    assert "Важно: обсудить сон" in lines[-1].text and "и ещё дальше" in lines[-1].text


def test_timestamped_forms_and_segments():
    lines, speakers = I.parse_speakers(["[00:01:02] Анна: привет", "00:01:03 Я: ответ", "Анна: ещё", "Я: да"])
    assert speakers == {"Анна": 2, "Я": 2}
    assert lines[0].start_ms == 62_000
    segments = I.segments_from_lines(lines, "Анна")
    assert segments[0].source == "me" and segments[1].source == "others"


def test_md_frontmatter():
    body = "---\nsource_name: \"a.docx\"\nsource_sha256: abc\nsource_created: 2024-03-14\nsource_mtime: 2025-01-01\nsource_kind: docx\nimages_skipped: 0\n---\n# a\n\nАнна: текст\n"
    lines, meta = I.read_md(body)
    assert meta["source_sha256"] == "abc" and meta["source_created"] == "2024-03-14" and "Анна: текст" in lines


def test_md_without_frontmatter():
    lines, meta = I.read_md("Анна: текст\n")
    assert meta == {} and lines == ["Анна: текст"]


def test_read_docx_keeps_soft_breaks_and_created_date():
    xml = ('<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
           '<w:body><w:p><w:r><w:t>Анна: первая</w:t></w:r><w:r><w:br/></w:r>'
           '<w:r><w:t>Я: вторая</w:t></w:r></w:p></w:body></w:document>')
    core = ('<cp:coreProperties xmlns:cp="http://purl.org/dc/elements/1.1/" '
            'xmlns:dcterms="http://purl.org/dc/terms/"><dcterms:created>2024-03-14T10:00:00Z</dcterms:created></cp:coreProperties>')
    data = BytesIO()
    with zipfile.ZipFile(data, "w") as archive:
        archive.writestr("word/document.xml", xml)
        archive.writestr("docProps/core.xml", core)
    assert I.read_docx(data.getvalue()) == (["Анна: первая", "Я: вторая"], "2024-03-14")


def test_read_docx_converts_timezone_aware_created_to_local_date():
    xml = ('<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'
           '<w:body><w:p><w:r><w:t>текст</w:t></w:r></w:p></w:body></w:document>')
    value = "2021-03-04T03:30:00Z"
    core = ('<cp:coreProperties xmlns:cp="http://purl.org/dc/elements/1.1/" '
            'xmlns:dcterms="http://purl.org/dc/terms/"><dcterms:created>'
            f'{value}</dcterms:created></cp:coreProperties>')
    data = BytesIO()
    with zipfile.ZipFile(data, "w") as archive:
        archive.writestr("word/document.xml", xml)
        archive.writestr("docProps/core.xml", core)
    expected = datetime.fromisoformat(value.replace("Z", "+00:00")).astimezone().date().isoformat()
    assert I.read_docx(data.getvalue())[1] == expected


def test_broken_docx_raises_import_format_error():
    with pytest.raises(I.ImportFormatError):
        I.read_docx(b"not a docx")
