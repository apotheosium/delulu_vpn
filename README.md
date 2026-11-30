# delulu_vpn

Клиент для Ubuntu: подключение к собственному VPS (Xray VLESS + Reality) с
правилами маршрутизации по доменам и приложениям.

- План проекта: [PLAN.md](PLAN.md)
- Статус: планирование, кода ещё нет.

## Кратко

- GUI: Tauri v2 + React/TS, трей.
- Ядро: Rust + SQLite + GNOME Keyring.
- Движок: sing-box (TUN, route rules, DNS split, Clash API).
- Привилегии: systemd-демон + polkit, UI без root.
- Пакеты: `.deb`, AppImage. Только Ubuntu, x86_64.

## MVP

`vless://` → подключение → правила `proxy/direct/block` → лог и статистика →
`.deb` с автозапуском и kill switch. Оценка: 3–4 недели (этапы M0–M3).
