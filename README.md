# delulu_vpn

Клиент для Ubuntu: подключение к собственному VPS (VLESS + Reality) с правилами
маршрутизации по доменам и приложениям.

- План и этапы: [PLAN.md](PLAN.md)
- Контракт UI ↔ демон: [docs/ipc.md](docs/ipc.md)
- Статус: M0 в работе, вертикальный срез ещё не собран.

## Кратко

- GUI: Tauri v2 + React/TS, трей.
- Ядро: Rust + SQLite + GNOME Keyring.
- Движок: sing-box 1.14 (TUN, route rules, split DNS, Clash API).
- Привилегии: systemd-демон + polkit, UI без root.
- Пакеты: `.deb`, AppImage. Только Ubuntu, x86_64.

## Структура

```
crates/core      модели, парсер vless://, генератор конфига, SQLite
crates/daemon    delulu-vpnd: D-Bus, polkit, supervisor, kill switch
crates/cli       delulu-vpn-cli: конфиг из ссылки, проверка, без GUI
src-tauri        Tauri-бэкенд и трей
src              React + TypeScript
resources/       golden-конфиги, скачанный sing-box
packaging/       systemd unit, polkit policy
scripts/         fetch-sing-box.sh, dev.sh
```

## Разработка

### Зависимости

```bash
sudo apt install -y build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev \
  libayatana-appindicator3-dev librsvg2-dev libsecret-1-dev libssl-dev nftables jq
rustup toolchain install stable
```

### Сборка без GUI

```bash
cargo test --workspace
bash scripts/fetch-sing-box.sh          # pinned 1.14.6 + sha256
```

### Конфиг из ссылки руками

```bash
cargo run -p delulu-cli -- config \
  --link 'vless://UUID@HOST:443?security=reality&sni=...&pbk=...&sid=...&flow=xtls-rprx-vision&fp=chrome&type=tcp' \
  --out /tmp/delulu.json --sing-box resources/bin/sing-box
sudo resources/bin/sing-box run -c /tmp/delulu.json
```

`delulu-vpn-cli parse --link '…'` печатает разобранные поля с замаскированным UUID.

### GUI

```bash
npm install
npm run tauri dev
```

## Лицензия

GPL-3.0-or-later: приложение распространяется вместе с бинарником sing-box
(GPL-3.0), поэтому совместимая лицензия обязательна.
