#!/usr/bin/env nu
def main [directory?: path] {
    cd ($directory | default ($env.FILE_PWD | path join ..))
    cargo build --locked --target xtensa-esp32s3-none-elf -Zbuild-std=core --release
}
