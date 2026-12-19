#!/usr/bin/env python3
"""Make a reproducible NOAA/NSIDC Sea Ice Index v4 replay; standard library only."""
import argparse
import csv
import datetime as dt
from decimal import Decimal
import hashlib
from pathlib import Path
from statistics import median
from struct import pack, unpack_from
import zlib

MAPS = (
    ("N",304,448,-3850000,5850000,3411,"7f3f3756a71f028ae5b51f8162b019354fb376fbdf0f27e0a868e2cf9c74884d"),
    ("S",316,332,-3950000,4350000,3412,"16cab95b2682f825814e689538ec6fdb37d2bccf499bf852ffa70e58cca68d98"),
)

SEPTEMBER = (
    ("20120916", "2666258bdf82b9dbd42f6518afe662edbb6e284cbae0a3fe0521255880d6ea0c", "b5259679ccea0a68996a34021dd40a853dda8ab0318e002746a56cc21b890f66"),
    ("20230916", "2335159a8d8f7b14e4ab97627e5a7f6f4008638d95d852710ce3ea50fa3e98bb", "23ad0fc2ac27b4b871f959d102a51d0f1b9577e813bfa6237bf6e377c5e42d9c"),
)

def pack_cases(inputs, out):
    for date, *digests in SEPTEMBER:
        for (hemi, *meta, _), digest in zip(MAPS, digests, strict=True):
            b = cells(inputs / f"{hemi}-{date}-v4.tif", *meta, digest)
            f = out / f"{hemi}-{date}.pice"
            f.write_bytes(b"PICE\x01" + zlib.compress(b, 9))
            print(f.name, len(f.read_bytes()), hashlib.sha256(f.read_bytes()).hexdigest())


def cells(path,w,h,ex,ey,epsg,sha):
    p=path.read_bytes()
    if hashlib.sha256(p).hexdigest()!=sha or p[:4]!=b"II*\x00":
        raise ValueError(f"unexpected input bytes: {path}")
    pos=unpack_from("<I",p,4)[0]
    n=unpack_from("<H",p,pos)[0]
    tags={}
    for i in range(n):
        at=pos+2+12*i
        k,t,count,ptr=unpack_from("<HHII",p,at)
        if k not in {256,257,258,259,262,273,277,278,279,339,33550,33922,34735}:
            continue
        typ,bytes_per={3:("H",2),4:("I",4),12:("d",8)}[t]
        if count*bytes_per<=4:
            ptr=at+8
        tags[k]=unpack_from(f"<{count}{typ}",p,ptr)
    assert tuple(tags[k][0] for k in (256,257,258,259,262,277,339))==(w,h,16,1,3,1,1)
    assert tags[33550][:2]==(25000.,25000.) and tags[33922][3:5]==(float(ex),float(ey))
    keys=tags[34735][4:]
    assert (3072,0,1,epsg) in tuple(keys[j:j+4] for j in range(0,len(keys),4))
    strips=list(zip(tags[273],tags[279],strict=True))
    rows=[]
    # Offsets are in logical strip order, not sorted by file position.
    for i,(ptr,length) in enumerate(strips):
        need=min(tags[278][0],h-i*tags[278][0])*w*2
        assert 0<need<=length and ptr+length<=len(p)
        rows.append(p[ptr:ptr+need])
    data=b"".join(rows)
    assert len(data)==w*h*2
    for i in range(0,len(data),2):
        v=unpack_from("<H",data,i)[0]
        assert 0<=v<=1000 or v in (2510,2530,2540,2550), v
    return pack("<HHiiH",w,h,ex,ey,epsg)+data

def extent(path):
    rows={}
    with path.open(encoding="ascii",newline="") as f:
        next(f); next(f)
        for line in f:
            year,m,d,area,missing,_=line.split(",",5)
            date=dt.date(int(year),int(m),int(d))
            if 1981<=date.year<=2010 or date.year in (2012,2023):
                assert date not in rows
                rows[date]=(Decimal(area),Decimal(missing))
    return rows

def climatology(rows,m,d):
    values=[]
    for year in range(1981,2011):
        try: day=dt.date(year,m,d)
        except ValueError: continue
        if day in rows and rows[day][1]==0 and rows[day][0]>=0:
            values.append(rows[day][0])
    if not values:
        return ("","","",0)
    values.sort()
    # Empirical nearest-rank 10th and 90th. No interpolation between absent days.
    q=lambda p: values[(len(values)*p+99)//100-1]
    return (f"{median(values):.4f}", f"{q(10):.3f}", f"{q(90):.3f}",len(values))

def pack_records(inputs,out):
    years=(2012,2023)
    tables=[extent(inputs/f"{h}-extent-v4.csv") for h in ("N","S")]
    with out.open("w",encoding="ascii",newline="") as f:
        writer=csv.writer(f,lineterminator="\n")
        columns=["extent_mkm2","missing_mkm2","median_mkm2","p10_mkm2","p90_mkm2","clim_n"]
        writer.writerow(["day"]+[f"{h}_{c}" for h in ("N","S") for c in columns])
        for year in years:
            date=dt.date(year,1,1)
            while date.year==year:
                data=[date.isoformat()]
                for table in tables:
                    obs=table.get(date)
                    data.extend(obs if obs is not None and obs[0]>=0 else ("",""))
                    data.extend(climatology(table,date.month,date.day))
                writer.writerow(data)
                date+=dt.timedelta(days=1)

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("inputs",type=Path)
    p.add_argument("out",type=Path)
    p.add_argument("--september-only", action="store_true")
    a=p.parse_args()
    if a.september_only:
        pack_cases(a.inputs, a.out)
        raise SystemExit(0)
    files=[]
    for hemi,*params in MAPS:
        b=cells(a.inputs/f"{hemi}-20230501-v4.tif",*params)
        out=a.out/f"{hemi}-20230501.pice"
        out.write_bytes(b"PICE\x01"+zlib.compress(b,9))
        files.append(out)
    series=a.out/"paired-extent.csv"
    pack_records(a.inputs,series)
    for out in (*files,series):
        print(out.name,len(out.read_bytes()),hashlib.sha256(out.read_bytes()).hexdigest())
