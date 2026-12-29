// Rebuild from the fixed, locally generated schedule CSVs only.
use std::fs;

fn rows(name: &str) -> Vec<Vec<String>> {
    let text = fs::read_to_string(format!("{name}.csv")).expect("missing sweep");
    text.lines()
        .skip(1)
        .map(|line| {
            let (name, values) = line.split_once(',').unwrap();
            assert!(matches!(name, "\"fleck\"" | "\"relay\"" | "\"wordpc\""));
            let mut row = vec![name.to_owned()];
            for v in values.split(',') {
                let n: f64 = v.parse().unwrap();
                assert!(n.is_finite());
                row.push(format!("{n:?}"));
            }
            assert_eq!(row.len(), 21);
            row
        })
        .collect()
}

fn main() {
    for name in ["stress", "phases"] {
        let mut tested = 0;
        for row in rows(name) {
            if row[3] == "0.0" {
                continue;
            }
            assert!([4, 7, 17].iter().all(|&i| row[i] == "0.0"));
            tested += 1;
        }
        assert_eq!(tested, 1536);
    }
    let mut series = vec![];
    for overhead in [0, 100, 250, 500, 1000] {
        let data = rows(&format!("cost-{overhead}"));
        assert_eq!(data.len(), 588);
        let items: Vec<_> = data.iter().map(|r| format!("[{}]", r.join(","))).collect();
        series.push(format!("\"{overhead}\":[{}]", items.join(",")));
    }
    let template = fs::read_to_string("template.html").unwrap();
    let html = template.replace("INSERT_ROWS", &format!("{{{}}}", series.join(",")));
    fs::write("index.html", html).unwrap();
}
