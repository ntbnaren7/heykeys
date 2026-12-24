"""Synthesize the modelled switch packs. No recorded audio is used.

A keystroke is a series of collisions. Each collision is a short contact pulse that excites
four banks of damped resonators (keycap, switch housing, plate, case), plus an extra bank for
click bars or springs. A switch model fixes the resonators; every take varies the timing,
force, and strike position, so no two takes are copies.
"""

import argparse
from concurrent.futures import ProcessPoolExecutor
import json
import math
from pathlib import Path
import random
import struct
from tempfile import TemporaryDirectory
import wave

from recording_pack import EVENTS, KEYS, MODELLED_CLIPS, MODELLED_TAKES, make_pack


ROOT = Path(__file__).resolve().parent.parent
RATE = 48_000
LENGTH = round(0.200 * RATE)

# tools/switches.json describes every switch. The sound comes from these fields:
#   action    linear, bump, dome, bar (click bar), jacket (click jacket), or spring (buckling spring)
#   contact   collision time in ms; a soft landing is longer and excites fewer high frequencies
#   tick      level of the bright, instantly damped plastic contact sound
#   friction, bounce, rattle, and level (overall loudness, default 1)
#   *Bank     [centre Hz, spread in octaves, resonator count, decay in ms at the centre, level]
SWITCHES = json.loads((ROOT / "tools" / "switches.json").read_text(encoding="utf-8"))

# Larger keys resonate lower and hit harder. Stabilized keys land one end after the other.
KEY_SIZES = {
    "regular": (1.00, 1.00, False), "space": (0.62, 1.20, True), "enter": (0.80, 1.08, True),
    "backspace": (0.83, 1.05, True), "modifier": (0.89, 1.02, False), "navigation": (1.06, 0.95, False),
}
BANKS = ("capBank", "housingBank", "plateBank", "caseBank", "tick", "extraBank")
PRESS = {"capBank": .8, "housingBank": .7, "plateBank": 1.0, "caseBank": 1.0, "tick": 1.0}
TOP_OUT = {"capBank": 1.0, "housingBank": 1.0, "plateBank": .6, "caseBank": .35, "tick": 1.2}
BUMP = {"capBank": .5, "housingBank": 1.0, "plateBank": .3, "caseBank": .1, "tick": .7}
RATTLE = {"capBank": .8, "housingBank": .9, "plateBank": .3, "caseBank": .1, "tick": .8}


def resonators(switch):
    """The fixed physical character of one switch, identical in every take."""
    rng = random.Random(f"{switch['id']}-resonators")
    banks = {}
    for bank in BANKS:
        if bank not in switch:
            continue
        # The tick is the dense, quickly damped top end that every plastic contact produces.
        centre, spread, count, decay, level = switch[bank] if bank != "tick" else (6200, .8, 22, 1.3, switch[bank])
        modes = []
        for index in range(count):
            # Stratified placement avoids gaps and clusters that sound like a single pure tone.
            position = (index + rng.uniform(.15, .85)) / count * 2 - 1
            hz = centre * 2 ** (position * spread * 1.6)
            gain = math.exp(-1.6 * position * position) * rng.uniform(.45, 1) * level / math.sqrt(count)
            modes.append((hz, decay * (centre / hz) ** .7 * rng.uniform(.75, 1.25), gain))
        banks[bank] = modes
    return banks


