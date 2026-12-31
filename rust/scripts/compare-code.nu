#!/usr/bin/env nu
# Compare every loadable code section of two linked ESP32-S3 images.
def sections [prefix: string file: path] {
    let tool = $prefix + 'objdump'
    let rows = (^$tool -h $file | lines)
    mut found = []
    for line in ($rows | enumerate) {
        if $line.item =~ 'LOAD,.*CODE' {
            let fields = ($rows | get ($line.index - 1) | str trim | split row -r '[[:space:]]+')
            $found = ($found | append ($fields | skip 1 | first 4 | str join ' '))
        }
    }
    if ($found | is-empty) { error make {msg: 'Missing executable sections'} }
    $found | sort
}

def main [old: path new: path] {
    let prefix = ($env.CROSS_COMPILE? | default xtensa-esp32s3-elf-)
    let base = (sections $prefix $old)
    if $base != (sections $prefix $new) { error make {msg: 'Loadable sections differ'} }
    let tmp = (mktemp -d)
    let tool = $prefix + 'objcopy'
    try {
        for row in $base {
            let f = ($row | split row ' ')
            let a = ($tmp | path join a)
            let b = ($tmp | path join b)
            ^$tool -j $f.0 -O binary $old $a
            ^$tool -j $f.0 -O binary $new $b
            if (^stat -c %s $a | into int) != ($f.1 | into int --radix 16) { error make {msg: 'Section truncated'} }
            ^cmp $a $b
            print $"($f.0) matches at ($f.2) \(load ($f.3), 0x($f.1) bytes\)"
        }
    } finally { rm -rf $tmp }
}
