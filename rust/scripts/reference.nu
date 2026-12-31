export def driver [out: path name: string modules: list<string>] {
    let suite = ($env.FILE_PWD | path join .. tests accuracy)
    cd $out
    (char nl) | save --append gbrt.rs
    for module in $modules {
        open --raw ($suite | path join $"($module).rs") | save --append gbrt.rs
    }
    let entry = $"($name)-main.rs"
    open --raw fixture.rs | str replace "gbrt::accuracy()" ("gbrt::" + $name + "()") | save $entry
    let link = $"link-arg=-Wl,-rpath,($out)"
    rustc -Awarnings --edition 2021 -O $entry -L $out -l sameboy -C $link -o $name
}

export def setup [out: path deps: path repos: list<string>] {
    ^mkdir -m 700 -- $out
    for repo in $repos {
        let rev = (git -C ($deps | path join $repo) rev-parse HEAD | str trim)
        $"($repo) ($rev)\n" | save --append ($out | path join revisions.txt)
    }
}

export def suite [root: path name: string binary: string] {
    rustc --edition 2021 ($root | path join tests accuracy $"($name).rs") -o $binary
}