def collisions(switch, event, stabilized, rng):
    """Return (time in ms, force, contact in ms, weight per bank) for one keystroke."""
    contact, action, bounce = switch["contact"], switch["action"], switch["bounce"]
    hits = []

    def hit(time, force, length, weights):
        hits.append((time, force * rng.uniform(.85, 1.12), length * rng.uniform(.88, 1.12), weights))

    pressed = event == "press"
    landing = 1.2
    if pressed:
        if action == "bump":
            hit(.5, .22, contact * .8, BUMP)
            landing = rng.uniform(3.6, 5.4)
        elif action == "bar":
            hit(.3, .95, .06, {"extraBank": 1.0, "housingBank": .5, "plateBank": .25})
            landing = rng.uniform(5.5, 8.5)
        elif action == "jacket":
            hit(.3, .55, .05, {"extraBank": .8, "housingBank": .4})
            hit(rng.uniform(1.4, 2.2), .85, .05, {"extraBank": 1.0, "housingBank": .5})
            landing = rng.uniform(6.5, 9.5)
        elif action == "spring":
            hit(.3, .8, .09, {"extraBank": 1.0, "plateBank": .6, "housingBank": .5})
            landing = rng.uniform(3.0, 5.0)
        weights, force = dict(PRESS), 1.0
        if action == "spring":
            weights["extraBank"] = .35
    else:
        if action in ("bar", "spring"):
            hit(.3, .6, .07, {"extraBank": 1.0, "housingBank": .4, "plateBank": .2})
            landing = rng.uniform(4.5, 7.5)
        elif action == "jacket":
            hit(.3, .3, .06, {"extraBank": .7, "housingBank": .3})
            landing = rng.uniform(4.0, 6.5)
        # Upstroke: the stem meets the top housing, with less mass behind it.
        weights, force = TOP_OUT, .8
        contact *= .85

    hit(landing, force, contact, weights)
    if stabilized:
        hit(landing + rng.uniform(.5, 2.4), force * rng.uniform(.45, .8), contact, weights)
        for _ in range(rng.randint(2, 3)):
            hit(landing + rng.uniform(2, 15), switch["rattle"] * rng.uniform(.3, .7), .09, RATTLE)
    first = landing + rng.uniform(2.6, 5.2)
    hit(first, force * bounce * rng.uniform(.7, 1.2), contact * 1.15, weights)
    hit(first + rng.uniform(3, 6.5), force * bounce * bounce * rng.uniform(.8, 1.6), contact * 1.3, weights)
    hit(landing + rng.uniform(5, 20), switch["rattle"] * rng.uniform(.1, .35), .1, RATTLE)
    return hits, landing


def resonate(output, drive, begin, end, a, b, injection):
    """Add one damped resonance, excited by the collision pulses in `drive`."""
    y1 = y2 = 0.0
    for n in range(begin, end):
        y = a * y1 + b * y2
        if n in drive:
            y += injection * drive[n]
        output[n] += y
        y2, y1 = y1, y


def keystroke(switch, banks, key, event, take):
    rng = random.Random(f"{switch['id']}-{key}-{event}-{take}")
    size, force, stabilized = KEY_SIZES[key]
    hits, landing = collisions(switch, event, stabilized, rng)
    # A keycap edge, a different finger speed, and neighbouring keys shift every take slightly.
    tension = size * rng.uniform(.985, 1.015)
    output = [0.0] * LENGTH

    for bank, modes in banks.items():
        drive = {}
        for time, strength, contact, weights in hits:
            if bank not in weights:
                continue
            start = round(time * RATE / 1000)
            width = max(2, round(contact * RATE / 1000 * (1 + .4 * (1 - size))))
            pulse = [math.sin(math.pi * (n + .5) / width) ** 2 * (1 + .5 * rng.gauss(0, 1)) for n in range(width)]
            scale = strength * weights[bank] * force * 2 / width
            for n, value in enumerate(pulse):
                drive[start + n] = drive.get(start + n, 0) + value * scale
        if not drive:
            continue
        begin, last = min(drive), max(drive)
        for hz, decay, gain in modes:
            hz *= (tension if bank not in ("extraBank", "tick") else tension ** .3) * rng.uniform(.994, 1.006)
            if hz > 17_000:
                continue
            # The strike position decides how strongly each resonance is excited.
            gain *= rng.uniform(.35, 1.25)
            damping = math.exp(-1000 / (decay * RATE))
            turn = 2 * math.pi * hz / RATE
            a, b = 2 * damping * math.cos(turn), -damping * damping
            injection = gain * damping * math.sin(turn)
            end = min(LENGTH, last + round(decay * RATE / 1000 * 10))
            resonate(output, drive, begin, end, a, b, injection)

    # Sliding plastic: quiet band-limited noise that fades once the stem lands.
    low = high = 0.0
    slide = switch["friction"] * (1 if event == "press" else .7)
    for n in range(min(LENGTH, round((landing + 22) * RATE / 1000))):
        ms = n * 1000 / RATE
        level = min(1, ms / .6) if ms < landing else math.exp((landing - ms) / 5)
        noise = rng.gauss(0, 1)
        low += .55 * (noise - low)
        high += .22 * (low - high)
        output[n] += slide * level * (low - high)
    return output


