#!/usr/bin/env nu
def main [...sources: path] {
    for source in $sources {
        let out = ($source | path join out)
        for name in [config bootloader/config] {
            let file = ($out | path join $name sdkconfig.h)
            ^grep -x '#define CONFIG_ESP_DEFAULT_CPU_FREQ_MHZ 40' $file
            let flags = '^#define CONFIG_(ESP_WIFI_ENABLED|BT_ENABLED|PM_ENABLE|FREERTOS_UNICORE) 1'
            if (open --raw $file) =~ ('(?m)' + $flags) {
                error make {msg: $"Unexpected CPU, radio or power setting in ($file)"}
            }
        }
        let config = ($out | path join config sdkconfig.h)
        ^grep -xq '#define CONFIG_ESPTOOLPY_FLASHFREQ_40M 1' $config
        ^grep -xq '#define CONFIG_SPIRAM_FETCH_INSTRUCTIONS 1' $config
        let binaries = (glob ($out | path join 'inkgb*.bin'))
        if ($binaries | length) != 1 { error make {msg: 'Expected one firmware image'} }
        let size = (^stat -c %s $binaries.0 | into int)
        if $size >= 3145728 { error make {msg: 'Firmware does not fit'} }
        print $"($source) ($size) bytes, (3145728 - $size) free"
    }
}
