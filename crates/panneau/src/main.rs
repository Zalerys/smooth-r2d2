//! Le panneau R2-D2 de la barre Smooth : le dashboard (vue `?barre=1`) dans une fenêtre
//! WebView2 sans cadre, ancrée au-dessus de l'île qui l'a ouverte.
//!
//! Un seul exemplaire tourne et reste en mémoire, caché, pour s'ouvrir sans attendre.
//! Il écoute des lignes de commande sur 127.0.0.1:47811 :
//!   `toggle X Y ONGLET`  ouvre (ou referme) le panneau, son bas centré sur le point X, Y (pixels écran)
//!   `show X Y ONGLET`    l'ouvre toujours
//!   `hide`               le referme
//! Lancement : `r2d2-panneau.exe <adresse du dashboard> [commande…]`. Si un exemplaire tourne
//! déjà, la commande lui est passée et ce processus s'arrête.
//!
//! La page parle au panneau par `window.ipc.postMessage` : `hide`, `pin:1`, `pin:0`, `open:<url https>`.
//! Il se referme quand une autre fenêtre passe devant, sauf s'il est épinglé.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use tao::dpi::{LogicalSize, PhysicalPosition};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::WindowBuilder;
use wry::{PermissionKind, PermissionResponse, WebContext, WebViewBuilder};

const PORT: u16 = 47811;
const WIDTH: f64 = 500.0;
const HEIGHT: f64 = 780.0;
const GAP: f64 = 10.0;

#[derive(Debug, Clone, PartialEq)]
enum Cmd {
    Toggle { x: i32, y: i32, tab: String },
    Show { x: i32, y: i32, tab: String },
    Hide,
    Pin(bool),
    Open(String),
}

/// Un onglet du dashboard (`chat`, `accueil`, `dev/clips`…) : rien d'autre ne passe dans le script.
fn clean_tab(t: &str) -> String {
    t.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_')).take(60).collect()
}

fn parse(line: &str) -> Option<Cmd> {
    let line = line.trim();
    if let Some(url) = line.strip_prefix("open:") {
        return url.starts_with("https://").then(|| Cmd::Open(url.to_string()));
    }
    let w: Vec<&str> = line.split_whitespace().collect();
    match w.as_slice() {
        ["hide"] => Some(Cmd::Hide),
        ["pin:1"] => Some(Cmd::Pin(true)),
        ["pin:0"] => Some(Cmd::Pin(false)),
        [verb @ ("toggle" | "show"), x, y, rest @ ..] => {
            let (x, y) = (x.parse().ok()?, y.parse().ok()?);
            let tab = clean_tab(rest.first().copied().unwrap_or(""));
            Some(if *verb == "toggle" { Cmd::Toggle { x, y, tab } } else { Cmd::Show { x, y, tab } })
        }
        _ => None,
    }
}

fn addr() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, PORT))
}

/// Passe la commande à l'exemplaire qui tourne déjà. Faux s'il n'y en a pas.
fn hand_over(line: &str) -> bool {
    match TcpStream::connect_timeout(&addr(), Duration::from_millis(300)) {
        Ok(mut s) => {
            let _ = s.write_all(format!("{line}\n").as_bytes());
            true
        }
        Err(_) => false,
    }
}

fn listen(l: TcpListener, proxy: EventLoopProxy<Cmd>) {
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let proxy = proxy.clone();
            std::thread::spawn(move || {
                let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                for line in BufReader::new(s).lines().map_while(Result::ok) {
                    if let Some(c) = parse(&line) {
                        let _ = proxy.send_event(c);
                    }
                }
            });
        }
    });
}

