#!/usr/bin/env nu
# Build from an allowlist, without other cartridge inputs.
def copy-inputs [root: path pass: path rom: path symbols: path] {
    mkdir $pass
    cp $rom ($pass | path join cart.gb)
    cp $symbols ($pass | path join code.sym)
    cd $pass
    mkdir compiler/tests/data scripts
    for name in [Cargo.toml Cargo.lock src] {
        cp -r ($root | path join $name) .
        cp -r ($root | path join compiler $name) compiler/
    }
    cp ($root | path join compiler tests data main.inc) compiler/tests/data/
    for helper in [tool standalone functions profile private] {
        cp ($root | path join scripts $"($helper).nu") scripts/
    }
    nu scripts/standalone.nu cart.gb code.sym result
}

def main [rom: path symbols: path] {
    let root = ($env.FILE_PWD | path join ..)
    let work = (mktemp -d)
    let original = $env.PWD
    hide-env --ignore-errors FUNCTION_MODE CARTRIDGE HYBRID CARGO_TARGET_DIR
    try {
        for pass in [first second] { copy-inputs $root ($work | path join $pass) $rom $symbols }
        cd $work
        ^diff -qr first/result second/result
        ^sha256sum second/result/src/guest/cartridge.rs ...(glob second/result/xtensa/*.S)
    } finally {
        cd $original
        rm -rf $work
    }
}
