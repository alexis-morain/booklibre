//! Le binaire `booklibre-mcp`, pour qui l'installe depuis les sources.
//! L'app livrée sert le même serveur par `--mcp` (voir `lib.rs`).

fn main() -> std::process::ExitCode {
    booklibre_mcp::servir_stdio(std::env::args().skip(1).collect())
}
