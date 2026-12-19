fn main() {
    // Recompila sqlx::migrate! cuando cambian las migraciones.
    println!("cargo:rerun-if-changed=../../migrations");
}
