# -*- coding: utf-8 -*-
"""
Network Tester — подбор самого быстрого DNS-сервера и установка его в систему (веб-версия).
Запуск: двойной клик по файлу (права администратора запросятся автоматически)
Открыть: http://localhost:5002
"""
import ctypes
import json
import os
import re
import subprocess
import sys
import threading
import time
import webbrowser
from concurrent.futures import ThreadPoolExecutor, as_completed
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

PORT = 5002
PING_COUNT = 10
PING_TIMEOUT_MS = 1000
TRACE_MAX_HOPS = 15
TRACE_TIMEOUT_MS = 800
HEARTBEAT_TIMEOUT_SEC = 15

# heartbeat: вкладка браузера стучится каждые 3 сек; нет стука — выключаемся
last_heartbeat = time.time()

# ~20 публичных DNS-провайдеров (основной + запасной), список фиксированный
PROVIDERS = [
    {"name": "Cloudflare",        "primary": "1.1.1.1",         "secondary": "1.0.0.1"},
    {"name": "Google",            "primary": "8.8.8.8",         "secondary": "8.8.4.4"},
    {"name": "Quad9",             "primary": "9.9.9.9",         "secondary": "149.112.112.112"},
    {"name": "Yandex",            "primary": "77.88.8.8",       "secondary": "77.88.8.1"},
    {"name": "OpenDNS",           "primary": "208.67.222.222",  "secondary": "208.67.220.220"},
    {"name": "AdGuard",           "primary": "94.140.14.14",    "secondary": "94.140.15.15"},
    {"name": "Comodo Secure",     "primary": "8.26.56.26",      "secondary": "8.20.247.20"},
    {"name": "Level3",            "primary": "4.2.2.1",         "secondary": "4.2.2.2"},
    {"name": "Verisign",          "primary": "64.6.64.6",       "secondary": "64.6.65.6"},
    {"name": "DNS.WATCH",         "primary": "84.200.69.80",    "secondary": "84.200.70.40"},
    {"name": "CleanBrowsing",     "primary": "185.228.168.9",   "secondary": "185.228.169.9"},
    {"name": "ControlD",          "primary": "76.76.2.2",       "secondary": "76.76.10.2"},
    {"name": "SafeDNS",           "primary": "195.46.39.39",    "secondary": "195.46.39.40"},
    {"name": "OpenNIC",           "primary": "94.247.43.254",   "secondary": "94.247.43.253"},
    {"name": "Neustar UltraDNS",  "primary": "156.154.70.1",    "secondary": "156.154.71.1"},
    {"name": "Cloudflare Family", "primary": "1.1.1.3",         "secondary": "1.0.0.3"},
    {"name": "Google (alt)",      "primary": "8.8.4.4",         "secondary": "8.8.8.8"},
    {"name": "Yandex Safe",       "primary": "77.88.8.88",      "secondary": "77.88.8.2"},
    {"name": "AdGuard Family",    "primary": "94.140.14.15",    "secondary": "94.140.15.16"},
    {"name": "Hurricane Electric","primary": "74.82.42.42",     "secondary": "209.51.161.14"},
]

job = {"running": False, "results": [], "best": None, "log": [], "applied": ""}

HTML = """<!DOCTYPE html>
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
</style></head><body><div class="card">
<h1>Network Tester</h1>
<p class="hint">Утилита проверяет <b>20 публичных DNS-провайдеров</b>: пингует каждый (10 пакетов),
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
  document.getElementById('log').textContent=r.log.join('\\n');
  if(r.results.length){
    let h='<table><tr><th>Провайдер</th><th>DNS</th><th>Ср. пинг</th><th>Мин/Макс</th><th>Потери</th><th>Хопов</th><th></th></tr>';
    for(const x of r.results){
      const best=(x.name===r.best)?' class="best"':'';
      const star=(x.name===r.best)?' ⭐ ЛУЧШИЙ':'';
      h+='<tr'+best+'><td>'+x.name+star+'</td><td>'+x.primary+'</td><td class="'+cls(x.avg)+'">'+(x.avg===null?'—':x.avg+' мс')+'</td><td>'+(x.min===null?'—':x.min+' / '+x.max)+'</td><td>'+x.loss+'%</td><td>'+(x.hops??'—')+'</td><td><button onclick="apply(\\''+x.name+'\\')">Установить</button></td></tr>';
    }
    document.getElementById('out').innerHTML=h+'</table>';
  }
  if(r.running){setTimeout(poll,800)}else{document.getElementById('go').disabled=false}
}
setInterval(()=>fetch('/api/heartbeat'),3000);
</script></body></html>"""


