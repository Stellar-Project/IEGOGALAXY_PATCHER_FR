#!/usr/bin/env python3
"""Generate the official patch manifest from local ZIP archives."""

from __future__ import annotations

import argparse
import hashlib
import json
from datetime import datetime, timezone
from pathlib import Path


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bigbang", required=True, type=Path)
    parser.add_argument("--supernova", required=True, type=Path)
    parser.add_argument("--version", required=True)
    parser.add_argument("--base-url", required=True)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()

    entries = []
    for game, path in (("bigbang", args.bigbang), ("supernova", args.supernova)):
        if not path.is_file():
            raise SystemExit(f"Archive introuvable : {path}")
        entries.append(
            {
                "game": game,
                "version": args.version,
                "url": f"{args.base_url.rstrip('/')}/{path.name}",
                "size": path.stat().st_size,
                "sha256": sha256(path),
            }
        )

    manifest = {
        "schema_version": 1,
        "published_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "patches": entries,
    }
    args.output.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    main()