#[cfg(windows)]
mod os {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE};
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetForegroundWindow, GA_ROOTOWNER};

    pub fn round(hwnd: isize) {
        let pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(
                HWND(hwnd as *mut _),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const _,
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
        }
    }
    /// Le panneau a le premier plan (lui ou une de ses fenêtres).
    pub fn front(hwnd: isize) -> Option<bool> {
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return None;
            }
            Some(GetAncestor(fg, GA_ROOTOWNER).0 as isize == hwnd || fg.0 as isize == hwnd)
        }
    }
    /// Passe devant : Windows refuse souvent le premier plan à un processus en arrière-plan,
    /// on s'attache un instant au fil de la fenêtre de devant pour qu'il l'accepte.
    pub fn raise(hwnd: isize) {
        use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use windows::Win32::UI::WindowsAndMessaging::{BringWindowToTop, GetWindowThreadProcessId, SetForegroundWindow};
        unsafe {
            let me = HWND(hwnd as *mut _);
            let fg = GetForegroundWindow();
            let other = GetWindowThreadProcessId(fg, None);
            let mine = GetCurrentThreadId();
            let tied = other != 0 && other != mine && AttachThreadInput(mine, other, true).as_bool();
            let _ = BringWindowToTop(me);
            let _ = SetForegroundWindow(me);
            if tied {
                let _ = AttachThreadInput(mine, other, false);
            }
        }
    }
}

#[cfg(not(windows))]
mod os {
    pub fn round(_: isize) {}
    pub fn front(_: isize) -> Option<bool> {
        None
    }
    pub fn raise(_: isize) {}
}

#[cfg(windows)]
fn hwnd_of(w: &tao::window::Window) -> isize {
    use tao::platform::windows::WindowExtWindows;
    w.hwnd()
}
#[cfg(not(windows))]
fn hwnd_of(_: &tao::window::Window) -> isize {
    0
}

/// Caché, la page ne doit plus rien dessiner : sans ça WebView2 continue de rendre le dashboard
/// (environ 70 % d'un cœur mesurés sur la tour). On la rend invisible et on baisse sa mémoire.
fn sleep(webview: &wry::WebView, asleep: bool) {
    #[cfg(windows)]
    {
        use wry::{MemoryUsageLevel, WebViewExtWindows};
        if asleep {
            let _ = webview.set_visible(false);
            let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
        } else {
            let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
            let _ = webview.set_visible(true);
        }
    }
    #[cfg(not(windows))]
    let _ = (webview, asleep);
}

