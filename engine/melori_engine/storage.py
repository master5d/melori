"""Is a folder fit to hold melori client data? Never raises; never logs paths."""
from __future__ import annotations

import os
import shutil
import uuid
from pathlib import Path, PureWindowsPath

from .diskcrypt import disk_encryption_status


def _existing_ancestor(path: Path) -> Path:
    current = path
    while not current.exists() and current != current.parent:
        current = current.parent
    return current


def probe(path: Path) -> dict:
    path = Path(path)
    base = _existing_ancestor(path)
    writable = False
    if base.is_dir():
        probe_file = base / f".melori-probe-{uuid.uuid4().hex}"
        try:
            probe_file.write_bytes(b"")
            writable = True
        except OSError:
            pass
        finally:
            try:
                probe_file.unlink()
            except OSError:
                pass
    try:
        free = shutil.disk_usage(base).free
    except OSError:
        free = 0
    clients_dir = path / "clients"
    try:
        clients = (sum(1 for child in clients_dir.iterdir() if child.is_dir())
                   if clients_dir.is_dir() else None)
    except OSError:
        clients = None
    return {
        "encryption": disk_encryption_status(base),
        "writable": writable,
        "free_bytes": int(free),
        "melori_clients": clients,
        "cloud": cloud_provider(path),
    }


_CLOUD_SEGMENTS = {
    "onedrive": "onedrive",
    "dropbox": "dropbox",
    "google drive": "google-drive",
    "my drive": "google-drive",
    "icloud drive": "icloud",
    "iclouddrive": "icloud",
    "com~apple~clouddocs": "icloud",
}


def cloud_provider(path: Path, env: dict | None = None) -> str | None:
    """Return the cloud provider for a whole path segment or configured OneDrive root."""
    env = os.environ if env is None else env
    raw = str(path)
    parts = (PureWindowsPath(raw).parts if "\\" in raw else Path(path).parts)
    for segment in (part.casefold() for part in parts):
        if segment in _CLOUD_SEGMENTS:
            return _CLOUD_SEGMENTS[segment]
        if segment.startswith("onedrive - "):
            return "onedrive"
    target = raw.casefold().rstrip("\\/")
    for key in ("OneDrive", "OneDriveCommercial", "OneDriveConsumer"):
        root = env.get(key)
        if not root:
            continue
        root_text = str(root).casefold().rstrip("\\/")
        if target == root_text or target.startswith(root_text + ("\\" if "\\" in target else "/")):
            return "onedrive"
    return None
