#!/usr/bin/env python3
"""Cuts the game's few real recordings out of public films, and writes where they are from.

    cut.py FOLDER_OF_SOURCES [FFMPEG]

Needs numpy, soundfile and ffmpeg with libvorbis. Each source is fetched once, from the page named in SOURCES.md. Everything here is a
work of the United States government, marked as public domain where it is published. Nothing else may be
added. No words are kept but those of one song: see "Voices" in SOURCES.md.
"""

import html
import json
import re
import struct
import subprocess
import sys
import urllib.request
from pathlib import Path

import numpy as np
import soundfile as sf

RATE = 32_000
# Blades a second over the tail of a Black Hawk at full speed: four, at 27 radians a second.
BEAT = 4 * 27 / (2 * np.pi)
HERE = Path(__file__).parent
SERVICES = {"F": "US Air Force", "A": "US Army", "Z": "US National Guard", "M": "US Marine Corps", "N": "US Navy"}
# Sounds from the Park Service's own gallery, which says of all of them: "The files are in the public domain".
GALLERY = "https://www.nps.gov/subjects/sound/gallery.htm"
AGENT = {"User-Agent": "Mozilla/5.0"}

# name: source, stretches in seconds, what it is, and how to treat it:
#   "beat"   move time a little so that every blade passes on the beat, BEAT to the second, the first at 0
#   "blow"   one short sound: as loud as its peak, and nothing below 250 Hz, which is only the wind
#   "breath" nothing below 350 Hz
FLIGHT = {
    "cabin": ("dvids-992308", [(27, 47)], "inside an F-22, flying"),
    "cabin-calm": ("dvids-976134", [(90, 104)], "inside an F-22, flying more slowly"),
    "cabin-hard": ("dvids-1013531", [(12, 28)], "inside an F-22, harder"),
    "cabin-pull": ("dvids-992308", [(56.4, 60.6)], "inside an F-22, pulling"),
    "idle": ("dvids-1030044", [(90, 102)], "an F-22 idling in a hangar at Elmendorf"),
    "dry": ("dvids-886588", [(108, 120)], "an F-22 at high power on the runway"),
    "burner": ("dvids-478567", [(61, 69)], "an F-22 in afterburner at Elmendorf"),
    "burner-near": ("dvids-768910", [(70.2, 79.3)], "F-22s taking off at Elmendorf"),
    "moan-1": ("dvids-481165", [(106.9, 109.3)], "an F-22 taxiing: a touch of power"),
    "moan-2": ("dvids-481165", [(111.0, 114.0)], "the same"),
    "moan-3": ("dvids-481165", [(121.7, 125.4)], "the same"),
    # A pilot's own breath, drawn through a mask in an altitude chamber.
    "breath-1": ("dvids-995799", [(265.38, 266.82)], "a pilot breathing in through a mask", "breath"),
    "breath-2": ("dvids-995799", [(262.02, 263.05)], "the same", "breath"),
    "breath-3": ("dvids-995799", [(441.45, 442.95)], "the same", "breath"),
    "breath-4": ("dvids-995799", [(281.2, 282.2)], "the same", "breath"),
    "apu": ("dvids-789527", [(42.6, 51.9)], "an F-22's small turbine, running before the engines"),
}
HELO = {
    "helo-hover": ("dvids-641245", [(12, 24)], "a Black Hawk hovering over snow", "beat"),
    "helo-ground": ("dvids-885529", [(177, 197)], "a Black Hawk turning on the ground", "beat"),
    "helo-slap": ("dvids-11107", [(85.2, 91.0)], "a Black Hawk coming down to land: the slap", "beat"),
    "helo-cabin": ("dvids-384552", [(100, 118)], "inside an Alaskan rescue helicopter in the hover, door open"),
    "geese": ("nps-canada-geese", [(0.2, 3.1)], "Canada geese"),
    "cranes": ("nps-sandhill-crane", [(0.1, 6.0)], "sandhill cranes, Denali"),
    "gulls": ("nps-western-gull", [(0.1, 4.6)], "a gull"),
    "helo-cruise": ("dvids-132667", [(104, 122)], "inside a Black Hawk, cruising"),
}
GROUND = {
    "dawn": ("nps-7ec91ef9-13c5-40d5-b657-3d0d657dec94", [(33.5, 53.5), (86.5, 91)], "a varied thrush at dawn, Glacier Bay"),
    "building": ("dvids-590562", [(482, 494)], "the inside of an F-22 squadron's building"),
    "crowd": ("dvids-949925", [(11.9, 22.6), (27.2, 33.2)], "a hall full of soldiers and airmen"),
    "kit": ("dvids-453125", [(150.6, 157.3), (131, 138)], "straps, buckles and cloth in a life support shop"),
    "cart": ("dvids-1019853", [(61, 73)], "a ground power cart by an E-3 at Elmendorf"),
    "line": ("dvids-1020895", [(52.5, 58), (76, 79)], "the flight line at Elmendorf, engines running"),
    "racks": ("dvids-841087", [(64, 77)], "inside a KC-135, the E-3's sister, on ground power"),
    "crew": ("dvids-348236", [(240, 256)], "in the back of an E-3, flying"),
    # A footstep is a soft push with a few grains of grit in it, and hardly any thud.
    "step-1": ("dvids-999538", [(13.345, 13.47)], "boots on a road at dawn", "blow"),
    "step-2": ("dvids-999538", [(22.030, 22.13)], "the same", "blow"),
    "step-3": ("dvids-999538", [(108.665, 108.80)], "the same", "blow"),
    "step-4": ("dvids-999538", [(13.635, 13.83)], "the same", "blow"),
    "step-5": ("dvids-999538", [(12.885, 13.05)], "the same", "blow"),
    "step-6": ("dvids-999538", [(14.125, 14.26)], "the same", "blow"),
    "grit-1": ("dvids-962380", [(343.31, 343.50)], "boots on tarmac", "blow"),
    "grit-2": ("dvids-962380", [(343.61, 343.76)], "the same", "blow"),
    # Single sounds, each begun a hair before it starts.
    "door-shut": ("dvids-819479", [(71.76, 72.45)], "a door in a dormitory at Incirlik"),
    "door-bar": ("dvids-819479", [(105.42, 105.85)], "the same place: a door pushed"),
    "latch": ("dvids-819479", [(75.85, 76.12)], "the same place: a latch"),
    "buckle-1": ("dvids-453125", [(168.63, 168.95)], "metal on metal in a life support shop"),
    "buckle-2": ("dvids-453125", [(81.64, 82.0)], "the same"),
    "buckle-3": ("dvids-670340", [(72.51, 72.85)], "a locker in a dormitory"),
    "clink": ("dvids-453125", [(155.12, 155.5)], "a clink in a life support shop"),
    "set-down": ("dvids-453125", [(220.85, 221.2)], "something put down in a life support shop"),
    "old-jet": ("dvids-846416", [(4, 18)], "an E-3 taxiing past"),
}


