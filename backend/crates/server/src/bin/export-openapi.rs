//! Imprime el contrato OpenAPI: `cargo run -q -p aquaplan-server --bin export-openapi > contracts/openapi.json`.
fn main() {
    print!("{}", aquaplan_server::openapi::contract_json());
}
