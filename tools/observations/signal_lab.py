"""Prepare air-line tables and measured interferometer replays. No model waveforms."""

import gzip
import html
import json
import re
from collections import defaultdict
from decimal import Decimal

import numpy as np
from io_data import emit, get, rec
from scipy import signal

NIST = "https://physics.nist.gov/PhysRefData/Handbook/Tables/"
ATOMS = """neon helium hydrogen argon mercury sodium iron lithium potassium calcium magnesium zinc krypton xenon oxygen carbon nitrogen copper silicon sulfur titanium chromium cobalt nickel silver gold barium strontium rubidium manganese vanadium tungsten cadmium"""
CATALOG = "https://gwosc.org/eventapi/json/GWTC-1-confident/"
RATE = 4096
# Half a second around the catalog's rounded GPS epoch. Frequency bins refer
# to a zero-padded 256-sample Hann window, not independent 4 Hz resolution.
OFFSET = np.arange(-1536, 513, 2)


def lines():
    for atom in ATOMS.split():
        url = NIST + atom + "table2.htm"
        page = get("nist-" + atom + ".htm", url).read_text(encoding="latin1")
        air = re.split(r"Air\s*<br[^>]*>\s*Wavelength", page, flags=re.IGNORECASE)
        if len(air) != 2:
            raise ValueError("Missing air wavelength header", atom)
        by_ion = defaultdict(dict)
        for row in re.findall(
            r"<tr[^>]*>(.*?)</tr>", air[1], re.DOTALL | re.IGNORECASE
        ):
            fields = [
                html.unescape(re.sub(r"<[^>]*>", "", v)).strip()
                for v in re.findall(
                    "<td[^>]*>(.*?)</td>", row, re.DOTALL | re.IGNORECASE
                )
            ]
            if len(fields) < 3 or not re.fullmatch(r"[A-Z][a-z]? I{1,2}", fields[2]):
                continue
            strength = re.match(r"(\d+(?:\.\d+)?)", fields[0])
            wave = re.fullmatch(r"\d+(?:\.\d+)?", fields[1])
            if not strength or not wave:
                continue
            nm = Decimal(wave[0]) / 10
            if Decimal(380) <= nm <= Decimal(780) and float(strength[0]) > 0:
                band = by_ion[fields[2]]
                if nm in band and band[nm] != float(strength[0]):
                    raise ValueError(atom, nm)
                band[nm] = float(strength[0])
        for species, data in sorted(by_ion.items()):
            if len(data) < 4:
                continue
            waves = sorted(data)
            ion = species.split()[1]
            yield rec(
                atom + "-" + ion,
                atom.title() + " / " + species,
                "Neutral" if ion == "I" else "Singly ionized",
                "NIST / Strong Lines",
                url,
                "Air wavelengths, 380-780 nm. Relative tabular intensities depend on the source. Symbolic colors. Width is decorative.",
                "nm",
                [float(w) for w in waves],
                [str(w) for w in waves],
                [("Intensity", "rel.", [data[w] for w in waves])],
                aliases=species + " emission",
            )


def detector(event, info, station):
    (row,) = [
        entry
        for entry in info["strain"]
        if entry["detector"] == station
        and entry["format"] == "txt"
        and entry["duration"] == 32
        and entry["sampling_rate"] == RATE
    ]
    page = get(event + station + ".txt.gz", row["url"])
    with gzip.open(page, "rt") as f:
        assert (
            station in next(f)
            and str(RATE) in next(f)
            and str(row["GPSstart"]) in next(f)
        )
        raw = np.loadtxt(f)
    assert len(raw) == 32 * RATE and np.isfinite(raw).all()
    ix = round((info["GPS"] - row["GPSstart"]) * RATE)
    assert 12 * RATE < ix < 20 * RATE
    # Median Welch spectrum of the detector's own off-event data. Apply a
    # smooth bandpass after whitening. No time shift, coincidence rule or sign flip.
    noise = np.concatenate((raw[: ix - 2 * RATE], raw[ix + 2 * RATE :]))
    freq, psd = signal.welch(noise, fs=RATE, nperseg=2 * RATE, average="median")
    assert np.all(psd > 0)
    spectrum = np.fft.rfft(raw * signal.windows.tukey(len(raw), 0.1))
    bins = np.fft.rfftfreq(len(raw), 1 / RATE)
    white = np.fft.irfft(spectrum / np.sqrt(np.interp(bins, freq, psd)))
    sos = signal.butter(4, [35, 350], fs=RATE, btype="bandpass", output="sos")
    filtered = signal.sosfiltfilt(sos, white)
    filtered /= np.std(filtered[ix - 10 * RATE : ix - 2 * RATE])
    # 32..352 Hz by 4 Hz. Magnitude is relative to that detector's own
    # median off-event bin, square-root scaled up to 16x median to retain transient peaks.
    slices = np.lib.stride_tricks.sliding_window_view(filtered, 256)

    def power(indices):
        return np.abs(np.fft.rfft(slices[indices] * np.hanning(256), n=1024, axis=1))[
            :, 8:89
        ]

    ref = np.median(power(np.arange(ix - 10 * RATE, ix - 2 * RATE, 64)), axis=0)
    image = np.rint(
        np.sqrt(np.clip(power(ix + OFFSET - 128) / ref / 16, 0, 1)) * 255
    ).astype(np.uint8)
    return np.round(filtered[ix + OFFSET], 5).tolist(), image.T.tolist()


def events():
    catalog = json.loads(get("gw-catalog.json", CATALOG).read_bytes())["events"]
    for event, summary in sorted(catalog.items()):
        if event.startswith("GW170817"):
            continue  # Different source class and long duration. No short-window proxy.
        info = json.loads(get(event + ".json", summary["jsonurl"]).read_bytes())[
            "events"
        ][event]
        assert info["GPS"] == summary["GPS"]
        traces, images = [], []
        for name, station in [("Hanford H1", "H1"), ("Livingston L1", "L1")]:
            values, image = detector(event, info, station)
            traces.append((name, "RMS", values))
            images.append(image)
        x = OFFSET * 1000 / RATE
        page = rec(
            event,
            info["commonName"],
            "Binary black hole / GWTC-1",
            "LIGO / GWOSC / GPS " + str(info["GPS"]),
            "https://gwosc.org/eventapi/html/GWTC-1-confident/"
            + info["commonName"]
            + "/v"
            + str(info["version"])
            + "/",
            "Filtered detector data and noise. Relative to catalog GPS. 35-350 Hz, whitened against each detector's off-event spectrum.",
            "ms",
            x.tolist(),
            [f"{v:+.2f}" for v in x],
            traces,
            overlay=True,
        )
        for field, bins in zip(page["series"], images, strict=True):
            field["power"] = bins
        yield page


if __name__ == "__main__":
    emit("elements", lines())
    emit("chirps", events())
