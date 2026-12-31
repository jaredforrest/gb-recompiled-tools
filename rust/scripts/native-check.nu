#!/usr/bin/env nu
# Simulator only. Generate the native path oracle for this private cartridge.
use private.nu fresh

def collect [out: path] {
    let files = (glob ($out | path join xtensa '*.S') | sort)
    let paths = ($out | path join paths)
    let declarations = ($out | path join declarations)
    mut pending = ''
    for file in $files {
        for line in (open --raw $file | lines) {
            if $line =~ '^\.global native_[0-9a-f]+_[0-9a-f]+$' {
                $pending = ($line | split row ' ' | last)
            }
            if $pending != '' and $line =~ '^movi a12,[0-9]+$' {
                let f = ($pending | split row '_')
                let k = ($line | split row ',' | last)
                ^echo ('extern "C"{fn ' + $pending + '(c:*mut GBContext);}') out>> $declarations
                ^echo $"\(0x($f.1),0x($f.2),($k),($pending)\)," out>> $paths
                $pending = ''
            }
        }
    }
    if not ($paths | path exists) { error make {msg: 'No native paths found'} }
}

def main [cart: path rom: path out: path] {
    let kit = $env.FILE_PWD
    fresh $out
    $env.CARTRIDGE = ($out | path expand)
    for file in [src Cargo.toml Cargo.lock rom.sha256 xtensa] { cp -r ($cart | path join $file) $out }
    collect $out
    let guest = ($out | path join src guest gbrt.rs)
    ^cat ($out | path join declarations) out>> $guest
    let template = ($kit | path join .. compiler src oracle.rs.in)
    let paths = (open --raw ($out | path join paths))
    open --raw $template | str replace NATIVE_PATHS $"\n($paths)" | save --append $guest
    NATIVE_TEST=1 nu ($kit | path join run.nu) $rom $out ($out | path join sim)
    ^grep 'Checked .*native paths' ($out | path join sim run.log)
}
