# Установка и что где лежит

Документ описывает текущую, «девелоперскую» установку. Пакета `.deb` пока нет,
поэтому системная часть ставится скриптом `scripts/install-dev.sh`, а приложение
запускается из репозитория.

## Что установлено в систему

Всё это появилось после `sudo bash scripts/install-dev.sh`.

| Путь | Что это | Права |
|---|---|---|
| `/usr/bin/delulu-vpnd` | привилегированный демон (Rust, release) | 0755 root |
| `/usr/lib/delulu-vpn/sing-box` | движок sing-box 1.14.6, закреплённая версия | 0755 root |
| `/etc/systemd/system/delulu-vpnd.service` | systemd-юнит с песочницей | 0644 root |
| `/usr/share/polkit-1/actions/org.delulu.vpn.policy` | действие `org.delulu.vpn.manage` | 0644 root |
| `/usr/share/dbus-1/system.d/org.delulu.vpn.conf` | политика системной шины | 0644 root |

Сервис включён и работает:

```bash
systemctl status delulu-vpnd
journalctl -u delulu-vpnd -f
```

Юнит намеренно зажат: `ProtectSystem=strict`, `ProtectHome=yes`,
`NoNewPrivileges`, `RestrictAddressFamilies`, `CapabilityBoundingSet=CAP_NET_ADMIN
CAP_NET_RAW CAP_NET_BIND_SERVICE`, `RuntimeDirectory=delulu-vpn` с режимом 0750.
Демону доступны только `/run/delulu-vpn` на запись и сеть.

Действие polkit:

```
id:            org.delulu.vpn.manage
allow_active:  yes        # в активной сессии без пароля
allow_inactive: no
allow_any:     auth_admin
```

## Что создаётся во время работы

| Путь | Что | Владелец |
|---|---|---|
| `/run/delulu-vpn/config.json` | конфиг, который реально читает sing-box; генерируется на каждое подключение | root, 0600 |
| `/run/delulu-vpn/` | каталог создаёт systemd (`RuntimeDirectory`) | root:root, 0750 |
| `~/.local/share/delulu-vpn/delulu.db` | SQLite: профили, правила, настройки, секрет Clash API | пользователь |
| GNOME Keyring, service `org.delulu.vpn` | UUID и ключи профилей; в БД только ссылка | пользователь |

Конфиг и секреты не попадают в домашний каталог: после перезагрузки всё
пересоздаётся из БД и keyring.

## Как обновить демон

```bash
cd ~/projects/delulu_vpn
sudo bash scripts/install-dev.sh
```

Скрипт собирает release, ставит бинарники, юнит, polkit и D-Bus политику,
перезагружает `dbus`, включает и перезапускает `delulu-vpnd`.

Если менялся только демон и он уже собран, достаточно:

```bash
sudo install -m 0755 target/release/delulu-vpnd /usr/bin/delulu-vpnd
sudo systemctl restart delulu-vpnd
```

Если менялся только UI — пересборки демона не нужно, Vite подхватит правки.

## Приложение (режим разработки)

```bash
cd ~/projects/delulu_vpn
npm install          # один раз
npm run tauri dev    # Vite на 127.0.0.1:1420 + окно Tauri
```

`src-tauri/tauri.conf.json` указывает `devUrl = http://127.0.0.1:1420`.
Именно IP, а не `localhost`: WebKitGTK в этом окружении пытается открыть
`localhost` по IPv6 и получает `connection refused`, окно показывает
«Could not connect to localhost».

В текущей сессии приложение запущено как два временных пользовательских юнита
(это удобно, чтобы окно переживало закрытие терминала):

```bash
systemctl --user status delulu-vite delulu-app
systemctl --user restart delulu-app     # перезапустить окно
systemctl --user restart delulu-vite    # перезапустить dev-сервер
```

Юниты созданы через `systemd-run --user --unit=…` и исчезнут после
`systemctl --user stop …`. В релизе их не будет: `.deb` повезёт собранный
`dist/` внутри приложения и dev-сервер не понадобится.

Обычная альтернатива — просто `npm run tauri dev` в терминале.

## Сборка и тесты

```bash
cargo test --workspace          # 47 тестов: 17 core, 8 golden, 14 daemon, 8 app
cargo clippy --workspace --all-targets -- -D warnings
npm run build                   # tsc + vite build
bash scripts/fetch-sing-box.sh  # скачать закреплённый sing-box с проверкой sha256
```

Golden-конфиги в `resources/golden/` проверяются `sing-box check` в тестах и CI.

## Непрерывная интеграция

`.github/workflows/ci.yml` гоняет два задания на каждый push в `main` и на
pull request:

| Job | Что делает |
|---|---|
| `backend` | системные зависимости Tauri, скачивание закреплённого sing-box, `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`, `sing-box check` по golden-конфигам |
| `frontend` | `npm ci`, `tsc` и `vite build` |

Устаревшие прогоны отменяются (`concurrency`). Права токена урезаны до
`contents: read`.

Скрипт `scripts/fetch-sing-box.sh` принимает только известные контрольные
суммы версии: upstream иногда перезаливает релизные архивы, поэтому в списке
может быть несколько хешей. Любой другой архив отвергается.

## Удаление

```bash
sudo systemctl disable --now delulu-vpnd
sudo rm -f /usr/bin/delulu-vpnd /usr/lib/delulu-vpn/sing-box \
  /etc/systemd/system/delulu-vpnd.service \
  /usr/share/polkit-1/actions/org.delulu.vpn.policy \
  /usr/share/dbus-1/system.d/org.delulu.vpn.conf
sudo systemctl daemon-reload
rm -rf ~/.local/share/delulu-vpn     # профили, правила, настройки
```

Записи в keyring удаляются при удалении профиля из интерфейса.

## Если что-то не работает

Короткий список — в [runbook.md](runbook.md). Общая схема — в
[architecture.md](architecture.md).
