"""Export EIA-930 reported MW by authority and local hour ending."""
import argparse
import csv
from datetime import date, datetime, timedelta, timezone
from pathlib import Path
from zoneinfo import ZoneInfo

STARTS = [date(2025, 7, 14), date(2025, 12, 15)]
DATES = [start + timedelta(days=i) for start in STARTS for i in range(7)]
DAYS = {d.strftime('%m/%d/%Y'): d for d in DATES}
# EIA uses each authority's chosen reporting clock, including fixed EST
# for MISO, Arizona time for PNM and Pacific time for Idaho Power.
ZONES = {
    'ERCO': ZoneInfo('America/Chicago'),
    'IID': ZoneInfo('America/Los_Angeles'),
    'LDWP': ZoneInfo('America/Los_Angeles'),
    'IPCO': ZoneInfo('America/Los_Angeles'),
    'AZPS': ZoneInfo('America/Phoenix'),
    'SRP': ZoneInfo('America/Phoenix'),
    'TEPC': ZoneInfo('America/Phoenix'),
    'PNM': ZoneInfo('America/Phoenix'),
    'MISO': timezone(timedelta(hours=-5), 'EST'),
    'SOCO': ZoneInfo('America/Chicago'),
    'CPLE': ZoneInfo('America/New_York'),
    'ISNE': ZoneInfo('America/New_York'),
}
FIELDS = {
    'Battery': 'Net Generation (MW) from Battery Storage',
    'Solar': 'Net Generation (MW) from Solar without Integrated Battery Storage',
    'Demand': 'Demand (MW)',
}
STAMP = '%m/%d/%Y %I:%M:%S %p'


def observation(row, ba, day, hour):
    local = datetime.strptime(row['Local Time at End of Hour'], STAMP)
    utc = datetime.strptime(row['UTC Time at End of Hour'], STAMP)
    expected = datetime.combine(day, datetime.min.time(), ZONES[ba]) + timedelta(hours=hour)
    if (local != expected.replace(tzinfo=None)
            or utc != expected.astimezone(timezone.utc).replace(tzinfo=None)):
        raise ValueError(f'unexpected time: {ba}, {day}, HE {hour}')
    values = [int(row[k]) if row[k] else '' for k in FIELDS.values()]
    return [ba, day.isoformat(), hour, expected.tzname(), utc.isoformat() + 'Z', *values]


def convert(src, dst):
    rows = {}
    with src.open(newline='', encoding='utf-8-sig') as f:
        for row in csv.DictReader(f):
            ba = row['Balancing Authority']
            day = DAYS.get(row['Data Date'])
            if ba not in ZONES or day is None:
                continue
            hour = int(row['Hour Number'])
            key = ba, day, hour
            if not 1 <= hour <= 24 or key in rows:
                raise ValueError(f'duplicate or out of bounds: {key}')
            rows[key] = observation(row, *key)
    if len(rows) != len(ZONES) * len(DAYS) * 24:
        raise ValueError(f'incomplete source archive, found {len(rows)} rows')
    with dst.open('w', newline='', encoding='utf-8') as f:
        out = csv.writer(f, lineterminator='\n')
        out.writerow(['ba', 'date', 'hour', 'zone', 'utc', *FIELDS])
        for ba in ZONES:
            for day in DAYS.values():
                for hour in range(1, 25):
                    out.writerow(rows[ba, day, hour])


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('source', type=Path)
    p.add_argument('destination', type=Path)
    args = p.parse_args()
    convert(args.source, args.destination)
