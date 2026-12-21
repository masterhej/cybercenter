"""Extract aligned NOAA February ice charts and separate lakewide totals."""
from zipfile import ZipFile
from pathlib import Path
from collections import Counter
import argparse, csv, struct, zlib

p = argparse.ArgumentParser(description=__doc__)
p.add_argument("source", type=Path)
p.add_argument("target", type=Path)
args = p.parse_args()

N = 1024
def grid(data):
    rows = data.splitlines()
    assert len(rows) == N and all(len(row.split()) == N for row in rows)
    return data.split()

out = args.target
out.mkdir(parents=True, exist_ok=True)
with ZipFile(args.source / 'coords.zip') as z:
    ids = grid(z.read('1024_lake_ids.txt'))
    lake = [i for i,x in enumerate(ids) if x == b'1']
    X=[i % N for i in lake]; Y=[i//N for i in lake]
    x0,x1=max(0,min(X)-10),min(N,max(X)+11)
    y0,y1=max(0,min(Y)-10),min(N,max(Y)+11)
    crop=[y*N+x for y in range(y0,y1) for x in range(x0,x1)]
    lat=grid(z.read('1024_latgrid.txt'))
    lon=grid(z.read('1024_longrid.txt'))
    print('dimensions/crop/lake pixels', (x1-x0,y1-y0), (x0,x1,y0,y1), len(lake))
    print('Superior lat/lon ranges', [(min(float(g[i]) for i in lake),max(float(g[i]) for i in lake)) for g in (lat,lon)])
    positions = b''.join(struct.pack('<hh', round(float(lat[i])*100),round(float(lon[i])*100)) for i in lake)
    (out/'coords.z').write_bytes(zlib.compress(positions,9))
    (out/'mask.z').write_bytes(zlib.compress(bytes(int(ids[i]) for i in crop),9))
    assert (x0, x1, y0, y1) == (10, 508, 144, 400) and len(lake) == 54277
table = (args.source / 'sup.txt').read_text().splitlines()
cols=table[0].split()
series = {name:vs for name,*vs in (s.split() for s in table[1:] if s.strip())}
flags = {}
for y in [2014,2024]:
    counts=Counter()
    frames=bytearray()
    with ZipFile(args.source / f'grid{y}.zip') as z:
        for d in range(1,29):
            fn=f'g{y}02{d:02}.ct'
            file=z.read(fn).split(b'\n',7)
            header=file[:7]
            for i,name,val in [(0,b'ncols',b'1024'),(1,b'nrows',b'1024'),(2,b'xllcorner',b'-10288021.9553'),(3,b'yllcorner',b'4675974.1583'),(4,b'cellsize',b'1800')]:
                assert header[i].split()==[name,val],(fn,header)
            no=int(header[5].split()[1])
            src=header[6].decode().split('source',1)[-1].strip()
            counts[(no,src)]+=1
            assert src in ('US National Ice Center', 'GLERL Temporal Interpolation'), src
            flags[y,d] = int(src == 'GLERL Temporal Interpolation')
            ints=grid(file[7])
            vals=[int(ints[i]) for i in lake]
            assert all(0 <= p <= 100 or p in (no,-1) for p in vals),fn
            count=Counter(vals)
            numeric=[p for p in vals if p>=0]
            if d in [18,19,20] or len(numeric)!=len(vals):
                print('Frame',y,d, 'live cells',len(numeric),'lookup dailypct=',series[f'Feb-{d:02}'][cols.index(str(y))], 'native avg',round(sum(numeric)/len(numeric),3), 'hist',dict(sorted(count.items())))
            frames.extend(255 if p==no else 254 if p==-1 else p for p in vals)
    print('headers',y,counts)
    (out/f'{y}.z').write_bytes(zlib.compress(frames,9))
with (out/'published.csv').open('w') as f:
    wr=csv.writer(f,lineterminator='\n')
    wr.writerow(['day','2014','2024','interp_2014','interp_2024'])
    for d in range(1,29):
        wr.writerow([d,*[series[f'Feb-{d:02}'][cols.index(str(y))] for y in (2014,2024)],flags[2014,d],flags[2024,d]])
