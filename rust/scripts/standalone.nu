#!/usr/bin/env nu
use private.nu digest

def --wrapped main [rom: path symbols: string out: path rows?: path ...extra: string] {
    if ($extra | is-not-empty) { error make {msg: 'Expected ROM CODE.sym|--auto NEW_DIR [TRAINING_ROWS]'} }
    let kit = $env.FILE_PWD
    let route = ($rows | default ($kit | path join .. compiler tests data main.inc))
    let inputs = (if $symbols == '--auto' { [$rom $route] } else { [$rom $route $symbols] })
    let hashes = ($inputs | each {|file| digest $file })
    let tmp = (mktemp -d)
    try {
        let training = ($tmp | path join training)
        nu ($kit | path join profile.nu) $rom $route $training
        let files = ([functions.txt sites.txt host.log] | each {|name| $training | path join $name })
        nu ($kit | path join tool.nu) discover $rom $symbols $files.0 $files.1
        if ($inputs | each {|file| digest $file }) != $hashes { error make {msg: 'Training inputs changed'} }
        nu ($kit | path join functions.nu) $rom $training $out
        cp ...$files $out
    } finally {
        rm -rf $tmp
    }
}
