// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    // `--mcp` : le serveur MCP sur stdio, et rien de Tauri (I-s1). Sur
    // ordinateur seulement : l'iPhone n'entre jamais ici (son point d'entrée
    // est `run`, par `mobile_entry_point`), et n'embarque pas le serveur.
    #[cfg(desktop)]
    if let Some(args) = booklibre_app_lib::serveur_mcp::arguments_mcp(std::env::args().skip(1)) {
        return booklibre_mcp::servir_stdio_avec(args, booklibre_app_lib::serveur_mcp::bac());
    }
    booklibre_app_lib::run();
    std::process::ExitCode::SUCCESS
}
