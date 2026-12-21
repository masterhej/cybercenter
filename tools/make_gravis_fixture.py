#!/usr/bin/env python3
"""Freeze GFZ GravIS terrestrial water storage and GFZ basin outlines."""
import argparse
import datetime as dt
import hashlib
import json
import math
from pathlib import Path
import time
from urllib.parse import quote
from urllib.request import urlopen
import zlib

ROOT = "https://gravis.gfz.de/"
SHAPES = "basins/rivbas/river_basins.geojson"
CHART = "chartdata/TWS/tws/rivbas/"

# Source spelling | stable ID | full label | short card | region | search aliases.
# First page preserves the original comparison. Remaining cards follow geography.
CATALOG = """\
Amazonas|amazonas|Amazonas|Amazonas|South America|Amazon Amazonia Brazil Peru Bolivia Colombia Ecuador Manaus
Mississippi River|mississippi|Mississippi River|Mississippi|United States|USA Louisiana Ohio Missouri Arkansas New Orleans North America
Murray|murray|Murray|Murray|Australia|Murray-Darling Darling New South Wales Victoria Queensland
Nile|nile|Nile|Nile|Northeast Africa|Egypt Sudan Ethiopia Uganda Lake Victoria Blue Nile White Nile Aswan
Congo|congo|Congo|Congo|Central Africa|DRC Democratic Republic of the Congo Zaire Kinshasa
Niger|niger|Niger|Niger|West Africa|Nigeria Niger Mali Guinea Bamako Niamey
Lake Chad|lake-chad|Lake Chad|Lake Chad|Central Africa|Sahel Chad Nigeria Cameroon Chari Logone
Lake Turkana|lake-turkana|Lake Turkana|Lake Turkana|East Africa|Kenya Ethiopia Omo Rudolf
Okavango|okavango|Okavango|Okavango|Southern Africa|Botswana Angola Namibia Cubango Delta
Zambezi|zambezi|Zambezi|Zambezi|Southern Africa|Zambia Zimbabwe Mozambique Victoria Falls Kariba
Limpopo|limpopo|Limpopo|Limpopo|Southern Africa|South Africa Botswana Zimbabwe Mozambique
Orange|orange|Orange River|Orange|Southern Africa|South Africa Namibia Lesotho Senqu Gariep Vaal
Volta|volta|Volta|Volta|West Africa|Lake Volta Ghana Burkina Faso Togo
Senegal|senegal|Senegal River|Senegal|West Africa|Senegal Mauritania Mali Guinea
Sanaga|sanaga|Sanaga|Sanaga|Cameroon|Central Africa Mbam
Ogooue|ogooue|Ogooue|Ogooue|Gabon|Central Africa Ogooué Ogowe Republic of Congo
Cuanza|cuanza|Cuanza|Cuanza|Angola|Africa Kwanza Cuanza
Rufiji|rufiji|Rufiji|Rufiji|Tanzania|East Africa Great Ruaha Kilombero
Rovuma|rovuma|Rovuma|Rovuma|East Africa|Ruvuma Tanzania Mozambique
Shebelle|shebelle|Shebelle|Shebelle|Horn of Africa|Somalia Ethiopia Shabelle Webi
Tigris & Euphrates|tigris-euphrates|Tigris & Euphrates|Tigris Euphr.|Western Asia|Mesopotamia Iraq Syria Turkey Iran Shatt al Arab Baghdad
Indus|indus|Indus|Indus|South Asia|Pakistan India Himalaya Sindh Punjab
Ganges|ganges|Ganges|Ganges|South Asia|India Bangladesh Nepal Ganga Padma Himalaya
Brahmaputra|brahmaputra|Brahmaputra|Brahmaputra|South Asia|India Bangladesh Tibet China Yarlung Tsangpo Assam Jamuna
Irrawaddy|irrawaddy|Irrawaddy|Irrawaddy|Myanmar|Southeast Asia Ayeyarwady Burma Mandalay
Salween|salween|Salween|Salween|Southeast Asia|Myanmar Thailand China Nu Thanlwin
Mekong|mekong|Mekong|Mekong|Southeast Asia|Laos Cambodia Thailand Vietnam China Lancang Tonle Sap
Godavari|godavari|Godavari|Godavari|India|South Asia Deccan Maharashtra Telangana
Krishna|krishna|Krishna|Krishna|India|South Asia Deccan Karnataka Andhra Pradesh
Mahanadi River (Mahahadi)|mahanadi|Mahanadi River|Mahanadi|India|South Asia Mahahadi Odisha Chhattisgarh
Chao Phraya|chao-phraya|Chao Phraya|Chao Phraya|Thailand|Southeast Asia Bangkok
Hong(Red River)|hong|Hong (Red River)|Hong (Red)|Vietnam, China|Southeast Asia Hanoi Song Hong Yuan
Xi Jiang|xi-jiang|Xi Jiang|Xi Jiang|China|East Asia Xijiang West River Pearl Guangxi Guangdong
Yangtze River (Chang Jiang)|yangtze|Yangtze River|Yangtze|China|East Asia Chang Jiang Changjiang Three Gorges Wuhan Shanghai
Huang He (Yellow River)|huang-he|Huang He (Yellow River)|Huang He|China|East Asia Yellow River Huanghe
Huai He|huai-he|Huai He|Huai He|China|East Asia Huaihe Anhui Henan Jiangsu
Yongding He|yongding-he|Yongding He|Yongding He|China|East Asia Beijing Hai River Hebei
Liao He|liao-he|Liao He|Liao He|China|East Asia Liaohe Liaoning
Amur|amur|Amur|Amur|Northeast Asia|Russia China Mongolia Heilongjiang Heilong Jiang
Tarim|tarim|Tarim|Tarim|China|Central Asia Xinjiang Taklamakan Taklimakan
Balkhash|balkhash|Lake Balkhash|Balkhash|Central Asia|Kazakhstan China Ili Balqash
Issyk-kul|issyk-kul|Issyk-Kul|Issyk-Kul|Central Asia|Kyrgyzstan Kazakhstan Lake Issyk Kul Ysyk Kol
Aral Drainage|aral|Aral Drainage|Aral Drainage|Central Asia|Aral Sea Uzbekistan Kazakhstan Amu Darya Syr Darya
Kura|kura|Kura|Kura|Caucasus|Georgia Azerbaijan Armenia Turkey Iran Aras Caspian Sea
Ural|ural|Ural|Ural|Russia, Kazakhstan|Europe Asia Caspian Sea Zhayik
Ob|ob|Ob|Ob|Western Siberia|Russia Asia Arctic Kazakhstan Irtysh
Yenisei|yenisei|Yenisei|Yenisei|Central Siberia|Russia Asia Arctic Mongolia Yenisey Angara Lake Baikal
Lena|lena|Lena|Lena|Eastern Siberia|Russia Asia Arctic Sakha Yakutia
Taz|taz|Taz|Taz|Western Siberia|Russia Asia Arctic Kara Sea
Khatanga|khatanga|Khatanga|Khatanga|Central Siberia|Russia Asia Arctic Laptev Sea
Lake Taymur|lake-taimyr|Lake Taimyr|Lake Taimyr|Northern Siberia|Russia Asia Arctic Lake Taymur Taymyr
Olenek|olenek|Olenek|Olenek|Eastern Siberia|Russia Asia Olenyok Arctic Laptev Sea
Yana|yana|Yana|Yana|Eastern Siberia|Russia Asia Arctic Sakha Laptev Sea
Indigirka|indigirka|Indigirka|Indigirka|Eastern Siberia|Russia Asia Arctic Sakha
Kolyma|kolyma|Kolyma|Kolyma|Eastern Siberia|Russia Asia Arctic Sakha
Anadyr|anadyr|Anadyr|Anadyr|Russian Far East|Russia Asia Chukotka Bering Sea
Pechora|pechora|Pechora|Pechora|Northern Russia|Europe Arctic Komi Barents Sea
Northern Dvina(Severnaya Dvina)|northern-dvina|Northern Dvina|N. Dvina|Northern Russia|Europe Severnaya Dvina White Sea Arkhangelsk
Neva|neva|Neva|Neva|Northwest Russia|Europe Lake Ladoga Onega Saint Petersburg Finland Baltic Sea
Volga|volga|Volga|Volga|European Russia|Europe Caspian Sea Kama Kazan Volgograd
Don|don|Don|Don|European Russia|Europe Sea of Azov Rostov
Dniepr|dnipro|Dnipro|Dnipro|Eastern Europe|Ukraine Belarus Russia Dniepr Dnieper Dnepr Kyiv
Wisla|vistula|Vistula|Vistula|Poland|Europe Wisla Wisła Warsaw Krakow Gdansk Baltic Sea
Oder River|oder|Oder River|Oder|Central Europe|Odra Poland Germany Czechia Baltic Sea
Elbe River|elbe|Elbe River|Elbe|Central Europe|Labe Germany Czechia Dresden Hamburg North Sea
Rhine|rhine|Rhine|Rhine|Western Europe|Rhein Rhin Rijn Germany France Switzerland Netherlands Kaub Rotterdam
Danube|danube|Danube|Danube|Central Europe|Donau Duna Dunav Dunarea Romania Serbia Hungary Austria Germany Vienna Budapest
Loire|loire|Loire|Loire|France|Western Europe Orleans Nantes Atlantic
St.Lawrence|st-lawrence|St. Lawrence|St. Lawrence|Canada, United States|North America Saint Lawrence Saint Laurent Great Lakes Superior Michigan Huron Erie Ontario Quebec
Nelson River|nelson|Nelson River|Nelson|Canada|North America Hudson Bay Manitoba Saskatchewan Lake Winnipeg Red River
Churchill River|churchill|Churchill River|Churchill|Canada|North America Hudson Bay Saskatchewan Manitoba
Albany River|albany|Albany River|Albany|Canada|North America Ontario James Bay Hudson Bay
Nottaway|nottaway|Nottaway|Nottaway|Canada|North America Quebec James Bay Hudson Bay
Mackenzie River|mackenzie|Mackenzie River|Mackenzie|Canada|North America Arctic Great Slave Lake Great Bear Lake Athabasca Peace
Back River|back-river|Back River|Back River|Canada|North America Arctic Nunavut Northwest Territories
Thelon River|thelon|Thelon River|Thelon|Canada|North America Nunavut Baker Lake Hudson Bay
Yukon River|yukon|Yukon River|Yukon|Canada, United States|North America Alaska Whitehorse Bering Sea
Kuskokwim River|kuskokwim|Kuskokwim River|Kuskokwim|United States|USA North America Alaska Bethel Bering Sea
Fraser River|fraser|Fraser River|Fraser|Canada|North America British Columbia Vancouver
Columbia River|columbia|Columbia River|Columbia|United States, Canada|USA North America Pacific Northwest Washington Oregon Idaho Snake
Colorado River (Pacific Ocean)|colorado|Colorado River (Pacific)|Colorado US|United States, Mexico|USA North America Colorado River Pacific Ocean Grand Canyon Lake Mead Lake Powell Arizona Utah
Brazos River|brazos|Brazos River|Brazos|United States|USA North America Texas New Mexico
Bravo|rio-grande|Rio Grande (Bravo)|Rio Grande|United States, Mexico|USA North America Rio Bravo del Norte Texas New Mexico Colorado
Santiago|santiago|Santiago|Santiago|Mexico|North America Rio Grande de Santiago Lerma Lake Chapala Jalisco
Grisalva|grijalva|Grijalva|Grijalva|Mexico, Guatemala|North America Grisalva Chiapas Tabasco Usumacinta
Magdalena|magdalena|Magdalena|Magdalena|Colombia|South America Cauca Caribbean
Orinoco|orinoco|Orinoco|Orinoco|Venezuela, Colombia|South America Llanos
Tocantins|tocantins|Tocantins|Tocantins|Brazil|South America Araguaia
Rio Parnaiba|parnaiba|Rio Parnaiba|Parnaiba|Brazil|South America Parnaíba Piaui Maranhao
Sao Francisco|sao-francisco|Sao Francisco|Sao Francisco|Brazil|South America São Francisco Bahia Minas Gerais
Parana|parana|Parana|Parana|South America|Paraná Brazil Argentina Paraguay Parana Plata Iguazu Itaipu
Uruguay|uruguay|Uruguay River|Uruguay|South America|Uruguay Argentina Brazil Rio de la Plata
Salado|salado|Salado|Salado|Argentina|South America Buenos Aires Pampas
Lake Mar Chiquita|mar-chiquita|Lake Mar Chiquita|Mar Chiquita|Argentina|South America Mar de Ansenuza Cordoba
Colorado (Argentinia)|colorado-argentina|Colorado (Argentina)|Colorado AR|Argentina|South America Rio Colorado Argentinia Patagonia
Negro (Argentinia)|negro-argentina|Negro (Argentina)|Negro AR|Argentina|South America Rio Negro Argentinia Patagonia
Chubut|chubut|Chubut|Chubut|Argentina|South America Patagonia
Eyre Lake|lake-eyre|Lake Eyre|Lake Eyre|Australia|Eyre Lake Kati Thanda Cooper Creek
Burdekin|burdekin|Burdekin|Burdekin|Australia|Queensland Great Barrier Reef
Fitzroy|fitzroy|Fitzroy|Fitzroy|Australia|Queensland Rockhampton Great Barrier Reef
"""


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


