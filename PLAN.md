# delulu_vpn — план проекта

Клиент для Ubuntu, который подключается к собственному VPS (Xray VLESS + Reality)
и позволяет управлять маршрутизацией: какие домены и приложения идут через VPN,
какие напрямую, а какие блокируются.

## 0. Текущий статус

| Что | Состояние |
|---|---|
| Сервер | Xray 26.11.9, VLESS+Reality, TCP **8443** (443 занят Caddy бота), dest `www.microsoft.com` |
| Клиентский туннель | проверен: TUN `delulu0`, exit IP NL, DNS-сплит, `direct`-исключения, kill switch, `Disconnect` |
| `crates/core` | готово: модели, парсер `vless://`, генератор sing-box 1.14, SQLite-хранилище |
| `crates/daemon` | готово: D-Bus, polkit, supervisor, nftables kill switch, systemd unit |
| `crates/cli` | готово: конфиг из ссылки, `sing-box check` |
| `src-tauri` + React | светлый интерфейс: профили, правила с областями, настройки, журнал из systemd, трей |
| Упаковка `.deb` | не начата (M3) |
| Тесты | 47: 17 core, 8 golden, 14 daemon, 8 app; `clippy -D warnings`, CI |
| Документация | `docs/connect.md`, `architecture.md`, `install.md`, `server.md`, `runbook.md`, `rules.md`, `ui.md`, `ipc.md` |

Отклонения от первоначального плана, принятые по факту:

1. **DNS** — не нужен отдельный резолвер на 127.0.0.1:53 и правила `hijack-dns`:
   sing-box 1.14 с `tun.dns_mode = "hijack"` сам прописывает DNS на интерфейс
   (`delulu0` → 172.19.0.2) и перехватывает 53-й порт.
2. **Блокировка** — не outbound `block` (legacy), а route action `reject`.
3. **Clash API** — слушает `127.0.0.1:<port>` с секретом из БД; unix-socket в
   документации sing-box не заявлен.
4. **Kill switch** обязан разрешать `oifname "delulu0"`, локальные сети,
   `100.64.0.0/10` (Tailscale/CGNAT) и явный локальный DNS — иначе рвётся либо
   сам туннель, либо локальная сеть.
5. **Имя TUN зафиксировано** (`delulu0`): firewall ссылается на него по имени.
6. **Kill switch разрешает сокеты sing-box по mark** (`meta mark and 0xff0000 ==
   0x80000`): без этого дропается собственный трафик движка, и правила `direct`
   с локальным DNS не работают. Запись `value/mask` недопустима — nft читает
   `/` как префикс CIDR.
7. **Диалоги — свои** (`src/components/Confirm.tsx`): `window.prompt` и
   `window.confirm` в WebKitGTK блокируют страницу без видимого окна.
8. **Dev-сервер по IP** (`127.0.0.1:1420`): с `localhost` WebKit может уйти в
   IPv6 и показать «Could not connect to localhost».

## 1. Цели и границы

### Цели
- Одна кнопка «подключить/отключить» в трее и окне приложения.
- Редактор правил: домен / суффикс / regex, IP-CIDR, порт, процесс, готовые наборы.
- Действия по правилу: `proxy` (через VPN), `direct` (напрямую), `block`.
- Корректный split DNS, чтобы не было утечек и не ломалась геолокация РФ-сайтов.
- Full-tunnel по умолчанию, split-tunnel — через правила.
- Статистика: текущая скорость, трафик по правилам, лог соединений, «добавить домен из лога».
- Импорт сервера по ссылке `vless://...`, несколько профилей.
- `.deb` + AppImage, автозапуск, kill switch.

### Не цели (пока)
- Windows, macOS, Android, iOS, роутеры.
- Свой VPN-протокол или свой сервер.
- Панель администрирования сервера, биллинг, мультитенантность.
- Обход DPI на уровне приложения — маскировку обеспечивает Reality на сервере.

### Целевая среда
- Ubuntu 24.04 LTS и 26.04, x86_64 (arm64 — позже).
- Wayland и X11, GNOME (трей через StatusNotifier/AppIndicator).
- Пользователь без root; система — через polkit/systemd.

## 2. Ключевые решения

