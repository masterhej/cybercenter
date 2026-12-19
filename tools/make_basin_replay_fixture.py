"""Build the dated NASA/USBR Lake Powell replay fixtures from local downloads."""
import argparse
import csv
from datetime import date, datetime, timedelta
from hashlib import sha256
from html.parser import HTMLParser
from pathlib import Path
import re

from PIL import Image

ROOT = "https://assets.science.nasa.gov/dynamicimage/assets/science/esd/eo/images/imagerecords/152000/152082/"
POOL_URL = (
    "https://www.usbr.gov/rsvrWater/table/HistoricTable.html?datatype=Daily+Data"
    "&elev=1928&endDate=21-Oct-2023&reservoirtype=Reservoir&siteID=919"
    "&siteName=LAKE+POWELL&startDate=22-Sep-2022&stor=1719"
)
IMAGES = (
    ("lakepowell_oli2_2022267_lrg", "2022-09-23", "7f135a055d1052d664f9f6a70a7bd691173d3f8eed107ab02f8631e6722c309e"),
    ("lakepowell_oli_2023293_lrg", "2023-10-20", "06385dfbbe3d77b25d1976192022c1249b49cf4e12bb7383466ebba80f3a1316"),
)
START, END = date(2022, 9, 23), date(2023, 10, 20)


class Table(HTMLParser):
    def __init__(self):
        super().__init__()
        self.cell = None
        self.row = []
        self.values = {}

    def handle_starttag(self, tag, attrs):
        if tag == "tr":
            self.row = []
        if tag == "td":
            self.cell = []

    def handle_data(self, data):
        if self.cell is not None:
            self.cell.append(data)

    def handle_endtag(self, tag):
        if tag == "td" and self.cell is not None:
            self.row.append("".join(self.cell).strip())
            self.cell = None
        if tag == "tr":
            self.save()

    def save(self):
        if not self.row or not re.fullmatch(r"\d\d-[A-Za-z]{3}-\d{4}", self.row[0]):
            return
        d = datetime.strptime(self.row[0], "%d-%b-%Y").date()
        if not START <= d <= END:
            return
        if len(self.row) != 3 or d in self.values:
            raise ValueError(f"unexpected or duplicate daily row: {self.row!r}")
        h, af = self.row[1:]
        if not (re.fullmatch(r"\d{4}\.\d{2}", h) and re.fullmatch(r"\d+", af)):
            raise ValueError(f"unexpected reading: {self.row!r}")
        self.values[d] = (h, af)


def series(src, output):
    table = Table()
    table.feed(src.read_text())
    if table.values.get(START) != ("3529.46", "5805107") or table.values.get(END) != ("3572.93", "8740787"):
        raise ValueError("source/date mismatch")
    with output.open("w", newline="") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(("date", "pool_ft", "storage_acre_ft"))
        for offset in range((END - START).days + 1):
            d = START + timedelta(days=offset)
            writer.writerow((d.isoformat(), *table.values.get(d, ("", ""))))


def run(src, out):
    out.mkdir(parents=True, exist_ok=True)
    series(src / "powell.html", out / "powell.csv")
    for name, day, digest in IMAGES:
        p = src / (name + ".jpg")
        if sha256(p.read_bytes()).hexdigest() != digest:
            raise ValueError(f"unexpected original: {name}")
        with Image.open(p) as photo:
            if photo.size != (1600, 1066):
                raise ValueError(f"unexpected dimension: {photo.size}")
            photo.convert("RGB").resize((720, 480), Image.Resampling.LANCZOS).save(
                out / (day + ".jpg"), quality=85, subsampling=0, optimize=True
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input_dir", type=Path)
    parser.add_argument("output_dir", type=Path)
    args = parser.parse_args()
    run(args.input_dir, args.output_dir)