def marker(ring):
    """Choose an interior location on the longest span through the middle latitude."""
    lat = (min(y for _, y in ring) + max(y for _, y in ring)) / 2
    hits = sorted(
        x + (lat - y) * (u - x) / (v - y)
        for (x, y), (u, v) in zip(ring, ring[1:]) if (y > lat) != (v > lat)
    )
    assert hits and len(hits) % 2 == 0
    left, right = max(zip(hits[::2], hits[1::2]), key=lambda pair: pair[1] - pair[0])
    return lat, (left + right) / 2


def readings(obj, name):
    assert (obj['basin'], obj['unit'], obj['field']) == (name, 'cm', 'tws')
    assert [v[0] for v in obj['cols']] == ['GFZOP', 'COSTG']
    assert [len(col) for col in obj['data']] == [262, 261]
    seq = {}
    for k, series in enumerate(obj['data']):
        for p in series:
            y, d = int(p['y']), int(p['d'])
            date = dt.date(y, 1, 1) + dt.timedelta(days=d-1)
            assert date.year == y
            fields = seq.setdefault(date, [None, None])
            assert fields[k] is None
            v, e = p['v'], p['e']
            assert math.isfinite(v) and math.isfinite(e) and e > 0
            assert abs(v) + e <= 60
            fields[k] = (v, e)
    assert len(seq) == 279
    for a, b in seq.values():
        assert not (a and b) or abs(a[0] - b[0]) <= 14
    return seq


