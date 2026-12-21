"""Pack public domain Natural Earth geography for the Places locator.

Run from the project root. Supply a directory of the four original ZIPs
as the optional argument to rebuild offline. No Python or external files
are required by the application.
"""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from struct import iter_unpack, pack, unpack_from
import sys
from urllib.request import urlopen
from zipfile import ZipFile
import zlib

LAYERS = {
    "110m_land": ("4.1.0", "1926c621afd6ac67c3f36639bb1236134a48d82226dc675d3e3df53d02d2a3de"),
    "50m_land": ("4.1.0", "0b8e670cf80dce9cbebe2a193bc44ba5602758c22e1fa603980553646d7ff162"),
    "50m_rivers_lake_centerlines": ("5.0.0", "c607d9d7e7702827a7996fff6dc17b87a338c5ed3b52d12c402e0c9669cc7b56"),
    "50m_lakes": ("5.0.0", "f28d42c286d96b57a17aac2cbeb432f8c65532c20063495711fbc64e24666df3"),
}


def load(layer):
    scale = layer.split("_")[0]
    name = "ne_" + layer
    version, digest = LAYERS[layer]
    if len(sys.argv) > 1:
        source = (Path(sys.argv[1]) / (name + ".zip")).read_bytes()
    else:
        url = f"https://naturalearth.s3.amazonaws.com/{scale}_physical/{name}.zip"
        with urlopen(url, timeout=45) as response:
            source = response.read()
    if sha256(source).hexdigest() != digest:
        raise ValueError(f"{name} changed. Verify the release before updating the locator.")
    with ZipFile(BytesIO(source)) as data:
        assert data.read(name + ".VERSION.txt").strip().decode("ascii") == version
        return data.read(name + ".shp")


def paths(data):
    offset = 100
    while offset < len(data):
        _, words = unpack_from(">ii", data, offset)
        offset += 8
        shape = data[offset:offset + words * 2]
        offset += words * 2
        kind = unpack_from("<i", shape)[0]
        if kind == 0:
            continue
        assert kind in (3, 5)  # PolyLine or Polygon
        parts, count = unpack_from("<ii", shape, 36)
        starts = (*unpack_from(f"<{parts}i", shape, 44), count)
        points = list(iter_unpack("<dd", shape[44 + parts * 4:]))
        assert len(points) == count
        for start, end in zip(starts, starts[1:]):
            ring = points[start:end]
            if kind == 5:
                assert len(ring) >= 4 and ring[0] == ring[-1]
            yield [(round(lon * 100), round(lat * 100)) for lon, lat in ring]


def main():
    world = bytearray()
    for ring in paths(load("110m_land")):
        world.extend(pack("<H", len(ring)))
        for x, y in ring:
            world.extend(pack("<hh", x, y))
    Path("assets/locator-land.z").write_bytes(zlib.compress(world, 9))

    # Use signed deltas for the local layers. Each path is independent.
    local = bytearray()
    for layer in ("50m_land", "50m_rivers_lake_centerlines", "50m_lakes"):
        for ring in paths(load(layer)):
            deltas = bytearray()
            prev = None
            px, py = 0, 0
            for x, y in ring:
                assert -18000 <= x <= 18000 and -9000 <= y <= 9000
                if (x, y) != prev:
                    deltas.extend(pack("<hh", x - px, y - py))
                    prev = px, py = x, y
            if len(deltas) >= 8:
                local.extend(pack("<H", len(deltas) // 4))
                local.extend(deltas)
        local.extend(pack("<H", 0))
    Path("assets/locator-region.z").write_bytes(zlib.compress(local, 9))


if __name__ == "__main__":
    main()
