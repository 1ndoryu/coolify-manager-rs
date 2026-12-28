#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
/* Alias de compatibilidad coolify-manager (mismo binario que pier). */
fn main() {
    std::process::exit(pier_cli::run());
}
