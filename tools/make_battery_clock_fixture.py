"""Select exact ERCOT reported rows and preserve blanks and both timestamps."""
import argparse
import csv
from datetime import date, datetime, timedelta
from pathlib import Path

STARTS = [date(2025, 7, 14), date(2025, 12, 15)]
DAYS = [d + timedelta(days=i) for d in STARTS for i in range(7)]
FIELDS = {
    'Battery': 'Net Generation (MW) from Battery Storage',
    'Solar': 'Net Generation (MW) from Solar without Integrated Battery Storage',
    'Demand': 'Demand (MW)',
}


def convert(src, dst):
    rows = {}
    with src.open(newline='', encoding='utf-8-sig') as f:
        for row in csv.DictReader(f):
            if row['Balancing Authority'] != 'ERCO':
                continue
            d = datetime.strptime(row['Data Date'], '%m/%d/%Y').date()
            if d not in DAYS:
                continue
            h = int(row['Hour Number'])
            assert 1 <= h <= 24 and (d, h) not in rows
            local = datetime.strptime(row['Local Time at End of Hour'], '%m/%d/%Y %I:%M:%S %p')
            utc = datetime.strptime(row['UTC Time at End of Hour'], '%m/%d/%Y %I:%M:%S %p')
            assert local == datetime.combine(d, datetime.min.time()) + timedelta(hours=h)
            assert utc - local == timedelta(hours=5 if d.month == 7 else 6)
            rows[d, h] = [d.isoformat(), h, utc.isoformat() + 'Z'] + [row[k] for k in FIELDS.values()]
    with dst.open('w', newline='') as f:
        out = csv.writer(f, lineterminator='\n')
        out.writerow(['date', 'hour', 'utc', *FIELDS])
        for d in DAYS:
            for h in range(1, 25):
                out.writerow(rows[d, h])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('source', type=Path)
    p.add_argument('destination', type=Path)
    args = p.parse_args()
    convert(args.source, args.destination)
