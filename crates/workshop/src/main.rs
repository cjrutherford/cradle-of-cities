//! Runs the workshop. All it needs to know comes from the environment.

use std::env::var;
use std::net::SocketAddr;
use workshop::{Config, Login, Review, Tanuki};

fn needed(name: &str, what: &str) -> Result<String, String> {
    var(name).map_err(|_| format!("{name} is not set. It is {what}."))
}

fn config(listen: SocketAddr) -> Result<Config, String> {
    let address = needed(
        "WORKSHOP_ADDRESS",
        "the address people know it by, such as https://...",
    )?;
    let address = address.trim_end_matches('/').to_string();
    let login = match var("WORKSHOP_TRY_OUT").is_ok_and(|v| v == "1") {
        true if !listen.ip().is_loopback() => {
            return Err("WORKSHOP_TRY_OUT believes whatever people say about who they are, so it only listens to this computer. Set WORKSHOP_LISTEN to 127.0.0.1:8787.".into());
        }
        true => Login::TryOut,
        false => Login::Tanuki(Tanuki {
            issuer: needed("WORKSHOP_TANUKI", "the address of Optimistic Tanuki")?
                .trim_end_matches('/')
                .into(),
            client: var("WORKSHOP_CLIENT").unwrap_or("jank-city".into()),
            back: format!("{address}/api/auth/ot/callback"),
        }),
    };
    let review = match var("WORKSHOP_REVIEW").as_deref() {
        Ok("nothing") => Review::Nothing,
        Ok("newcomers") | Err(_) => Review::Newcomers,
        Ok("everything") => Review::Everything,
        Ok(other) => {
            return Err(format!(
                "WORKSHOP_REVIEW is {other}, but can be nothing, newcomers or everything."
            ));
        }
    };
    let moderators = var("WORKSHOP_MODERATORS").unwrap_or_default();
    let moderators = moderators
        .split(',')
        .map(str::trim)
        .filter(|m| !m.is_empty());
    Ok(Config {
        database: needed("DATABASE_URL", "where Postgres is")?,
        files: needed("WORKSHOP_FILES", "the folder for the adventures")?.into(),
        address,
        login,
        moderators: moderators.map(String::from).collect(),
        review,
        proxied: var("WORKSHOP_PROXIED").is_ok_and(|v| v == "1"),
        contact: var("WORKSHOP_CONTACT").unwrap_or_default(),
    })
}

async fn run() -> Result<(), String> {
    let listen = var("WORKSHOP_LISTEN").unwrap_or("127.0.0.1:8787".into());
    let listen: SocketAddr = listen
        .parse()
        .map_err(|e| format!("WORKSHOP_LISTEN: {e}"))?;
    let config = config(listen)?;
    if config.moderators.is_empty() && config.review != Review::Nothing {
        println!(
            "NOTE: nobody is a moderator, so nothing can be let through. Set WORKSHOP_MODERATORS."
        );
    }
    let address = config.address.clone();
    let service = workshop::shop(config).await.map_err(|e| e.to_string())?;
    let service = service.into_make_service_with_connect_info::<SocketAddr>();
    let door = tokio::net::TcpListener::bind(listen).await;
    let door = door.map_err(|e| format!("{listen}: {e}"))?;
    println!("The workshop is open at {address}, and listens at {listen}.");
    let served = axum::serve(door, service).with_graceful_shutdown(told_to_stop());
    served.await.map_err(|e| e.to_string())
}

async fn told_to_stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("The workshop did not open. {problem}");
            std::process::ExitCode::FAILURE
        }
    }
}
