"""Pack paired measured Iowa Environmental Mesonet RAOB profiles for offline use."""

import argparse
import json
from pathlib import Path
import zlib

STATIONS = """
KUIL KOTX KSLE KMFR KOAK KREV KLKN KVEF KBOI KTFX
KRIW KGJT KABQ KEPZ KFGZ KABR KUNR KDDC KOUN KFWD
KDRT KCRP KBRO KGRB KAPX KDTX KBUF KMPX KOAX KDVN
KILX KSGF KLZK KLCH KLIX KMFL KJAX KTBW KKEY KIAD
KGSO KMHX KCHS KOKX KALB KGYX KCAR PANC PADQ TJSJ
MDSD
""".split()
FIELDS = ("pres", "hght", "tmpc", "dwpc", "drct", "sknt")


def read_cycle(source, day):
    path = source / f"202612{day}0000.json"
    profiles = {}
    for entry in json.loads(path.read_bytes())["profiles"]:
        code = entry["station"]
        if code not in STATIONS:
            continue
        assert code not in profiles
        assert entry["valid"] == f"2026-12-{day}T00:00:00Z"
        levels = [{name: row[name] for name in FIELDS} for row in entry["profile"]]
        assert sum(row["tmpc"] is not None for row in levels) >= 8
        profiles[code] = {"station": code, "valid": entry["valid"], "profile": levels}
    assert set(profiles) == set(STATIONS)
    return profiles


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("target", type=Path)
    args = parser.parse_args()
    reference = read_cycle(args.source, 20)
    active = read_cycle(args.source, 21)
    pairs = {sid: [active[sid], reference[sid]] for sid in STATIONS}
    raw = json.dumps(pairs, separators=(",", ":"), allow_nan=False).encode()
    args.target.mkdir(parents=True, exist_ok=True)
    (args.target / "december-2026.z").write_bytes(zlib.compress(raw, 9))


if __name__ == "__main__":
    main()
