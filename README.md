# Network Tester

Finds the fastest DNS and sets it in the system — a web utility on a local server, with no third-party libraries.

## Features
- **20 fixed public DNS providers** (Cloudflare, Google, Quad9, Yandex, etc.);
- **parallel testing**: all servers are checked simultaneously — 10-packet ping (avg/min/max, loss) and traceroute up to 15 hops;
- automatic selection of the best DNS: lowest loss → lowest ping → fewer hops;
- **set the chosen DNS in the system with one button** (netsh, administrator rights are requested via UAC automatically);
- revert DNS to automatic (DHCP) and flush the DNS cache;
- the console window is hidden, the utility shuts down via a button in the web interface.

## Requirements
- Windows 10/11;
- Python 3.10+.

## Run
- `Запуск.bat` — start without a console window (via pythonw);
- or double-click `network_tester.py`.

Opens http://localhost:5002

## Alternative
A Rust version exists (a single .exe with no dependencies) — see the `network-tester-rust` repository.

---

# Network Tester

Подбор самого быстрого DNS и установка его в систему — веб-утилита на локальном сервере, без сторонних библиотек.

## Возможности
- **20 фиксированных публичных DNS-провайдеров** (Cloudflare, Google, Quad9, Яндекс и др.);
- **параллельный тест**: все серверы проверяются одновременно — пинг 10 пакетов (avg/min/max, потери) и трассировка до 15 хопов;
- автоматический выбор лучшего DNS: минимальные потери → минимальный пинг → меньше хопов;
- **установка выбранного DNS в систему одной кнопкой** (netsh, права администратора запрашиваются через UAC автоматически);
- возврат DNS на автоматический (DHCP) и очистка кэша DNS;
- консольное окно скрывается, утилита выключается кнопкой в веб-интерфейсе.

## Требования
- Windows 10/11;
- Python 3.10+.

## Запуск
- `Запуск.bat` — старт без консольного окна (через pythonw);
- или двойной клик по `network_tester.py`.

Откроется http://localhost:5002

## Альтернатива
Существует версия на Rust (один .exe без зависимостей) — см. репозиторий `network-tester-rust`.
