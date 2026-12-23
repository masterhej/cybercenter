"""Supplement WDI maps from a single, version-checked bulk release."""

import csv
import io
import math
from collections import defaultdict
from zipfile import ZipFile

from annual import YEARS, AnnualArchive
from io_data import FIXTURES, OUT, get

BULK = "https://databank.worldbank.org/data/download/WDI_CSV.zip"
CREDIT = "World Bank / World Development Indicators, December 2026. CC BY 4.0. Annual extracts for 1990-2025 where reported."

# A leading minus on a short code enables signed ranking colors. No
# substitution of zeros, interpolation or rebasing across survey vintages.
GROUPS = """
@DEMOGRAPHY KOR
Crude rates use the midyear population. Migration is the net number of people, not a rate. Remittances include employee compensation.
SP.DYN.CBRT.IN Births | Crude birth rate | /1k people
SP.DYN.CDRT.IN Deaths | Crude death rate | /1k people
SM.POP.NETM -Net | Net migration | people
BX.TRF.PWKR.CD.DT Inflow | Remittances received | USD
BX.TRF.PWKR.DT.GD.ZS Share | Receipts vs output | % GDP
@CITIES JPN
City and urban definitions vary by economy. Agglomerations use the WDI million-person threshold, irrespective of administrative city limits.
EN.URB.LCTY.UR.ZS Largest | Largest city | % urban
EN.URB.MCTY.TL.ZS Million | Million-plus urban areas | % pop
SP.URB.GROW -Urban | Urban growth | %/yr
SP.RUR.TOTL.ZG -Rural | Rural growth | %/yr
SP.URB.TOTL Cities | Urban population | people
SP.RUR.TOTL Country | Rural population | people
@SANITATION IND
WHO/UNICEF JMP. Safe management imposes stricter conditions than basic access. Hygiene means soap and water at a handwashing facility.
SH.H2O.SMDW.ZS Water | Safe drinking water | % pop
SH.H2O.SMDW.UR.ZS W-city | Water in cities | % urban
SH.H2O.SMDW.RU.ZS W-rural | Rural water | % rural
SH.STA.SMSS.ZS Waste | Safe sanitation | % pop
SH.STA.SMSS.UR.ZS S-city | Urban sanitation | % urban
SH.STA.SMSS.RU.ZS S-rural | Rural sanitation | % rural
SH.STA.HYGN.ZS Hygiene | Handwashing | % pop
@NUTRITION BGD
Undernourishment and food insecurity use multi-year estimates. Child indicators use the reported survey year. Overlapping categories must not be added.
SN.ITK.DEFC.ZS Diet | Undernourished | % pop
SN.ITK.MSFI.ZS Access | Moderate or severe food insecurity | % pop
SN.ITK.SVFI.ZS Severe | Severe food insecurity | % pop
SH.STA.STNT.ZS Height | Stunting | % age <5
SH.STA.MALN.ZS Weight | Underweight | % age <5
SH.STA.WAST.ZS Wasting | Wasting | % age <5
SH.STA.OWGH.ZS Excess | Overweight | % age <5
@INCOMES BRA
Household surveys measure income or consumption. Years and welfare definitions differ. Each fifth represents 20% of people, ordered from lowest to highest.
SI.POV.GINI Gini | Gini index | /100
SI.DST.FRST.20 Low | Bottom fifth | % share
SI.DST.02ND.20 2nd | Second fifth | % share
SI.DST.03RD.20 Middle | Middle fifth | % share
SI.DST.04TH.20 4th | Fourth fifth | % share
SI.DST.05TH.20 High | Top fifth | % share
SI.POV.DDAY Poverty | Below $3 a day, 2021 PPP | % pop
@BANKING KEN
Branches and machines are counts per adult population. Survey shares include mobile money accounts and use age 15 and above.
FB.CBK.BRCH.P5 Branch | Bank branches | /100k adults
FB.ATM.TOTL.P5 ATM | Cash machines | /100k adults
FX.OWN.TOTL.ZS Account | Account holders | % age 15+
FX.OWN.TOTL.FE.ZS Women | Women with accounts | % age 15+
FX.OWN.TOTL.MA.ZS Men | Men with accounts | % age 15+
FX.OWN.TOTL.40.ZS Low40 | Poorest 40% | % age 15+
FX.OWN.TOTL.60.ZS Top60 | Richest 60% | % age 15+
@FISCAL GBR
Central government coverage varies. Expense excludes acquisition of nonfinancial assets. Net lending is positive and borrowing negative.
GC.NLD.TOTL.GD.ZS -Net | Net lending or borrowing | % GDP
GC.DOD.TOTL.GD.ZS Debt | Central government debt | % GDP
GC.REV.XGRT.GD.ZS Revenue | Revenue excluding grants | % GDP
GC.TAX.TOTL.GD.ZS Tax | Tax revenue | % GDP
GC.XPN.TOTL.GD.ZS Expense | Expense | % GDP
GC.XPN.INTP.RV.ZS Cost | Interest payments | % revenue
@FUNDING IDN
Amounts are in current US dollars. Reserve totals include gold. External debt service is a payment flow. Aid is net official development assistance received.
NY.GNP.PCAP.CD Income | GNI per person, Atlas method | USD
NY.GNP.MKTP.KD.ZG -Growth | Real GNI growth | %/yr
FI.RES.TOTL.MO Cover | Import cover | months
FI.RES.TOTL.CD Reserve | Total reserves | USD
DT.TDS.DECT.GN.ZS Service | External debt service | % GNI
DT.ODA.ODAT.GN.ZS -Aid | Net aid received | % GNI
@GOODS MYS
UN Comtrade merchandise values. Each share uses either exports or imports of goods as denominator. Selected product groups do not exhaust the total.
TX.VAL.MANF.ZS.UN Mfg-out | Manufactures exported | % exports
TM.VAL.MANF.ZS.UN Mfg-in | Manufactures imported | % imports
TX.VAL.FUEL.ZS.UN Oil-out | Fuels exported | % exports
TM.VAL.FUEL.ZS.UN Oil-in | Fuels imported | % imports
TX.VAL.FOOD.ZS.UN Ag-out | Food exported | % exports
TM.VAL.FOOD.ZS.UN Ag-in | Food imported | % imports
TX.VAL.MMTL.ZS.UN Ore-out | Ores and metals exported | % exports
TM.VAL.MMTL.ZS.UN Ore-in | Ores and metals imported | % imports
@DEPENDENCE FRA
Negative net import shares indicate net exporters. Primary energy and electricity use different denominators. Losses include distribution and transmission.
EG.IMP.CONS.ZS -Imports | Net energy imports | % use
EG.USE.PCAP.KG.OE Use | Energy per person | kg oil eq
EG.USE.COMM.FO.ZS Fossil | Fossil fuel use | % energy
EG.ELC.LOSS.ZS Losses | Electricity losses | % output
EG.ELC.NGAS.ZS Gas | Gas generation | % power
EG.ELC.PETR.ZS Oil | Oil generation | % power
@RENTS AUS
Rents estimate resource value less production costs. They are shares of GDP, not extraction volumes, tax receipts or reserve estimates.
NY.GDP.TOTL.RT.ZS Total | Natural resource rents | % GDP
NY.GDP.PETR.RT.ZS Oil | Oil | % GDP
NY.GDP.NGAS.RT.ZS Gas | Natural gas | % GDP
NY.GDP.COAL.RT.ZS Coal | Coal | % GDP
NY.GDP.MINR.RT.ZS Mineral | Minerals | % GDP
NY.GDP.FRST.RT.ZS Forest | Forest | % GDP
@FARMS ARG
Land classes and denominators differ. Irrigation is a share of agricultural land. Fertilizer is per arable hectare. Production index base is 2014-16.
AG.CON.FERT.ZS Inputs | Fertilizer use | kg/ha
AG.LND.IRIG.AG.ZS Water | Irrigated land | % farm
AG.LND.ARBL.HA.PC Arable | Arable land | ha/person
AG.LND.CROP.ZS Crops | Permanent crops | % land
AG.LND.CREL.HA Grain | Cereal area | ha
AG.PRD.CREL.MT Tonnes | Cereal output | t
AG.PRD.LVSK.XD Stock | Livestock production | index
@CONNECTED CHL
ITU country indicators. Subscription totals are connections, not unique people. The shares are internet users within each sex.
IT.NET.BBND Fixed | Fixed broadband | lines
IT.CEL.SETS Mobile | Mobile subscriptions | lines
IT.MLT.MAIN Land | Fixed telephone | lines
IT.MLT.MAIN.P2 Density | Fixed telephone | /100 people
IT.NET.USER.FE.ZS Women | Women online | %
IT.NET.USER.MA.ZS Men | Men online | %
"""


