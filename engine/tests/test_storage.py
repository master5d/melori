from pathlib import Path

import pytest

from melori_engine import storage


def test_probe_empty_writable_dir(tmp_path):
    r = storage.probe(tmp_path)
    assert r["writable"] is True and r["free_bytes"] > 0
    assert r["melori_clients"] is None
    assert r["encryption"] in ("on", "off", "unknown")
    assert list(tmp_path.iterdir()) == []


def test_probe_counts_existing_clients(tmp_path):
    for cid in ("anna", "boris"):
        (tmp_path / "clients" / cid).mkdir(parents=True)
    (tmp_path / "clients" / "readme.txt").write_text("x", encoding="utf-8")
    assert storage.probe(tmp_path)["melori_clients"] == 2


def test_probe_missing_dir_checks_the_parent(tmp_path):
    r = storage.probe(tmp_path / "not" / "yet")
    assert r["writable"] is True and r["melori_clients"] is None


def test_probe_file_path_is_not_writable(tmp_path):
    f = tmp_path / "file.txt"
    f.write_text("x", encoding="utf-8")
    assert storage.probe(f)["writable"] is False


@pytest.mark.parametrize("path, expected", [
    (r"C:\Profiles\u\OneDrive\melori", "onedrive"),
    (r"C:\Profiles\u\OneDrive - Clinic LLC\melori", "onedrive"),
    ("/Users/u/Dropbox/melori", "dropbox"),
    ("/Users/u/Google Drive/melori", "google-drive"),
    (r"G:\My Drive\melori", "google-drive"),
    (r"C:\Profiles\u\iCloudDrive\melori", "icloud"),
    ("/Users/u/Library/Mobile Documents/com~apple~CloudDocs/melori", "icloud"),
    (r"D:\Data\melori", None),
    ("/Users/u/Documents/dropboxes-old/melori", None),
])
def test_cloud_provider_by_path(path, expected):
    assert storage.cloud_provider(Path(path), env={}) == expected


def test_cloud_provider_by_onedrive_env(tmp_path):
    root = tmp_path / "Corp Sync"
    assert storage.cloud_provider(root / "melori", env={"OneDriveCommercial": str(root)}) == "onedrive"
    assert storage.cloud_provider(tmp_path / "other", env={"OneDrive": str(root)}) is None
