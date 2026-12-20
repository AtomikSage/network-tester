#![windows_subsystem = "windows"]

//! Network Tester — подбор самого быстрого DNS и установка его в систему.
//! Веб-интерфейс: http://localhost:5003
//! Только стандартная библиотека Rust, внешних зависимостей нет.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::windows::process::CommandExt;
use std::process::{exit, Command};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

/// CREATE_NO_WINDOW — дочерние процессы (ping, tracert, netsh) без окон консоли.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const PORT: u16 = 5003;
const PING_COUNT: u32 = 10;
const PING_TIMEOUT_MS: u32 = 1000;
const TRACE_MAX_HOPS: u32 = 15;
const TRACE_TIMEOUT_MS: u32 = 800;

/// Heartbeat: страница браузера стучится каждые 3 сек; нет стука 15 сек — выходим.
static LAST_HEARTBEAT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn epoch_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

struct Provider {
    name: &'static str,
    primary: &'static str,
    secondary: &'static str,
}

const PROVIDERS: &[Provider] = &[
    Provider { name: "Cloudflare",         primary: "1.1.1.1",        secondary: "1.0.0.1" },
    Provider { name: "Google",             primary: "8.8.8.8",        secondary: "8.8.4.4" },
    Provider { name: "Quad9",              primary: "9.9.9.9",        secondary: "149.112.112.112" },
    Provider { name: "Yandex",             primary: "77.88.8.8",      secondary: "77.88.8.1" },
    Provider { name: "OpenDNS",            primary: "208.67.222.222", secondary: "208.67.220.220" },
    Provider { name: "AdGuard",            primary: "94.140.14.14",   secondary: "94.140.15.15" },
    Provider { name: "Comodo Secure",      primary: "8.26.56.26",     secondary: "8.20.247.20" },
    Provider { name: "Level3",             primary: "4.2.2.1",        secondary: "4.2.2.2" },
    Provider { name: "Verisign",           primary: "64.6.64.6",      secondary: "64.6.65.6" },
    Provider { name: "DNS.WATCH",          primary: "84.200.69.80",   secondary: "84.200.70.40" },
    Provider { name: "CleanBrowsing",      primary: "185.228.168.9",  secondary: "185.228.169.9" },
    Provider { name: "ControlD",           primary: "76.76.2.2",      secondary: "76.76.10.2" },
    Provider { name: "SafeDNS",            primary: "195.46.39.39",   secondary: "195.46.39.40" },
    Provider { name: "OpenNIC",            primary: "94.247.43.254",  secondary: "94.247.43.253" },
    Provider { name: "Neustar UltraDNS",   primary: "156.154.70.1",   secondary: "156.154.71.1" },
    Provider { name: "Cloudflare Family",  primary: "1.1.1.3",        secondary: "1.0.0.3" },
    Provider { name: "Google (alt)",       primary: "8.8.4.4",        secondary: "8.8.8.8" },
    Provider { name: "Yandex Safe",        primary: "77.88.8.88",     secondary: "77.88.8.2" },
    Provider { name: "AdGuard Family",     primary: "94.140.14.15",   secondary: "94.140.15.16" },
    Provider { name: "Hurricane Electric", primary: "74.82.42.42",    secondary: "209.51.161.14" },
];

struct TestResult {
    name: String,
    primary: String,
    secondary: String,
    avg: Option<i64>,
    min: Option<i64>,
    max: Option<i64>,
    loss: i64,
    hops: Option<i64>,
}

struct Job {
    running: bool,
    results: Vec<TestResult>,
    best: Option<String>,
    log: Vec<String>,
}

type Shared = Arc<Mutex<Job>>;

