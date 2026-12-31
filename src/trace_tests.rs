use super::*;
use deadlines::compare;
use frames::{frames, windows};
use trace::*;
#[test]
fn frame_boundaries() -> Result<()> {
    let mut data = vec![
        Slice {
            window: 1,
            ticks: 32768,
            work: 7000,
            ..Default::default()
        },
        Slice {
            window: 2,
            ticks: 32768,
            done: 1,
            work: 8625,
            a: 80,
            ..Default::default()
        },
    ];
    for work in [14062, 14063, 15626, 20313] {
        data.push(Slice {
            window: 2,
            ticks: 65536,
            done: 1,
            work,
            ..Default::default()
        });
    }
    let frames_out = frames(&data)?;
    assert_eq!(
        frames_out
            .iter()
            .map(frames::Frame::band)
            .collect::<Vec<_>>(),
        ["near", "ok", "near", "late", "severe"]
    );
    assert_eq!(frames_out[0].pack(), 2.0);
    assert_eq!(frames_out[0].budget(), frames_out[0].work as f64);
    assert!(frames(&data[..1]).is_err());
    Ok(())
}
#[test]
fn capture() -> Result<()> {
    let raw = [70224u32 | 1 << 31, 17000, 80, 19000]
        .map(u32::to_le_bytes)
        .concat();
    let bytes = raw.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let log = format!(
        "core_khz=40000\ncore_khz=39998\nrow=1 slices=1 cycles=70224 frames=1 late=1 \
            peak_us=17000 imiss=4 ibus=100\nTRACE 0 {bytes}\ntrace_crc={:08x} count=1\n",
        crc32fast::hash(&raw)
    );
    let stream = board(&log)?;
    assert_eq!(frames(&stream)?[0].band(), "late");
    let cache = windows(&log, &stream)?[0];
    assert_eq!(
        (
            cache.misses,
            cache.accesses,
            cache.frames,
            cache.over,
            cache.work
        ),
        (4, 100, 1, 1, 17000)
    );
    for bad in ["0", "3"] {
        assert!(windows(&log.replace("ibus=100", &format!("ibus={bad}")), &stream).is_err());
    }
    let host = "P 5000 700\nF 1 70224 1 1024 144\n";
    assert_eq!(
        compare(&stream, &stream, 15000, false, Some(host))?[0].profile,
        Some([5000, 700, 1024, 144])
    );
    assert!(
        compare(
            &stream,
            &stream,
            15000,
            false,
            Some(&host.replace("70224", "70228"))
        )
        .is_err()
    );
    for field in ["TRACE 0", "frames=1", "count=1", "core_khz=40000", &bytes] {
        assert!(board(&log.replace(field, &format!("{field}1"))).is_err());
    }
    Ok(())
}
#[test]
fn strict_limit() -> Result<()> {
    let sample = |work| {
        [Slice {
            window: 1,
            ticks: 70224,
            done: 1,
            work,
            ..Default::default()
        }]
    };
    for (a, b, strict, status) in [
        (15000, 14999, true, "recovered"),
        (14999, 15000, true, "lost"),
        (15000, 15000, false, "held"),
        (15001, 15000, false, "recovered"),
        (15000, 15001, false, "lost"),
        (15001, 44000, false, "over"),
    ] {
        assert_eq!(
            compare(&sample(a), &sample(b), 15000, strict, None)?[0].status,
            status
        );
    }
    let mut other = sample(14999);
    other[0].ticks += 4;
    assert!(compare(&sample(15000), &other, 15000, false, None).is_err());
    Ok(())
}
#[test]
fn probe_alignment() -> Result<()> {
    let row = "R 1 70224 738 1234 state=aa mono=bb\n";
    let log = format!("T 1 23456\n{row}COMPLETE\n");
    let host = format!("F 1 70224 1 100 144\n{row}");
    assert_eq!(frames(&simulated(&log, &host)?)?[0].work, 23456);
    for field in ["F 1", "70224", "mono=bb"] {
        assert!(simulated(&log, &host.replace(field, &format!("{field}1"))).is_err());
    }
    Ok(())
}
#[test]
fn pc_packets_and_symbols() -> Result<()> {
    use samples::*;
    let raw = [2u32, 0x40374700, 0x42000000, 0]
        .map(u32::to_le_bytes)
        .concat();
    let text = format!(
        "PCS 1 4037470042000000\nPCS 2 \npcs_crc={:08x}\n",
        crc32fast::hash(&raw)
    );
    assert_eq!(packets(&text, 2)?, [vec![0x40374700, 0x42000000], vec![]]);
    for bad in [text.replace("4700", "4701"), text.replace("PCS 2", "PCS 3")] {
        assert!(packets(&bad, 2).is_err());
    }
    let table = symbols("42001100 00000008 T body_0042\n42001110 00000010 t gb_read8\n")?;
    assert_eq!(category(lookup(&table, 0x42001107)), 0);
    assert_eq!(category(lookup(&table, 0x42001110)), 2);
    assert_eq!(category("memcmp"), 3);
    assert_eq!(category("inkboy::guest::ppu::complete_row"), 4);
    assert_eq!(lookup(&table, 0x42001108), "unknown");
    assert_eq!(lookup(&table, 0), "unknown");
    Ok(())
}
