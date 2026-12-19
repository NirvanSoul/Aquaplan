use aquaplan_server::openapi::contract_json;

#[test]
fn contract_up_to_date() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../contracts/openapi.json"
    );
    let committed = std::fs::read_to_string(path).expect("contracts/openapi.json existe");
    assert!(
        committed == contract_json(),
        "contracts/openapi.json está desactualizado. Regenera con: \
         cargo run -q -p aquaplan-server --bin export-openapi > contracts/openapi.json"
    );
}

#[test]
fn contract_documents_every_route() {
    let doc: serde_json::Value = serde_json::from_str(&contract_json()).expect("json");
    let paths = doc["paths"].as_object().expect("paths");
    for p in [
        "/api/v1/health",
        "/api/v1/auth/demo-users",
        "/api/v1/auth/demo-login",
        "/api/v1/auth/logout",
        "/api/v1/me",
        "/api/v1/org/units",
        "/api/v1/org/units/{id}",
        "/api/v1/org/units/{id}/move",
        "/api/v1/org/units/{id}/archive",
        "/api/v1/org/teams",
        "/api/v1/org/teams/{id}/archive",
        "/api/v1/employees",
        "/api/v1/employees/{id}",
        "/api/v1/audit",
    ] {
        assert!(paths.contains_key(p), "falta {p} en el contrato");
    }
}
