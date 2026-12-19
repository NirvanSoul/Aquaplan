#![allow(clippy::unwrap_used)]
use aquaplan_tools::seed::{SeedOptions, run_seed};
use sqlx::{Executor, PgPool};

fn opt(employees: usize) -> SeedOptions {
    SeedOptions {
        seed: 42,
        employees,
        reset: false,
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn migraciones_aplican_y_siembran_roles(pool: PgPool) {
    let roles: i64 = sqlx::query_scalar("SELECT count(*) FROM access_roles")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(roles, 5);
    let perms: i64 = sqlx::query_scalar("SELECT count(*) FROM role_permissions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(perms, 22);
}

#[sqlx::test(migrations = "../../migrations")]
async fn exclude_rechaza_vigencias_solapadas(pool: PgPool) {
    pool.execute(
        "INSERT INTO org_units (id, code, name, kind, valid_during) VALUES
         ('00000000-0000-0000-0000-000000000001','A','A','x','[2024-01-01,)'),
         ('00000000-0000-0000-0000-000000000002','B','B','x','[2024-01-01,)');
         INSERT INTO org_unit_links (unit_id, parent_id, valid_during)
         VALUES ('00000000-0000-0000-0000-000000000002','00000000-0000-0000-0000-000000000001','[2024-01-01,2025-01-01)')",
    )
    .await
    .unwrap();
    let solapa = sqlx::query(
        "INSERT INTO org_unit_links (unit_id, parent_id, valid_during)
         VALUES ('00000000-0000-0000-0000-000000000002', NULL, '[2024-06-01,)')",
    )
    .execute(&pool)
    .await;
    assert!(solapa.is_err());
    // Contiguo (semiabierto) sí es válido.
    sqlx::query(
        "INSERT INTO org_unit_links (unit_id, parent_id, valid_during)
         VALUES ('00000000-0000-0000-0000-000000000002', NULL, '[2025-01-01,)')",
    )
    .execute(&pool)
    .await
    .unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn la_app_no_puede_modificar_auditoria(pool: PgPool) {
    let mut c = pool.acquire().await.unwrap();
    c.execute("SET ROLE aquaplan_app").await.unwrap();
    sqlx::query(
        "INSERT INTO audit_logs (action, entity_type, correlation_id) VALUES ('t','t','c1')",
    )
    .execute(&mut *c)
    .await
    .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs")
        .fetch_one(&mut *c)
        .await
        .unwrap();
    assert_eq!(n, 1);
    for sql in [
        "UPDATE audit_logs SET action = 'x'",
        "DELETE FROM audit_logs",
        "TRUNCATE audit_logs",
    ] {
        let e = sqlx::query(sql).execute(&mut *c).await.unwrap_err();
        assert!(e.to_string().contains("permission denied"), "{sql}: {e}");
    }
    // La app sí puede operar sobre el resto (DML).
    sqlx::query("UPDATE org_units SET name = name")
        .execute(&mut *c)
        .await
        .unwrap();
}

async fn huella(pool: &PgPool) -> (Vec<i64>, Vec<String>) {
    let mut cuentas = Vec::new();
    for t in [
        "org_units",
        "org_unit_links",
        "teams",
        "employees",
        "team_memberships",
        "employee_positions",
        "users",
        "user_role_scopes",
    ] {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {t}")))
            .fetch_one(pool)
            .await
            .unwrap();
        cuentas.push(n);
    }
    let nombres: Vec<String> = sqlx::query_scalar(
        "SELECT display_name || '|' || status FROM employees ORDER BY display_name",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    (cuentas, nombres)
}

#[sqlx::test(migrations = "../../migrations")]
async fn seed_determinista_e_invariantes(pool: PgPool) {
    let s1 = run_seed(&pool, &opt(200)).await.unwrap();
    let h1 = huella(&pool).await;
    let o = SeedOptions {
        reset: true,
        ..opt(200)
    };
    let s2 = run_seed(&pool, &o).await.unwrap();
    let h2 = huella(&pool).await;
    assert_eq!(s1, s2);
    assert_eq!(h1, h2);
    assert_eq!(h1.0[3], 200);

    // Sin --reset, una base con datos se rechaza.
    assert!(run_seed(&pool, &opt(200)).await.is_err());

    // Cada empleado activo: exactamente una pertenencia principal vigente hoy.
    let malos: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM employees e WHERE e.status = 'active' AND
         (SELECT count(*) FROM team_memberships m WHERE m.employee_id = e.id
            AND m.is_primary AND m.valid_during @> current_date) <> 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(malos, 0);
    // Los inactivos no tienen pertenencia vigente.
    let inact: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM employees e WHERE e.status = 'inactive' AND EXISTS
         (SELECT 1 FROM team_memberships m WHERE m.employee_id = e.id AND m.valid_during @> current_date)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(inact, 0);
    // Sin enlaces solapados (lo garantiza EXCLUDE; se verifica explícitamente).
    let solapes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM org_unit_links a JOIN org_unit_links b
         ON a.unit_id = b.unit_id AND a.id < b.id AND a.valid_during && b.valid_during",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(solapes, 0);
    // Cada unidad no archivada tiene un enlace vigente hoy; hay una archivada y un movimiento.
    let sin_link: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM org_units u WHERE u.valid_during @> current_date AND NOT EXISTS
         (SELECT 1 FROM org_unit_links l WHERE l.unit_id = u.id AND l.valid_during @> current_date)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(sin_link, 0);
    let arch: i64 =
        sqlx::query_scalar("SELECT count(*) FROM org_units WHERE NOT upper_inf(valid_during)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(arch, 1);
    // Un supervisor por equipo vigente y usuarios demo completos.
    let sin_sup: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM teams t WHERE upper_inf(t.valid_during) AND NOT EXISTS
         (SELECT 1 FROM team_memberships m WHERE m.team_id = t.id AND m.membership_role='supervisor'
            AND m.valid_during @> current_date)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(sin_sup, 0);
    assert_eq!(h1.0[6], 7);
}

#[sqlx::test(migrations = "../../migrations")]
async fn seed_900_y_tamanos_pequenos(pool: PgPool) {
    let s = run_seed(&pool, &opt(50)).await.unwrap();
    assert_eq!(s.employees, 50);
    let o = SeedOptions {
        reset: true,
        ..opt(900)
    };
    let s = run_seed(&pool, &o).await.unwrap();
    assert_eq!(s.employees, 900);
    assert_eq!(s.teams, 61);
}

// ---------------------------------------------------------------------------
// Sprint 2: restricciones y triggers de planificación (0007-0009)
// ---------------------------------------------------------------------------

const U: &str = "00000000-0000-0000-0000-0000000000a1";
const E1: &str = "00000000-0000-0000-0000-0000000000e1";
const E2: &str = "00000000-0000-0000-0000-0000000000e2";
const V: &str = "00000000-0000-0000-0000-0000000000b1";
const V2: &str = "00000000-0000-0000-0000-0000000000b2";
const S1: &str = "00000000-0000-0000-0000-0000000000c1";
const ACT_ID: &str = "00000000-0000-0000-0000-0000000000d1";
const ACT2_ID: &str = "00000000-0000-0000-0000-0000000000d2";

/// Unidad, dos empleados, usuario, dos actividades y una versión borrador (2030-01-01..2030-01-08).
async fn base_horarios(pool: &PgPool) {
    pool.execute(
        "INSERT INTO org_units (id, code, name, kind, valid_during) VALUES
           ('00000000-0000-0000-0000-0000000000a1','U','U','x','[2024-01-01,)');
         INSERT INTO employees (id, display_name) VALUES
           ('00000000-0000-0000-0000-0000000000e1','E1'), ('00000000-0000-0000-0000-0000000000e2','E2');
         INSERT INTO users (id, display_name) VALUES ('00000000-0000-0000-0000-0000000000f1','P');
         INSERT INTO activities (id, code, name, kind, is_paid, counts_toward_capacity, color_token) VALUES
           ('00000000-0000-0000-0000-0000000000d1','A1','A1','work',true,true,'t'),
           ('00000000-0000-0000-0000-0000000000d2','A2','A2','meal',false,false,'t');
         INSERT INTO schedule_versions (id, unit_id, period, kind, label, created_by) VALUES
           ('00000000-0000-0000-0000-0000000000b1','00000000-0000-0000-0000-0000000000a1',
            '[2030-01-01,2030-01-08)','plan','v','00000000-0000-0000-0000-0000000000f1')",
    )
    .await
    .unwrap();
}

async fn turno(
    pool: &PgPool,
    id: &str,
    ver: &str,
    emp: &str,
    date: &str,
    ini: &str,
    fin: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO shift_assignments (id, version_id, employee_id, work_date, start_time, end_time, modality)
         VALUES ($1::uuid,$2::uuid,$3::uuid,$4::date,$5::time,$6::time,'onsite')",
    )
    .bind(id)
    .bind(ver)
    .bind(emp)
    .bind(date)
    .bind(ini)
    .bind(fin)
    .execute(pool)
    .await
    .map(|_| ())
}

async fn actividad(
    pool: &PgPool,
    shift: &str,
    act: &str,
    ini: &str,
    fin: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time) VALUES ($1::uuid,$2::uuid,$3::time,$4::time)")
        .bind(shift).bind(act).bind(ini).bind(fin)
        .execute(pool).await.map(|_| ())
}

fn sqlstate(e: &sqlx::Error) -> String {
    e.as_database_error()
        .and_then(|d| d.code().map(|c| c.to_string()))
        .unwrap_or_default()
}

#[sqlx::test(migrations = "../../migrations")]
async fn calendario_zona_horaria_y_horas(pool: PgPool) {
    let e =
        sqlx::query("INSERT INTO calendars (code, name, timezone) VALUES ('X','X','Mars/Olympus')")
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ004");
    sqlx::query("INSERT INTO calendars (id, code, name, timezone) VALUES ('00000000-0000-0000-0000-0000000000c9','X','X','Europe/Madrid')")
        .execute(&pool).await.unwrap();
    let e = sqlx::query("UPDATE calendars SET timezone = 'No/Existe'")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ004");
    let c = "'00000000-0000-0000-0000-0000000000c9'";
    pool.execute(sqlx::AssertSqlSafe(format!(
        "INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during)
         VALUES ({c}, 1, '08:30', '18:30', '[2024-01-01,)')"
    )))
    .await
    .unwrap();
    // Solape misma semana-día: rechazado; otro día o vigencia contigua: válido.
    for sql in [
        "INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during) VALUES ({c}, 1, '09:00', '10:00', '[2025-01-01,)')",
        "INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during) VALUES ({c}, 8, '09:00', '10:00', '[2025-01-01,)')",
        "INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during) VALUES ({c}, 2, '10:00', '10:00', '[2025-01-01,)')",
        "INSERT INTO calendar_exceptions (calendar_id, on_date, is_closed, opens_at, closes_at) VALUES ({c}, '2030-01-01', true, '09:00', '10:00')",
        "INSERT INTO calendar_exceptions (calendar_id, on_date, is_closed) VALUES ({c}, '2030-01-01', false)",
    ] {
        let q = sql.replace("{c}", c);
        assert!(
            pool.execute(sqlx::AssertSqlSafe(q.clone())).await.is_err(),
            "{q}"
        );
    }
    pool.execute(sqlx::AssertSqlSafe(format!(
        "INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during)
         VALUES ({c}, 2, '08:30', '18:30', '[2024-01-01,)');
         INSERT INTO calendar_exceptions (calendar_id, on_date, is_closed) VALUES ({c}, '2030-01-01', true)"))).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn plantillas_actividades_dentro_y_sin_solape(pool: PgPool) {
    base_horarios(&pool).await;
    pool.execute("INSERT INTO shift_templates (id, code, name, start_time, end_time) VALUES ('00000000-0000-0000-0000-0000000000f9','T','T','08:30','14:30')").await.unwrap();
    let ins = |a: &'static str, i: &'static str, f: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query("INSERT INTO shift_template_activities (template_id, activity_id, start_time, end_time) VALUES ('00000000-0000-0000-0000-0000000000f9', $1::uuid, $2::time, $3::time)")
                .bind(a).bind(i).bind(f).execute(&pool).await.map(|_| ())
        }
    };
    ins(ACT_ID, "08:30", "10:00").await.unwrap();
    assert_eq!(
        sqlstate(&ins(ACT_ID, "08:00", "09:00").await.unwrap_err()),
        "AQ003"
    );
    assert_eq!(
        sqlstate(&ins(ACT_ID, "14:00", "15:00").await.unwrap_err()),
        "AQ003"
    );
    assert_eq!(
        sqlstate(&ins(ACT2_ID, "09:30", "10:30").await.unwrap_err()),
        "23P01"
    );
    ins(ACT2_ID, "10:00", "11:00").await.unwrap(); // contiguo
    // Encoger la plantilla dejando actividades fuera se rechaza.
    let e = sqlx::query("UPDATE shift_templates SET end_time = '10:30'")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ003");
    // Borrar la plantilla arrastra sus actividades; la app no puede borrar plantillas.
    sqlx::query("DELETE FROM shift_templates")
        .execute(&pool)
        .await
        .unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn versiones_periodo_y_exclusividad_publicada(pool: PgPool) {
    base_horarios(&pool).await;
    let ins = |id: &'static str, per: &'static str, kind: &'static str, st: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, status, label, created_by) VALUES ($1::uuid, $2::uuid, $3::daterange, $4, $5, 'v', '00000000-0000-0000-0000-0000000000f1')")
                .bind(id).bind(U).bind(per).bind(kind).bind(st).execute(&pool).await.map(|_| ())
        }
    };
    // Periodo: 1-42 días, con extremos.
    assert!(
        ins(V2, "[2031-01-01,2031-01-01)", "plan", "draft")
            .await
            .is_err()
    );
    assert!(ins(V2, "[2031-01-01,)", "plan", "draft").await.is_err());
    assert!(
        ins(V2, "[2031-01-01,2031-02-13)", "plan", "draft")
            .await
            .is_err()
    ); // 43 días
    ins(V2, "[2031-01-01,2031-02-12)", "plan", "draft")
        .await
        .unwrap(); // 42 días
    // Publicados: un único plan por unidad y periodo solapado.
    ins(
        "00000000-0000-0000-0000-0000000000b3",
        "[2032-01-01,2032-01-08)",
        "plan",
        "published",
    )
    .await
    .unwrap();
    let e = ins(
        "00000000-0000-0000-0000-0000000000b4",
        "[2032-01-05,2032-01-12)",
        "plan",
        "published",
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&e), "23P01");
    let e = ins(
        "00000000-0000-0000-0000-0000000000b5",
        "[2032-01-05,2032-01-12)",
        "scenario",
        "published",
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ006");
    ins(
        "00000000-0000-0000-0000-0000000000b6",
        "[2032-01-05,2032-01-12)",
        "plan",
        "draft",
    )
    .await
    .unwrap();
    ins(
        "00000000-0000-0000-0000-0000000000b7",
        "[2032-01-08,2032-01-15)",
        "plan",
        "published",
    )
    .await
    .unwrap(); // contiguo
    // Recortar el periodo dejando un turno fuera: AQ002.
    turno(&pool, S1, V, E1, "2030-01-07", "08:30", "14:30")
        .await
        .unwrap();
    let e = sqlx::query(
        "UPDATE schedule_versions SET period = '[2030-01-01,2030-01-05)' WHERE id = $1::uuid",
    )
    .bind(V)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ002");
}

#[sqlx::test(migrations = "../../migrations")]
async fn turnos_solape_periodo_y_actividades(pool: PgPool) {
    base_horarios(&pool).await;
    turno(&pool, S1, V, E1, "2030-01-02", "08:30", "14:30")
        .await
        .unwrap();
    // Solape del mismo empleado y versión rechazado; contiguo, otro empleado, otro día: válidos.
    let e = turno(
        &pool,
        "00000000-0000-0000-0000-0000000000c2",
        V,
        E1,
        "2030-01-02",
        "14:00",
        "18:00",
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&e), "23P01");
    turno(
        &pool,
        "00000000-0000-0000-0000-0000000000c2",
        V,
        E1,
        "2030-01-02",
        "14:30",
        "18:00",
    )
    .await
    .unwrap();
    turno(
        &pool,
        "00000000-0000-0000-0000-0000000000c3",
        V,
        E2,
        "2030-01-02",
        "08:30",
        "14:30",
    )
    .await
    .unwrap();
    turno(
        &pool,
        "00000000-0000-0000-0000-0000000000c4",
        V,
        E1,
        "2030-01-03",
        "08:30",
        "14:30",
    )
    .await
    .unwrap();
    // Fuera de periodo (antes, después, y borde superior exclusivo).
    for d in ["2029-12-31", "2030-01-08"] {
        let e = turno(
            &pool,
            "00000000-0000-0000-0000-0000000000c5",
            V,
            E1,
            d,
            "08:30",
            "09:30",
        )
        .await
        .unwrap_err();
        assert_eq!(sqlstate(&e), "AQ002", "{d}");
    }
    let e = turno(
        &pool,
        "00000000-0000-0000-0000-0000000000c5",
        V,
        E1,
        "2030-01-04",
        "10:00",
        "10:00",
    )
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&e), "23514");
    // Actividades: dentro del turno, sin solape, contiguas válidas.
    actividad(&pool, S1, ACT_ID, "08:30", "10:00")
        .await
        .unwrap();
    assert_eq!(
        sqlstate(
            &actividad(&pool, S1, ACT_ID, "08:00", "09:00")
                .await
                .unwrap_err()
        ),
        "AQ003"
    );
    assert_eq!(
        sqlstate(
            &actividad(&pool, S1, ACT_ID, "14:00", "15:00")
                .await
                .unwrap_err()
        ),
        "AQ003"
    );
    assert_eq!(
        sqlstate(
            &actividad(&pool, S1, ACT2_ID, "09:30", "10:30")
                .await
                .unwrap_err()
        ),
        "23P01"
    );
    actividad(&pool, S1, ACT2_ID, "10:00", "11:00")
        .await
        .unwrap();
    // Encoger el turno dejando actividades fuera: se rechaza al confirmar (restricción diferida).
    let e = sqlx::query("UPDATE shift_assignments SET end_time = '10:30' WHERE id = $1::uuid")
        .bind(S1)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ003");
    // ...pero en una transacción que reemplaza las actividades, el orden es libre.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE shift_assignments SET end_time = '10:30' WHERE id = $1::uuid")
        .bind(S1)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "DELETE FROM activity_assignments WHERE shift_id = $1::uuid AND start_time >= '10:00'",
    )
    .bind(S1)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn inmutabilidad_fuera_de_borrador_y_cascada(pool: PgPool) {
    base_horarios(&pool).await;
    turno(&pool, S1, V, E1, "2030-01-02", "08:30", "14:30")
        .await
        .unwrap();
    actividad(&pool, S1, ACT_ID, "08:30", "10:00")
        .await
        .unwrap();
    // Borrar un turno de un borrador arrastra sus actividades.
    turno(
        &pool,
        "00000000-0000-0000-0000-0000000000c2",
        V,
        E2,
        "2030-01-02",
        "08:30",
        "14:30",
    )
    .await
    .unwrap();
    actividad(
        &pool,
        "00000000-0000-0000-0000-0000000000c2",
        ACT_ID,
        "09:00",
        "10:00",
    )
    .await
    .unwrap();
    sqlx::query("DELETE FROM shift_assignments WHERE id = '00000000-0000-0000-0000-0000000000c2'")
        .execute(&pool)
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM activity_assignments")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    // Cambios de estado vía SQL del migrador; cualquier estado distinto de draft es inmutable.
    for st in ["in_review", "published", "superseded"] {
        sqlx::query("UPDATE schedule_versions SET status = $1 WHERE id = $2::uuid")
            .bind(st)
            .bind(V)
            .execute(&pool)
            .await
            .unwrap();
        let errs = [
            turno(
                &pool,
                "00000000-0000-0000-0000-0000000000c9",
                V,
                E2,
                "2030-01-03",
                "08:30",
                "09:30",
            )
            .await
            .unwrap_err(),
            sqlx::query("UPDATE shift_assignments SET note = 'x'")
                .execute(&pool)
                .await
                .unwrap_err(),
            sqlx::query("DELETE FROM shift_assignments")
                .execute(&pool)
                .await
                .unwrap_err(),
            actividad(&pool, S1, ACT2_ID, "11:00", "12:00")
                .await
                .unwrap_err(),
            sqlx::query("UPDATE activity_assignments SET end_time = '09:00'")
                .execute(&pool)
                .await
                .unwrap_err(),
            sqlx::query("DELETE FROM activity_assignments")
                .execute(&pool)
                .await
                .unwrap_err(),
        ];
        for e in errs {
            assert_eq!(sqlstate(&e), "AQ001", "{st}: {e}");
        }
    }
    // Mover un turno hacia otra versión no borrador también se rechaza.
    sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, status, label, created_by) VALUES ($1::uuid, $2::uuid, '[2030-01-01,2030-01-08)', 'plan', 'published', 'p', '00000000-0000-0000-0000-0000000000f1')")
        .bind(V2).bind(U).execute(&pool).await.unwrap();
    let e = sqlx::query("UPDATE shift_assignments SET version_id = $1::uuid")
        .bind(V2)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ001");
    // Un borrador descartado también es inmutable.
    let v3 = "00000000-0000-0000-0000-0000000000b8";
    sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, label, created_by) VALUES ($1::uuid, $2::uuid, '[2040-01-01,2040-01-08)', 'plan', 'd', '00000000-0000-0000-0000-0000000000f1')")
        .bind(v3).bind(U).execute(&pool).await.unwrap();
    turno(
        &pool,
        "00000000-0000-0000-0000-0000000000c8",
        v3,
        E1,
        "2040-01-02",
        "08:30",
        "09:30",
    )
    .await
    .unwrap();
    sqlx::query("UPDATE schedule_versions SET status = 'discarded' WHERE id = $1::uuid")
        .bind(v3)
        .execute(&pool)
        .await
        .unwrap();
    let e = sqlx::query("DELETE FROM shift_assignments WHERE version_id = $1::uuid")
        .bind(v3)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(&e), "AQ001");
}

