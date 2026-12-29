use super::*;
use std::process::Command;

#[derive(Default)]
struct Cartridge {
    rom: Vec<u8>,
    pcs: Vec<u8>,
    expected: Vec<usize>,
}
impl Cartridge {
    fn put(&mut self, start: usize, code: &[u8]) {
        self.rom[start..start + code.len()].copy_from_slice(code);
    }
    fn arms(&mut self, base: usize) {
        let arms: &[&[u8]] = &[
            &[0x3c],
            &[0x80],
            &[0xcb, 0x11],
            &[0x34],
            &[0xaf],
            &[0x77],
            &[0x3e, 0x92],
            &[0x2b],
        ];
        for (slot, arm) in arms.iter().enumerate() {
            let start = base + 16 * slot;
            let entry = start + if slot < 4 { 2 } else { 3 };
            let join = entry + arm.len();
            if slot < 4 {
                self.put(start, &[0x20 + 8 * slot as u8, arm.len() as u8]);
            } else {
                self.rom[start] = 0xc2 + 8 * (slot - 4) as u8;
                let addr = if base >= 0x8000 { join - 0x4000 } else { join };
                self.put(start + 1, &(addr as u16).to_le_bytes());
            }
            self.put(entry, arm);
            self.rom[join] = 0xc9;
            self.pcs[start] = 3;
            self.pcs[join] = 3;
            self.expected.push(entry);
        }
    }
    fn fusible(&mut self) {
        let groups: &[&[u8]] = &[
            &[0x78, 0x81, 0x47, 0x0d, 0x09, 0x77, 0xc9],
            &[0x7e, 0x23, 0xb6, 0x57, 0xc9],
            &[0x3c, 0x8f, 0x97, 0x9b, 0xb2, 0xe6, 0x19, 0xc9],
        ];
        for (i, code) in groups.iter().enumerate() {
            let start = 0x500 + i * 16;
            self.put(start, code);
            self.pcs[start..start + code.len()].fill(1);
            self.pcs[start] = 3;
        }
        self.pcs[0x526] = 0; // immediate operand
    }
    fn rejected(&mut self) {
        // HALT, a colliding operand, indirect jump, nonterminal store and long path.
        let arms: &[&[u8]] = &[&[0x76], &[1], &[0xe9], &[0x77, 0], &[0; 9]];
        for (i, arm) in arms.iter().enumerate() {
            let pos = 0x300 + 16 * i;
            self.put(pos, &[0x28, arm.len() as u8]);
            self.put(pos + 2, arm);
            self.rom[pos + 2 + arm.len()] = 0xc9;
            self.pcs[pos] = 3;
            self.pcs[pos + 2 + arm.len()] = 3;
        }
        self.put(0x3ffd, &[0x28, 1, 0, 0xc9]);
        self.pcs[0x3ffd] = 3;
        self.pcs[0x4000] = 3;
    }
    fn synthetic() -> Self {
        let mut c = Self {
            rom: vec![0; 65536],
            pcs: vec![0; 65536],
            ..Self::default()
        };
        c.put(0x100, &[0xc3, 0x50, 1]);
        c.pcs[0x100] = 3;
        c.put(0x147, &[0x11, 1]);
        c.arms(0x150);
        c.arms(0x8200);
        for (addr, op) in [(0x8700, 0x3c), (0xc700, 5)] {
            c.put(addr, &[op, 0xc9]);
            c.pcs[addr..addr + 2].copy_from_slice(&[3, 1]);
        }
        c.fusible();
        c.rejected();
        c.rom[0x14d] = c.rom[0x134..0x14d]
            .iter()
            .fold(0u8, |sum, v| sum.wrapping_sub(*v).wrapping_sub(1));
        let sum = c
            .rom
            .iter()
            .fold(0u16, |sum, v| sum.wrapping_add(*v as u16));
        c.put(0x14e, &sum.to_be_bytes());
        c
    }
}
pub fn scan(program: &Path, root: &Path) -> Result<()> {
    let cart = Cartridge::synthetic();
    fs::write(root.join("cart.gb"), cart.rom)?;
    fs::write(root.join("trace"), &cart.pcs)?;
    fs::write(root.join("bad"), &cart.pcs[..cart.pcs.len() - 1])?;
    let scan = |folder: &str, trace: &str, limit: &str| {
        Command::new(program)
            .current_dir(root)
            .args(["cart.gb", folder, trace, limit])
            .status()
    };
    ensure!(
        scan("badout", "bad", "1")?.code().is_some_and(|n| n != 0),
        "expected clean rejection of truncated map"
    );
    check_reports(program, root)?;
    for limit in [0, 3, 100] {
        let folder = limit.to_string();
        ensure!(scan(&folder, "trace", &folder)?.success(), "scanner failed");
        let result = fs::read(root.join(folder).join("pcs"))?;
        let mut expected = cart.pcs.clone();
        for &addr in cart.expected.iter().take(limit) {
            expected[addr] = 3;
        }
        ensure!(
            result == expected,
            "unexpected selection with limit {limit}"
        );
    }
    Ok(())
}

// Anchor the analyzer boundary independently of trace expansion. A PC filter
// belongs to generation and must never affect either scanner pass.
fn check_reports(program: &Path, root: &Path) -> Result<()> {
    let dir = root.join("untraced");
    let result = Command::new(program)
        .current_dir(root)
        .env("S3_PC_MAP", root.join("bad"))
        .args(["cart.gb", "untraced"])
        .output()?;
    ensure!(result.status.success(), "untraced scan failed");
    ensure!(
        !dir.join("pcs").exists() && !dir.join("entries.txt").exists(),
        "unexpected trace artifacts"
    );
    let report = fs::read_to_string(dir.join("banks.csv"))?;
    ensure!(
        report
            == "bank,candidates,observed,intersection,added,entry_driven\n\
    0,289,0,0,0,271\n1,1,0,0,0,0\n2,14,0,0,0,4\n3,0,0,0,0,0\n",
        "unexpected static coverage: {report}"
    );
    let sites = fs::read_to_string(dir.join("sites.csv"))?;
    ensure!(
        sites.lines().count() == 305 && sites.lines().any(|row| row == "0,404,1,16,0,return,0,1"),
        "instruction metadata changed"
    );
    let issues = fs::read_to_string(dir.join("diagnostics.csv"))?;
    ensure!(
        issues
            .lines()
            .any(|row| row == "0,327,data_as_code_candidate,candidate"),
        "missing analyzer diagnostic"
    );
    Ok(())
}