| Решение | Выбор | Почему |
|---|---|---|
| Движок туннеля | **sing-box** | TUN + auto_route, `domain_suffix`/`process_name`/`rule_set` в route rules, Clash API, VLESS/Reality outbound |
| GUI-фреймворк | **Tauri v2 + React + TypeScript** | ~10 МБ бандл, нативный трей, Rust-бэкенд без отдельного сервера |
| Ядро приложения | **Rust** (в том же Tauri-процессе + отдельный helper) | генерация конфига, управление процессом, SQLite, keyring |
| Хранилище | **SQLite** (rusqlite) | профили, правила, история; один файл, простые миграции |
| Секреты | **libsecret / GNOME Keyring** | UUID и приватные данные не в открытом JSON |
| Привилегии | systemd-юнит `delulu-vpnd` + polkit-действие | UI не работает от root, TUN поднимает демон |
| Управление в рантайме | **Clash API** (unix socket) | статистика, лог соединений, горячая смена правил |
| Пакетирование | cargo-deb + AppImage, позже Flatpak | Ubuntu-первый сценарий |
| Лицензия | MIT/Apache-2.0 (решить) | совместимо с sing-box (GPL-3.0 — учесть при линковке/бандлинге) |

> Важно: sing-box распространяется под GPL-3.0. Если бандлить бинарник как
> sidecar — приложение должно быть совместимо с GPL при распространении.
> Решение зафиксировать до публикации (см. риски).

## 3. Архитектура

```
┌─────────────────────────────┐
│  GUI: Tauri WebView (React) │  тумблер, профили, правила,
│  tray · окно · уведомления  │  логи, графики, настройки
└──────────────┬──────────────┘
               │ Tauri IPC (Rust commands)
┌──────────────▼──────────────┐
│  Core (Rust)                │  генерация config.json, валидация,
│  store · rules · profiles   │  миграции БД, keyring, обновления
└──────┬──────────────────────┘
       │ D-Bus / polkit          │ HTTP unix socket
┌──────▼──────────────┐   ┌──────▼───────────────┐
│ delulu-vpnd         │   │ Clash API            │
│ (root, systemd)     │   │ /traffic /connections│
│ запуск sing-box,    │   │ /configs /proxies    │
│ TUN, kill switch    │   └──────┬───────────────┘
└──────┬──────────────┘          │
       │ spawn                   │
┌──────▼──────────────────────────▼──────┐
│ sing-box: TUN + auto_route + DNS split │
│ route rules → proxy / direct / block   │
└──────┬─────────────────────────────────┘
       │ VLESS + Reality, TCP 443
┌──────▼──────────────┐
│ VPS NL: Xray-core   │
└─────────────────────┘
```

Поток данных при старте:
1. UI → Core: `connect(profile_id)`.
2. Core собирает `config.json` из профиля + правил, валидирует (`sing-box check`).
3. Core → `delulu-vpnd` через D-Bus: путь к конфигу + режим (tun/system-proxy).
4. Демон поднимает sing-box, ждёт готовности Clash API, возвращает статус.
5. UI подписывается на `/traffic` и `/connections` для графиков и лога.

## 4. Структура репозитория

```
delulu_vpn/
├── PLAN.md
├── README.md
├── LICENSE
├── .editorconfig
├── .gitignore
├── Cargo.toml                # workspace: core, daemon, src-tauri
├── package.json              # фронтенд
├── crates/
│   ├── core/                 # модели, БД, генератор конфига, keyring
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── model.rs      # Profile, Rule, RuleSet, Settings
│   │   │   ├── store.rs      # SQLite + миграции
│   │   │   ├── config.rs     # Rule[] -> sing-box config.json
│   │   │   ├── dns.rs        # split DNS стратегии
│   │   │   ├── clash.rs      # клиент Clash API
│   │   │   └── vless.rs      # парсинг vless:// ссылок
│   │   └── tests/            # golden-конфиги, property-тесты
│   ├── daemon/               # delulu-vpnd: polkit, запуск sing-box
│   │   └── src/
│   │       ├── main.rs
│   │       ├── dbus.rs
│   │       ├── supervisor.rs # restart, health, kill switch
│   │       └── firewall.rs   # nftables/iptables fallback
│   └── cli/                  # delulu-vpn-cli (headless, для тестов)
│       └── src/main.rs
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/
│   ├── icons/
│   └── src/
│       ├── main.rs
│       └── commands.rs       # invoke-хендлеры для UI
├── src/                      # React + TS
│   ├── main.tsx
│   ├── App.tsx
│   ├── routes/
│   │   ├── Dashboard.tsx
│   │   ├── Rules.tsx
│   │   ├── Logs.tsx
│   │   └── Settings.tsx
│   ├── components/
│   │   ├── RuleEditor.tsx
│   │   ├── RuleList.tsx      # drag&drop приоритеты
│   │   ├── TrafficChart.tsx
│   │   └── ProfileCard.tsx
│   ├── lib/api.ts            # типизированные обёртки invoke
│   └── i18n/                 # ru, en
├── resources/
│   ├── sing-box              # sidecar-бинарь (скачивается при сборке)
│   ├── rule-sets/            # начальные наборы (RU-direct, ads, streaming)
│   └── polkit/               # org.delulu.vpn.policy
├── packaging/
│   ├── deb/                  # control, postinst, systemd unit
│   ├── appimage/
│   └── flatpak/              # позже
├── docs/
│   ├── architecture.md
│   ├── rules.md              # семантика правил и приоритетов
│   ├── dns.md
│   ├── server.md             # как настроен VPS (Reality), требования
│   └── adr/                  # architecture decision records
└── scripts/
    ├── dev.sh                # запуск dev-режима
    ├── fetch-sing-box.sh
    └── e2e.sh                # тест против staging VPS
```

