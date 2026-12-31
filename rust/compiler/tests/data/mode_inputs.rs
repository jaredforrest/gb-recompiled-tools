pub(super) fn mode_inputs() -> (Vec<u8>, String, String) {
    let mut rom = vec![0; 1 << 20];
    // CALL 0010, LD B,A. Leaf loads a constant and returns.
    rom[..4].copy_from_slice(&[0xcd, 16, 0, 0x47]);
    rom[16..19].copy_from_slice(&[0x3e, 42, 0xc9]);
    rom[16384..16386].copy_from_slice(&[0x3e, 7]);
    rom[32768..32770].copy_from_slice(&[0x3e, 12]);
    rom[48..58].copy_from_slice(&[0x3e, 0xc0, 0xe0, 0x46, 0x3e, 0x28, 0x3d, 0x20, 0xfd, 0xc9]);
    // ADD B, ADC A, INC C. Another bank jumps to the same numeric PC.
    rom[16388..16391].copy_from_slice(&[0x80, 0x8f, 0x0c]);
    rom[32772..32775].copy_from_slice(&[0xc3, 5, 0x40]);
    rom[64..66].copy_from_slice(&[0xa7, 0xc9]);
    rom[80] = 0xfb;
    let map =
        "fn 00:0000 0000 0003\nfn 00:0010 0010 0012\nfn 01:4000 4000\nfn 02:4000 4000\nfn 01:4004 4004 4005 \
            4006\nfn 02:4004 4004\nfn 00:0040 0040 0041\nfn 00:0050 0050\ndma ff80 48";

    // Cross a hot/cold split in both directions and jump between two
    // physical functions with a cycle in the call graph.
    let mut map = map.to_string() + "\nfn 00:0100";
    use std::fmt::Write;
    for pc in 256..304 {
        write!(map, " {pc:04x}").unwrap();
    }
    rom[272] = 0x04;
    rom[273] = 0x0c;
    rom[288] = 0x14;
    rom[320..326].copy_from_slice(&[0xc3, 0x43, 1, 0xc3, 0x40, 1]);
    map.push_str("\nfn 00:0140 0140\nfn 00:0143 0143");
    // INC B followed by JR NZ or JP NZ. Targets are outside the map.
    rom[512..515].copy_from_slice(&[0x04, 0x20, 5]);
    rom[528..532].copy_from_slice(&[0x04, 0xc2, 0x18, 2]);
    map.push_str("\nfn 00:0200 0200 0201\nfn 00:0210 0210 0211");
    // INC B followed by unconditional JR and JP outside the map.
    rom[544..547].copy_from_slice(&[0x04, 0x18, 5]);
    rom[560..564].copy_from_slice(&[0x04, 0xc3, 0x38, 2]);
    map.push_str("\nfn 00:0220 0220 0221\nfn 00:0230 0230 0231");
    // These banked entries intentionally collide in the resident target cache.
    rom[32768 + 0xc3..32768 + 0xc5].copy_from_slice(&[0x3e, 9]);
    map.push_str("\nfn 02:40c3 40c3\nfn 00:0300");
    let mut visits = String::new();
    for pc in (768..800).step_by(2) {
        rom[pc] = 0x20;
        rom[pc + 1] = (798 - pc) as u8;
        write!(map, " {pc:04x}").unwrap();
        writeln!(visits, "1200 00:{pc:04x}").unwrap();
    }
    // Read the last byte of work RAM, then add B. A second block
    // modifies RAM in place and reads the resulting flags via ADC.
    rom[0x600..0x602].copy_from_slice(&[0x2a, 0x80]);
    rom[0x610..0x612].copy_from_slice(&[0x34, 0x88]);
    map.push_str("\nfn 00:0600 0600 0601\nfn 00:0610 0610 0611");
    for pc in [0x600, 0x601, 0x610, 0x611] {
        writeln!(visits, "1200 00:{pc:04x}").unwrap();
    }
    (rom, map, visits)
}
