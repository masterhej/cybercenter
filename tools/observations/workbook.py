"""Extract published XLSX cell values without evaluating formulas."""

from xml.etree import ElementTree
from zipfile import ZipFile


def sheet(path, number):
    """Read the stored values and shared strings, preserving fractional values."""
    with ZipFile(path) as z:
        labels = [
            "".join(e.itertext())
            for e in ElementTree.fromstring(z.read("xl/sharedStrings.xml"))
        ]
        root = ElementTree.fromstring(z.read(f"xl/worksheets/sheet{number}.xml"))
    for r in root.findall(".//{*}row"):
        cells = {}
        for c in r.findall("{*}c"):
            v = c.findtext("{*}v")
            if v is not None:
                column = c.get("r").rstrip("0123456789")
                cells[column] = labels[int(v)] if c.get("t") == "s" else v
        if cells:
            yield cells