# Only for the flypast. The song is kept whole and from the first second of the film, because the game knows its
# phrases by the time: guns-audio/src/anthem.rs. A smaller rate is enough for loudspeakers.
ANTHEM = {
    "anthem": ("dvids-943685", [(0, 105.6)], "an airman, a tanker's crew chief, sings The Star-Spangled Banner"),
    "stand": ("dvids-824432", [(40.2, 47.4)], "a stadium's crowd at Pittsburgh"),
}


def fetch(source, folder):
    """The sound of a source as a file, and what its page says about it."""
    wave, notes = folder / f"{source}.wav", folder / f"{source}.json"
    if not (wave.exists() and notes.exists()):
        kind, number = source.split("-", 1)
        if kind == "dvids":
            page = f"https://www.dvidshub.net/video/{number}"
            text = urllib.request.urlopen(urllib.request.Request(page, headers=AGENT), timeout=60).read().decode("utf8", "replace")
            plain = re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", re.sub(r"<(script|style).*?</\1>", " ", text, flags=re.S))))
            file = re.search(r"https?://[^\"' ]+\.mp4", text).group(0)
            title = re.search(r"This work, (.*?) , (?:by |identified by |must comply)", plain).group(1)
            # The second part of a VIRIN begins with a letter for the service.
            # Older pages have none, and say only that it is the military's. Any other letter is somebody else: refused.
            virin = re.search(r"VIRIN: \d+-(\w)", plain)
            service = SERVICES[virin.group(1)] if virin else "US military"
            note = {"page": page, "free": "PUBLIC DOMAIN" in plain, "title": title, "by": service}
        elif not re.match(r"[0-9a-f]{8}-", number):
            page = f"https://www.nps.gov/subjects/sound/sounds-{number}.htm"
            text, all_of_them = (urllib.request.urlopen(urllib.request.Request(p, headers=AGENT), timeout=60).read().decode("utf8", "replace") for p in (page, GALLERY))
            file = re.search(r"https://www\.nps\.gov/nps-audiovideo[^\"]*mp3", text).group(0)
            free = "files are in the public domain" in re.sub(r"\s+", " ", all_of_them)
            note = {"page": page, "free": free, "title": number.replace("-", " ").capitalize(), "by": "National Park Service"}
        else:
            page = f"https://npgallery.nps.gov/AssetDetail/{number}"
            text = urllib.request.urlopen(urllib.request.Request(page, headers=AGENT), timeout=60).read().decode("utf8", "replace")
            file = f"https://npgallery.nps.gov/GetAsset/{number}/original.mp3"
            note = {"page": page, "free": "public domain" in text.lower(), "title": "A varied thrush at Bartlett Cove", "by": "National Park Service"}
        if not wave.exists():
            subprocess.run([FFMPEG, "-y", "-v", "error", "-user_agent", AGENT["User-Agent"], "-i", file, "-vn", "-ar", "48000", str(wave)], check=True)
        notes.write_text(json.dumps(note, indent=1))
    note = json.loads(notes.read_text())
    assert note["free"], f"{source} is not marked as public domain"
    return wave, note


