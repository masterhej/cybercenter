"""Bundle adjusted USGS XYZ minute captures for the May 2024 storm."""
import argparse
from datetime import datetime, timedelta, timezone
import json
from pathlib import Path
from time import sleep
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import urlopen

CODES = ('BRW', 'DED', 'SHU', 'SIT', 'NEW', 'FRN', 'FRD', 'BSL', 'SJG', 'HON', 'GUA')
START = datetime(2024, 5, 10, 19, tzinfo=timezone.utc)
TIMES = [(START + timedelta(minutes=i)).strftime('%Y-%m-%dT%H:%M:%S.000Z')
         for i in range(361)]
BASE = 'https://geomag.usgs.gov/ws/data/'


def download(code):
    start, end = (stamp.replace('.000Z', 'Z') for stamp in (TIMES[0], TIMES[-1]))
    query = urlencode(dict(id=code, starttime=start, endtime=end,
                           elements='X,Y,Z', sampling_period=60,
                           type='adjusted', format='json'))
    for attempt in range(3):
        try:
            with urlopen(f'{BASE}?{query}', timeout=15) as response:
                return response.read()
        except HTTPError:
            raise
        except (TimeoutError, URLError):
            if attempt == 2:
                raise
            sleep(2 ** attempt)


def capture(code, cache):
    path = cache / f'{code}.json' if cache else None
    if path and path.exists():
        return observation(code, path.read_bytes())
    raw = download(code)
    doc = observation(code, raw)
    if path:
        path.write_bytes(raw)
    return doc


def observation(code, raw):
    doc = json.loads(raw)
    meta = doc['metadata']
    source = meta['intermagnet']
    observed = (doc['type'], meta['status'], source['imo']['iaga_code'],
                source['data_type'], source['reported_orientation'], source['sampling_period'])
    if observed != ('Timeseries', 200, code, 'adjusted', 'XYZ', 60) or doc['times'] != TIMES:
        raise ValueError(f'unexpected station or clock for {code}')
    if [v['id'] for v in doc['values']] != ['X', 'Y', 'Z']:
        raise ValueError(f'unexpected field order for {code}')
    for field in doc['values']:
        values = field['values']
        expected_nulls = len(TIMES) if code == 'HON' else 0
        if len(values) != len(TIMES) or values.count(None) != expected_nulls:
            raise ValueError(f'changed coverage at {code}, review documentation')
    # Only retain observation metadata. Server response timestamps vary by request.
    doc['metadata'] = {'intermagnet': source, 'status': meta['status']}
    return doc


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('destination', type=Path)
    parser.add_argument('--cache', type=Path, help='Store and reuse downloaded CODE.json responses')
    args = parser.parse_args()
    if args.cache:
        args.cache.mkdir(parents=True, exist_ok=True)
    documents = [capture(code, args.cache) for code in CODES]
    args.destination.write_bytes((json.dumps(documents, separators=(',', ':'), sort_keys=True,
                                             allow_nan=False) + '\n').encode())
