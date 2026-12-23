"""Shared download cache and archive schema for the measurement viewers."""

import json
import subprocess
from pathlib import Path

CACHE = Path("target/atlas-dev/data")
FIXTURES = Path("src/providers/fixtures")
OUT = CACHE.parent / "rebuilt"
INPUTS = set()
EMITTED = set()


def remember(path):
    INPUTS.add(path)
    return path


def get(name, url):
    """Record the exact remote payload consumed by a measurement builder."""
    return remember(cached(name, url))


def cached(name, url, *, timeout=150):
    """Cache a download, including metadata or containers used to obtain inputs."""
    CACHE.mkdir(parents=True, exist_ok=True)
    p = CACHE / name
    if not p.is_file():
        print("Fetching", name, flush=True)
        tmp = p.with_suffix(p.suffix + ".part")
        subprocess.run(
            [
                "curl",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--retry",
                "2",
                "--max-time",
                str(timeout),
                "-fsSL",
                url,
                "-o",
                str(tmp),
            ],
            check=True,
        )
        tmp.replace(p)
    return p


def rec(
    code,
    name,
    region,
    credit,
    url,
    note,
    axis,
    x,
    labels,
    series,
    coords=None,
    **options,
):
    item = dict(
        id=code,
        name=name,
        region=region,
        credit=credit,
        url=url,
        note=note,
        axis=axis,
        x=list(x),
        labels=list(labels),
        series=[{"name": k, "unit": u, "values": list(rows)} for k, u, rows in series],
        **options,
    )
    if coords is not None:
        item.update(lat=float(coords[0]), lon=float(coords[1]))
    return item


def emit(key, rows):
    if key in EMITTED:
        raise ValueError(f"Multiple builders emitted {key}")
    out = CACHE.parent / "sets"
    out.mkdir(parents=True, exist_ok=True)
    rows = list(rows)
    if not rows:
        raise ValueError(key)
    (out / (key + ".json")).write_text(
        json.dumps(rows, allow_nan=False, ensure_ascii=False), encoding="utf-8"
    )
    EMITTED.add(key)
    print(
        key,
        len(rows),
        sum(len(s["values"]) for r in rows for s in r["series"]),
        flush=True,
    )
