.text
.align 4
.global board_cycles
.type board_cycles,@function
board_cycles:
    entry a1,32
    rsr a2,ccount
    retw
