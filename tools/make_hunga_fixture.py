"""Freeze Van Eaton et al. Hunga detections/counts and same-bin stereo outlines."""
from collections import Counter
from datetime import datetime, timedelta
import hashlib
from math import cos, radians, floor, isfinite
from pathlib import Path
import struct
import sys
import xml.etree.ElementTree as ET
from zipfile import ZipFile
import zlib

import openpyxl
import shapefile

START = datetime(2022, 1, 15, 4, 10)
BINS = 132
STEP = 300
GRID = 50
KM = 20
HALF = GRID * KM / 2
ORIGIN_LAT, ORIGIN_LON = -20.5532, -175.3841
R = 6371.0088
HASHES = [
    "f9fc4bc00e639625440d446230a379873af13bafdb6769d28f3b7e4422cf1205",
    "04da4e993767687668130d3f976e681d0d4d68e689074a0fe7ced32617c205a6",
    "e547d749445eaa0964aba76738090ec88f5e63c4585122170f98c67a7ea922dc",
]


def verified(path, digest):
    assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, path


def local(lon, lat):
    assert abs(lat) < 90 and abs(lon) <= 180, (lon, lat)
    delta = (lon - ORIGIN_LON + 180) % 360 - 180
    return R*radians(delta)*cos(radians(ORIGIN_LAT)), R*radians(lat-ORIGIN_LAT)


def basin_index(t):
    if not isinstance(t, datetime):
        return None
    n = floor((t - START).total_seconds() / STEP)
    return n if 0 <= n < BINS else None


def xy(lon, lat):
    e, n = local(lon, lat)
    x, y = floor((e + HALF) / KM), floor((HALF - n) / KM)
    return y * GRID + x if 0 <= x < GRID and 0 <= y < GRID else None


def kmz_extract(source):
    ns = {"k": "http://www.opengis.net/kml/2.2"}
    shapes = {}
    with ZipFile(source) as z:
        root = ET.fromstring(z.read("doc.kml"))
    for p in root.findall(".//k:Placemark", ns):
        hm = p.findtext("k:name", namespaces=ns)
        assert len(hm) == 4 and hm.isdigit()
        dt = START.replace(hour=int(hm[:2]), minute=int(hm[2:]))
        i = basin_index(dt)
        assert i is not None and i not in shapes
        c = p.find(".//k:Polygon/k:outerBoundaryIs/k:LinearRing/k:coordinates", ns)
        pts = [local(*map(float, x.split(",")[:2])) for x in c.text.split()]
        assert pts[0] == pts[-1]
        assert max(max(abs(x), abs(y)) for x,y in pts) < HALF
        shapes[i] = (hm, pts)
    assert len(shapes) == 18
    return shapes


def land_extract(source):
    # Shapefile index uses geographic degrees; restrict to the displayed rectangle.
    with ZipFile(source) as z:
        from io import BytesIO
        s = shapefile.Reader(shp=BytesIO(z.read("ne_10m_land.shp")))
        rings=[]
        for geom in s.iterShapes(bbox=[-180.,-25.06,-170.55,-16.03]):
            for i,j in zip(geom.parts,list(geom.parts[1:])+[len(geom.points)]):
                pts=[local(*xy) for xy in geom.points[i:j]]
                if pts and all(abs(x)<=HALF and abs(y)<=HALF for x,y in pts):
                    rings.append(pts)
        return rings


def write_rings(out, rings):
    for label, ring in rings:
        out.write(label + "," + " ".join(f"{x:.3f}:{y:.3f}" for x,y in ring) + "\n")