def energy(samples):
    return math.sqrt(sum(value * value for value in samples) / 480)


def limit(value, knee=.6, ceiling=.95):
    """Round off the few samples at the tip of a hard impact instead of turning the whole switch down."""
    excess = abs(value) - knee
    if excess <= 0:
        return value
    return math.copysign(knee + (ceiling - knee) * math.tanh(excess / (ceiling - knee)), value)


def build(switch, output):
    banks = resonators(switch)
    clips = {(key, event, take): keystroke(switch, banks, key, event, take)
             for event in EVENTS for key in KEYS for take in range(1, MODELLED_TAKES + 1)}
    # Match loudness between switches on ordinary keys.
    regular = [energy(clips["regular", "press", take]) for take in range(1, MODELLED_TAKES + 1)]
    gain = .13 * switch.get("level", 1) * len(regular) / sum(regular)

    manifest = {
        "id": f"modelled-{switch['id']}", "mode": "modelled",
        "switchBrand": "HeyClicks", "switchModel": switch["name"], "switchFeel": switch["feel"],
        "switchMechanism": switch["mechanism"], "board": "Modelled keyboard", "mount": switch["mount"],
        "caseMaterial": switch["case"], "plate": switch["plate"], "keycaps": switch["caps"],
        "stabilizers": "Modelled", "mods": switch["mods"], "microphone": "None",
        "setup": "Synthesized from a model of the collisions inside a switch. Not a recording.",
        "recordedBy": "HeyClicks", "recordedOn": "Unknown", "license": "MIT",
        "source": "tools/switch_synth.py", "edits": "None. Every sample is generated.",
        "licenseNotice": (ROOT / "LICENSE").read_text(encoding="utf-8"), "soundTags": switch["tags"],
    }
    with TemporaryDirectory(prefix="heyclicks-") as directory:
        scratch = Path(directory)
        (scratch / "recording.json").write_text(json.dumps(manifest), encoding="utf-8")
        for (key, event, take), clip in clips.items():
            pcm = [round(limit(value * gain) * 32767) for value in clip]
            end = max(index for index, value in enumerate(pcm) if abs(value) > 16) + 1
            fade = min(end, 240)
            for n in range(fade):
                pcm[end - 1 - n] = round(pcm[end - 1 - n] * n / fade)
            with wave.open(str(scratch / f"{key}-{event}-{take}.wav"), "wb") as wav:
                wav.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
                wav.writeframes(struct.pack(f"<{end}h", *pcm[:end]))
        assert all((scratch / name).exists() for name in MODELLED_CLIPS)
        pack_id, data = make_pack(scratch)
    path = output / f"{pack_id}.heyclicks"
    path.write_bytes(data)
    return f"{path.name}  {len(data) // 1024} KB"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("switches", nargs="*", help="switch ids to build (default: all)")
    parser.add_argument("--output", type=Path, default=ROOT / "library" / "modelled")
    args = parser.parse_args()
    known = {switch["id"]: switch for switch in SWITCHES}
    unknown = [name for name in args.switches if name not in known]
    if unknown:
        parser.error(f"unknown switch: {', '.join(unknown)}")
    chosen = [known[name] for name in args.switches] or SWITCHES
    args.output.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor() as pool:
        for line in pool.map(build, chosen, [args.output] * len(chosen)):
            print(line)


if __name__ == "__main__":
    main()
