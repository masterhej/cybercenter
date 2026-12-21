#!/usr/bin/env python3
"""Freeze GFZ GravIS chart payloads and triangulate the three original basin outlines."""
import csv
import datetime as dt
import json
import math
from pathlib import Path
import sys

SRC = Path(sys.argv[1])
DEST = Path(sys.argv[2])
LABELS = [('Amazonas','Amazonas'), ('Mississippi','Mississippi River'), ('Murray','Murray')]


def cross(a, b, c):
    return (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])


def mesh(ring):
    assert ring[0] == ring[-1]
    ring = list(dict.fromkeys(tuple(p) for p in ring[:-1]))
    area = sum(cross((0,0), a, b) for a, b in zip(ring, ring[1:]+ring[:1]))
    if area < 0:
        ring.reverse()
    slots = list(range(len(ring)))
    tris = []
    while len(slots) > 3:
        for j, i in enumerate(slots):
            a, b, c = (slots[j-1], i, slots[(j+1)%len(slots)])
            A, B, C = ring[a], ring[b], ring[c]
            if cross(A,B,C) <= 1e-10:
                continue
            if any(min(cross(A,B,ring[k]),cross(B,C,ring[k]),cross(C,A,ring[k])) >= -1e-10
                   for k in slots if k not in (a,b,c)):
                continue
            tris.append((a,b,c))
            slots.pop(j)
            break
        else:
            raise ValueError("not a simple polygon")
    tris.append(tuple(slots))
    assert math.isclose(sum(cross(*(ring[i] for i in t)) for t in tris), abs(area), rel_tol=1e-9)
    midlat = sum(y for x,y in ring) / len(ring)
    dx = math.cos(math.radians(midlat))
    ring = [(x*dx,y) for x,y in ring]
    left,right=min(x for x,y in ring),max(x for x,y in ring)
    bottom,top=min(y for x,y in ring),max(y for x,y in ring)
    span=max(right-left,top-bottom)
    return [((x-(left+right)/2)/span,(y-(bottom+top)/2)/span) for x,y in ring], tris


DEST.mkdir(parents=True, exist_ok=True)
shapes = {f['properties']['name']: f['geometry'] for f in json.loads((SRC/'river_basins.geojson').read_text())['features']}
for slug,name in LABELS:
    obj=json.loads((SRC/(slug+'.json')).read_text())
    assert (obj['basin'],obj['unit'],obj['field']) == (name,'cm','tws')
    assert [v[0] for v in obj['cols']] == ['GFZOP','COSTG']
    seq = {}
    for k,series in enumerate(obj['data']):
        for p in series:
            y,d=int(p['y']),int(p['d'])
            date=dt.date(y,1,1)+dt.timedelta(days=d-1)
            assert date.year==y
            fields=seq.setdefault(date,[None,None])
            assert fields[k] is None
            v,e=p['v'],p['e']
            assert math.isfinite(v) and math.isfinite(e) and e>0
            fields[k]=(v,e)
    with (DEST/(slug.lower()+'.csv')).open('w') as f:
        w=csv.writer(f,lineterminator='\n')
        w.writerow(('date','epoch_day','gfz_cm','gfz_sigma','costg_cm','costg_sigma'))
        for date, fields in sorted(seq.items()):
            w.writerow((date.isoformat(),(date-dt.date(2002,1,1)).days,*(
                x for q in fields for x in (['',''] if q is None else map(lambda n:f'{n:.6f}',q)))))
    geometry=shapes[name]
    assert geometry['type']=='Polygon' and len(geometry['coordinates'])==1
    pts, tris=mesh(geometry['coordinates'][0])
    with (DEST/(slug.lower()+'.mesh')).open('w') as f:
        for x,y in pts:
            print(f'v,{x:.8f},{y:.8f}',file=f)
        for a,b,c in tris:
            print(f't,{a},{b},{c}',file=f)