def extract(book, kmz, land, output):
    for path,digest in zip((book,kmz,land),HASHES):
        verified(path,digest)
    w=openpyxl.load_workbook(book,read_only=True,data_only=True)
    names=["1. Ground-based flashes","2. Ground-based rates","3. Optical GLM flashes & rates","4. Volcanic plume dimensions"]
    assert w.sheetnames==names
    grids=[[Counter(),Counter()] for _ in range(BINS)]
    outside=[Counter(),Counter()]
    columns=Counter()
    for row in w[names[0]].iter_rows(min_row=2,values_only=True):
        ts=row[1]
        if not isinstance(ts,str) or not ts.startswith("2022-01-15"):
            continue
        i=basin_index(datetime.fromisoformat(ts.rstrip("Z")))
        if i is None:
            continue
        a,b=row[5:7]
        assert a is not None and b is not None and (abs(a)>90) != (abs(b)>90)
        columns[abs(a)>90]+=1
        lon,lat=(a,b) if abs(a)>90 else (b,a)
        cell=xy(lon,lat)
        if cell is None: outside[0][i]+=1
        else: grids[i][0][cell]+=1

    gr={}
    for dt,_,total,*_ in w[names[1]].iter_rows(min_row=2,values_only=True):
        if basin_index(dt) is not None:
            k=round((dt-START).total_seconds()/60)
            assert k not in gr and isinstance(total,int) and total>=0
            gr[k]=total

    opt={}
    for dt,lat,lon,energy,area,dist,rate_time,value in w[names[2]].iter_rows(min_row=2,values_only=True):
        i=basin_index(dt)
        if i is not None:
            cell=xy(lon,lat)
            if cell is None: outside[1][i]+=1
            else: grids[i][1][cell]+=1
        if isinstance(rate_time,datetime):
            k=round((rate_time-START).total_seconds()/60)
            if 0<=k<BINS*5:
                assert k not in opt and (value is None or isinstance(value,int) and value>=0)
                opt[k]=value

    heights={}
    for dt,h,u,method,r,*_ in w[names[3]].iter_rows(min_row=2,values_only=True):
        i=basin_index(dt)
        if i is not None and isinstance(h,(int,float)) and isfinite(h):
            assert i not in heights
            sigma=f"{u:.2f}" if isinstance(u,(int,float)) else ""
            heights[i]=(dt.strftime("%H:%M"),f"{h:.2f}",sigma, "interp" if "interpolat" in method else "source")

    shapes=kmz_extract(kmz)
    coast=land_extract(land)
    assert coast
    assert len(gr)==len(opt)==BINS*5
    assert columns=={True:192166}
    assert not outside[0] and not outside[1]
    assert sum(sum(g[1].values()) for g in grids)==262
    output.mkdir(exist_ok=True,parents=True)
    data=bytearray()
    with (output/"counts.csv").open("w") as f:
        for i,(a,b) in enumerate(grids):
            vals=[sum(a.values()),sum(b.values())]
            values=[list(m.get(k) for k in range(i*5,i*5+5)) for m in [gr,opt]]
            reported=[str(sum(v)) if all(x is not None for x in v) else "" for v in values]
            h=heights.get(i,("","","",""))
            f.write(",".join(map(str,[i,*vals,*reported,outside[0][i],outside[1][i],*h,shapes[i][0] if i in shapes else ""]))+"\n")
            for x in (a,b):
                data.extend(struct.pack(f"<{GRID*GRID}H", *(x[k] for k in range(GRID*GRID))))
    (output/"grid.z").write_bytes(zlib.compress(data,9))
    with (output/"outlines.csv").open("w") as f:
        write_rings(f,[(str(i),p) for i,(_,p) in sorted(shapes.items())])
    with (output/"land.csv").open("w") as f:
        write_rings(f,[("land",p) for p in coast])
    print("ground coordinate order (lon first):",columns,"outside grid per sensor:",[sum(c.values()) for c in outside])
    print("point count all windows:",[sum(sum(g[i].values()) for g in grids) for i in range(2)])
    print("published rows:",len(gr),len(opt),"height rows",len(heights),"land rings",len(coast))


if __name__=="__main__":
    extract(*(Path(a) for a in sys.argv[1:]))