def read_table(archive, table):
    with archive.open(table) as stream:
        yield from csv.DictReader(io.TextIOWrapper(stream, encoding="utf-8-sig"))


def tables(archive, codes):
    meta = {
        row["Series Code"]: row
        for row in read_table(archive, "WDISeries.csv")
        if row["Series Code"] in codes
    }
    if set(meta) != codes or any(
        m["License Type"] != "CC BY-4.0" for m in meta.values()
    ):
        raise ValueError("Missing or unlicensed series", codes - meta.keys())
    rows = defaultdict(dict)
    for row in read_table(archive, "WDICSV.csv"):
        code = row["Indicator Code"]
        if code not in codes:
            continue
        for year in YEARS:
            raw = row[str(year)]
            if not raw:
                continue
            key = (row["Country Code"], year)
            value = float(raw)
            if key in rows[code] or not math.isfinite(value):
                raise ValueError(code, key, raw)
            rows[code][key] = (value, " ")
    return meta, rows


def build():
    atlas = AnnualArchive.from_atlas()
    # The supplemental pages follow the existing FAO and tourism block.
    import zlib

    atlas.base += len(zlib.decompress((FIXTURES / "observations/flags.z").read_bytes()))
    groups = GROUPS.strip().removeprefix("@").split("\n@")
    keys = []
    codes = [line.split()[0] for group in groups for line in group.splitlines()[2:]]
    if len(set(codes)) != len(codes):
        raise ValueError("Duplicate indicator")
    with ZipFile(get("atlas-wdi-20261218.zip", BULK)) as archive:
        if archive.getinfo("WDICSV.csv").date_time[:3] != (2026, 12, 18):
            raise ValueError("WDI edition changed, check licensing and coverage")
        meta, rows = tables(archive, set(codes))
    docs = [
        "# Additional World Development Indicators",
        "",
        "World Bank, December 2026 bulk edition, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Each map uses published annual values for 1990–2025 where available. The World line uses the provider aggregate. Missing observations stay blank.",
        "",
    ]
    for group in groups:
        header, caveat, *lines = group.splitlines()
        key, default = header.split()
        keys.append(key)
        links, fields, signed = [], [], set()
        for line in lines:
            spec, label, unit = line.split(" | ")
            code, short = spec.split()
            if short.startswith("-"):
                short = short[1:]
                signed.add(short)
            links.append("https://data.worldbank.org/indicator/" + code)
            fields.append((label, short, unit, rows[code]))
            docs.extend(
                [
                    f"## [{meta[code]['Indicator Name']}]({links[-1]})",
                    "",
                    f"`{code}` · {' '.join(meta[code]['Source'].split())}",
                    "",
                ]
            )
        atlas.add_group(
            key,
            default,
            provider="WDI",
            tag="World Bank / annual indicators",
            credit=CREDIT,
            caveat=caveat,
            links=links,
            tables=fields,
            signed=signed,
        )
    atlas.groups.extend(
        ["#[cfg(test)]", "const INDICATORS: &[Group] = &[" + ", ".join(keys) + "];"]
    )
    atlas.write(OUT, "indicators", "indicators-flags")
    (OUT / "world-series.md").write_text(
        "\n".join(docs), encoding="utf-8", newline="\n"
    )


if __name__ == "__main__":
    build()
