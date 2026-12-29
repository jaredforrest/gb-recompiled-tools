use super::*;
use std::collections::{HashMap, HashSet};
type Names = HashMap<String, String>;
const PAGE: &str = r"(?s)void cart_dispatch_([0-9a-f]{2})\(GBContext\* ctx, uint16_t addr, uint16_t bank\) \{\n    switch \(addr\) \{\n(.*?)        default: gbrt_execute_dispatch_fallback\(ctx, bank, addr, GB_DISPATCH_FALLBACK_ADDRESS_NOT_COMPILED, 0\); break;\n    \}\n\}";
const WRAPPER: &str = r"(?m)^void (\w+)\(GBContext\* ctx\) \{\n    (body_\w+)\(ctx\);\n\}";
const CASE: &str = r"        case 0x([0-9a-f]{4}):\n            switch \(bank\) \{\n((?:                case \d+: \w+\(ctx\); break;\n)+)                default: gbrt_execute_dispatch_fallback\(ctx, bank, addr, GB_DISPATCH_FALLBACK_BANK_NOT_COMPILED, (\d+)\); break;\n            \}\n            break;\n";
use crate::page::render;
type Pair = (u16, usize);
#[derive(Default)]
struct Tables {
    ids: HashMap<String, usize>,
    offsets: HashMap<Vec<Pair>, usize>,
    records: Vec<Pair>,
}
impl Tables {
    fn index(&mut self, pairs: Vec<Pair>, direct: bool) -> usize {
        if direct {
            return pairs[0].1;
        }
        *self.offsets.entry(pairs).or_insert_with_key(|key| {
            let index = self.records.len() + 1;
            self.records.extend(key);
            self.records.last_mut().unwrap().0 |= 0x8000;
            index
        })
    }
    fn pairs(&mut self, text: &str, names: &Names) -> Result<Vec<Pair>> {
        let mut banks = HashSet::new();
        let mut pairs = vec![];
        for cap in re!(r"case (\d+): (\w+)\(").captures_iter(text) {
            let bank = cap[1].parse::<u16>()?;
            ensure!(
                bank < 32768 && banks.insert(bank),
                "inconsistent bank metadata"
            );
            let name = names
                .get(&cap[2])
                .cloned()
                .unwrap_or_else(|| cap[2].to_string());
            let next = self.ids.len() + 1;
            pairs.push((bank, *self.ids.entry(name).or_insert(next)));
        }
        Ok(pairs)
    }
    fn page(&mut self, page: u32, body: &str, names: &Names) -> Result<String> {
        let mut entries = vec![];
        let mut pos = 0;
        let mut direct = true;
        for cap in re!(CASE).captures_iter(body) {
            let span = cap.get(0).unwrap();
            ensure!(span.start() == pos, "unsupported dispatch in page {page:x}");
            let addr = hex(&cap[1])?;
            let pairs = self.pairs(&cap[2], names)?;
            ensure!(
                addr >> 8 == page && pairs.len() == cap[3].parse::<usize>()?,
                "bad dispatch metadata"
            );
            direct &= pairs.len() == 1 && pairs[0].0 == 0;
            entries.push(((addr & 255) as usize, pairs));
            pos = span.end();
        }
        ensure!(pos == body.len(), "incomplete dispatch");
        let mut table = [0; 256];
        for (slot, pairs) in entries {
            ensure!(table[slot] == 0, "duplicate dispatch");
            table[slot] = self.index(pairs, direct);
            ensure!(
                table[slot] <= 65535 && self.ids.len() <= 65535,
                "dispatch exceeds 16-bit indices"
            );
        }
        Ok(render(page, &table, direct))
    }
    fn definitions(&self) -> String {
        let mut targets = vec![""; self.ids.len()];
        for (name, id) in &self.ids {
            targets[id - 1] = name
        }
        let mut out = format!(
            "static void (*const compact_targets[])(GBContext*) = {{\n    {}\n}};\n",
            targets.join(",\n    ")
        );
        if !self.records.is_empty() {
            out += "typedef struct { uint16_t tag, target; } CompactEntry;\nstatic const CompactEntry compact_entries[] = {\n";
            for (bank, id) in &self.records {
                out += &format!("    {{{bank},{id}}},\n");
            }
            out += "};\n";
        }
        out
    }
}
fn chunk(src: &str, names: &Names) -> Result<(String, usize, usize)> {
    let mut result = String::new();
    let mut tables = Tables::default();
    let mut pos = 0;
    let mut count = 0;
    for cap in re!(PAGE).captures_iter(src) {
        let span = cap.get(0).unwrap();
        let page = hex(&cap[1])?;
        result += &src[pos..span.start()];
        if page >= 128 {
            result += &cap[0]
        } else {
            result += &tables.page(page, &cap[2], names)?
        }
        count += 1;
        pos = span.end();
    }
    ensure!(
        count > 0 && count == src.matches("void cart_dispatch_").count(),
        "unexpected dispatch format"
    );
    result += &src[pos..];
    if !tables.ids.is_empty() {
        let marker = format!("{INCLUDE}\n");
        ensure!(result.matches(&marker).count() == 1, "missing cart header");
        result = result.replace(&marker, &format!("{marker}{}", tables.definitions()));
    }
    Ok((result, tables.ids.len(), tables.records.len()))
}
pub fn run(root: &Path, keep: bool) -> Result<()> {
    let mut updates = vec![];
    let mut names = Names::new();
    if !keep {
        for path in files(root, "cart_funcs_")? {
            let mut canonical = Names::new();
            let code = fs::read_to_string(&path)?;
            let result = re!(WRAPPER).replace_all(&code, |cap: &regex::Captures| {
                let (_, [func, body]) = cap.extract();
                names.insert(
                    func.into(),
                    canonical
                        .entry(body.into())
                        .or_insert_with(|| func.into())
                        .clone(),
                );
                format!(r#"void {func}(GBContext*) __attribute__((alias("{body}")));"#)
            });
            updates.push((path, result.into_owned()));
        }
    }
    let chunks = files(root, "cart_dispatch_chunk_")?;
    ensure!(!chunks.is_empty(), "expected dispatch chunks");
    let (mut targets, mut records) = (0, 0);
    for path in chunks {
        let (result, t, r) = chunk(&fs::read_to_string(&path)?, &names)?;
        targets += t;
        records += r;
        updates.push((path, result));
    }
    for (path, code) in updates {
        fs::write(path, code)?;
    }
    println!(
        "{} aliases, {targets} handler pointers, {records} bank records",
        names.len()
    );
    Ok(())
}
