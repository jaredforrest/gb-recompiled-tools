# All instrumentation happens in a fresh private copy.
export def prepare [cart: path tmp: path] {
    let kit = $env.FILE_PWD
    let root = ($kit | path join ..)
    cp -r ($root | path join firmware) $kit $tmp
    ln -s ($root | path join compiler) ($tmp | path join compiler)
    cp -r $cart ($tmp | path join game)
    ln -s ($tmp | path join game src) ($tmp | path join src)
}

export def simulate [tmp: path rom: path out: path] {
    nu ($tmp | path join scripts run.nu) $rom ($tmp | path join game) $out
}
