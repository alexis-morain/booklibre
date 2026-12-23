fn main() {
    // Aucune commande offerte à la fenêtre : le Rust de l'app appelle le
    // greffon, et la fenêtre appelle le Rust. Donc aucune permission non plus.
    tauri_plugin::Builder::new(&[]).ios_path("ios").build();
}
