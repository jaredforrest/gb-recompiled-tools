#!/usr/bin/env nu
# Run a host replay without generated ROM regions. Emit simulator-format checkpoints.
use private.nu [attach edit]

def trace [kit: path] {
    let interp = 'src/guest/interpreter.rs'
    let call = 'crate::profile::record(gb_resolve_rom_bank(ctx,pc),pc);'
    ^sed -i ('/INTERPRETER_FETCH_HOOK/i let pc=(*ctx).pc; if pc<32768 {' + $call + '}') $interp
    let record = 'if counts[index]==0 {SEEN.with_borrow_mut(|seen| seen.push(index));}'
    ^sed -i ('/counts\[index\] += 1;/i ' + $record) src/profile.rs
    ^grep -q 'crate::profile::record' $interp
    ^grep -q 'seen.push(index)' src/profile.rs
    ^cat ($kit | path join frame-sites.rs) out>> src/profile.rs
    cp ($kit | path join frame-probe.rs) probe
    ^sed -i '
        /for (j, row) in route.iter()/i\
            let mut packed = [[0u8;5760];3]; let mut reference = [0u8;5760];\
            let mut stale = [[0u32;5];3]; let mut back = 0;
        /total += u64::from(play_slice/ {
            r probe
            d
        }' src/guest/gbrt.rs
}

def generate [root: path size: int tmp: path] {
    cd $tmp
    cp -r ($root | path join src) .
    let templates = ($root | path join compiler src)
    edit src/guest/mod.rs 'mod gbrt;' 'pub mod gbrt;'
    let rom = ($templates | path join cartridge.rs.in)
    let stub = '#[no_mangle] unsafe extern "C" fn extra_rom(_: *mut GBContext, _: u32, _: u32) -> i32 { 0 }'
    ^sed $"s/ROM_BYTES/($size)/" $rom out> src/guest/cartridge.rs
    ^echo $stub out>> src/guest/cartridge.rs
    ^sed '/^extern "C" fn game_audio_submit/,+1d' ($templates | path join profile.rs.in) out> src/profile.rs
    ^echo 'mod profile;fn main(){profile::main()}' out>> src/lib.rs
    attach $tmp
    let platform = ($root | path join firmware sim platform.rs)
    ^sed -n '/^static mut MONO:/,/^unsafe fn execute(/{ /^unsafe fn execute(/!p; }' $platform out>> src/guest/gbrt.rs
    ^sed '/for (j, row)/i\    let mut digest=2166136261u32;use super::audio::samples;
        /let mut total/i\        samples=0;
        /println!/c\        snapshot(&*ctx,&mut digest);\
        println!("R {} {} {} {:04x} state={:08x} mono={:08x}",j+1,total,{samples},(*ctx).pc,digest,{MONO});
    ' ($templates | path join runner.rs.in) out>> src/guest/gbrt.rs
    if ($env.FRAME_TRACE? | default '0') == '1' { trace ($root | path join scripts) }
    rustc --edition 2021 -A dead_code -O src/lib.rs -o scalar
}

def main [rom: path route: path] {
    let tmp = (mktemp -d)
    try {
        generate ($env.FILE_PWD | path join ..) (^stat -c %s $rom | into int) $tmp
        let bin = ($tmp | path join scalar)
        ^$bin $rom $route ($tmp | path join counts)
    } finally { rm -rf $tmp }
}