def without_low(sound, hz):
    spectrum = np.fft.rfft(sound)
    f = np.fft.rfftfreq(len(sound), 1 / 48_000)
    return np.fft.irfft(spectrum / np.sqrt(1 + (hz / np.maximum(f, 1e-3)) ** 8), len(sound))


def on_the_beat(sound):
    """Move time so that the blows of the blades come BEAT times a second exactly, the first at the start."""
    fine, rate = 48, 1_000
    bright = without_low(sound, 150)
    envelope = np.abs(bright[: len(bright) // fine * fine]).reshape(-1, fine).max(1)
    envelope = envelope / envelope.mean() - 1
    t = np.arange(len(envelope)) / rate
    # Its own rate first, then how it wanders: the turn of the beat against a steady one, over a second.
    pad = 1 << 18
    spectrum = np.abs(np.fft.rfft(envelope * np.hanning(len(envelope)), pad))
    hz = np.fft.rfftfreq(pad, 1 / rate)
    near = (hz > 16.4) & (hz < 18.6)
    own = hz[near][spectrum[near].argmax()]
    window = np.hanning(900)
    turn = np.convolve(envelope * np.exp(-2j * np.pi * own * t), window / window.sum(), "same")
    beats = own * t + np.unwrap(np.angle(turn)) / (2 * np.pi)
    # Where in the beat the blow falls.
    share = beats % 1
    shape = np.array([envelope[(share >= k / 40) & (share < (k + 1) / 40)].mean() for k in range(40)])
    beats = beats - (shape.argmax() + 0.5) / 40
    first, last = int(np.ceil(beats[0] + 0.5)), int(beats[-1] - 0.5)
    at = np.arange(int((last - first) / BEAT * 48_000)) / 48_000
    source = np.interp(at * BEAT + first, beats, t) * 48_000
    # Four times as fine, so that reading between samples costs nothing that can be heard.
    many = np.fft.irfft(np.fft.rfft(sound), 4 * len(sound)) * 4
    print(f"  its own beat {own:.2f} Hz; blow {shape.max() + 1:.2f} times the mean")
    return np.interp(source * 4, np.arange(len(many)), many)


def cut(wave, stretches, how=""):
    """One side, joined with short fades, as loud as every other cut."""
    parts, fade = [], int(0.05 * 48_000)
    for a, b in stretches:
        sound, rate = sf.read(wave, start=int(a * 48_000), stop=int(b * 48_000), always_2d=True)
        assert rate == 48_000
        part = sound.mean(1)
        if parts:
            up = np.sin(np.linspace(0, np.pi / 2, fade))
            parts[-1][-fade:] = parts[-1][-fade:] * up[::-1] + part[:fade] * up
            part = part[fade:]
        parts.append(part.copy())
    out = np.concatenate(parts)
    out -= out.mean()
    if how == "beat":
        out = on_the_beat(out)
    if how in ("blow", "breath"):
        out = without_low(out, 250 if how == "blow" else 350)
    if how == "blow":
        return out * 0.7 / np.abs(out).max()
    return out * min(0.12 / np.sqrt((out**2).mean()), 0.89 / np.abs(out).max())


def pack(name, cuts, folder, quality, rate=RATE):
    clips, seconds = [], 0
    for clip, (source, stretches, _, *how) in cuts.items():
        wave, _ = fetch(source, folder)
        sound = cut(wave, stretches, *how)
        seconds += len(sound) / 48_000
        plain = folder / "cut.wav"
        sf.write(plain, sound, 48_000, subtype="PCM_24")
        ogg = subprocess.run([FFMPEG, "-v", "error", "-i", str(plain), "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-ar", str(rate), "-ac", "1", "-c:a", "libvorbis",
                              "-q:a", str(quality), "-f", "ogg", "-"], capture_output=True, check=True).stdout
        clips.append((clip.encode(), ogg))
    at = 8 + 24 * len(clips)
    head = b"GSND" + struct.pack("<I", len(clips))
    for clip, ogg in clips:
        head += struct.pack("<16sII", clip, at, len(ogg))
        at += len(ogg)
    (HERE / f"{name}.gsn").write_bytes(head + b"".join(ogg for _, ogg in clips))
    print(f"{name}: {len(clips)} clips, {seconds:.0f} s, {at / 1e3:.0f} kB")


def credits(folder):
    lines = [
        "# Where the real sounds come from\n",
        "Written by `cut.py`. Every recording is a work of the United States government and is marked as public",
        "domain on the page it came from. The Department of Defense and the National Park Service do not endorse",
        "this game. The Defense Department's terms are at https://www.dvidshub.net/about/copyright and the Park",
        "Service's at https://www.nps.gov/aboutus/disclaimer.htm. Each page names whoever held the camera.\n",
        "| Clip | What it is | Made by | Page |",
        "| --- | --- | --- | --- |",
    ]
    for clip, (source, stretches, what, *_) in {**FLIGHT, **HELO, **GROUND, **ANTHEM}.items():
        _, note = fetch(source, folder)
        when = ", ".join(f"{a:g} to {b:g} s" for a, b in stretches)
        lines.append(f"| `{clip}` | {what} | {note['by']} | [{note['title'].replace('|', '/')}]({note['page']}), {when} |")
    lines += [
        "\n## Voices\n",
        "No clip may hold words that anyone could make out: the people in these films did not agree to be in a game.",
        "`crowd` is a hall of about a hundred people a long way from the microphone, and is only ever played as short,",
        "overlapping scraps in random order. So is `stand`.\n",
        "`anthem` is the one exception: a performance in public, in uniform, of a song everybody knows, by one airman",
        "for an official film. She is not named in the game.\n",
    ]
    (HERE / "SOURCES.md").write_text("\n".join(lines))


if __name__ == "__main__":
    sources = Path(sys.argv[1])
    FFMPEG = sys.argv[2] if len(sys.argv) > 2 else "ffmpeg"
    pack("flight", FLIGHT, sources, 4)
    pack("helo", HELO, sources, 4)
    pack("ground", GROUND, sources, 2)
    pack("anthem", ANTHEM, sources, 1, 16_000)
    credits(sources)
