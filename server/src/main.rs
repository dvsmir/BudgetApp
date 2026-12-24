use std::io::{BufRead, IsTerminal};
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use axum_server::Handle;
use axum_server::tls_rustls::RustlsConfig;
use budget::config::Config;
use budget::db::Db;
use budget::{api, auth, backup, tls, web};
use time::OffsetDateTime;

const USAGE: &str = "Usage:
  budget                            run the service
  budget user add <name>            create a user
  budget user set-password <name>   set a new password and end the user's sessions
  budget openapi                    print the API description";

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        [] => serve().await,
        ["user", "add", name] => {
            let db = Db::open(&Config::from_env()?.data_dir).await?;
            auth::add_user(&db, name, &ask_password()?).await?;
            println!("User {name} was created.");
            Ok(())
        }
        ["user", "set-password", name] => {
            let db = Db::open(&Config::from_env()?.data_dir).await?;
            auth::set_password(&db, name, &ask_password()?).await?;
            println!("User {name} has a new password and must log in again.");
            Ok(())
        }
        ["openapi"] => {
            print!("{}", api::openapi_file());
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}

async fn serve() -> Result<()> {
    let log = tracing_subscriber::fmt()
        .with_target(false)
        .with_ansi(std::io::stdout().is_terminal())
        .finish();
    // Not `init`, which also collects the messages of libraries that use the crate `log`. Those
    // that read a PDF put parts of the file in them.
    tracing::subscriber::set_global_default(log)?;
    tracing::info!("BudgetApp {}", env!("CARGO_PKG_VERSION"));
    let config = Config::from_env()?;
    let tls = tls::server_config(&config, OffsetDateTime::now_utc())?;
    let db = Db::open(&config.data_dir).await?;
    tokio::spawn(backup::run(config.data_dir.clone()));

    let handle = Handle::new();
    tokio::spawn({
        let handle = handle.clone();
        async move {
            stop_signal().await;
            tracing::info!("stopping");
            handle.graceful_shutdown(Some(Duration::from_secs(5)));
        }
    });

    let app = api::router(db.clone()).merge(web::router(&config.web_dir));
    let address = SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port));
    tracing::info!("listening on port {} (HTTPS)", config.port);
    if config.tls_files.is_none() {
        let port = config.port;
        match &config.computer {
            Some(name) => tracing::info!("open https://{name}:{port}"),
            None => tracing::info!(
                "open https://localhost:{port}. For other devices, start the container with \
                 --hostname \"$(hostname)\""
            ),
        }
    }
    axum_server::bind_rustls(address, RustlsConfig::from_config(tls))
        .handle(handle)
        .serve(app.into_make_service())
        .await
        .with_context(|| format!("cannot listen on port {}", config.port))?;
    db.close().await;
    Ok(())
}

async fn stop_signal() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate()).expect("signals are available");
        tokio::select! { _ = interrupt => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = interrupt.await;
}

/// Asks for the password, so that it does not end up in the shell history.
fn ask_password() -> Result<String> {
    if !std::io::stdin().is_terminal() {
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line)?;
        return Ok(line.trim_end_matches(['\r', '\n']).to_owned());
    }
    let password = rpassword::prompt_password("Password: ")?;
    if rpassword::prompt_password("Repeat the password: ")? != password {
        bail!("the passwords are different");
    }
    Ok(password)
}
