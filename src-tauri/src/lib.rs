mod recur;

use chrono::{Datelike, Duration, Local, NaiveDateTime, Timelike};
use recur::{from_local, next_after, to_local};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration as StdDuration, SystemTime, UNIX_EPOCH};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_opener::OpenerExt;

const REPO: &str = "https://github.com/mateusvpassos/lembreme";
const POPUP_W: f64 = 404.0;
const REPEATS: [&str; 5] = ["unica", "diaria", "semanal", "mensal", "anual"];
const TYPES: [&str; 9] = ["conta", "fatura", "imposto", "parcela", "saude", "trabalho", "compromisso", "pessoal", "outro"];
// mesmos argumentos nas duas janelas (o WebView2 exige); o som do popup toca sem clique
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required";

static QUITTING: AtomicBool = AtomicBool::new(false);
static PACKAGED: bool = !cfg!(debug_assertions);

// ---------- tipos ----------
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Reminder {
    id: String,
    message: String,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    due: String,
    recurrence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    anchor_day: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    done: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    done_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    created: Option<String>,
    // campos que outra versão tenha gravado
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl Reminder {
    fn is_done(&self) -> bool {
        self.done.unwrap_or(false)
    }
}

#[derive(Deserialize, Default)]
struct Input {
    id: Option<String>,
    message: Option<String>,
    due: Option<String>,
    recurrence: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct Db {
    #[serde(default)]
    reminders: Vec<Reminder>,
    #[serde(default)]
    settings: Map<String, Value>,
}

#[derive(Serialize, Clone)]
struct Alert {
    key: String,
    id: Option<String>,
    message: String,
    due: String,
    recurrence: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    late: bool,
}

struct State {
    db: Mutex<Db>,
    alerts: Mutex<Vec<Alert>>,
    tray: Mutex<Option<TrayIcon>>,
}

// ---------- utilitários ----------
fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("LEMBREME_DATA") {
        return PathBuf::from(d);
    }
    // mesma pasta da versão Electron: %APPDATA%\Lembreme
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("Lembreme")
}
fn data_file() -> PathBuf {
    data_dir().join("lembretes.json")
}
fn inbox_dir() -> PathBuf {
    data_dir().join("inbox")
}

fn now() -> NaiveDateTime {
    Local::now().naive_local().with_second(0).unwrap().with_nanosecond(0).unwrap()
}
fn now_exact() -> NaiveDateTime {
    Local::now().naive_local()
}

fn base36(mut n: u128) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut s = Vec::new();
    loop {
        s.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}

fn uniq() -> String {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let r = (t.subsec_nanos() as u128 ^ (SEQ.fetch_add(7919, Ordering::Relaxed) as u128 * 2654435761)) % 1_679_616;
    format!("{}{:0>4}", base36(t.as_millis()), base36(r))
}

// log simples em %APPDATA%\Lembreme\lembreme.log (diagnóstico de inicialização)
fn log(msg: &str) {
    let f = data_dir().join("lembreme.log");
    if fs::metadata(&f).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = fs::rename(&f, f.with_extension("log.1"));
    }
    if let Ok(mut h) = fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(h, "{} {}", Local::now().format("%Y-%m-%dT%H:%M:%S"), msg);
    }
}

// ---------- dados ----------
fn load() -> Db {
    let f = data_file();
    let _ = fs::create_dir_all(data_dir());
    let mut db = match fs::read_to_string(&f) {
        Err(_) => Db::default(),
        Ok(s) => serde_json::from_str::<Db>(&s).unwrap_or_else(|e| {
            // arquivo corrompido: guarda uma cópia em vez de sobrescrever os lembretes
            let bak = data_dir().join(format!("lembretes.json.corrompido-{}", Local::now().timestamp_millis()));
            let _ = fs::copy(&f, &bak);
            log(&format!("lembretes.json ilegível, cópia em {} {e}", bak.display()));
            Db::default()
        }),
    };
    for r in &mut db.reminders {
        if r.kind.is_none() {
            r.kind = Some("outro".into());
        }
    }
    save(&db);
    db
}

fn save(db: &Db) {
    let f = data_file();
    let tmp = f.with_extension("json.tmp");
    match serde_json::to_string_pretty(db) {
        Ok(s) => {
            if fs::write(&tmp, s).and_then(|_| fs::rename(&tmp, &f)).is_err() {
                log("falha ao gravar lembretes.json");
            }
        }
        Err(e) => log(&format!("serializar: {e}")),
    }
}

