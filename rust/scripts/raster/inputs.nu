use ../private.nu [attach edit]

def runner [source: path] {
    let kit = ($env.FILE_PWD | path join raster)
    let run = (open --raw $source)
    let start = (open --raw ($kit | path join start.rs.in))
    let slice = (open --raw ($kit | path join slice.rs.in))
    let row = (open --raw ($kit | path join row.rs.in))
    let stop = (open --raw ($kit | path join stop.rs.in))
    let play = 'total += u64::from(play_slice(ctx, row.keys(i)));'
    $run
        | str replace '    for (j, row)' ($start + '    for (j, row)')
        | str replace 'let mut total' 'samples = 0; let mut total'
        | str replace $play ($play + "\n" + $slice)
        | str replace --regex '(?m)^ +println!.*$' $row
        | str replace '    gb_context_destroy' ($stop + '    gb_context_destroy')
}

export def setup [root: path work: path size: int] {
    mkdir $work
    cd $work
    ^cp -RL -- ($root | path join src) .
    let templates = ($root | path join compiler src)
    edit src/guest/mod.rs 'mod gbrt;' 'pub mod gbrt;'
    let stub = '#[no_mangle] unsafe extern "C" fn extra_rom(_: *mut GBContext, _: u32, _: u32) -> i32 { 0 }'
    ^sed $"s/ROM_BYTES/($size)/" ($templates | path join cartridge.rs.in) out> src/guest/cartridge.rs
    ^echo $stub out>> src/guest/cartridge.rs
    ^sed '/^extern "C" fn game_audio_submit/,+1d' ($templates | path join profile.rs.in) out> src/profile.rs
    ^echo 'mod profile; fn main(){profile::main()}' out>> src/lib.rs
    ^cat ($env.FILE_PWD | path join raster audio.rs.in) out>> src/guest/audio.rs
    attach $work
    let app = '#[cfg(raster_worker)] pub(crate) mod app { pub fn notify_raster(){ std::thread::yield_now(); } }'
    ^echo $app out>> src/guest/gbrt.rs
    ^echo 'static mut PCM:Vec<u8>=Vec::new();' out>> src/guest/gbrt.rs
    let platform = ($root | path join firmware sim platform.rs)
    let pcm = '(*(&raw mut PCM)).extend_from_slice(core::slice::from_raw_parts(p.cast(),2*n));'
    ^sed -n '/^static mut MONO:/,/^unsafe fn execute(/{ /^unsafe fn execute(/!p; }' $platform
        | ^sed ('/let mut hash = MONO;/a ' + $pcm) out>> src/guest/gbrt.rs
    runner ($templates | path join runner.rs.in) | save --append src/guest/gbrt.rs
    ^grep -q 'extend_from_slice' src/guest/gbrt.rs
    ^grep -q 'out.write_all' src/guest/gbrt.rs
}

# Instrument disposable host sources only. Capture successful shortcuts
# by slice so a fixed selection can be applied after the run.
export def access-counts [work: path] {
    cd ($work | path join src guest)
    ^echo 'static mut STAMPS: [u32; 3] = [0; 3];' out>> gbrt.rs
    ^sed -i '/Some((divider_at/i\    STAMPS[0] += 1;
    /bus_write_device(ctx, addr, value);/i\    STAMPS[1] += 1;STAMPS[2] += u32::from(addr==0xff1c);' reserved_devices.rs
    ^grep -Fq 'STAMPS[0] +=' reserved_devices.rs
    ^grep -Fq 'STAMPS[1] +=' reserved_devices.rs
    ^sed -i '/let frame: .*core::slice::from_raw_parts/i\
        eprintln!("ACCESS {} {} {} {} {}",j+1,i+1,STAMPS[0],STAMPS[1],STAMPS[2]);STAMPS=[0;3];' gbrt.rs
    ^grep -Fq 'ACCESS ' gbrt.rs
}
