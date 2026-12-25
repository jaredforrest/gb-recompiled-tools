"""Generate an original four-bank test fixture. No external cartridge needed."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

scan, select, cc = sys.argv[1:4]
local = sys.argv[4:]
if local:
    filename, trace, budget = local
    filename, trace = Path(filename).resolve(), Path(trace).resolve()
harness = Path(__file__).resolve().with_name("test.c")
rom = bytearray(65536)
pcs = bytearray(len(rom))
rom[0x100:0x103] = bytes.fromhex("c3 50 01")
pcs[0x100] = 3
rom[0x147:0x149] = bytes([0x11, 1])
expected = set()
for base in (0x150, 0x8200):
    for slot, ins in enumerate(("3c", "80", "cb 11", "34", "af", "77", "3e 92", "2b")):
        arm = bytes.fromhex(ins)
        start = base + 16*slot
        join = start + (2 if slot < 4 else 3) + len(arm)
        branch = (bytes([0x20+8*slot, len(arm)]) if slot < 4 else
                  bytes([0xc2+8*(slot-4)]) + (join-(0x4000 if base>=0x8000 else 0)).to_bytes(2,"little"))
        rom[start:join+1] = branch + arm + b"\xc9"
        pcs[start] = pcs[join] = 3
        expected.add(start+len(branch))

# Same PC in two switched banks plus an uncompiled neighboring bank.
for pos in (0x8700, 0xc700):
    rom[pos:pos+2]=bytes([0x3c if pos==0x8700 else 0x05,0xc9])
    pcs[pos:pos+2]=bytes([3,1])

# Independent fusible sequences cover register aliases, stores and OAM guards.
for index,code in enumerate(("78 81 47 0d 09 77", "7e 23 b6 57", "3c 8f 97 9b b2 e6 19")):
    start=0x500+index*16
    pos=start
    for byte in bytes.fromhex(code+" c9"):
        rom[pos]=byte
        pcs[pos]=1
        pos+=1
    pcs[start]=3
    if index==2:
        pcs[pos-2]=0  # immediate operand

# Reject HALT, a colliding immediate, an indirect jump, an excessive path and a window crossing.
for i, arm in enumerate((b"\x76", b"\x01", b"\xe9", b"\x77\x00", bytes(9))):
    p = 0x300+16*i
    rom[p:p+3+len(arm)] = bytes([0x28,len(arm)])+arm+b"\xc9"
    pcs[p] = pcs[p+2+len(arm)] = 3
rom[0x3ffd:0x4001] = bytes.fromhex("28 01 00 c9")
pcs[0x3ffd] = pcs[0x4000] = 3
rom[0x14d] = -sum(rom[0x134:0x14d])-25 & 255
rom[0x14e:0x150] = (sum(rom)&65535).to_bytes(2,"big")

def run(*args, **kw):
    subprocess.run(args, check=True, **kw)

with tempfile.TemporaryDirectory() as tmp:
    os.chdir(tmp)
    if local:
        folder = Path("analysis")
        Path("cart.gb").write_bytes(filename.read_bytes())
        run(scan,"cart.gb",folder,trace,budget)
    else:
        Path("cart.gb").write_bytes(rom)
        Path("trace").write_bytes(pcs)
        Path("bad").write_bytes(pcs[:-1])
        if not subprocess.run([scan,"cart.gb","badout","bad","1"]).returncode:
            raise RuntimeError("accepted truncated map")
        for limit in (0, 3, 100):
            folder = Path(str(limit))
            run(scan,"cart.gb",folder,"trace",str(limit))
            result = (folder/"pcs").read_bytes()
            added = {i for i,x in enumerate(result) if x!=pcs[i]}
            if added != set(sorted(expected)[:limit]) or any(result[i]!=3 for i in added):
                raise RuntimeError(f"unexpected selection {added}")
    out = Path("generated")
    run(select,"--reachable-only","--use-trace",folder/"entries.txt","--limit","0",
        "cart.gb","-o",out,env=dict(os.environ,S3_PC_MAP=str(folder/"pcs")))
    if not local:
        shutil.copytree(out, "original")
        run(sys.executable,harness.with_name("compact.py"),out)
        run(sys.executable,harness.with_name("dispatch_test.py"),"original",out,cc)
        shutil.copytree("original","profile")
        run(sys.executable,harness.with_name("fuse.py"),"profile","--profile-eligible")
        for path in Path("profile").glob("cart_funcs_*.c"):
            run(cc,"-std=gnu11","-fsyntax-only","-Iprofile","-Iprofile/runtime/include",path)
    sources = [out/"runtime/src"/(f+".c") for f in
               "gbrt interpreter ppu audio audio_stats gbrt_data_mod gbrt_hash".split()]
    run(cc,"-std=gnu11","-O2","-ffunction-sections","-fdata-sections","-Igenerated",
        "-Igenerated/runtime/include",harness,out/"cart.c",out/"cart_rom.c",
        *out.glob("cart_funcs_*.c"),*out.glob("cart_dispatch_chunk_*.c"),*sources,
        "-Wl,--gc-sections","-lm","-o","compare")
    run("./compare",folder/"arms.csv")
    if not local:
        run("./compare",folder/"arms.csv","branches")

        run(sys.executable,harness.with_name("fuse.py"),out,"--test-header","groups.h")
        run(cc,"-std=gnu11","-O2","-ffunction-sections","-fdata-sections","-Igenerated",
            "-Igenerated/runtime/include","-I.",harness.with_name("fusion_test.c"),
            out/"cart.c",out/"cart_rom.c",*out.glob("cart_funcs_*.c"),
            *out.glob("cart_dispatch_chunk_*.c"),*sources,
            "-Wl,--gc-sections","-lm","-o","check_fusion")
        run("./check_fusion")

        # An unintegrated target keeps every window closed. Check the complete
        # transformed synthetic cartridge against ordinary execution again.
        run(sys.executable,harness.with_name("stops.py"),out)
        control=out/"runtime/include/gbrt.h"
        control.write_text(control.read_text().replace(
            "typedef struct GBContext {", "typedef struct GBContext {\n    uint32_t safe_ticks;", 1))
        run(sys.executable,harness.with_name("windows.py"),out,"--fixed-bank-zero")
        run(cc,"-std=gnu11","-O2","-ffunction-sections","-fdata-sections","-Igenerated",
            "-Igenerated/runtime/include",harness,out/"cart.c",out/"cart_rom.c",
            *out.glob("cart_funcs_*.c"),*out.glob("cart_dispatch_chunk_*.c"),*sources,
            "-Wl,--gc-sections","-lm","-o","closed")
        run("./closed",folder/"arms.csv")
        run("./closed",folder/"arms.csv","branches")
