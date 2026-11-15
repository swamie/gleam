//! Test target for `launch::run`: writes its working directory and the
//! arguments it received (as Rust debug strings) to `args_echo.txt` in the
//! system temp folder, then exits.
//!
//! ```text
//! cargo run -p gleam-runtime --example try -- run target\debug\examples\args_echo.exe "a b" "C:\x\" "q\"uote"
//! ```

fn main() {
    let cwd = std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let report = format!("cwd={cwd}\nargs={args:?}\n");
    let _ = std::fs::write(std::env::temp_dir().join("args_echo.txt"), report);
}
