#!/usr/bin/env nu
use private.nu [crate digest seal verify attach]

def check-sidecar [tool: path inputs: list<string> profile: path] {
    let sidecar = $"($profile).sha256"
    if not ($sidecar | path exists) { return }
    let work = (mktemp -d)
    try {
        let source = ($work | path join all.rs)
        nu $tool functions ...$inputs $source ($work | path join all.S) resident
        let hashes = ([$inputs.0 $source $profile] | each {|file| digest $file } | str join (char nl))
        if (open --raw $sidecar) != ($hashes + (char nl)) { error make {msg: 'WRAM profile mismatch'} }
    } finally {
        rm -rf $work
    }
}

def main [rom: path training: path out: path] {
    let hash = (digest $rom)
    verify $hash $training
    let tool = ($env.FILE_PWD | path join tool.nu)
    let inputs = [$rom ($training | path join functions.txt) ($training | path join sites.txt)]
    mut extra = []
    if ($env.WRAM_PROFILE? | is-not-empty) {
        $env.WRAM_FUSION = '1'
        if ($env.WRAM_LIMIT? | is-empty) { error make {msg: 'Set WRAM_LIMIT for fused sites'} }
        check-sidecar $tool $inputs $env.WRAM_PROFILE
        $extra = [$env.WRAM_PROFILE $env.WRAM_LIMIT]
    }
    crate $out
    mkdir ($out | path join xtensa)
    let assembly = ($out | path join xtensa cart_funcs_native.S)
    let mode = ($env.FUNCTION_MODE? | default standard)
    nu $tool functions ...$inputs ($out | path join src guest cartridge.rs) $assembly $mode ...$extra
    attach $out
    seal $rom $out $hash
}
