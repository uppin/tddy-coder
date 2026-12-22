//! `tddy-git-stub` — see the library docs.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = tddy_git_stub::run(&args, &tddy_git_stub::Context::from_process());
    std::process::exit(code);
}
