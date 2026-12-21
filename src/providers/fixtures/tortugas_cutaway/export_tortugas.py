#!/usr/bin/env python3
"""Export a 600 m NOAA COPC subset; measured class-wise points and statistics."""
import argparse
from collections import Counter
from pathlib import Path
import re
import zlib
import numpy as np
import laspy

X0, Y0 = 310050, 2724900
SIDE = 600
G = SIDE//10
DISPLAY = SIDE//5
CLASSES = (2, 26, 27)
NAMES = [f'20150317_{x}e_{y}n.copc.laz' for x in (310000,310500) for y in (2725000,2725500)]

def data(path):
    results = {c:[] for c in CLASSES}
    audit=Counter()
    for filename in NAMES:
        with laspy.open(path / filename) as reader:
            crs = next(v.string for v in reader.header.vlrs if hasattr(v,'string') and 'COMPD_CS' in v.string)
            assert 'NAD83(2011) / UTM zone 17N' in crs and 'NAVD88 height' in crs
            for p in reader.chunk_iterator(500_000):
                x,y = np.asarray(p.x)-X0,np.asarray(p.y)-Y0
                use = (x>=0)&(x<SIDE)&(y>=0)&(y<SIDE)&~np.asarray(p.withheld,dtype=bool)
                z=np.asarray(p.z)
                cl=np.asarray(p.classification)
                for c in CLASSES:
                    keep=use&(cl==c)
                    audit[c]+=int(keep.sum())
                    q=np.stack((x[keep],y[keep],z[keep]),axis=1)
                    assert np.isfinite(q).all()
                    results[c].append(q)
    print('Included non-withheld returns', dict(audit), flush=True)
    return {c:np.concatenate(v) for c,v in results.items()}

def group(points, size):
    dim=SIDE//size
    x,y=np.floor(points[:,:2]/size).astype(np.int32).T
    group=y*dim+x
    order=np.lexsort((points[:,2],group))
    counts=np.bincount(group,minlength=dim*dim)
    assert counts.max()<65536
    begin=np.cumsum(counts)-counts
    ix=np.flatnonzero(counts)
    return order,counts,begin,ix

def produce(source,output):
    tables=[]
    pointsets=[]
    for c,p in data(source).items():
        order,counts,begin,valid=group(p,10)
        top=np.zeros((G*G,4),dtype='<i2')
        top[:,0]=counts.astype('<u2').view('<i2')
        for j,percent in enumerate((10,50,90),1):
            kth=np.minimum(counts[valid]-1, ((counts[valid]-1)*percent+50)//100)
            top[valid,j]=np.rint(p[order[begin[valid]+kth],2]*100).astype('<i2')
        tables.append(top)
        order,counts,begin,valid=group(p,5)
        select=p[order[begin[valid]+(counts[valid]-1)//2]]
        coords=np.rint(select*[10.,10.,100.]).astype('<i2')
        coords[:,:2]=np.minimum(coords[:,:2], SIDE*10-1)
        pointsets.append(coords)
        masks=np.flatnonzero(top[:,0].view('<u2')>=5)
        best=masks[np.argmin(top[masks,2])]
        print(c,len(p),'point glyphs',len(coords),'observed min|max',
              p[:,2].min(),p[:,2].max(),'best low median cell (x,y,median,n)',
              (best%G,best//G,top[best,2],top[best,0]),flush=True)
        for x,y in [(12,34),(24,34),(32,34),(48,34),(28,43),(50,51)]:
            print(x,y,list(top[y*G+x]),end='; ')
        print(flush=True)
    output.mkdir(parents=True,exist_ok=True)
    (output/'surface-stats.z').write_bytes(zlib.compress(np.stack(tables).tobytes(),9))
    for c,p in zip(CLASSES,pointsets):
        (output/f'cloud-{c}.z').write_bytes(zlib.compress(p.tobytes(),9))

if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument('input',type=Path)
    a.add_argument('output',type=Path)
    o=a.parse_args()
    produce(o.input,o.output)