fn data_dir() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Smooth").join("panneau")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let base = args.first().cloned().unwrap_or_default().trim_end_matches('/').to_string();
    let first = args[1.min(args.len())..].join(" ");
    let first = if first.trim().is_empty() { "show 0 0 chat".to_string() } else { first };
    if hand_over(&first) {
        return;
    }
    if !base.starts_with("http") {
        eprintln!("usage : r2d2-panneau <adresse du dashboard> [toggle|show X Y ONGLET]");
        std::process::exit(2);
    }
    let Ok(listener) = TcpListener::bind(addr()) else {
        // Un autre exemplaire vient de démarrer en même temps.
        let _ = hand_over(&first);
        return;
    };

    let event_loop = EventLoopBuilder::<Cmd>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    listen(listener, proxy.clone());

    #[allow(unused_mut)]
    let mut builder = WindowBuilder::new()
        .with_title("R2-D2 · panneau")
        .with_decorations(false)
        .with_resizable(false)
        .with_visible(false)
        .with_always_on_top(true)
        .with_inner_size(LogicalSize::new(WIDTH, HEIGHT));
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        builder = builder.with_skip_taskbar(true).with_undecorated_shadow(true);
    }
    let window = builder.build(&event_loop).expect("fenêtre du panneau");
    let hwnd = hwnd_of(&window);
    os::round(hwnd);

    let tab0 = match parse(&first) {
        Some(Cmd::Toggle { tab, .. } | Cmd::Show { tab, .. }) if !tab.is_empty() => tab,
        _ => "chat".to_string(),
    };
    let mut ctx = WebContext::new(Some(data_dir()));
    let ipc = proxy.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_url(format!("{base}/?barre=1#{tab0}"))
        .with_background_color((7, 11, 24, 255))
        .with_focused(true)
        .with_permission_handler(|k| match k {
            PermissionKind::Microphone | PermissionKind::Notifications | PermissionKind::ClipboardRead => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        })
        .with_ipc_handler(move |req| {
            if let Some(c) = parse(req.body()) {
                let _ = ipc.send_event(c);
            }
        })
        .build(&window)
        .expect("WebView2 du panneau");

    sleep(&webview, true);
    let mut tab = tab0;
    let mut pinned = false;
    let mut shown_at = Instant::now();
    let mut armed = false;
    let mut hidden_at: Option<Instant> = None;
    if let Some(c) = parse(&first) {
        let _ = proxy.send_event(c);
    }

    event_loop.run(move |event, target, flow| {
        let visible = window.is_visible();
        *flow = if visible { ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(200)) } else { ControlFlow::Wait };

        let hide = |window: &tao::window::Window, hidden_at: &mut Option<Instant>| {
            if window.is_visible() {
                window.set_visible(false);
                sleep(&webview, true);
            }
            *hidden_at = Some(Instant::now());
        };

        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                match os::front(hwnd) {
                    Some(true) => armed = true,
                    Some(false) if visible && armed && !pinned && shown_at.elapsed() > Duration::from_millis(400) => {
                        hide(&window, &mut hidden_at);
                    }
                    _ => {}
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => hide(&window, &mut hidden_at),
            Event::UserEvent(cmd) => match cmd {
                Cmd::Hide => hide(&window, &mut hidden_at),
                Cmd::Pin(p) => pinned = p,
                Cmd::Open(url) => {
                    let _ = std::process::Command::new("explorer").arg(url).spawn();
                    if !pinned {
                        hide(&window, &mut hidden_at);
                    }
                }
                Cmd::Toggle { .. } if visible => hide(&window, &mut hidden_at),
                // Le clic sur l'île vient de le refermer en passant devant : il reste fermé.
                Cmd::Toggle { .. } if hidden_at.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) => {}
                Cmd::Toggle { x, y, tab: want } | Cmd::Show { x, y, tab: want } => {
                    let monitor = target
                        .available_monitors()
                        .find(|m| {
                            let (p, s) = (m.position(), m.size());
                            x >= p.x && y >= p.y && x < p.x + s.width as i32 && y <= p.y + s.height as i32
                        })
                        .or_else(|| target.primary_monitor());
                    if let Some(m) = monitor {
                        let scale = m.scale_factor();
                        let (p, s) = (m.position(), m.size());
                        let (w, h) = ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32);
                        let (mw, mh) = (s.width as i32, s.height as i32);
                        let h = h.min(mh - (24.0 * scale) as i32);
                        window.set_inner_size(tao::dpi::PhysicalSize::new(w as u32, h as u32));
                        let (ax, ay) = if x == 0 && y == 0 { (p.x + mw / 2, p.y + mh - (64.0 * scale) as i32) } else { (x, y) };
                        let px = (ax - w / 2).clamp(p.x + 8, p.x + mw - w - 8);
                        let py = (ay - h - (GAP * scale) as i32).clamp(p.y + 8, p.y + mh - h - 8);
                        window.set_outer_position(PhysicalPosition::new(px, py));
                    }
                    if !want.is_empty() && want != tab {
                        let _ = webview.evaluate_script(&format!("location.hash = '#{want}'"));
                        tab = want;
                    }
                    sleep(&webview, false);
                    window.set_visible(true);
                    window.set_focus();
                    os::raise(hwnd);
                    armed = false;
                    let _ = webview.focus();
                    let _ = webview.evaluate_script("window.dispatchEvent(new Event('r2d2-panneau'))");
                    shown_at = Instant::now();
                    hidden_at = None;
                }
            },
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lit_les_commandes() {
        assert_eq!(parse("toggle 1200 1380 chat"), Some(Cmd::Toggle { x: 1200, y: 1380, tab: "chat".into() }));
        assert_eq!(parse("show -1 5 dev/clips'"), Some(Cmd::Show { x: -1, y: 5, tab: "dev/clips".into() }));
        assert_eq!(parse("hide"), Some(Cmd::Hide));
        assert_eq!(parse("pin:1"), Some(Cmd::Pin(true)));
        assert_eq!(parse("open:javascript:alert(1)"), None);
        assert_eq!(parse("toggle x 1 chat"), None);
    }
}
