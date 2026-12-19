use anyhow::{Context, Result, bail};
use aquaplan_tools::seed::{SeedOptions, run_seed};
use sqlx::postgres::PgPoolOptions;

const USO: &str = "Uso:\n  aquaplan-tools migrate --database-url URL\n  aquaplan-tools seed --database-url URL [--seed 42] [--employees 900] [--reset]";

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        bail!(USO);
    };
    let mut url = None;
    let mut seed = 42u64;
    let mut employees = 900usize;
    let mut reset = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--database-url" => url = args.next(),
            "--seed" => seed = args.next().context("falta valor de --seed")?.parse()?,
            "--employees" => {
                employees = args.next().context("falta valor de --employees")?.parse()?
            }
            "--reset" => reset = true,
            otro => bail!("argumento desconocido: {otro}\n{USO}"),
        }
    }
    let url = url
        .or_else(|| std::env::var("DATABASE_URL").ok())
        .context("falta --database-url (o DATABASE_URL)")?;
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await?;
    match cmd.as_str() {
        "migrate" => {
            aquaplan_tools::migrate(&pool).await?;
            println!("Migraciones aplicadas.");
        }
        "seed" => {
            println!("== DATOS SINTÉTICOS: no contienen información real de AquaService ==");
            let t = std::time::Instant::now();
            let s = run_seed(
                &pool,
                &SeedOptions {
                    seed,
                    employees,
                    reset,
                },
            )
            .await?;
            println!("{s:#?}\nTiempo: {:.2?}", t.elapsed());
        }
        _ => bail!(USO),
    }
    Ok(())
}