#[sqlx::test(migrations = "../../migrations")]
async fn transiciones_de_estado_y_campos_inmutables(pool: PgPool) {
    base_horarios(&pool).await;
    let estados = ["draft", "in_review", "published", "superseded", "discarded"];
    let permitidas = [
        ("draft", "in_review"),
        ("in_review", "draft"),
        ("draft", "published"),
        ("in_review", "published"),
        ("published", "superseded"),
        ("draft", "discarded"),
        ("in_review", "discarded"),
    ];
    // Matriz completa: cada par origen/destino sobre una versión nueva en el estado de origen.
    for (i, from) in estados.iter().enumerate() {
        for to in estados {
            let id = format!("00000000-0000-0000-0000-00000000{:02}{:02}", 10 + i, 0);
            sqlx::query("DELETE FROM schedule_versions WHERE id = $1::uuid")
                .bind(&id)
                .execute(&pool)
                .await
                .ok();
            sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, status, label, created_by) VALUES ($1::uuid, $2::uuid, '[2050-01-01,2050-01-08)', 'plan', $3, 'x', '00000000-0000-0000-0000-0000000000f1')")
                .bind(&id).bind(U).bind(from).execute(&pool).await.unwrap();
            let r = sqlx::query("UPDATE schedule_versions SET status = $2 WHERE id = $1::uuid")
                .bind(&id)
                .bind(to)
                .execute(&pool)
                .await;
            if *from == to || permitidas.contains(&(*from, to)) {
                r.unwrap_or_else(|e| panic!("{from}->{to} debía permitirse: {e}"));
            } else {
                assert_eq!(sqlstate(&r.unwrap_err()), "AQ005", "{from}->{to}");
            }
            sqlx::query("DELETE FROM schedule_versions WHERE id = $1::uuid")
                .bind(&id)
                .execute(&pool)
                .await
                .unwrap();
        }
    }
    // Un escenario nunca se publica (ni nace publicado).
    sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, label, created_by) VALUES ('00000000-0000-0000-0000-0000000000b9', $1::uuid, '[2060-01-01,2060-01-08)', 'scenario', 's', '00000000-0000-0000-0000-0000000000f1')").bind(U).execute(&pool).await.unwrap();
    let e = sqlx::query("UPDATE schedule_versions SET status = 'published' WHERE id = '00000000-0000-0000-0000-0000000000b9'").execute(&pool).await.unwrap_err();
    assert_eq!(sqlstate(&e), "AQ006");
    // Publicar fija published_at; pasa a in_review/draft sin tocar campos; después de salir de
    // borrador, unit/periodo/kind/base son inmutables y published_at/by no cambian.
    let f1 = "00000000-0000-0000-0000-0000000000f1";
    sqlx::query("UPDATE schedule_versions SET status = 'published', published_by = $2::uuid, published_note = 'n' WHERE id = $1::uuid")
        .bind(V).bind(f1).execute(&pool).await.unwrap();
    let con_fecha: bool = sqlx::query_scalar(
        "SELECT published_at IS NOT NULL FROM schedule_versions WHERE id = $1::uuid",
    )
    .bind(V)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(con_fecha);
    for sql in [
        "UPDATE schedule_versions SET period = '[2030-01-01,2030-01-09)'",
        "UPDATE schedule_versions SET kind = 'scenario'",
        "UPDATE schedule_versions SET base_version_id = '00000000-0000-0000-0000-0000000000b9'",
        "UPDATE schedule_versions SET unit_id = unit_id, published_at = now() - interval '1 day'",
        "UPDATE schedule_versions SET published_by = NULL",
    ] {
        let e = sqlx::query(sqlx::AssertSqlSafe(format!("{sql} WHERE id = '{V}'")))
            .execute(&pool)
            .await
            .unwrap_err();
        // published -> scenario salta AQ006 antes que AQ005: ambos prohíben el cambio.
        let esperado = if sql.contains("kind") {
            "AQ006"
        } else {
            "AQ005"
        };
        assert_eq!(sqlstate(&e), esperado, "{sql}");
    }
    // Superseder con su sustituta (campo permitido) y metadatos intactos.
    sqlx::query("UPDATE schedule_versions SET status = 'superseded', superseded_by_version_id = '00000000-0000-0000-0000-0000000000b9' WHERE id = $1::uuid").bind(V).execute(&pool).await.unwrap();
    // Un solo plan publicado por unidad y periodo solapado sigue vigente.
    sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, status, label, created_by) VALUES ('00000000-0000-0000-0000-0000000000ba', $1::uuid, '[2030-01-01,2030-01-08)', 'plan', 'published', 'a', $2::uuid)").bind(U).bind(f1).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, label, created_by) VALUES ('00000000-0000-0000-0000-0000000000bb', $1::uuid, '[2030-01-05,2030-01-12)', 'plan', 'b', $2::uuid)").bind(U).bind(f1).execute(&pool).await.unwrap();
    let e = sqlx::query("UPDATE schedule_versions SET status = 'published' WHERE id = '00000000-0000-0000-0000-0000000000bb'").execute(&pool).await.unwrap_err();
    assert_eq!(sqlstate(&e), "23P01");
}

