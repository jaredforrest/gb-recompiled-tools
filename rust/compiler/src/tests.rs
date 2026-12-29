use super::*;
#[test]
fn instruction_boundaries() {
    let mut rom = vec![0; 32768];
    let end = Site {
        bank: 0,
        pc: 0x3fff,
    };
    rom[0x3fff] = 0x01;
    assert!(end.decode(&rom).is_none());
    assert!(Site {
        bank: 2,
        pc: 0x4000
    }
    .decode(&rom)
    .is_none());
    assert!(Site {
        bank: 0,
        pc: 0x8000
    }
    .decode(&rom)
    .is_none());
    for op in 0..=255 {
        let data = [op, 0x34, 0x12];
        let site = Site { bank: 0, pc: 0 };
        let len = width(op);
        assert!(site.decode(&data[..len - 1]).is_none());
        let decoded = site.decode(&data).unwrap();
        assert_eq!(decoded.value, [0, 0, 0x34, 0x1234][len]);
        let unsupported = matches!(
            op,
            0x08 | 0x10
                | 0x76
                | 0xd3
                | 0xdb
                | 0xdd
                | 0xe3
                | 0xe4
                | 0xeb
                | 0xec
                | 0xed
                | 0xf3
                | 0xf4
                | 0xfb
                | 0xfc
                | 0xfd
        );
        assert_eq!(lower(decoded).is_none(), unsupported, "opcode {op:02x}");
        assert!(lower(site.decode(&[0xcb, op]).unwrap()).is_some());
    }
}
#[test]
fn graph_respects_banks() {
    let mut rom = vec![0; 3 * 16384];
    rom[..3].copy_from_slice(&[0xc3, 0, 0x40]);
    rom[16384..16387].copy_from_slice(&[0x20, 0xfe, 0xc9]);
    rom[32768] = 0xc9;
    let fixed = Site { bank: 0, pc: 0 };
    let b1 = Site {
        bank: 1,
        pc: 0x4000,
    };
    let b2 = Site {
        bank: 2,
        pc: 0x4000,
    };
    assert_eq!(reachable(&rom, [fixed]).len(), 1);
    let graph = reachable(&rom, [b1, b2, b1]);
    assert_eq!(graph.len(), 3);
    assert_eq!(graph[&b1].relative(), 0x4000);
    assert_eq!(Site::from_key(b2.key()), b2);
    assert_eq!(
        emit(graph.values().copied()),
        emit(graph.values().rev().copied())
    );
}