## 5. Модель данных

```sql
profiles(
  id TEXT PK, name TEXT, host TEXT, port INT, uuid_ref TEXT,
  sni TEXT, public_key TEXT, short_id TEXT, flow TEXT,
  fingerprint TEXT, created_at INT, updated_at INT
)

rules(
  id TEXT PK, profile_id TEXT NULL,      -- NULL = глобальное
  position INT, enabled INT,
  match_type TEXT,                       -- domain|suffix|keyword|regex|ip_cidr|port|process|rule_set
  match_value TEXT,
  action TEXT,                           -- proxy|direct|block
  note TEXT, created_at INT
)

rule_sets(
  id TEXT PK, name TEXT, url TEXT, format TEXT,  -- source|binary
  last_updated INT, enabled INT
)

settings(key TEXT PK, value TEXT)

events(id INTEGER PK, ts INT, kind TEXT, payload TEXT)  -- только локально, ротация
```

Правила применяются сверху вниз, первое совпадение выигрывает; в конце —
системное правило `default_action` (по умолчанию `proxy`). Встроенные пресеты
создаются при первом запуске и помечаются `system=1`, их можно отключать, но не удалять.

### Матчеры → route rules sing-box

| UI | sing-box |
|---|---|
| domain | `domain` |
| suffix | `domain_suffix` |
| keyword | `domain_keyword` |
| regex | `domain_regex` |
| ip_cidr | `ip_cidr` |
| port | `port` |
| process | `process_name` |
| rule_set | `rule_set` |
| action proxy | `action: "route", outbound: "proxy"` |
| action direct | `action: "route", outbound: "direct"` |
| action block | `action: "reject"` |

## 6. DNS и доменные правила

- sing-box 1.14 сам настраивает DNS на TUN-интерфейсе: `tun.dns_mode = "hijack"`
  прописывает адрес резолвера на `delulu0` (172.19.0.2) через systemd-resolved и
  перехватывает 53-й порт. Отдельный слушатель :53 не нужен.
- Два резолвера:
  - `dns-local` — системный резолвер (или заданный в настройках, например 77.88.8.8)
    для доменов из правил `direct`;
  - `dns-remote` — DoH `https://1.1.1.1/dns-query` через outbound `proxy`
    (`detour: "proxy"`).
- `route.default_domain_resolver = dns-remote`, у outbound `direct` —
  `domain_resolver = dns-local`.
- Правила для DNS строятся из тех же пользовательских правил (зеркалирование:
  `direct` → `dns-local`, `block` → DNS action `reject`).
- Известное ограничение: DoH/DoT/ECH внутри приложений обходит доменные правила.
  В UI — предупреждение и подсказка «добавьте process-правило или заблокируйте
  встроенный DoH у приложения».
- IPv6: по умолчанию `strategy: ipv4_only`, TUN без IPv6-адреса; опция включает
  IPv6 и `prefer_ipv4`.

## 7. Привилегии и безопасность

- UI и Core — от пользователя. Демон — `delulu-vpnd.service` (root, `NoNewPrivileges`,
  `ProtectSystem=strict`, `CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW`).