/// Grava, avisa a janela e atualiza a bandeja.
fn changed(app: &AppHandle) {
    let st = app.state::<State>();
    let list = {
        let db = st.db.lock().unwrap();
        save(&db);
        db.reminders.clone()
    };
    let _ = app.emit_to("main", "changed", list);
    update_tray(app);
}

fn validate(r: &Input) -> Option<&'static str> {
    if r.message.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Some("Escreva o que lembrar.");
    }
    let due = r.due.as_deref().unwrap_or("");
    let due_ok = due.len() == 16 && from_local(due).is_some();
    if !due_ok {
        return Some("Escolha dia e hora.");
    }
    let rec = r.recurrence.as_deref().unwrap_or("");
    if !REPEATS.contains(&rec) {
        return Some("Repetição inválida.");
    }
    if rec == "unica" && from_local(due).unwrap() <= now_exact() {
        return Some("Esse horário já passou.");
    }
    if let Some(t) = r.kind.as_deref().filter(|t| !t.is_empty()) {
        if !TYPES.contains(&t) {
            return Some("Tipo inválido.");
        }
    }
    None
}

fn save_reminder(app: &AppHandle, r: Input) -> Value {
    if let Some(err) = validate(&r) {
        return json!({ "error": err });
    }
    let message = r.message.unwrap().trim().to_string();
    let due = r.due.unwrap();
    let recurrence = r.recurrence.unwrap();
    let kind = Some(r.kind.filter(|t| !t.is_empty()).unwrap_or_else(|| "outro".into()));
    let anchor_day = due[8..10].parse().ok();
    {
        let st = app.state::<State>();
        let mut db = st.db.lock().unwrap();
        match r.id.as_deref().and_then(|id| db.reminders.iter_mut().find(|x| x.id == id)) {
            Some(x) => {
                x.message = message;
                x.kind = kind;
                x.due = due;
                x.recurrence = recurrence;
                x.anchor_day = anchor_day;
                x.done = Some(false);
                x.done_at = None;
            }
            None => db.reminders.push(Reminder {
                id: uniq(),
                message,
                kind,
                due,
                recurrence,
                anchor_day,
                done: None,
                done_at: None,
                created: Some(to_local(now())),
                extra: Map::new(),
            }),
        }
    }
    changed(app);
    json!({ "ok": true })
}

// ---------- agendador ----------
fn tick(app: &AppHandle) {
    let n = now_exact();
    let st = app.state::<State>();
    let mut fired = Vec::new();
    {
        let mut db = st.db.lock().unwrap();
        for r in db.reminders.iter_mut() {
            let Some(due) = from_local(&r.due) else { continue };
            if r.is_done() || due > n {
                continue;
            }
            fired.push(Alert {
                key: uniq(),
                id: Some(r.id.clone()),
                message: r.message.clone(),
                due: r.due.clone(),
                recurrence: r.recurrence.clone(),
                kind: r.kind.clone(),
                late: n - due > Duration::minutes(2),
            });
            if r.recurrence == "unica" {
                r.done = Some(true);
                r.done_at = Some(to_local(now()));
            } else {
                match next_after(&r.due, &r.recurrence, r.anchor_day, n) {
                    Some(next) => r.due = next,
                    None => r.done = Some(true),
                }
            }
        }
    }
    if !fired.is_empty() {
        st.alerts.lock().unwrap().extend(fired);
        changed(app);
        show_alerts(app);
    }
}

