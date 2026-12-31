#!/usr/bin/env nu
use private.nu [fresh digest verify]
use firmware-config.nu [require common rows simulator]
use firmware-board.nu [board components]

def prepare [fw: path cart: path route: path] {
    mkdir main cart
    for name in [Cargo.toml Cargo.lock src] { cp -r ($cart | path join $name) cart/ }
    for name in [CMakeLists.txt sdkconfig.defaults partitions.csv] { cp ($fw | path join $name) . }
    cp ($fw | path join main.cmake) main/CMakeLists.txt
    cp ($fw | path join entry.S) main/
    cd cart/src/guest
    cp ($fw | path join .. app.rs) ($fw | path join platform.rs) .
    ^echo '#[path="app.rs"] pub(crate) mod app;' out>> gbrt.rs
    ^echo 'const ROUTE:&[Row]=&[' out> route.rs
    for row in (rows $route) {
        ^echo $"Row{count:($row.count),mask:($row.mask),period:($row.period)}," out>> route.rs
    }
    ^echo '];' out>> route.rs
}


def compile [kit: path] {
    $env.PATH = ($env.PATH | prepend $env.ESP_RUST)
    $env.RUSTC = ($env.ESP_RUST | path join rustc)
    hide-env --ignore-errors CARGO_TARGET_DIR CARGO_BUILD_BUILD_DIR
    nu ($kit | path join xtensa.nu) cart
}

def link [cart: path] {
    cp cart/target/xtensa-esp32s3-none-elf/release/libinkboy.a .
    for source in (glob ($cart | path join xtensa 'cart_funcs_*.S')) {
        if (^stat -c %s $source | into int) > 0 {
            let obj = (($source | path parse | get stem) + '.o')
            xtensa-esp32s3-elf-gcc -c $source -o $obj
            xtensa-esp-elf-ar r libinkboy.a $obj
        }
    }
    xtensa-esp-elf-objcopy --redefine-sym stderr=ink_stderr libinkboy.a
    cmake -G Ninja -B out $"-DPYTHON=(which python3 | first | get path)" -DPYTHON_DEPS_CHECKED=1
    cmake --build out -j12
}

def main [input: path source: path out: path platform: string] {
    require ($platform in [sim board]) 'Choose sim or board'
    let kit = $env.FILE_PWD
    let rom = ($input | path expand)
    let cart = ($source | path expand)
    let fw = ($kit | path join .. firmware $platform)
    let hash = (digest $rom)
    verify $hash $cart
    let route = ($env.REPLAY_ROWS? | default ($kit | path join .. compiler tests data main.inc) | path expand)
    let ext = (if $platform == board { $env.INK_DRIVERS | path expand } else { '' })
    fresh $out
    cd $out
    prepare $fw $cart $route
    common ($platform == board)
    if $platform == sim {
        simulator $rom $hash
    } else {
        board $fw $ext $hash
        components $ext $rom
    }
    compile $kit
    link $cart
    if $platform == sim {
        ^grep -x '#define CONFIG_ESP_DEFAULT_CPU_FREQ_MHZ 40' out/config/sdkconfig.h
        nu ($kit | path join tool.nu) image
    } else {
        nu ($kit | path join audit.nu) .
    }
}
