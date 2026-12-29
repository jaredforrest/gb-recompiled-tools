.text
.align 4
.global measure
.type measure,@function
.literal .Lplay, play_slice
measure:
    entry a1, 32
    mov a10,a2
    mov a11,a3
    l32r a7,.Lplay
    rsil a4,5
    rsr a5,ccount
    callx8 a7
    rsr a6,ccount
    wsr a4,ps
    rsync
    sub a3,a6,a5
    mov a2,a10
    retw