// ---------- popup no canto ----------
fn popup(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window("popup") {
        return Some(w);
    }
    WebviewWindowBuilder::new(app, "popup", WebviewUrl::App("popup.html".into()))
        .title("Lembreme")
        .inner_size(POPUP_W, 200.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .additional_browser_args(BROWSER_ARGS)
        .build()
        .map_err(|e| log(&format!("popup: {e}")))
        .ok()
}

fn show_alerts(app: &AppHandle) {
    let alerts = app.state::<State>().alerts.lock().unwrap().clone();
    let Some(p) = popup(app) else { return };
    if alerts.is_empty() {
        let _ = p.hide();
        return;
    }
    // o popup se mede e chama popup_size, que posiciona e mostra
    let _ = p.emit_to("popup", "alerts", alerts);
}

fn push_test_alert(app: &AppHandle) {
    app.state::<State>().alerts.lock().unwrap().push(Alert {
        key: uniq(),
        id: None,
        message: "Teste: é assim que o lembrete aparece".into(),
        due: to_local(now()),
        recurrence: "unica".into(),
        kind: Some("conta".into()),
        late: false,
    });
    show_alerts(app);
}

// ---------- janela ----------
fn create_window(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Lembreme")
        .inner_size(1000.0, 760.0)
        .min_inner_size(800.0, 600.0)
        .decorations(false)
        .background_color(tauri::window::Color(0x0d, 0x0e, 0x13, 0xff))
        .visible(visible)
        .center()
        .additional_browser_args(BROWSER_ARGS)
        .build()?;
    // fechar só esconde: continua avisando pela bandeja
    let w2 = w.clone();
    w.on_window_event(move |e| {
        if let WindowEvent::CloseRequested { api, .. } = e {
            if !QUITTING.load(Ordering::SeqCst) {
                api.prevent_close();
                let _ = w2.hide();
            }
        }
    });
    Ok(())
}

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn quit(app: &AppHandle) {
    QUITTING.store(true, Ordering::SeqCst);
    log("saindo");
    app.exit(0);
}

// ---------- iniciar com o Windows ----------
// atalho na pasta Inicializar (a chave Run não estava sendo executada)
fn startup_lnk() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default())
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup\Lembreme.lnk")
}
fn login_enabled() -> bool {
    PACKAGED && startup_lnk().exists()
}
fn write_startup_lnk() {
    let Ok(exe) = std::env::current_exe() else { return };
    let res = mslnk::ShellLink::new(&exe).and_then(|mut l| {
        l.set_arguments(Some("--oculto".into()));
        l.set_working_dir(exe.parent().map(|p| p.display().to_string()));
        l.set_icon_location(Some(exe.display().to_string()));
        l.set_name(Some("Lembreme".into()));
        l.create_lnk(startup_lnk())
    });
    if let Err(e) = res {
        log(&format!("atalho de inicialização: {e}"));
    }
}
fn set_login(app: &AppHandle, on: bool) {
    if !PACKAGED {
        return;
    }
    if on {
        write_startup_lnk();
    } else {
        let _ = fs::remove_file(startup_lnk());
    }
    log(&format!("iniciar com o Windows: {on}"));
    {
        let st = app.state::<State>();
        let mut db = st.db.lock().unwrap();
        db.settings.insert("openAtLogin".into(), json!(on));
        save(&db);
    }
    update_tray(app);
    let _ = app.emit_to("main", "settings", settings_value());
}
fn settings_value() -> Value {
    json!({ "openAtLogin": login_enabled(), "packaged": PACKAGED })
}

// ---------- bandeja ----------
fn tray_tip(db: &Db) -> String {
    const DIAS: [&str; 7] = ["dom.", "seg.", "ter.", "qua.", "qui.", "sex.", "sáb."];
    let mut tip = String::from("Lembreme");
    let next = db.reminders.iter().filter(|r| !r.is_done()).min_by(|a, b| a.due.cmp(&b.due));
    if let Some(r) = next {
        if let Some(d) = from_local(&r.due) {
            let day = if d.date() == now().date() {
                "hoje".to_string()
            } else {
                format!("{}, {:02}/{:02}", DIAS[d.weekday().num_days_from_sunday() as usize], d.day(), d.month())
            };
            tip.push_str(&format!("\nPróximo: {day} {} · {}", &r.due[11..16], r.message));
        }
    }
    tip.chars().take(127).collect()
}

fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Abrir Lembreme", true, None::<&str>)?,
            &MenuItem::with_id(app, "test", "Testar aviso", true, None::<&str>)?,
            &MenuItem::with_id(app, "about", "Sobre o Lembreme", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &CheckMenuItem::with_id(app, "login", "Iniciar com o Windows", PACKAGED, login_enabled(), None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Sair", true, None::<&str>)?,
        ],
    )
}

fn update_tray(app: &AppHandle) {
    let st = app.state::<State>();
    let tip = tray_tip(&st.db.lock().unwrap());
    let tray = st.tray.lock().unwrap().clone();
    if let Some(t) = tray {
        let _ = t.set_tooltip(Some(tip));
        if let Ok(m) = tray_menu(app) {
            let _ = t.set_menu(Some(m));
        }
    }
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let icon = tauri::image::Image::from_bytes(include_bytes!("../../renderer/icon.png"))?;
    let tray = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("Lembreme")
        .menu(&tray_menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show_window(app),
            "test" => push_test_alert(app),
            "about" => {
                show_window(app);
                let _ = app.emit_to("main", "about", ());
            }
            "login" => set_login(app, !login_enabled()),
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_window(t.app_handle());
            }
        })
        .build(app)?;
    *app.state::<State>().tray.lock().unwrap() = Some(tray);
    update_tray(app);
    Ok(())
}

