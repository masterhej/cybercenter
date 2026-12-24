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


def edition_spec(edition):
    if edition == "records":
        return BUILDERS, OUTPUTS, pack.sources, "records", "inputs.sha256"
    if edition == "atlas":
        from atlas_books import BOOKS

        return (
            (
                "indicators",
                "sky_sites",
                "signal_lab",
                "water_records",
                "benchmarks",
                "civic",
            ),
            (
                "atlas.inc",
                "atlas.z",
                "cities.inc",
                "indicators.inc",
                "indicators.z",
                "indicators-flags.z",
                "world-series.md",
                "atlas-inputs.sha256",
            ),
            BOOKS,
            "atlas",
            "atlas-inputs.sha256",
        )
    if edition == "horizon":
        from horizon_books import HORIZON

        return (
            ("climate_records", "society_records", "prices"),
            (
                "horizon.inc",
                "horizon.z",
                "prices.inc",
                "prices.z",
                "prices-flags.z",
                "horizon-series.md",
                "horizon-inputs.sha256",
            ),
            HORIZON,
            "horizon",
            "horizon-inputs.sha256",
        )
    raise ValueError(f"Unknown edition {edition!r}")


EDITIONS = ("records", "atlas", "horizon")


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
        help="Alias for --edition atlas",
    )
    cli.add_argument(
        "--edition",
        choices=EDITIONS,
        default=None,
        help="Observation edition to rebuild (default: records)",
    )
    args = cli.parse_args()
    if args.atlas and args.edition and args.edition != "atlas":
        cli.error("--atlas cannot be combined with a different --edition")
    edition = "atlas" if args.atlas else (args.edition or "records")
    if not __debug__:
        cli.error("Archive validation requires Python assertions")
    published = files.FIXTURES / "observations"
    files.INPUTS.clear()
    files.EMITTED.clear()
    builders, outputs, groups, name, manifest = edition_spec(edition)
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
    for output_name in outputs:
        generated = files.OUT / output_name
        checked = published / output_name
        if args.write:
            shutil.copyfile(generated, checked)
        elif not checked.exists() or generated.read_bytes() != checked.read_bytes():
            changed.append(output_name)
    if changed:
        raise SystemExit(
            "Rebuilt files differ in " + str(files.OUT) + ": " + ", ".join(changed)
        )
    print("Verified", len(files.INPUTS), "inputs and", len(outputs), "archive files")


if __name__ == "__main__":
    main()