- D-Bus интерфейс `org.delulu.vpn.Daemon`: `Connect(path)`, `Disconnect()`, `Status()`,
  `SetKillSwitch(bool)`. Доступ — polkit-действие `org.delulu.vpn.manage`.
- Конфиг генерируется только Core, передаётся демону по файлу в `/run/delulu-vpn/`
  с правами root; демон прогоняет `sing-box check` перед стартом.
- Ключи — в GNOME Keyring, в БД только ссылки (`uuid_ref`).
- Ссылки `vless://` валидируются строго; неизвестные параметры отклоняются.
- Телеметрии нет. Лог соединений — только локально, ротация 7 дней, по умолчанию выключен.
- Обновления — только подписанные артефакты (minisign/Ed25519), проверка подписи в установщике.
- Kill switch: при падении sing-box демон ставит nftables-правило, блокирующее
  весь output, кроме loopback и адреса VPS, затем перезапускает туннель.

## 8. Этапы (M0–M4)

### M0. Скелет и вертикальный срез (5–7 дней)
- [x] git init, workspace Cargo, Tauri v2 + React + TS, линтеры (rustfmt, clippy, eslint, prettier).
- [x] `scripts/fetch-sing-box.sh`: скачивание и проверка контрольной суммы бинаря.
- [x] `crates/core`: модели `Profile`/`Rule`, парсер `vless://`, SQLite + миграции.
- [x] Генератор минимального конфига: TUN + один VLESS/Reality outbound + `default: proxy`.
- [x] `delulu-vpnd`: polkit, D-Bus, запуск/остановка sing-box, статус.
- [x] UI: окно с тумблером, статус, импорт ссылки, трей.
- [x] `sing-box check` в CI + smoke-тест «поднялся, Clash API отвечает».
- **Критерий готовности:** на чистой Ubuntu по ссылке подключаюсь, `curl ifconfig.me`
  показывает IP VPS, отключение возвращает прямой маршрут, утечек IPv4/IPv6 нет.

### M1. Правила и DNS (6–8 дней)
- [ ] CRUD правил в БД, drag&drop приоритеты, включение/выключение.
- [ ] Генерация route rules + зеркалирование в DNS-правила.
- [ ] Пресеты: `ru-direct` (geosite:category-ru), `ads` (block), `private` (direct).
- [ ] Rule-set по URL с кэшем и ручным обновлением.
- [ ] UI-редактор правил с валидацией (regex, CIDR, порт), предпросмотр JSON.
- [ ] Горячее применение правил через Clash API без реконнекта (fallback — рестарт).
- [ ] `delulu-vpn-cli rules export/import`.
- **Критерий готовности:** `example.ru` идёт напрямую (IP клиента), `example.com` — через VPN,
  реклама блокируется, при переключении правил соединение не рвётся.

### M2. Наблюдаемость и удобство (6–8 дней)
- [ ] `/traffic`: график up/down, счётчики за сессию и за сутки.
- [ ] `/connections`: лог с доменом, процессом, правилом, outbound; фильтры.
- [ ] «Добавить домен из лога» → создание правила в один клик.
- [ ] Per-app правила (`process_name`) с автодополнением по запущенным процессам.
- [ ] Тест правила в UI («куда пойдёт этот домен»).
- [ ] Kill switch в настройках + индикатор в трее.
- [ ] Уведомления: подключено/отключено, ошибка, обновление rule-set.
- [ ] Настройки: автозапуск, автоподключение, порт Clash API, язык ru/en.
- **Критерий готовности:** в логе видно, по какому правилу ушло соединение; добавление
  домена из лога меняет маршрут без перезапуска.

### M3. Упаковка и надёжность (4–5 дней)
- [ ] `.deb` (cargo-deb): бинарь, sidecar sing-box, systemd unit, polkit policy, иконки, desktop-файл.
- [ ] AppImage для переносимого запуска; инструкция про polkit-хелпер.
- [ ] Автозапуск через XDG autostart, трей при старте сессии.
- [ ] Миграции БД при обновлении, бэкап/восстановление настроек.
- [ ] Подпись релизов, `SHA256SUMS`, changelog.
- [ ] Документация: установка, первая настройка, troubleshooting, FAQ по DNS/ECH.
- [ ] CI: сборка deb/AppImage, clippy, тесты, `sing-box check` на golden-конфигах.
- **Критерий готовности:** установка `.deb` на чистую Ubuntu одной командой, запуск из меню,
  автоподключение после логина.

