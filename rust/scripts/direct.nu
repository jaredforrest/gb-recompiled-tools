#!/usr/bin/env nu
use private.nu [digest verify crate attach seal]

def native [out: path dir: path limit: string] {
    if ($env.NATIVE? | default '1') != '1' { return [] }
    mkdir ($out | path join xtensa)
    let asm = ($out | path join xtensa cart_funcs_native.S)
    let paths = ($dir | path join paths.txt)
    if not ($paths | path exists) { return [$asm] }
    if (open --raw ($dir | path join limit) | str trim) != $limit {
        error make {msg: 'Re-train with matching site limit'}
    }
    [$asm $paths]
}

def --wrapped main [rom: path out: path ...options: string] {
    let hash = (digest $rom)
    let tool = ($env.FILE_PWD | path join tool.nu)
    let output = ($out | path join src guest cartridge.rs)
    let profile = ($options | first 1) == ['--profile']
    let count = ($options | length)
    if ($profile and ($count not-in [2 3])) or (not $profile and $count > 1) {
        error make {msg: 'Expected ROM NEW_DIR [ROOTS | --profile PROFILE_DIR [SITE_LIMIT]]'}
    }
    if $profile { verify $hash $options.1 }
    crate $out
    if $profile {
        let limit = ($options.2? | default '16000')
        let extra = (native $out $options.1 $limit)
        nu $tool profile $rom ($options.1 | path join sites.txt) $limit $output ...$extra
    } else {
        nu $tool compile $rom $output ...$options
    }
    attach $out
    seal $rom $out $hash
}