#[sqlx::test(migrations = "../../migrations")]
async fn la_app_no_borra_catalogos_ni_versiones(pool: PgPool) {
    base_horarios(&pool).await;
    pool.execute("INSERT INTO calendars (code, name, timezone) VALUES ('C','C','UTC');
                  INSERT INTO work_profiles (code, name, paid_minutes, meal_minutes, break_minutes) VALUES ('P','P',480,60,0);
                  INSERT INTO shift_templates (code, name, start_time, end_time) VALUES ('T','T','08:00','12:00')").await.unwrap();
    let mut c = pool.acquire().await.unwrap();
    c.execute("SET ROLE aquaplan_app").await.unwrap();
    for t in [
        "calendars",
        "unit_calendars",
        "activities",
        "work_profiles",
        "employee_work_profiles",
        "shift_templates",
        "schedule_versions",
    ] {
        let e = sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {t}")))
            .execute(&mut *c)
            .await
            .unwrap_err();
        assert!(e.to_string().contains("permission denied"), "{t}: {e}");
    }
    // Sí puede actualizar catálogos y operar sobre turnos y sobre listas de reemplazo.
    for sql in [
        "UPDATE activities SET active = false",
        "UPDATE schedule_versions SET revision = revision + 1",
        "DELETE FROM calendar_hours",
        "DELETE FROM calendar_exceptions",
        "DELETE FROM shift_template_activities",
        "DELETE FROM shift_assignments",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
            .execute(&mut *c)
            .await
            .unwrap();
    }
    // Funciona el trigger con el rol de la app (lee schedule_versions bajo FOR SHARE).
    sqlx::query("INSERT INTO shift_assignments (version_id, employee_id, work_date, start_time, end_time, modality) VALUES ($1::uuid,$2::uuid,'2030-01-02','08:00','09:00','remote')")
        .bind(V).bind(E1).execute(&mut *c).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn permisos_de_planificacion_sembrados(pool: PgPool) {
    let p: Vec<String> = sqlx::query_scalar(
        "SELECT r.code || ':' || p.permission FROM role_permissions p JOIN access_roles r ON r.id = p.role_id
         WHERE p.permission LIKE 'schedule.%' OR p.permission = 'catalog.write' ORDER BY 1",
    ).fetch_all(&pool).await.unwrap();
    assert_eq!(
        p,
        [
            "admin:catalog.write",
            "agent:schedule.read_own",
            "direction:schedule.read",
            "planning:catalog.write",
            "planning:schedule.publish",
            "planning:schedule.read",
            "planning:schedule.read_own",
            "planning:schedule.write",
            "supervisor:schedule.read",
            "supervisor:schedule.read_own",
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn seed_planificacion_conteos_y_determinismo(pool: PgPool) {
    let s = run_seed(&pool, &opt(200)).await.unwrap();
    assert_eq!(
        (s.activities, s.work_profiles, s.templates, s.versions),
        (6, 2, 2, 2)
    );
    let activos: i64 = sqlx::query_scalar("SELECT count(*) FROM employees WHERE status = 'active'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(s.shifts as i64, activos * 10);
    let n = |t: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {t}")))
                .fetch_one(&pool)
                .await
                .unwrap()
        }
    };
    assert_eq!(n("shift_assignments").await, s.shifts as i64);
    assert_eq!(
        n("activity_assignments").await,
        s.activity_assignments as i64
    );
    assert_eq!(n("employee_work_profiles").await, 195);
    assert_eq!(n("shift_template_activities").await, 4);
    // Etiquetas demo, calendario, borrador de la unidad raíz en la semana ISO actual (L-D).
    let sin_demo: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM activities WHERE name NOT LIKE '%demo%') + (SELECT count(*) FROM work_profiles WHERE name NOT LIKE '%(demo)') + (SELECT count(*) FROM shift_templates WHERE name NOT LIKE '%(demo%') + (SELECT count(*) FROM calendars WHERE name NOT LIKE '%(demo)')").fetch_one(&pool).await.unwrap();
    assert_eq!(sin_demo, 0);
    let (tz, status, lunes, ok_root): (String, String, bool, bool) = sqlx::query_as(
        "SELECT c.timezone, v.status, extract(isodow FROM lower(v.period)) = 1 AND upper(v.period) - lower(v.period) = 7,
                v.unit_id = (SELECT id FROM org_units WHERE code = 'RAIZ')
         FROM schedule_versions v, calendars c WHERE v.status = 'draft'",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(
        (tz.as_str(), status.as_str(), lunes, ok_root),
        ("Europe/Madrid", "draft", true, true)
    );
    // Perfil: supervisores 8 h. Cada empleado tiene exactamente un perfil.
    let sup6: i64 = sqlx::query_scalar("SELECT count(*) FROM employee_work_profiles ep JOIN work_profiles w ON w.id = ep.work_profile_id JOIN team_memberships m ON m.employee_id = ep.employee_id AND m.membership_role = 'supervisor' AND m.valid_during @> current_date WHERE w.code = 'J6'").fetch_one(&pool).await.unwrap();
    assert_eq!(sup6, 0);
    // Todos los turnos son válidos: dentro de la apertura, 8 h con un único almuerzo de 60 min
    // (y 480 min retribuidos), 6 h con 360 min retribuidos y sin descanso planificado.
    let malos: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM shift_assignments s WHERE s.start_time < '08:30' OR s.end_time > '18:30'
         OR (SELECT count(*) FROM activity_assignments a JOIN activities x ON x.id = a.activity_id WHERE a.shift_id = s.id AND x.kind = 'break') > 0
         OR (SELECT coalesce(sum(extract(epoch FROM a.end_time - a.start_time) / 60), 0) FROM activity_assignments a JOIN activities x ON x.id = a.activity_id WHERE a.shift_id = s.id AND x.kind = 'meal')
            <> CASE WHEN s.end_time - s.start_time = interval '9 hours' THEN 60 ELSE 0 END
         OR (SELECT count(*) FROM activity_assignments a JOIN activities x ON x.id = a.activity_id WHERE a.shift_id = s.id AND x.kind = 'meal') > 1
         OR s.end_time - s.start_time - (SELECT coalesce(sum(a.end_time - a.start_time), interval '0') FROM activity_assignments a JOIN activities x ON x.id = a.activity_id WHERE a.shift_id = s.id AND NOT x.is_paid)
            NOT IN (interval '8 hours', interval '6 hours')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(malos, 0);
    // Aviso de demo: exactamente 5 empleados activos, no supervisores, sin perfil asignado.
    let sin_perfil: i64 = sqlx::query_scalar("SELECT count(*) FROM employees e WHERE e.status = 'active' AND NOT EXISTS (SELECT 1 FROM employee_work_profiles p WHERE p.employee_id = e.id)").fetch_one(&pool).await.unwrap();
    assert_eq!(sin_perfil, 5);
    // Determinismo: la misma semilla reproduce exactamente los mismos turnos.
    let firma = |pool: PgPool| async move {
        sqlx::query_scalar::<_, String>("SELECT md5(string_agg(e.display_name || s.work_date || s.start_time || s.end_time || s.modality, ',' ORDER BY e.display_name, s.work_date, s.start_time)) FROM shift_assignments s JOIN employees e ON e.id = s.employee_id")
            .fetch_one(&pool).await.unwrap()
    };
    let a = firma(pool.clone()).await;
    let s2 = run_seed(
        &pool,
        &SeedOptions {
            reset: true,
            ..opt(200)
        },
    )
    .await
    .unwrap();
    assert_eq!(s, s2);
    assert_eq!(a, firma(pool.clone()).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn seed_semana_previa_publicada_y_usuarios_vinculados(pool: PgPool) {
    run_seed(&pool, &opt(200)).await.unwrap();
    let (n, ok): (i64, bool) = sqlx::query_as(
        "SELECT count(*), bool_and(published_by = (SELECT u.id FROM users u WHERE u.display_name = 'Demo Planificación')
            AND published_at IS NOT NULL AND upper(period) = (SELECT lower(period) FROM schedule_versions WHERE status = 'draft'))
         FROM schedule_versions WHERE status = 'published'",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!((n, ok), (1, true));
    // Usuarios agente/supervisión vinculados a empleados activos con turno en el borrador y en la publicada.
    let sin_turnos: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM users u JOIN user_role_scopes s ON s.user_id = u.id JOIN access_roles r ON r.id = s.role_id
         WHERE r.code IN ('agent','supervisor') AND (u.employee_id IS NULL OR
           (SELECT count(DISTINCT sa.version_id) FROM shift_assignments sa WHERE sa.employee_id = u.employee_id) <> 2)",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(sin_turnos, 0);
    let con_permiso: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT u.id) FROM users u JOIN user_role_scopes s ON s.user_id = u.id JOIN role_permissions p ON p.role_id = s.role_id
         WHERE p.permission = 'schedule.read_own' AND u.employee_id IS NOT NULL",
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(con_permiso, 4);
}