// ---------- caixa de entrada (outros apps, ex.: Valete) ----------
// Cada pedido é um arquivo <dados>/inbox/*.json: { op: 'add'|'done'|'remove', reminder?, id? }.
// O resultado vai para inbox/done/<mesmo nome> para quem pediu conferir.
#[derive(Deserialize)]
struct InboxReq {
    op: String,
    #[serde(default)]
    reminder: Option<Input>,
    #[serde(default)]
    id: Option<String>,
}

fn process_inbox(app: &AppHandle) {
    let dir = inbox_dir();
    let Ok(rd) = fs::read_dir(&dir) else { return };
    let files: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json"))
        .collect();
    if files.is_empty() {
        return;
    }
    let done_dir = dir.join("done");
    let _ = fs::create_dir_all(&done_dir);
    for full in files {
        // arquivo ainda sendo escrito: tenta na próxima volta
        let Ok(text) = fs::read_to_string(&full) else { continue };
        let Ok(req) = serde_json::from_str::<InboxReq>(&text) else {
            let age = fs::metadata(&full).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            if age.is_some_and(|a| a > StdDuration::from_secs(30)) {
                finish_inbox(&full, &done_dir, json!({ "error": "Pedido inválido." }));
            }
            continue;
        };
        let res = match req.op.as_str() {
            "add" => save_reminder(app, Input { id: None, ..req.reminder.unwrap_or_default() }),
            "done" | "remove" => {
                let found = {
                    let st = app.state::<State>();
                    let mut db = st.db.lock().unwrap();
                    let id = req.id.unwrap_or_default();
                    match db.reminders.iter().position(|x| x.id == id) {
                        None => false,
                        Some(i) => {
                            if req.op == "remove" {
                                db.reminders.remove(i);
                            } else {
                                db.reminders[i].done = Some(true);
                                db.reminders[i].done_at = Some(to_local(now()));
                            }
                            true
                        }
                    }
                };
                if found {
                    changed(app);
                    json!({ "ok": true })
                } else {
                    json!({ "error": "Lembrete não encontrado." })
                }
            }
            _ => json!({ "error": "Pedido inválido." }),
        };
        finish_inbox(&full, &done_dir, res);
    }
}

fn finish_inbox(full: &PathBuf, done_dir: &PathBuf, res: Value) {
    let name = full.file_name().unwrap();
    if let Err(e) = fs::write(done_dir.join(name), res.to_string()).and_then(|_| fs::remove_file(full)) {
        log(&format!("inbox {e}"));
    }
}

// ---------- comandos da janela ----------
#[tauri::command]
fn list(st: tauri::State<State>) -> Vec<Reminder> {
    st.db.lock().unwrap().reminders.clone()
}

#[tauri::command]
fn save_cmd(app: AppHandle, r: Input) -> Value {
    save_reminder(&app, r)
}

#[tauri::command]
fn remove(app: AppHandle, id: String) -> Option<Reminder> {
    let r = {
        let st = app.state::<State>();
        let mut db = st.db.lock().unwrap();
        let i = db.reminders.iter().position(|x| x.id == id);
        i.map(|i| db.reminders.remove(i))
    };
    changed(&app);
    r
}

#[tauri::command]
fn restore(app: AppHandle, r: Option<Reminder>) {
    if let Some(r) = r {
        let st = app.state::<State>();
        let mut db = st.db.lock().unwrap();
        if !db.reminders.iter().any(|x| x.id == r.id) {
            db.reminders.push(r);
        }
    }
    changed(&app);
}

#[tauri::command]
fn clear_done(app: AppHandle) {
    app.state::<State>().db.lock().unwrap().reminders.retain(|x| !x.is_done());
    changed(&app);
}

#[tauri::command]
fn settings() -> Value {
    settings_value()
}

#[tauri::command]
fn set_login_cmd(app: AppHandle, on: bool) {
    set_login(&app, on);
}

#[tauri::command]
fn test_popup(app: AppHandle) {
    push_test_alert(&app);
}

#[tauri::command]
fn about(app: AppHandle) -> Value {
    json!({ "version": app.package_info().version.to_string() })
}

