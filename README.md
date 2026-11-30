# delulu_vpn

[![ci](https://github.com/apotheosium/delulu_vpn/actions/workflows/ci.yml/badge.svg)](https://github.com/apotheosium/delulu_vpn/actions/workflows/ci.yml)

Клиент для Ubuntu: подключение к собственному VPS по VLESS + Reality с
правилами маршрутизации — «весь трафик через сервер, кроме указанного».

GUI на русском, трей, отдельный привилегированный демон, конфиг sing-box
генерируется локально.

## Документация

| Документ | О чём |
|---|---|
| [docs/connect.md](docs/connect.md) | **инструкция по подключению**: установка, импорт ссылки, исключения, проверка |
| [docs/architecture.md](docs/architecture.md) | как всё устроено: процессы, D-Bus, маршрутизация, DNS, kill switch |
| [docs/install.md](docs/install.md) | что и куда установлено, как обновить и удалить |
| [docs/server.md](docs/server.md) | что работает на VPS, как добавить устройство, ротация ключей |
| [docs/runbook.md](docs/runbook.md) | диагностика и типовые поломки |
| [docs/rules.md](docs/rules.md) | семантика правил, приоритеты, ограничения |
| [docs/ui.md](docs/ui.md) | дизайн-система интерфейса |
| [docs/ipc.md](docs/ipc.md) | контракт UI ↔ демон (D-Bus) |
| [PLAN.md](PLAN.md) | этапы и текущий статус |

## Состояние

- Туннель проверен вживую: exit IP — Нидерланды, split DNS, `direct`-исключения,
  kill switch (обход туннеля блокируется).
- 47 тестов (`cargo test --workspace`), `clippy -D warnings`, golden-конфиги
  проходят `sing-box check`.
- Интерфейс: профили, правила с областями, настройки, журнал из systemd.
- Не сделано: `.deb`, наборы правил по URL, история соединений, графики.

## Быстрый старт (разработка)

```bash
# зависимости
sudo apt install -y build-essential pkg-config libwebkit2gtk-4.1-dev \
  libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libsecret-1-dev \
  libssl-dev nftables jq
rustup toolchain install stable

# системная часть: демон, sing-box, юнит, polkit, D-Bus
sudo bash scripts/install-dev.sh

# приложение
npm install
npm run tauri dev
```

Дальше: вставить ссылку `vless://…`, нажать «Импортировать профиль», затем
«Подключиться». Подробная инструкция со скриншотными шагами и проверками —
в [docs/connect.md](docs/connect.md).

Быстрая проверка после подключения:

```bash
curl -s https://api.ipify.org; echo     # IP сервера
journalctl -u delulu-vpnd -f            # журнал туннеля
```

## Структура

```
crates/core      модели, парсер vless://, генератор sing-box, SQLite
crates/daemon    delulu-vpnd: D-Bus, polkit, supervisor, nftables kill switch
crates/cli       delulu-vpn-cli: конфиг из ссылки, проверка, без GUI
src-tauri        Tauri-бэкенд: команды, трей, worktree-free SQLite
src              React + TypeScript, интерфейс
resources/       golden-конфиги и закреплённый sing-box
packaging/       systemd unit, polkit policy, D-Bus policy
scripts/         fetch-sing-box.sh, install-dev.sh, spike-tun.sh
docs/            документация (см. таблицу выше)
```

## Команды

```bash
cargo test --workspace                              # все тесты
cargo clippy --workspace --all-targets -- -D warnings
npm run build                                       # tsc + vite build
cargo run -p delulu-vpn-cli -- config --link 'vless://…' --out /tmp/c.json
bash scripts/fetch-sing-box.sh                      # sing-box 1.14.6 + sha256
```

## Безопасность

- UI не работает от root; привилегии — у демона, доступ к нему через
  системную D-Bus-шину и polkit.
- UUID и ключи профилей лежат в GNOME Keyring, в SQLite только ссылка на запись.
- Рабочий конфиг — `/run/delulu-vpn/config.json`, 0600 root, пересоздаётся на
  каждое подключение.
- Kill switch дропает всё, кроме туннеля, локальной сети и собственных сокетов
  sing-box.
- Ссылка `vless://` содержит UUID и является секретом: её нельзя публиковать.

## Лицензия

GPL-3.0, полный текст — в [LICENSE](LICENSE).
