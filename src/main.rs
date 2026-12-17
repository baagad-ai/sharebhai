use phone_share::core::Config;
use phone_share::{clipboard, net, server};

struct Args {
    port: Option<u16>,
    open: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        port: None,
        open: true,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--no-open" => args.open = false,
            "--port" => {
                let v = it.next().ok_or("--port needs a number")?;
                args.port = Some(v.parse().map_err(|_| format!("bad port: {v}"))?);
            }
            "--help" | "-h" => {
                println!("phone-share [--port <n>] [--no-open]");
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(args)
}

#[tokio::main]
async fn main() {
    if let Some(code) = phone_share::elevate::from_command_line() {
        std::process::exit(code);
    }
    tracing_subscriber::fmt().init();
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let range = match args.port {
        Some(p) => p..=p,
        None => 8787..=8800,
    };
    let listener = match net::bind_first_free(range).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Could not open a port: {e}");
            std::process::exit(1);
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let (core, https) = server::make_core(Config::default(), port, net::detect_lan_ip()).await;
    println!("Phone Share is running.");
    println!("  Phone address: {}", core.lan_url());
    if let Some(u) = core.https_url() {
        println!("  Secure address: {u}");
    }
    println!("  Island page:   {}", core.island_url());
    for w in core.warnings() {
        println!("  Warning: {w}");
    }
    clipboard::start_watcher(core.clone());
    if args.open {
        open_browser(&core.island_url());
    }
    if let Err(e) = server::serve_all(listener, https, core).await {
        eprintln!("Server stopped: {e}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn open_browser(url: &str) {
    // `start` needs an empty title argument before the URL.
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
}

#[cfg(not(windows))]
fn open_browser(_url: &str) {}