const HTML: &str = r##"<!DOCTYPE html>
<html lang="ru"><head><meta charset="utf-8"><title>Network Tester — подбор DNS</title>
<style>
  * { margin:0; padding:0; box-sizing:border-box; }
  body{font-family:'Segoe UI',system-ui,sans-serif;
    background: radial-gradient(1200px 600px at 20% 10%, #1b2a4a 0%, #0d1117 55%);
    color:#e6edf3;min-height:100vh;padding:24px;display:flex;justify-content:center}
  .card{width:100%;max-width:940px;background:rgba(22,27,34,.85);border:1px solid #30363d;
    border-radius:16px;padding:32px;box-shadow:0 20px 60px rgba(0,0,0,.5)}
  h1{font-size:24px;margin-bottom:4px;color:#79c0ff}
  .hint{color:#8b949e;font-size:14px;margin-bottom:20px;max-width:860px}
  button{padding:12px 20px;border:none;border-radius:10px;font-size:15px;font-weight:600;cursor:pointer;transition:.15s;color:#fff;margin:0 10px 10px 0}
  button:disabled{opacity:.5;cursor:not-allowed}
  .btn-go{background:linear-gradient(135deg,#1f6feb,#388bfd)}
  .btn-go:hover:not(:disabled){background:linear-gradient(135deg,#388bfd,#58a6ff)}
  button.ghost{background:#21262d;border:1px solid #30363d;color:#c9d1d9}
  button.ghost:hover{background:#30363d}
  table{width:100%;border-collapse:collapse;margin-top:18px;font-size:14px}
  td,th{border:1px solid #21262d;padding:8px 10px;text-align:left}
  th{background:#0d1117;color:#8b949e;text-transform:uppercase;font-size:12px;letter-spacing:.5px}
  tr.best{background:rgba(46,160,67,.15)}
  tr.best td:first-child{color:#3fb950;font-weight:600}
  .good{color:#3fb950}.mid{color:#d29922}.bad{color:#f85149}
  td button{padding:6px 12px;font-size:13px;background:#21262d;border:1px solid #30363d;color:#c9d1d9;margin:0}
  td button:hover{border-color:#58a6ff;color:#fff}
  #log{background:#0d1117;border:1px solid #21262d;border-radius:10px;padding:14px;
    font-family:Consolas,monospace;font-size:12px;color:#8b949e;margin-top:16px;max-height:160px;overflow-y:auto;white-space:pre-wrap}
  #banner{margin-top:14px;padding:12px;border-radius:10px;display:none;font-size:14px}
</style></head>
<body><div class="card">
<h1>Network Tester (Rust)</h1>
<p class="hint">Утилита проверяет <b>20 публичных DNS-провайдеров</b> параллельно: пингует каждый (10 пакетов),
строит трассировку и определяет, какой DNS отвечает быстрее и стабильнее всего именно у вас.
Быстрый DNS = быстрее открываются сайты. После теста лучший вариант можно установить в систему одной кнопкой.</p>
<button id="go" class="btn-go" onclick="start()">Найти лучший DNS</button>
<button class="ghost" onclick="apply('')">Вернуть DNS на автоматический (DHCP)</button>
<button class="ghost" onclick="quitApp()">Выключить утилиту</button>
<div id="banner"></div>
<div id="out"></div>
<div id="log"></div>
</div>
<script>
function cls(ms){if(ms===null)return 'bad';if(ms<25)return 'good';if(ms<60)return 'mid';return 'bad'}
async function start(){
  document.getElementById('go').disabled=true;document.getElementById('out').innerHTML='';document.getElementById('log').innerHTML='';
  await fetch('/api/start',{method:'POST'});
  poll();
}
async function apply(name){
  const r=await(await fetch('/api/apply',{method:'POST',body:name})).json();
  const b=document.getElementById('banner');
  b.style.display='block';b.textContent=r.message;
  b.style.background=r.ok?'#264b2e':'#5a2e2e';
}
async function quitApp(){
  await fetch('/api/quit',{method:'POST'});
  document.body.innerHTML='<div class="card"><h1>Утилита остановлена</h1><p class="hint">Вкладку можно закрыть.</p></div>';
}
async function poll(){
  const r=await(await fetch('/api/status')).json();
  document.getElementById('log').textContent=r.log.join('\n');
  if(r.results.length){
    let h='<table><tr><th>Провайдер</th><th>DNS</th><th>Ср. пинг</th><th>Мин/Макс</th><th>Потери</th><th>Хопов</th><th></th></tr>';
    for(const x of r.results){
      const best=(x.name===r.best)?' class="best"':'';
      const star=(x.name===r.best)?' ⭐ ЛУЧШИЙ':'';
      h+='<tr'+best+'><td>'+x.name+star+'</td><td>'+x.primary+'</td><td class="'+cls(x.avg)+'">'+(x.avg===null?'—':x.avg+' мс')+'</td><td>'+(x.min===null?'—':x.min+' / '+x.max)+'</td><td>'+x.loss+'%</td><td>'+(x.hops??'—')+'</td><td><button onclick="apply(\''+x.name+'\')">Установить</button></td></tr>';
    }
    document.getElementById('out').innerHTML=h+'</table>';
  }
  if(r.running){setTimeout(poll,800)}else{document.getElementById('go').disabled=false}
}
setInterval(()=>fetch('/api/heartbeat'),3000);
</script></body></html>"##;

// ---------- утилиты ----------

/// Декодирование вывода консоли Windows (CP866) — без внешних крейтов.
fn decode_cp866(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            0x00..=0x7F => b as char,
            0x80..=0xAF => char::from_u32(0x0410 + (b as u32 - 0x80)).unwrap(),
            0xE0..=0xEF => char::from_u32(0x0440 + (b as u32 - 0xE0)).unwrap(),
            0xF0 => 'Ё',
            0xF1 => 'ё',
            _ => '�',
        })
        .collect()
}

fn run_output(args: &[&str]) -> String {
    let out = Command::new(args[0])
        .args(&args[1..])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(o) => decode_cp866(&o.stdout),
        Err(_) => String::new(),
    }
}

fn now_hms() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let local = (secs % 86400) as i64 + 3 * 3600; // UTC+3 (Ростов-на-Дону)
    let h = (local / 3600) % 24;
    let m = (local / 60) % 60;
    let s = local % 60;
    format!("{:02}:{:02}:{:02}", h, m, s)
}

/// Разбор вывода ping: (avg, min, max, loss%)
fn ping_stats(host: &str) -> (Option<i64>, Option<i64>, Option<i64>, i64) {
    let out = run_output(&["ping", "-n", &PING_COUNT.to_string(), "-w", &PING_TIMEOUT_MS.to_string(), host]);
    let mut times: Vec<i64> = Vec::new();
    // ищем "время=12" / "time=12" / "время<1" / "time<1"
    let lower = out.to_lowercase();
    for marker in ["время=", "время<", "time=", "time<"] {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(marker) {
            let abs = start + pos + marker.len();
            let digits: String = lower[abs..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(v) = digits.parse::<i64>() {
                times.push(v.max(1));
            }
            start = abs;
        }
    }
    // потери: число перед "%"
    let mut loss: i64 = if times.is_empty() { 100 } else { 0 };
    if let Some(pct) = lower.find('%') {
        let before: String = lower[..pct].chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
        if let Ok(v) = before.parse::<i64>() {
            loss = v;
        }
    }
    if times.is_empty() {
        (None, None, None, loss)
    } else {
        let sum: i64 = times.iter().sum();
        (
            Some(sum / times.len() as i64),
            times.iter().copied().min(),
            times.iter().copied().max(),
            loss,
        )
    }
}

fn trace_hops(host: &str) -> Option<i64> {
    let out = run_output(&["tracert", "-d", "-h", &TRACE_MAX_HOPS.to_string(), "-w", &TRACE_TIMEOUT_MS.to_string(), host]);
    let count = out
        .lines()
        .filter(|l| l.trim_start().chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
        .count() as i64;
    if count == 0 { None } else { Some(count) }
}

fn test_provider(p: &Provider) -> TestResult {
    let (avg, min, max, loss) = ping_stats(p.primary);
    let hops = trace_hops(p.primary);
    TestResult {
        name: p.name.to_string(),
        primary: p.primary.to_string(),
        secondary: p.secondary.to_string(),
        avg, min, max, loss, hops,
    }
}

// ---------- установка DNS ----------

fn active_interface() -> Option<String> {
    let out = run_output(&[
        "powershell", "-NoProfile", "-Command",
        "(Get-NetAdapter -Physical | Where-Object Status -eq 'Up' | Sort-Object LinkSpeed -Descending | Select-Object -First 1).Name",
    ]);
    out.lines().next().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn set_dns(name: &str) -> (bool, String) {
    let iface = match active_interface() {
        Some(i) => i,
        None => return (false, "Не найден активный сетевой адаптер.".into()),
    };
    if name.is_empty() {
        let out = run_output(&["netsh", "interface", "ip", "set", "dns", &format!("name={}", iface), "dhcp"]);
        let _ = out;
        return (true, format!("DNS сброшен на автоматический (DHCP) для «{}».", iface));
    }
    let prov = match PROVIDERS.iter().find(|p| p.name == name) {
        Some(p) => p,
        None => return (false, "Неизвестный провайдер.".into()),
    };
    run_output(&["netsh", "interface", "ip", "set", "dns", &format!("name={}", iface), "static", prov.primary]);
    run_output(&["netsh", "interface", "ip", "add", "dns", &format!("name={}", iface), prov.secondary, "index=2"]);
    run_output(&["ipconfig", "/flushdns"]);
    (true, format!("Установлен DNS {}: {} / {} (адаптер «{}»). Кэш DNS очищен.", prov.name, prov.primary, prov.secondary, iface))
}

fn is_admin() -> bool {
    let out = run_output(&[
        "powershell", "-NoProfile", "-Command",
        "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)",
    ]);
    out.trim().eq_ignore_ascii_case("true")
}

fn elevate_and_exit() -> ! {
    if let Ok(exe) = std::env::current_exe() {
        run_output(&[
            "powershell", "-NoProfile", "-Command",
            &format!("Start-Process -FilePath '{}' -Verb RunAs", exe.display()),
        ]);
    }
    exit(0);
}

// ---------- HTTP ----------

fn json_status(job: &Job) -> String {
    let mut results = String::from("[");
    for (i, r) in job.results.iter().enumerate() {
        if i > 0 { results.push(','); }
        let opt = |v: Option<i64>| v.map(|x| x.to_string()).unwrap_or_else(|| "null".into());
        results.push_str(&format!(
            "{{\"name\":\"{}\",\"primary\":\"{}\",\"avg\":{},\"min\":{},\"max\":{},\"loss\":{},\"hops\":{}}}",
            r.name, r.primary, opt(r.avg), opt(r.min), opt(r.max), r.loss, opt(r.hops)
        ));
    }
    results.push(']');
    let log = job.log.iter().map(|l| format!("\"{}\"", l.replace('\\', "\\\\").replace('"', "\\\""))).collect::<Vec<_>>().join(",");
    let best = job.best.as_ref().map(|b| format!("\"{}\"", b)).unwrap_or_else(|| "null".into());
    format!("{{\"running\":{},\"results\":{},\"best\":{},\"log\":[{}]}}", job.running, results, best, log)
}

fn send(stream: &mut std::net::TcpStream, body: &str, ctype: &str) {
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        ctype, body.len(), body
    );
    let _ = stream.write_all(resp.as_bytes());
}

fn handle(mut stream: std::net::TcpStream, shared: Shared) {
    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) { Ok(n) if n > 0 => n, _ => return };
    let req = String::from_utf8_lossy(&buf[..n]).to_string();
    let first = req.lines().next().unwrap_or("").to_string();
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    match (method, path) {
        ("GET", "/") => send(&mut stream, HTML, "text/html"),
        ("GET", "/api/status") => {
            let body = { json_status(&shared.lock().unwrap()) };
            send(&mut stream, &body, "application/json");
        }
        ("GET", "/api/heartbeat") => {
            LAST_HEARTBEAT.store(epoch_secs(), std::sync::atomic::Ordering::Relaxed);
            send(&mut stream, "{}", "application/json");
        }
        ("POST", "/api/start") => {
            let mut should_start = false;
            {
                let mut job = shared.lock().unwrap();
                if !job.running {
                    job.running = true;
                    job.results.clear();
                    job.best = None;
                    job.log = vec![format!("[{}] Параллельный тест {} провайдеров...", now_hms(), PROVIDERS.len())];
                    should_start = true;
                }
            }
            if should_start {
                let shared2 = Arc::clone(&shared);
                thread::spawn(move || {
                    let mut handles = Vec::new();
                    for p in PROVIDERS {
                        handles.push(thread::spawn(move || test_provider(p)));
                    }
                    let mut results: Vec<TestResult> = Vec::new();
                    for h in handles {
                        if let Ok(r) = h.join() {
                            let mut job = shared2.lock().unwrap();
                            job.log.push(format!(
                                "  {}: avg={} мин={} макс={} потери={}% хопов={}",
                                r.name,
                                r.avg.map(|v| v.to_string()).unwrap_or("—".into()),
                                r.min.map(|v| v.to_string()).unwrap_or("—".into()),
                                r.max.map(|v| v.to_string()).unwrap_or("—".into()),
                                r.loss,
                                r.hops.map(|v| v.to_string()).unwrap_or("—".into())
                            ));
                            results.push(r);
                        }
                    }
                    results.sort_by_key(|r| (r.avg.is_none(), r.loss, r.avg.unwrap_or(9999), r.hops.unwrap_or(999)));
                    let mut job = shared2.lock().unwrap();
                    if let Some(best) = results.iter().find(|r| r.avg.is_some()) {
                        job.best = Some(best.name.clone());
                        job.log.push(format!("Итог: лучший DNS — {} ({})", best.name, best.primary));
                    } else {
                        job.log.push("Итог: ни один сервер не отвечает.".into());
                    }
                    job.results = results;
                    job.running = false;
                });
            }
            send(&mut stream, "{\"ok\":true}", "application/json");
        }
        ("POST", "/api/apply") => {
            let body = req.split("\r\n\r\n").nth(1).unwrap_or("").trim_matches(char::from(0)).trim().to_string();
            let (ok, message) = set_dns(&body);
            let body = format!("{{\"ok\":{},\"message\":\"{}\"}}", ok, message.replace('"', "\\\""));
            send(&mut stream, &body, "application/json");
        }
        ("POST", "/api/quit") => {
            send(&mut stream, "{\"ok\":true}", "application/json");
            thread::spawn(|| {
                thread::sleep(std::time::Duration::from_millis(400));
                exit(0);
            });
        }
        _ => {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        }
    }
}

fn main() {
    if !is_admin() {
        elevate_and_exit();
    }
    let shared: Shared = Arc::new(Mutex::new(Job {
        running: false,
        results: Vec::new(),
        best: None,
        log: Vec::new(),
    }));
    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("порт занят");
    let _ = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &format!("http://localhost:{}", PORT)])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    // сторожевой поток: закрыли вкладку — heartbeat пропал — выключаемся
    LAST_HEARTBEAT.store(epoch_secs(), std::sync::atomic::Ordering::Relaxed);
    thread::spawn(|| loop {
        thread::sleep(std::time::Duration::from_secs(3));
        let last = LAST_HEARTBEAT.load(std::sync::atomic::Ordering::Relaxed);
        if epoch_secs().saturating_sub(last) > 15 {
            exit(0);
        }
    });
    for stream in listener.incoming() {
        if let Ok(s) = stream {
            let shared = Arc::clone(&shared);
            thread::spawn(move || handle(s, shared));
        }
    }
}