#[tauri::command]
fn notices(app: AppHandle) -> String {
    let res = app.path().resource_dir().ok();
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    [("LICENSE.txt", "LICENSE"), ("THIRD-PARTY-NOTICES.md", "THIRD-PARTY-NOTICES.md")]
        .iter()
        .map(|(packaged, src)| {
            res.as_ref()
                .and_then(|d| fs::read_to_string(d.join(packaged)).ok())
                .or_else(|| fs::read_to_string(dev.join(src)).ok())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(&format!("\n\n{}\n\n", "─".repeat(60)))
}

#[tauri::command]
fn open_link(app: AppHandle, which: String) {
    let url = match which.as_str() {
        "repo" => REPO.to_string(),
        "issues" => format!("{REPO}/issues/new/choose"),
        _ => return,
    };
    let _ = app.opener().open_url(url, None::<&str>);
}

// ---------- comandos do popup ----------
#[tauri::command]
fn alerts(st: tauri::State<State>) -> Vec<Alert> {
    st.alerts.lock().unwrap().clone()
}

#[tauri::command]
fn popup_size(app: AppHandle, h: f64) {
    let Some(p) = app.get_webview_window("popup") else { return };
    if app.state::<State>().alerts.lock().unwrap().is_empty() {
        return;
    }
    let Ok(Some(mon)) = p.primary_monitor() else { return };
    let scale = mon.scale_factor();
    let wa = mon.work_area();
    let w = (POPUP_W * scale).round() as u32;
    let height = ((h * scale).ceil() as u32).min(wa.size.height);
    let _ = p.set_size(PhysicalSize::new(w, height));
    let _ = p.set_position(PhysicalPosition::new(
        wa.position.x + wa.size.width as i32 - w as i32,
        wa.position.y + wa.size.height as i32 - height as i32,
    ));
    if !p.is_visible().unwrap_or(false) {
        let _ = p.show();
        let _ = p.set_always_on_top(true);
    }
}

#[tauri::command]
fn popup_action(app: AppHandle, key: String, action: String, minutes: i64) {
    let a = {
        let st = app.state::<State>();
        let mut alerts = st.alerts.lock().unwrap();
        let i = alerts.iter().position(|x| x.key == key);
        i.map(|i| alerts.remove(i))
    };
    if let Some(a) = a {
        if action == "snooze" {
            let due = now() + Duration::minutes(minutes.max(1));
            app.state::<State>().db.lock().unwrap().reminders.push(Reminder {
                id: uniq(),
                message: a.message,
                kind: a.kind,
                due: to_local(due),
                recurrence: "unica".into(),
                anchor_day: None,
                done: None,
                done_at: None,
                created: Some(to_local(now())),
                extra: Map::new(),
            });
            changed(&app);
        }
        if action == "open" {
            show_window(&app);
        }
    }
    show_alerts(&app);
}

// ---------- início ----------
pub fn run() {
    let start_hidden = std::env::args().any(|a| a == "--oculto");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_window(app)))
        .plugin(tauri_plugin_opener::init())
        .manage(State { db: Mutex::new(Db::default()), alerts: Mutex::new(Vec::new()), tray: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![
            list, save_cmd, remove, restore, clear_done, settings, set_login_cmd, test_popup, about, notices,
            open_link, alerts, popup_size, popup_action
        ])
        .setup(move |app| {
            let h = app.handle().clone();
            log(&format!("iniciando {}", std::env::args().skip(1).collect::<Vec<_>>().join(" ")));
            *h.state::<State>().db.lock().unwrap() = load();
            // liga o "iniciar com o Windows" na primeira execução e refaz o atalho se o exe mudou de lugar
            if PACKAGED {
                let off = h.state::<State>().db.lock().unwrap().settings.get("openAtLogin") == Some(&json!(false));
                if !off {
                    write_startup_lnk();
                }
            }
            create_window(&h, !start_hidden)?;
            popup(&h);
            // no login a bandeja do Windows pode ainda não estar pronta: tenta de novo
            let h2 = h.clone();
            std::thread::spawn(move || {
                for attempt in 1..=10 {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let h3 = h2.clone();
                    let _ = h2.run_on_main_thread(move || {
                        let _ = tx.send(create_tray(&h3).map_err(|e| e.to_string()));
                    });
                    match rx.recv() {
                        Ok(Ok(())) => break,
                        Ok(Err(e)) => log(&format!("bandeja falhou, tentativa {attempt} {e}")),
                        Err(_) => break,
                    }
                    std::thread::sleep(StdDuration::from_secs(5));
                }
            });
            // agendador, caixa de entrada e dica da bandeja
            let h4 = h.clone();
            let _ = fs::create_dir_all(inbox_dir());
            std::thread::spawn(move || {
                let mut sec: u64 = 0;
                loop {
                    if sec % 10 == 0 {
                        tick(&h4);
                    }
                    if sec % 2 == 0 {
                        process_inbox(&h4);
                    }
                    if sec % 60 == 30 {
                        update_tray(&h4);
                    }
                    sec += 1;
                    std::thread::sleep(StdDuration::from_secs(1));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("erro ao iniciar o Lembreme")
        .run(|_, e| {
            // continua na bandeja mesmo sem janela visível
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = e {
                if !QUITTING.load(Ordering::SeqCst) {
                    api.prevent_exit();
                }
            }
        });
}
