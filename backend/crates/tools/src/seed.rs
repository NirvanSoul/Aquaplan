//! Fixtures sintéticos deterministas. Nombres genéricos; ningún dato real.

use anyhow::{Result, bail};
use rand::{Rng, RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SeedOptions {
    pub seed: u64,
    pub employees: usize,
    pub reset: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedSummary {
    pub units: usize,
    pub unit_links: usize,
    pub teams: usize,
    pub employees: usize,
    pub memberships: usize,
    pub users: usize,
    pub activities: usize,
    pub work_profiles: usize,
    pub templates: usize,
    pub versions: usize,
    pub shifts: usize,
    pub activity_assignments: usize,
}

fn id(rng: &mut ChaCha8Rng) -> Uuid {
    let mut b = [0u8; 16];
    rng.fill_bytes(&mut b);
    uuid::Builder::from_random_bytes(b).into_uuid()
}

fn pick(rng: &mut ChaCha8Rng, n: usize) -> usize {
    rng.random_range(0..n)
}

/// Rango abierto desde `from`; cerrado hasta `to` si se indica.
fn rango(from: &str, to: Option<&str>) -> String {
    format!("[{from},{})", to.unwrap_or(""))
}

fn base_permitida(db: &str) -> bool {
    db == "aquaplan_dev" || db == "aquaplan_test" || db.starts_with("_sqlx_test")
}

/// (id, empleado, nombre, rol, ámbito)
type DemoUser<'a> = (Uuid, Option<Uuid>, &'a str, &'a str, Option<Uuid>);

#[derive(Default)]
struct Units {
    id: Vec<Uuid>,
    code: Vec<String>,
    name: Vec<String>,
    kind: Vec<String>,
    valid: Vec<String>,
}
impl Units {
    fn add(&mut self, u: Uuid, code: String, name: String, kind: &str, valid: String) {
        self.id.push(u);
        self.code.push(code);
        self.name.push(name);
        self.kind.push(kind.into());
        self.valid.push(valid);
    }
}
#[derive(Default)]
struct Links {
    id: Vec<Uuid>,
    unit: Vec<Uuid>,
    parent: Vec<Option<Uuid>>,
    valid: Vec<String>,
}
impl Links {
    fn add(&mut self, rng: &mut ChaCha8Rng, unit: Uuid, parent: Option<Uuid>, valid: String) {
        self.id.push(id(rng));
        self.unit.push(unit);
        self.parent.push(parent);
        self.valid.push(valid);
    }
}
#[derive(Default)]
struct Teams {
    id: Vec<Uuid>,
    unit: Vec<Uuid>,
    code: Vec<String>,
    name: Vec<String>,
    valid: Vec<String>,
}
#[derive(Default)]
struct Mem {
    id: Vec<Uuid>,
    emp: Vec<Uuid>,
    team: Vec<Uuid>,
    role: Vec<String>,
    valid: Vec<String>,
}
impl Mem {
    fn add(&mut self, rng: &mut ChaCha8Rng, emp: Uuid, team: Uuid, sup: bool, valid: String) {
        self.id.push(id(rng));
        self.emp.push(emp);
        self.team.push(team);
        self.role
            .push(if sup { "supervisor" } else { "member" }.into());
        self.valid.push(valid);
    }
}

pub async fn run_seed(pool: &PgPool, opt: &SeedOptions) -> Result<SeedSummary> {
    if opt.employees == 0 {
        bail!("--employees debe ser > 0");
    }
    let mut tx = pool.begin().await?;
    let db: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&mut *tx)
        .await?;
    if opt.reset {
        if !base_permitida(&db) {
            bail!(
                "--reset solo se permite en aquaplan_dev, aquaplan_test o bases _sqlx_test*; base actual: {db}"
            );
        }
        sqlx::query(
            "TRUNCATE activity_assignments, shift_assignments, schedule_versions, \
             shift_template_activities, shift_templates, employee_work_profiles, work_profiles, \
             unit_calendars, calendar_exceptions, calendar_hours, calendars, activities, \
             audit_logs, sessions, user_role_scopes, users, team_memberships, \
             employee_positions, employees, job_positions, teams, org_unit_links, org_units \
             RESTART IDENTITY",
        )
        .execute(&mut *tx)
        .await?;
    } else {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM org_units")
            .fetch_one(&mut *tx)
            .await?;
        if n > 0 {
            bail!("la base ya contiene datos; usa --reset (solo en bases de desarrollo/test)");
        }
    }
    let s = generar(&mut tx, opt).await?;
    tx.commit().await?;
    Ok(s)
}

async fn generar(tx: &mut Transaction<'_, Postgres>, opt: &SeedOptions) -> Result<SeedSummary> {
    let mut rng = ChaCha8Rng::seed_from_u64(opt.seed);
    let n = opt.employees;
    let desde = "2024-01-01";

    // --- Organigrama ---
    let mut units = Units::default();
    let mut links = Links::default();
    let root = id(&mut rng);
    units.add(
        root,
        "RAIZ".into(),
        "Organización Sintética".into(),
        "organización",
        rango(desde, None),
    );
    links.add(&mut rng, root, None, rango(desde, None));
    let n1 = if n < 200 { 4 } else { 5 };
    let mut nivel1 = Vec::new();
    let mut hojas: Vec<Uuid> = Vec::new();
    let mut subunidades: Vec<(Uuid, Uuid)> = Vec::new(); // (sub, padre)
    for i in 1..=n1 {
        let u = id(&mut rng);
        nivel1.push(u);
        units.add(
            u,
            format!("U{i}"),
            format!("Unidad Sintética {i}"),
            "departamento",
            rango(desde, None),
        );
        links.add(&mut rng, u, Some(root), rango(desde, None));
        if n >= 200 {
            for l in ["A", "B"] {
                let s = id(&mut rng);
                units.add(
                    s,
                    format!("U{i}{l}"),
                    format!("Área Sintética {i}-{l}"),
                    "área",
                    rango(desde, None),
                );
                links.add(&mut rng, s, Some(u), rango(desde, None));
                subunidades.push((s, u));
                hojas.push(s);
            }
        } else {
            hojas.push(u);
        }
    }
    // Movimiento histórico: una subunidad cambia de padre (si existe).
    if n >= 200 {
        let (s, _) = subunidades[0];
        let nuevo = nivel1[1];
        let idx = links.unit.iter().position(|x| *x == s).unwrap_or(0);
        links.valid[idx] = rango(desde, Some("2025-03-01"));
        links.add(&mut rng, s, Some(nuevo), rango("2025-03-01", None));
    }
    // Unidad archivada, con un movimiento propio previo.
    let arch = id(&mut rng);
    units.add(
        arch,
        "UARCH".into(),
        "Unidad Sintética Archivada".into(),
        "departamento",
        rango(desde, Some("2025-06-01")),
    );
    links.add(
        &mut rng,
        arch,
        Some(nivel1[0]),
        rango(desde, Some("2024-09-01")),
    );
    links.add(
        &mut rng,
        arch,
        Some(nivel1[1]),
        rango("2024-09-01", Some("2025-06-01")),
    );

    // --- Equipos ---
    let n_equipos = n.div_ceil(15).max(1);
    let mut teams = Teams::default();
    for t in 0..n_equipos {
        let h = t % hojas.len();
        let ronda = t / hojas.len();
        let letra = (b'A' + (ronda % 26) as u8) as char;
        teams.id.push(id(&mut rng));
        teams.unit.push(hojas[h]);
        teams.code.push(format!("EQ{:03}", t + 1));
        teams.name.push(format!("Equipo {}-{letra}", t + 1));
        teams.valid.push(rango(desde, None));
    }
    let eq_arch = id(&mut rng);
    teams.id.push(eq_arch);
    teams.unit.push(arch);
    teams.code.push("EQARCH".into());
    teams.name.push("Equipo Sintético Archivado".into());
    teams.valid.push(rango(desde, Some("2025-06-01")));

    // --- Empleados, cargos, pertenencias ---
    let cargos: Vec<(Uuid, &str, &str)> = [
        ("CARGO-A", "Cargo Sintético A"),
        ("CARGO-B", "Cargo Sintético B"),
        ("CARGO-C", "Cargo Sintético C"),
        ("CARGO-SUP", "Cargo Sintético de Supervisión"),
    ]
    .iter()
    .map(|(c, nm)| (id(&mut rng), *c, *nm))
    .collect();
    let mut emp_id = Vec::with_capacity(n);
    let mut emp_name = Vec::with_capacity(n);
    let mut emp_ext = Vec::with_capacity(n);
    let mut emp_status = Vec::with_capacity(n);
    let mut ep_id = Vec::new();
    let mut ep_emp = Vec::new();
    let mut ep_pos = Vec::new();
    let mut ep_valid = Vec::new();
    let mut mem = Mem::default();
    let mut miembros: Vec<(Uuid, Uuid, bool)> = Vec::new(); // (emp, team, supervisor) activos
    for i in 0..n {
        let e = id(&mut rng);
        let team_idx = i % n_equipos;
        let team = teams.id[team_idx];
        let sup = i < n_equipos; // el primero asignado a cada equipo supervisa
        let inactivo = !sup && pick(&mut rng, 100) < 3;
        emp_id.push(e);
        emp_name.push(format!("Persona {:04}", i + 1));
        emp_ext.push(format!("S{:04}", i + 1));
        emp_status.push(if inactivo { "inactive" } else { "active" });
        let cargo = if sup { 3 } else { pick(&mut rng, 3) };
        ep_id.push(id(&mut rng));
        ep_emp.push(e);
        ep_pos.push(cargos[cargo].0);
        ep_valid.push(rango(desde, None));
        if inactivo {
            mem.add(&mut rng, e, team, false, rango(desde, Some("2025-09-01")));
        } else {
            // ~8%: histórico con equipo anterior cerrado.
            if !sup && (n_equipos..n_equipos + 3).contains(&i) {
                // Historial en el equipo archivado.
                mem.add(
                    &mut rng,
                    e,
                    eq_arch,
                    false,
                    rango(desde, Some("2025-06-01")),
                );
                mem.add(&mut rng, e, team, false, rango("2025-06-01", None));
            } else if !sup && pick(&mut rng, 100) < 8 && n_equipos > 1 {
                let prev = teams.id[(team_idx + 1) % n_equipos];
                mem.add(&mut rng, e, prev, false, rango(desde, Some("2025-02-01")));
                mem.add(&mut rng, e, team, false, rango("2025-02-01", None));
            } else {
                mem.add(&mut rng, e, team, sup, rango(desde, None));
            }
            miembros.push((e, team, sup));
        }
    }
    // --- Usuarios demo ---
    let sup_de = |u: Uuid| -> Option<(Uuid, Uuid)> {
        let hijos: Vec<Uuid> = hojas_de(&links, u);
        (0..n_equipos).find_map(|t| {
            let tu = teams.unit[t];
            if hijos.contains(&tu) || tu == u {
                miembros
                    .iter()
                    .find(|(_, tm, s)| *s && *tm == teams.id[t])
                    .map(|(e, _, _)| (*e, u))
            } else {
                None
            }
        })
    };
    let ag: Vec<Uuid> = miembros
        .iter()
        .filter(|(_, _, s)| !*s)
        .take(2)
        .map(|(e, _, _)| *e)
        .collect();
    let mut users: Vec<DemoUser> = Vec::new();
    users.push((id(&mut rng), None, "Demo Planificación", "planning", None));
    users.push((id(&mut rng), None, "Demo Dirección", "direction", None));
    if let Some((e, u)) = sup_de(nivel1[0]) {
        users.push((
            id(&mut rng),
            Some(e),
            "Demo Supervisión 1",
            "supervisor",
            Some(u),
        ));
    }
    if let Some((e, u)) = sup_de(nivel1[1]) {
        users.push((
            id(&mut rng),
            Some(e),
            "Demo Supervisión 2",
            "supervisor",
            Some(u),
        ));
    }
    for (k, e) in ag.iter().enumerate() {
        let nm = if k == 0 {
            "Demo Agente 1"
        } else {
            "Demo Agente 2"
        };
        users.push((id(&mut rng), Some(*e), nm, "agent", None));
    }
    users.push((id(&mut rng), None, "Demo Administración", "admin", None));

    // --- Inserción por lotes ---
    sqlx::query("INSERT INTO org_units (id, code, name, kind, valid_during) SELECT a,b,c,d,e::daterange FROM UNNEST($1::uuid[],$2::text[],$3::text[],$4::text[],$5::text[]) AS t(a,b,c,d,e)")
        .bind(&units.id).bind(&units.code).bind(&units.name).bind(&units.kind).bind(&units.valid)
        .execute(&mut **tx).await?;
    sqlx::query("INSERT INTO org_unit_links (id, unit_id, parent_id, valid_during) SELECT a,b,c,d::daterange FROM UNNEST($1::uuid[],$2::uuid[],$3::uuid[],$4::text[]) AS t(a,b,c,d)")
        .bind(&links.id).bind(&links.unit).bind(&links.parent).bind(&links.valid)
        .execute(&mut **tx).await?;
    sqlx::query("INSERT INTO teams (id, unit_id, code, name, valid_during) SELECT a,b,c,d,e::daterange FROM UNNEST($1::uuid[],$2::uuid[],$3::text[],$4::text[],$5::text[]) AS t(a,b,c,d,e)")
        .bind(&teams.id).bind(&teams.unit).bind(&teams.code).bind(&teams.name).bind(&teams.valid)
        .execute(&mut **tx).await?;
    let c_id: Vec<Uuid> = cargos.iter().map(|c| c.0).collect();
    let c_code: Vec<&str> = cargos.iter().map(|c| c.1).collect();
    let c_name: Vec<&str> = cargos.iter().map(|c| c.2).collect();
    sqlx::query("INSERT INTO job_positions (id, code, name) SELECT * FROM UNNEST($1::uuid[],$2::text[],$3::text[])")
        .bind(&c_id).bind(&c_code).bind(&c_name).execute(&mut **tx).await?;
    let src = vec!["sintetico"; n];
    sqlx::query("INSERT INTO employees (id, external_source, external_id, display_name, status) SELECT * FROM UNNEST($1::uuid[],$2::text[],$3::text[],$4::text[],$5::text[])")
        .bind(&emp_id).bind(&src).bind(&emp_ext).bind(&emp_name).bind(&emp_status)
        .execute(&mut **tx).await?;
    sqlx::query("INSERT INTO employee_positions (id, employee_id, job_position_id, valid_during) SELECT a,b,c,d::daterange FROM UNNEST($1::uuid[],$2::uuid[],$3::uuid[],$4::text[]) AS t(a,b,c,d)")
        .bind(&ep_id).bind(&ep_emp).bind(&ep_pos).bind(&ep_valid).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO team_memberships (id, employee_id, team_id, membership_role, is_primary, valid_during) SELECT a,b,c,d,true,e::daterange FROM UNNEST($1::uuid[],$2::uuid[],$3::uuid[],$4::text[],$5::text[]) AS t(a,b,c,d,e)")
        .bind(&mem.id).bind(&mem.emp).bind(&mem.team).bind(&mem.role).bind(&mem.valid)
        .execute(&mut **tx).await?;
    for (uid, emp, name, role, scope) in &users {
        sqlx::query(
            "INSERT INTO users (id, employee_id, display_name, is_demo) VALUES ($1,$2,$3,true)",
        )
        .bind(uid)
        .bind(emp)
        .bind(name)
        .execute(&mut **tx)
        .await?;
        sqlx::query("INSERT INTO user_role_scopes (user_id, role_id, scope_unit_id, valid_during) SELECT $1, id, $3, daterange('2024-01-01', NULL) FROM access_roles WHERE code = $2")
            .bind(uid).bind(role).bind(scope).execute(&mut **tx).await?;
    }
    let todos: Vec<(Uuid, bool)> = emp_id
        .iter()
        .enumerate()
        .map(|(i, e)| (*e, i < n_equipos))
        .collect();
    let planning_user = users[0].0;
    let plan = planificacion(tx, &mut rng, root, planning_user, &todos, &miembros).await?;
    Ok(SeedSummary {
        activities: plan.activities,
        work_profiles: plan.work_profiles,
        templates: plan.templates,
        versions: plan.versions,
        shifts: plan.shifts,
        activity_assignments: plan.activity_assignments,
        units: units.id.len(),
        unit_links: links.id.len(),
        teams: teams.id.len(),
        employees: n,
        memberships: mem.id.len(),
        users: users.len(),
    })
}

/// Unidades hoja bajo `u` (sus hijas vigentes actualmente, a un nivel) según los enlaces generados.
fn hojas_de(links: &Links, u: Uuid) -> Vec<Uuid> {
    links
        .unit
        .iter()
        .zip(&links.parent)
        .zip(&links.valid)
        .filter(|((_, p), v)| **p == Some(u) && v.ends_with(",)"))
        .map(|((c, _), _)| *c)
        .collect()
}

struct PlanSummary {
    activities: usize,
    work_profiles: usize,
    templates: usize,
    versions: usize,
    shifts: usize,
    activity_assignments: usize,
}

/// Actividades de una jornada: (índice de actividad, inicio, fin) en "HH:MM".
type Tramo = (usize, &'static str, &'static str);

/// Catálogos de planificación, perfil de jornada para todos y un borrador de la semana actual
/// para la unidad raíz. Todo etiquetado "(demo)". Avisos intencionados (deterministas, por
/// orden de empleado): ver `AVISOS_DEMO` en la documentación del sprint.
async fn planificacion(
    tx: &mut Transaction<'_, Postgres>,
    rng: &mut ChaCha8Rng,
    root: Uuid,
    planning_user: Uuid,
    todos: &[(Uuid, bool)],
    activos: &[(Uuid, Uuid, bool)],
) -> Result<PlanSummary> {
    let tz = std::env::var("APP_TIMEZONE")
        .ok()
        .filter(|z| !z.trim().is_empty())
        .unwrap_or_else(|| "Europe/Madrid".into());
    let desde = "[2024-01-01,)";

    // --- Calendario: L-V 08:30-18:30 (dato de calendario, C04/BR-01) asignado a la raíz ---
    let cal = id(rng);
    sqlx::query("INSERT INTO calendars (id, code, name, timezone) VALUES ($1,'GENERAL','Calendario general (demo)',$2)")
        .bind(cal).bind(&tz).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during) SELECT $1, d, '08:30', '18:30', $2::daterange FROM generate_series(1,5) d")
        .bind(cal).bind(desde).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO unit_calendars (unit_id, calendar_id, valid_during) VALUES ($1,$2,$3::daterange)")
        .bind(root).bind(cal).bind(desde).execute(&mut **tx).await?;

    // --- Catálogo de actividades ---
    const ACT: [(&str, &str, &str, bool, bool, &str); 6] = [
        (
            "LLAMADAS",
            "Llamadas (demo)",
            "work",
            true,
            true,
            "activity-calls",
        ),
        (
            "OTROS",
            "Otros canales (demo)",
            "work",
            true,
            false,
            "activity-other-channels",
        ),
        (
            "DESCANSO",
            "Descanso (no se planifica, demo)",
            "break",
            true,
            false,
            "activity-break",
        ),
        (
            "ALMUERZO",
            "Almuerzo (demo, no retribuido)",
            "meal",
            false,
            false,
            "activity-meal",
        ),
        (
            "FORMACION",
            "Formación (demo)",
            "training",
            true,
            false,
            "activity-training",
        ),
        (
            "REUNION",
            "Reunión (demo)",
            "meeting",
            true,
            false,
            "activity-meeting",
        ),
    ];
    let act_id: Vec<Uuid> = ACT.iter().map(|_| id(rng)).collect();
    for (k, a) in ACT.iter().enumerate() {
        sqlx::query("INSERT INTO activities (id, code, name, kind, is_paid, counts_toward_capacity, color_token) VALUES ($1,$2,$3,$4,$5,$6,$7)")
            .bind(act_id[k]).bind(a.0).bind(a.1).bind(a.2).bind(a.3).bind(a.4).bind(a.5)
            .execute(&mut **tx).await?;
    }
    let (llamadas, almuerzo) = (0usize, 3usize);

    // --- Perfiles y plantillas ---
    let p8 = id(rng);
    let p6 = id(rng);
    sqlx::query("INSERT INTO work_profiles (id, code, name, paid_minutes, meal_minutes, break_minutes) VALUES ($1,'J8','Jornada 8 h (demo)',480,60,0), ($2,'J6','Jornada 6 h (demo)',360,0,15)")
        .bind(p8).bind(p6).execute(&mut **tx).await?;
    let t8 = id(rng);
    let t6 = id(rng);
    sqlx::query("INSERT INTO shift_templates (id, code, name, start_time, end_time, work_profile_id, modality) VALUES ($1,'T8','Turno 8 h (demo, ventana de almuerzo pendiente de confirmar)','08:30','17:30',$2,'onsite'), ($3,'T6','Turno 6 h (demo, ventana de descanso pendiente de confirmar)','08:30','14:30',$4,'onsite')")
        .bind(t8).bind(p8).bind(t6).bind(p6).execute(&mut **tx).await?;
    let tramos8: [Tramo; 3] = [
        (llamadas, "08:30", "12:30"),
        (almuerzo, "12:30", "13:30"),
        (llamadas, "13:30", "17:30"),
    ];
    // El descanso de 15 min es retribuido y lo toman libremente los gestores: no se planifica.
    let tramos6: [Tramo; 1] = [(llamadas, "08:30", "14:30")];
    for (t, tr) in [(t8, &tramos8[..]), (t6, &tramos6[..])] {
        for &(a, ini, fin) in tr {
            sqlx::query("INSERT INTO shift_template_activities (template_id, activity_id, start_time, end_time) VALUES ($1,$2,$3::time,$4::time)")
                .bind(t).bind(act_id[a]).bind(ini).bind(fin).execute(&mut **tx).await?;
        }
    }

    // --- Perfil para todos: supervisores 8 h; resto mezcla determinista 65 % / 35 % ---
    let mut es8 = Vec::with_capacity(todos.len());
    for (_, sup) in todos {
        es8.push(*sup || pick(rng, 100) < 65);
    }
    // Aviso de demo (no_work_profile): los primeros 5 empleados activos no supervisores
    // (por orden de generación) quedan SIN perfil asignado.
    let sin_perfil: Vec<Uuid> = activos
        .iter()
        .filter(|(_, _, sup)| !*sup)
        .take(5)
        .map(|(e, _, _)| *e)
        .collect();
    let ids: Vec<Uuid> = todos.iter().map(|t| t.0).collect();
    let (ids_perfil, perfiles): (Vec<Uuid>, Vec<Uuid>) = ids
        .iter()
        .zip(&es8)
        .filter(|(e, _)| !sin_perfil.contains(e))
        .map(|(e, b)| (*e, if *b { p8 } else { p6 }))
        .unzip();
    sqlx::query("INSERT INTO employee_work_profiles (employee_id, work_profile_id, valid_during) SELECT a, b, $3::daterange FROM UNNEST($1::uuid[],$2::uuid[]) AS t(a,b)")
        .bind(&ids_perfil).bind(&perfiles).bind(desde).execute(&mut **tx).await?;

    // --- Borrador de la semana ISO actual (hora local de APP_TIMEZONE), unidad raíz ---
    let lunes: String = sqlx::query_scalar(
        "SELECT to_char(date_trunc('week', now() AT TIME ZONE $1)::date, 'YYYY-MM-DD')",
    )
    .bind(&tz)
    .fetch_one(&mut **tx)
    .await?;
    let version = id(rng);
    sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, status, label, created_by, status_changed_by) VALUES ($1,$2,daterange($3::date, $3::date + 7),'plan','draft','Semana actual (demo, borrador)',$4,$4)")
        .bind(version).bind(root).bind(&lunes).bind(planning_user).execute(&mut **tx).await?;

    let perfil_de: std::collections::HashMap<Uuid, bool> =
        ids.iter().copied().zip(es8.iter().copied()).collect();
    // Semana actual (borrador) y semana anterior (publicada) para probar comparación y "Mi horario".
    let previa = id(rng);
    sqlx::query("INSERT INTO schedule_versions (id, unit_id, period, kind, status, label, created_by, status_changed_by) VALUES ($1,$2,daterange($3::date - 7, $3::date),'plan','draft','Semana anterior (demo, publicada)',$4,$4)")
        .bind(previa).bind(root).bind(&lunes).bind(planning_user).execute(&mut **tx).await?;
    let (mut total_shifts, mut total_acts) = (0, 0);
    for (vers, desplaz) in [(version, 0i32), (previa, -7i32)] {
        let mut s_id = Vec::new();
        let mut s_emp = Vec::new();
        let mut s_off = Vec::new();
        let mut s_ini: Vec<&str> = Vec::new();
        let mut s_fin: Vec<&str> = Vec::new();
        let mut s_mod: Vec<&str> = Vec::new();
        let mut s_tpl = Vec::new();
        let mut a_shift = Vec::new();
        let mut a_act = Vec::new();
        let mut a_ini: Vec<&str> = Vec::new();
        let mut a_fin: Vec<&str> = Vec::new();
        const LLAMADAS_8: [(&str, &str, &str, &str); 3] = [
            ("08:30", "12:00", "13:00", "17:30"),
            ("08:30", "12:30", "13:30", "17:30"),
            ("08:30", "13:00", "14:00", "17:30"),
        ];
        for (e, _, _) in activos {
            let es_8 = perfil_de.get(e).copied().unwrap_or(true);
            let sup = todos.iter().any(|(x, s)| x == e && *s);
            let k = pick(rng, 3);
            let remoto = !sup && pick(rng, 100) < 10;
            for dia in 0..5i32 {
                let sid = id(rng);
                let mut tramos: Vec<(usize, &str, &str)> = Vec::new();
                let (ini, fin, tpl);
                if es_8 {
                    (ini, fin, tpl) = ("08:30", "17:30", t8);
                    let (a1, a2, b1, b2) = LLAMADAS_8[k];
                    tramos.push((llamadas, a1, a2));
                    tramos.push((almuerzo, a2, b1));
                    tramos.push((llamadas, b1, b2));
                } else {
                    (ini, fin, tpl) = ("08:30", "14:30", t6);
                    tramos.extend_from_slice(&tramos6);
                }
                s_id.push(sid);
                s_emp.push(*e);
                s_off.push(dia);
                s_ini.push(ini);
                s_fin.push(fin);
                s_mod.push(if remoto { "remote" } else { "onsite" });
                s_tpl.push(tpl);
                for (a, i, f) in tramos {
                    a_shift.push(sid);
                    a_act.push(act_id[a]);
                    a_ini.push(i);
                    a_fin.push(f);
                }
            }
        }
        sqlx::query("INSERT INTO shift_assignments (id, version_id, employee_id, work_date, start_time, end_time, modality, template_id) SELECT a, $1, b, $8::date + c + $10::int, d::time, e::time, f, g FROM UNNEST($2::uuid[],$3::uuid[],$4::int[],$5::text[],$6::text[],$7::text[],$9::uuid[]) AS t(a,b,c,d,e,f,g)")
        .bind(vers).bind(&s_id).bind(&s_emp).bind(&s_off).bind(&s_ini).bind(&s_fin).bind(&s_mod)
        .bind(&lunes).bind(&s_tpl).bind(desplaz)
        .execute(&mut **tx).await?;
        sqlx::query("INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time) SELECT a, b, c::time, d::time FROM UNNEST($1::uuid[],$2::uuid[],$3::text[],$4::text[]) AS t(a,b,c,d)")
        .bind(&a_shift).bind(&a_act).bind(&a_ini).bind(&a_fin)
        .execute(&mut **tx).await?;
        total_shifts += s_id.len();
        total_acts += a_shift.len();
    }
    sqlx::query("UPDATE schedule_versions SET status = 'published', published_by = $2, status_changed_by = $2 WHERE id = $1")
        .bind(previa).bind(planning_user).execute(&mut **tx).await?;
    Ok(PlanSummary {
        activities: ACT.len(),
        work_profiles: 2,
        templates: 2,
        versions: 2,
        shifts: total_shifts,
        activity_assignments: total_acts,
    })
}