### M4. Полировка (по необходимости)
- [ ] arm64, Flatpak, тёмная тема, локализация.
- [ ] Экспорт диагностики (без секретов) для баг-репортов.
- [ ] Автообновление приложения.
- [ ] Задел под Android: вынести `core` в переиспользуемую библиотеку.

Итого MVP (M0–M3): **~3–4 недели** при полной занятости.

## 9. Серверная часть

Сервер уже есть (NL, SSH с этой машины). Приложение его не меняет — нужен
только рабочий Xray VLESS + Reality на TCP 443.

Требования к серверу:

| Ресурс | Для 1–10 устройств | Запас на 20+ |
|---|---|---|
| CPU | 1 vCPU с AES-NI (300–800 Мбит/с) | 2 vCPU |
| RAM | 512 МБ–1 ГБ | 2 ГБ |
| Диск | 10–20 ГБ | 20–40 ГБ |
| Сеть | лимит — канал и трафик, не CPU | 1 Гбит/с, без жёсткого cap |
| Swap | 1–2 ГБ | 2 ГБ |

- Правила и DNS-split живут на клиенте → нулевая дополнительная нагрузка на VPS.
- Нагрузка от самого приложения на сервер: только обычный прокси-трафик.
- Резервный канал AmneziaWG (UDP) — опционально, +10–15 % CPU под нагрузкой.
- Мониторинг: внешний ping на 443 + node_exporter; access-log Xray выключен.
- Перед стартом разработки: проверить `ss -lntp` (свободен ли 443), версию ОС,
  отсутствие конфликтующего nginx/docker, наличие snapshot.

## 10. Тестирование

- **Юнит:** парсер `vless://`, генератор конфига (golden-файлы на каждый набор правил),
  приоритеты правил, миграции SQLite, редактор CIDR/regex.
- **Интеграция:** `sing-box check` на всех генерируемых конфигах; запуск sing-box в netns
  без root-требований к TUN (system-proxy режим) для CI.
- **E2E (staging):** отдельный тестовый профиль на VPS; проверки внешнего IP, DNS-leak,
  IPv6-leak, kill switch, переключение правил.
- **Ручные чек-листы:** Wayland/X11, GNOME/KDE, спящий режим, смена сети Wi-Fi↔Ethernet,
  отсутствие сети, неверный ключ, заблокированный IP.

## 11. Риски

| Риск | Влияние | Митигация |
|---|---|---|
| sing-box GPL-3.0 при бандлинге | юридическое | сделать проект GPL-3.0-совместимым или запускать как отдельный процесс без линковки; зафиксировать в ADR |
| TUN требует root → сложный UX | среднее | polkit-диалог один раз; альтернатива system-proxy без TUN |
| Доменные правила обходятся DoH/ECH | среднее | предупреждения в UI, process/ip-правила, блокировка DoH у приложений |
| Блокировка IP VPS | высокое | второй профиль/порт, быстрая смена IP, экспорт правил |
| sing-box API меняется между версиями | среднее | пиннинг версии, golden-тесты, слой абстракции в `config.rs` |
| Утечка при падении туннеля | высокое | kill switch по умолчанию + тесты |
| Слабый CPU у роутера/ноутбука | низкое | Reality на ноутбуке ок; профиль «system-proxy» как лёгкий режим |

## 12. Решения, которые надо принять

1. Лицензия проекта (GPL-3.0 vs MIT + отдельный процесс sing-box).
2. Минимальная версия Ubuntu: 24.04 или 26.04.
3. Хранить ли лог соединений по умолчанию (приватность vs удобство).
4. Нужен ли режим без TUN (system proxy) в MVP — полезен для отладки и CI.
5. Название пакета/домен для polkit и D-Bus (`org.delulu.vpn` — ок?).

## 13. Definition of Done для MVP

- `.deb` ставится на чистую Ubuntu 24.04/26.04 без ручных шагов, кроме импорта ссылки.
- Подключение/отключение из трея и окна, автозапуск.
- Правила доменов/процессов работают и применяются без рестарта туннеля.
- DNS-split работает: РФ-домены резолвятся локально, остальное — через VPN.
- Нет утечек IPv4/IPv6/DNS при включённом туннеле; kill switch проверен.
- Логи и статистика не содержат секретов и не уходят наружу.
- Документация: установка, правила, troubleshooting.