def export(src, dest, download):
    digests = []

    def read(file, url):
        p = src / file
        if download and not p.exists():
            p.parent.mkdir(parents=True, exist_ok=True)
            with urlopen(ROOT + url, timeout=45) as res:
                data = res.read()
            json.loads(data)
            p.write_bytes(data)
            time.sleep(0.5)
        data = p.read_bytes()
        digests.append(f'{hashlib.sha256(data).hexdigest()}  {file}\n')
        return json.loads(data)

    shapes = {f['properties']['name']: f['geometry']
              for f in read('river_basins.geojson', SHAPES)['features']}
    entries = [row.split('|') for row in CATALOG.splitlines()]
    assert len(entries) == len({r[1] for r in entries}) == len(shapes) == 100
    assert {r[0] for r in entries} == shapes.keys()
    index = ['// Generated by tools/make_gravis_fixture.py\nbasins! {\n']
    data = bytearray()
    calendar = None
    for name, slug, label, short, region, aliases in entries:
        assert len(short) <= 13 and short.isascii()
        url_name = quote(name, safe='')
        series = readings(read(f'gfz/{name}.json', CHART + url_name), name)
        if calendar is None:
            calendar = sorted(series)
        assert sorted(series) == calendar
        geometry = shapes[name]
        assert geometry['type'] == 'Polygon' and len(geometry['coordinates']) == 1
        ring = geometry['coordinates'][0]
        pts, tris = mesh(ring)
        lat, lon = marker(ring)

        # One independent zlib stream per basin, three sections separated by blank lines.
        def sample(pair):
            return ',' if pair is None else f'{pair[0]:.6f},{pair[1]:.6f}'

        body = ''.join(','.join(map(sample, series[d])) + '\n' for d in calendar)
        body += '\n' + ''.join(f'{x:.8f},{y:.8f}\n' for x, y in pts)
        body += '\n' + ''.join(f'{a},{b},{c}\n' for a, b, c in tris)
        start = len(data)
        data.extend(zlib.compress(body.encode(), 9))
        args = ', '.join(json.dumps(t, ensure_ascii=False) for t in
                         (slug, label, short.upper(), region, aliases, url_name))
        index.append(f'    ({args}, {lat:.4f}, {lon:.4f}, {start}..{len(data)}),\n')

    index.append('}\n')
    dest.mkdir(parents=True, exist_ok=True)
    dates = ''.join(f'{d.isoformat()},{(d - dt.date(2002, 1, 1)).days}\n' for d in calendar)
    (dest / 'calendar.csv').write_bytes(dates.encode())
    (dest / 'basins.in').write_bytes(''.join(index).encode())
    (dest / 'basins.z').write_bytes(data)
    (dest / 'SHA256SUMS').write_bytes(''.join(digests).encode())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--download', action='store_true', help='retrieve missing inputs from GFZ')
    args = parser.parse_args()
    export(args.source, args.output, args.download)
