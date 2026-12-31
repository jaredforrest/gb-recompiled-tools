# Refuse existing output directories. Private generated cartridges stay inaccessible to other users.
export def fresh [path: path] {
    ^mkdir -m 700 -- $path
}

export def crate [out: path] {
    fresh $out
    let root = ($env.FILE_PWD | path join ..)
    for path in [Cargo.toml Cargo.lock src] { cp -r ($root | path join $path) $out }
}

export def digest [path: path] {
    open --raw $path | hash sha256
}

export def verify [expected: string dir: path] {
    if (open --raw ($dir | path join rom.sha256) | str trim) != $expected {
        error make {msg: 'ROM mismatch'}
    }
}

export def seal [rom: path out: path expected: string] {
    if (digest $rom) != $expected { error make {msg: 'ROM changed while compiling'} }
    $"($expected)\n" | save ($out | path join rom.sha256)
}

export def attach [dir: path] {
    let module = '#[path="cartridge.rs"] mod cartridge;'
    $"\n($module)\n" | save --append ($dir | path join src guest gbrt.rs)
}

export def edit [file: path before: string after: string] {
    let text = (open --raw $file)
    if ($text | split row $before | length) != 2 {
        error make {msg: $"Expected exactly one edit location in ($file)"}
    }
    $text | str replace $before $after | save -f $file
}