# ---------- система ----------
def is_admin():
    try:
        return ctypes.windll.shell32.IsUserAnAdmin()
    except Exception:
        return False


def elevate():
    """Перезапуск с правами администратора (UAC)."""
    ctypes.windll.shell32.ShellExecuteW(None, "runas", sys.executable, f'"{__file__}"', None, 1)


def run_cmd(args):
    """Запуск команды без окна консоли (CREATE_NO_WINDOW)."""
    r = subprocess.run(args, capture_output=True, text=True, encoding="cp866", errors="replace",
                       creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    return r.returncode, (r.stdout + r.stderr)


def active_interface():
    """Имя активного сетевого адаптера (Ethernet/Wi-Fi)."""
    code, out = run_cmd(["powershell", "-NoProfile", "-Command",
                         "(Get-NetAdapter -Physical | Where-Object Status -eq 'Up' | "
                         "Sort-Object LinkSpeed -Descending | Select-Object -First 1).Name"])
    name = out.strip().splitlines()
    return name[0].strip() if name and name[0].strip() else None


def set_dns(provider_name):
    """Установить DNS провайдера (или DHCP, если имя пустое). Возвращает (ok, message)."""
    iface = active_interface()
    if not iface:
        return False, "Не найден активный сетевой адаптер."
    if not provider_name:
        code, out = run_cmd(["netsh", "interface", "ip", "set", "dns", f'name={iface}', "dhcp"])
        if code == 0:
            return True, f"DNS сброшен на автоматический (DHCP) для «{iface}»."
        return False, f"Ошибка netsh: {out.strip()[:300]}"
    prov = next((p for p in PROVIDERS if p["name"] == provider_name), None)
    if not prov:
        return False, "Неизвестный провайдер."
    code1, out1 = run_cmd(["netsh", "interface", "ip", "set", "dns", f'name={iface}', "static", prov["primary"]])
    code2, out2 = run_cmd(["netsh", "interface", "ip", "add", "dns", f'name={iface}', prov["secondary"], "index=2"])
    if code1 == 0 and code2 == 0:
        run_cmd(["ipconfig", "/flushdns"])
        return True, f"Установлен DNS {prov['name']}: {prov['primary']} / {prov['secondary']} (адаптер «{iface}»). Кэш DNS очищен."
    return False, f"Ошибка netsh: {(out1 + out2).strip()[:300]}"


# ---------- тест ----------
def ping_stats(host):
    _, out = run_cmd(["ping", "-n", str(PING_COUNT), "-w", str(PING_TIMEOUT_MS), host])
    times = [int(t) for t in re.findall(r"(?:время|time)[=<]\s*(\d+)\s*(?:мс|ms)", out, re.IGNORECASE)]
    loss_m = re.search(r"(\d+)%\s*(?:потерь|loss)", out, re.IGNORECASE)
    loss = int(loss_m.group(1)) if loss_m else (0 if times else 100)
    if not times:
        return None, None, None, loss
    return round(sum(times) / len(times)), min(times), max(times), loss


def trace_hops(host):
    _, out = run_cmd(["tracert", "-d", "-h", str(TRACE_MAX_HOPS), "-w", str(TRACE_TIMEOUT_MS), host])
    hops = re.findall(r"^\s*\d+\s", out, re.MULTILINE)
    return len(hops) if hops else None


def test_provider(prov):
    """Пинг + трассировка одного провайдера -> dict результата."""
    host = prov["primary"]
    avg, mn, mx, loss = ping_stats(host)
    hops = trace_hops(host)
    return {"name": prov["name"], "primary": host, "secondary": prov["secondary"],
            "avg": avg, "min": mn, "max": mx, "loss": loss, "hops": hops}


def worker():
    """Все 20 провайдеров тестируются параллельно."""
    job["results"] = []
    job["best"] = None
    job["log"] = [f"[{time.strftime('%H:%M:%S')}] Параллельный тест {len(PROVIDERS)} провайдеров..."]

    def log(msg):
        job["log"].append(msg)

    with ThreadPoolExecutor(max_workers=len(PROVIDERS)) as pool:
        futures = {pool.submit(test_provider, p): p for p in PROVIDERS}
        for fut in as_completed(futures):
            r = fut.result()
            job["results"].append(r)
            log(f"  {r['name']}: avg={r['avg']} мин={r['min']} макс={r['max']} "
                f"потери={r['loss']}% хопов={r['hops'] if r['hops'] is not None else '—'}")

    # сортировка: потери -> ср. пинг -> хопы (недоступные в конец)
    job["results"].sort(key=lambda r: (r["avg"] is None, r["loss"], r["avg"] if r["avg"] is not None else 9999,
                                       r["hops"] if r["hops"] is not None else 999))
    candidates = [r for r in job["results"] if r["avg"] is not None]
    if candidates:
        job["best"] = candidates[0]["name"]
        log(f"Итог: лучший DNS — {candidates[0]['name']} ({candidates[0]['primary']})")
    else:
        log("Итог: ни один сервер не отвечает. Проверьте интернет-соединение.")
    job["running"] = False


# ---------- веб ----------
class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _send(self, body, ctype="text/html; charset=utf-8"):
        data = body.encode("utf-8")
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/":
            self._send(HTML)
        elif self.path == "/api/heartbeat":
            global last_heartbeat
            last_heartbeat = time.time()
            self._send("{}", "application/json")
        elif self.path == "/api/status":
            self._send(json.dumps(job, ensure_ascii=False), "application/json; charset=utf-8")
        else:
            self.send_error(404)

    def _quit(self):
        self._send(json.dumps({"ok": True}), "application/json")
        threading.Thread(target=lambda: (time.sleep(0.5), os._exit(0)), daemon=True).start()

    def do_POST(self):
        if self.path == "/api/quit":
            self._quit()
        elif self.path == "/api/start":
            if not job["running"]:
                job["running"] = True
                threading.Thread(target=worker, daemon=True).start()
            self._send(json.dumps({"ok": True}), "application/json")
        elif self.path == "/api/apply":
            name = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode("utf-8").strip()
            if not is_admin():
                ok, msg = False, "Нужны права администратора. Закройте и запустите файл заново — Windows предложит запрос прав."
            else:
                ok, msg = set_dns(name)
            self._send(json.dumps({"ok": ok, "message": msg}, ensure_ascii=False), "application/json; charset=utf-8")
        else:
            self.send_error(404)


if __name__ == "__main__":
    if not is_admin():
        print("Запрос прав администратора (UAC)...")
        elevate()
        sys.exit(0)
    # прячем консольное окно — утилита живёт в трее браузера, выключается кнопкой в веб-интерфейсе
    try:
        ctypes.windll.user32.ShowWindow(ctypes.windll.kernel32.GetConsoleWindow(), 0)
    except Exception:
        pass
    print(f"Network Tester: http://localhost:{PORT}")
    webbrowser.open(f"http://localhost:{PORT}")

    def watchdog():
        while True:
            time.sleep(3)
            if time.time() - last_heartbeat > HEARTBEAT_TIMEOUT_SEC:
                os._exit(0)

    threading.Thread(target=watchdog, daemon=True).start()
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
