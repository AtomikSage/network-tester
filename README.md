# Network Tester

Finds the fastest DNS and sets it in the system - a web utility on a local server.

Two implementations: **Python** (`python/`) and **Rust** single-exe (`rust/`, see Releases).

## Features
- **20 fixed public DNS providers** (Cloudflare, Google, Quad9, Yandex, etc.);
- **parallel testing**: all servers are checked simultaneously - 10-packet ping (avg/min/max, loss) and traceroute up to 15 hops;
- automatic selection of the best DNS: lowest loss -> lowest ping -> fewer hops;
- **set the chosen DNS in the system with one button** (netsh, administrator rights are requested via UAC automatically);
- revert DNS to automatic (DHCP) and flush the DNS cache;
- no console window, shutdown via a button in the web interface.

## Run

### Python (`python/`)
Requires Windows 10/11 and Python 3.10+.
- `Запуск.bat` - start without a console window (via pythonw);
- or double-click `network_tester.py`.

Opens http://localhost:5002

### Rust (`rust/`)
Download `network_tester.exe` from Releases (or build with `cargo build --release`) and double-click it - accept the UAC prompt - the browser opens at http://localhost:5003. No dependencies, standard library only.

---

# Network Tester

Находит самый быстрый DNS и устанавливает его в системе - веб-утилита на локальном сервере.

Две реализации: **Python** (`python/`) и **Rust** одним exe (`rust/`, см. Releases).

## Возможности
- **20 фиксированных публичных DNS-провайдеров** (Cloudflare, Google, Quad9, Яндекс и др.);
- **параллельный тест**: все серверы проверяются одновременно - пинг 10 пакетов (avg/min/max, потери) и трассировка до 15 хопов;
- автоматический выбор лучшего DNS: меньше потерь -> ниже пинг -> меньше хопов;
- **установка выбранного DNS в системе одной кнопкой** (netsh, права администратора запрашиваются через UAC автоматически);
- возврат DNS на автомат (DHCP) и очистка кэша DNS;
- без консольного окна, выключение кнопкой в веб-интерфейсе.

## Запуск

### Python (`python/`)
Нужны Windows 10/11 и Python 3.10+.
- `Запуск.bat` - запуск без консольного окна (через pythonw);
- или двойной клик по `network_tester.py`.

Откроется http://localhost:5002

### Rust (`rust/`)
Скачайте `network_tester.exe` из Releases (или сберите `cargo build --release`) и запустите двойным кликом - подтвердите UAC - откроется браузер на http://localhost:5003. Без зависимостей, только стандартная библиотека.
