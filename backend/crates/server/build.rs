fn main() {
    // Recompila sqlx::migrate! / #[sqlx::test] cuando cambian las migraciones.
    println!("cargo:rerun-if-changed=../../migrations");
}
