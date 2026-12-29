fn main() {
    if let Err(error) = gbtools::run(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
