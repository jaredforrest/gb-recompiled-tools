"""Run the pinned public cartridges in separate processes, failing on DMG regressions."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys

runner, blargg, moon = (Path(arg).resolve() for arg in sys.argv[1:])
cpu = sorted((blargg / "cpu_instrs").rglob("*.gb"))
acceptance = sorted((moon / "build/acceptance").rglob("*.gb"))
if len(cpu) != 12 or len(acceptance) != 75:
    sys.exit("Expected 12 CPU ROMs and 75 acceptance ROMs. Check pinned versions and build.")
cases = cpu + [blargg / "instr_timing/instr_timing.gb"] + acceptance


def run(path):
    group = "dmg"
    if path in acceptance:
        if path.stem.endswith(("-S", "-sgb", "-sgb2", "-mgb", "-dmg0")):
            group = "other-model"
    else:
        group = "blargg"
    try:
        p = subprocess.run([runner, path], capture_output=True, text=True, timeout=30)
        status = next((x for x in p.stdout.splitlines() if " pc=" in x), "ERROR no status")
        if p.returncode:
            status = f"ERROR {p.returncode} {p.stderr[-100:]!r}"
    except subprocess.TimeoutExpired:
        status = "TIMEOUT host"
    return group, path.name, status


failed = False
with ThreadPoolExecutor(5) as pool:
    for group, name, status in pool.map(run, cases):
        print(group, name, status, flush=True)
        if not status.startswith("PASS ") and not (
            group == "other-model" and status.startswith("FAIL ")
        ):
            failed = True
sys.exit(int(failed))
