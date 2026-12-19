import csv,io,json,sys,collections,subprocess
from pathlib import Path
raw = subprocess.run(['zstd','-dc',sys.argv[1]],capture_output=True,check=False).stdout
lines=raw[:raw.rfind(b'\n')+1].decode('utf-8','replace')
zones=((32.,35.,-120.,-116.),(39.5,42.,-75.,-71.))
groups=[collections.defaultdict(list) for _ in zones]
for r in csv.DictReader(io.StringIO(lines)):
 try:
  stamp=r['base_date_time']
  if not '2025-01-15 00:00:00'<=stamp<='2025-01-15 00:20:00':continue
  typ=int(r['vessel_type'])
  if not 70<=typ<=89:continue
  lat,lon=float(r['latitude']),float(r['longitude'])
  speed,course=float(r['sog']),float(r['cog'])
  mmsi=int(r['mmsi'])
  if not 100000000<=mmsi<=999999999:continue
 except (KeyError,ValueError,TypeError):continue
 for i,(a,b,c,d) in enumerate(zones):
  if a<=lat<=b and c<=lon<=d:
   groups[i][mmsi].append((stamp,lon,lat,typ,r['vessel_name'],speed,course))
out=[]
for zone, group in enumerate(groups):
 for lo,hi in ((70,79),(80,89)):
  picked=0
  for mmsi,rows in sorted(group.items()):
   rows=sorted(set(rows))
   tm,lon,lat,typ,name,speed,course=rows[-1]
   if len(rows)<6 or not 2.<=speed<25 or not lo<=typ<=hi:continue
   # Retain observed points, with timestamps. The 00:20 cutoff excludes the final partial minute.
   out.append(dict(region=zone,name=name,mmsi=mmsi,ship_type=typ,speed=speed,course=course,fixes=[(row[0],row[1],row[2],row[5],row[6]) for row in rows]))
   picked+=1
   if picked>=6:break
  print(zone,lo,picked,file=sys.stderr)
Path(sys.argv[2]).write_text(json.dumps(out,separators=(',',':'),ensure_ascii=True)+'\n')
