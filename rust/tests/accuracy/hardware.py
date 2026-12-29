"""Compare Blargg cartridge RAM signatures. Diagnostic failures stay visible."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import re
from collections import Counter
import subprocess
import sys

build, roms = (Path(s).resolve() for s in sys.argv[1:])
cases = sorted(p for group in ("dmg_sound", "mem_timing-2", "oam_bug")
               for p in (roms / group).rglob("*.gb"))
if len(cases) != 26:
    sys.exit("Expected 26 device cartridges")


def run(command):
    try:
        result = subprocess.run(command, capture_output=True, text=True, timeout=90)
    except subprocess.TimeoutExpired:
        return {"status": "HOST_TIMEOUT"}
    if result.returncode:
        return {"status": "ERROR", "detail": result.stderr[-512:]}
    for line in result.stdout.splitlines():
        if line.startswith("RAM "):
            _, code, detail = line.split(" ", 2)
            return {"status": "PASS" if code == "0" else "FAIL", "code": int(code),
                    "detail": detail}
    return {"status": "NO_RESULT", "detail": result.stdout[-256:]}


def compare(path):
    return {"test": str(path.relative_to(roms)),
            "rust": run([build / "runner", path, "--ram"]),
            "sameboy": run([build / "hardware", "rom", path])}


out = build.parent
failed = False
errors = False
with ThreadPoolExecutor(6) as pool, (out / "roms.jsonl").open("w") as log:
    results = []
    for row in pool.map(compare, cases):
        print(json.dumps(row), file=log, flush=True)
        results.append(row)
        for engine in ("rust", "sameboy"):
            status = row[engine]["status"]
            if status != "PASS":
                print(engine, status, row["test"])
                failed = True
                errors |= status in ("ERROR", "HOST_TIMEOUT")

# Extra diagnostic only. Keep the original result in the strict checks.
# Blargg's standalone timing_effect writes a long trace past BFFF and into
# the WRAM program. Replace the output cursor store by an equal-time load.
# The saved AF is restored immediately afterwards. CRC and status stay intact.
case = roms / "oam_bug/rom_singles/7-timing_effect.gb"
if any(row["test"] == str(case.relative_to(roms)) and
       all(row[key]["status"] == "NO_RESULT" for key in ("rust", "sameboy"))
       for row in results):
    data = bytearray(case.read_bytes())
    writer = bytes.fromhex("e5 f5 fa 83 d8 6f fa 84 d8 67 23 36 00 7d ea 83 d8 7c ea 84 d8 2b f1 77 e1 c9")
    if data.count(writer) != 1:
        sys.exit("Unrecognized cartridge output routine")
    data[data.index(writer) + 14] = 0xfa
    diagnostic = build / "bounded-output.gb"
    diagnostic.write_bytes(data)
    for engine, command in (("rust", [build / "runner", diagnostic, "--ram"]),
                            ("sameboy", [build / "hardware", "rom", diagnostic])):
        result = run(command)
        print(engine, "bounded-output diagnostic", result["status"])
        errors |= result["status"] in ("ERROR", "HOST_TIMEOUT")
        failed |= result["status"] != "PASS"

for group in sorted({row["test"].split("/")[0] for row in results}):
    for engine in ("rust", "sameboy"):
        counts = Counter(row[engine]["status"] for row in results
                         if row["test"].startswith(group + "/"))
        print(group, engine, dict(counts))

# Require all summary lines even when a probe exits early or changes its output.
probes = {"reads": ["READ"] * 16, "irq": ["IRQ"], "timer": ["TIMER"], "dma": ["DMA"],
          "bus": ["BUS"] * 2, "apu": ["WAVE"] + ["APU"] * 4}
for mode in ("ppu", "control", "aligned", "aligned-control", "guest", "guest-control"):
    probes[mode] = ["BGP", "SCX", "PPU"]

for mode, expected in probes.items():
    path = out / (mode + ".log")
    with path.open("w") as log:
        try:
            subprocess.run([build / "hardware", mode], stdout=log,
                           stderr=subprocess.STDOUT, timeout=30, check=True)
        except (subprocess.SubprocessError, OSError) as exc:
            print(mode, "ERROR", exc)
            errors = True
    found = []
    for line in path.read_text().splitlines():
        if not line.startswith(tuple(name + " " for name in expected)):
            continue
        print(mode, line)
        found.append(line.split()[0])
        values = re.findall(r"different=(\d+)", line)
        errors |= len(values) != (2 if line.startswith("PPU ") else 1)
        failed |= any(map(int, values))
    if found != expected:
        print(mode, "missing or unexpected summaries", found)
        errors = True

sys.exit(2 if errors else int(failed))
