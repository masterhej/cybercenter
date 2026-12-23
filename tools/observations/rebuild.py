"""Build the observation archives from a checkout and verify the pinned edition."""

import argparse
import hashlib
import runpy
import shutil
from pathlib import Path

import io_data as files
import pack

BUILDERS = (
    "annual",
    "science",
    "hydro",
    "stations",
    "traffic",
    "geophysics",
    "ocean",
    "environment",
    "supplement",
    "lakes",
)
OUTPUTS = (
    "records.inc",
    "records.z",
    "economic.inc",
    "economic.z",
    "flags.z",
    "inputs.sha256",
)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument(
        "--write",
        action="store_true",
        help="Replace the checked-in edition after validation",
    )
    cli.add_argument(
        "--atlas",
        action="store_true",
        help="Rebuild the second atlas edition independently",
    )
    args = cli.parse_args()
    if not __debug__:
        cli.error("Archive validation requires Python assertions")
    published = files.FIXTURES / "observations"
    files.INPUTS.clear()
    files.EMITTED.clear()
    builders, outputs, groups, name, manifest = (
        BUILDERS,
        OUTPUTS,
        pack.sources,
        "records",
        "inputs.sha256",
    )
    if args.atlas:
        from atlas_books import BOOKS

        groups = BOOKS
        builders = (
            "indicators",
            "sky_sites",
            "signal_lab",
            "water_records",
            "benchmarks",
            "civic",
        )
        name, manifest = "atlas", "atlas-inputs.sha256"
        outputs = (
            "atlas.inc",
            "atlas.z",
            "cities.inc",
            "indicators.inc",
            "indicators.z",
            "indicators-flags.z",
            "world-series.md",
            manifest,
        )
    for builder in builders:
        runpy.run_path(
            str(Path(__file__).with_name(builder + ".py")), run_name="__main__"
        )
    pack.check_groups(files.EMITTED, groups)
    pack.pack(groups, name)
    with (files.OUT / manifest).open("w", encoding="utf-8", newline="\n") as out:
        for p in sorted(files.INPUTS):
            with p.open("rb") as src:
                digest = hashlib.file_digest(src, "sha256").hexdigest()
            print(digest, p.name, sep="  ", file=out)
    changed = []
    for name in outputs:
        generated = files.OUT / name
        checked = published / name
        if args.write:
            shutil.copyfile(generated, checked)
        elif not checked.exists() or generated.read_bytes() != checked.read_bytes():
            changed.append(name)
    if changed:
        raise SystemExit(
            "Rebuilt files differ in " + str(files.OUT) + ": " + ", ".join(changed)
        )
    print("Verified", len(files.INPUTS), "inputs and", len(outputs), "archive files")


if __name__ == "__main__":
    main()
