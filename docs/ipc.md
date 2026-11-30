# IPC: UI ↔ delulu-vpnd

Демон `delulu-vpnd` работает от root через systemd. UI (Tauri) — от пользователя.
Вся привилегированная работа идёт через системную шину D-Bus.

| | |
|---|---|
| Bus | system |
| Service | `org.delulu.vpn` |
| Object | `/org/delulu/vpn` |
| Interface | `org.delulu.vpn.Manager` |
| Polkit action | `org.delulu.vpn.manage` |

## Состояния

`disconnected` → `connecting` → `connected` → `stopping` → `disconnected`
Любая ошибка → `error` (+ текст в `last_error`).

## Методы

| Метод | Signature | Polkit | Описание |
|---|---|---|---|
| `Connect` | `s b → s` | да | `config_json`, `kill_switch`; проверяет конфиг через `sing-box check`, пишет `/run/delulu-vpn/config.json`, поднимает туннель. Возвращает состояние. |
| `Reload` | `s → s` | да | Валидирует конфиг и перезапускает sing-box с ним (≤2 c), kill switch сохраняется. |
| `Disconnect` | `→ s` | да | Останавливает туннель и снимает kill switch. |
| `SetKillSwitch` | `b → s` | да | Включает/выключает kill switch при активном туннеле. |
| `Status` | `→ s u t s` | нет | `state`, `pid`, `since_unix`, `last_error`. |

Ошибки возвращаются как D-Bus error, в частности `org.delulu.vpn.NotAuthorized`
и `org.delulu.vpn.InvalidConfig` (текст содержит stderr от `sing-box check`).

## Сигналы

`StateChanged(s state, s error)` — при каждом изменении состояния.

## Файлы

| Путь | Владелец | Права |
|---|---|---|
| `/run/delulu-vpn/` | root:root | 0750 |
| `/run/delulu-vpn/config.json` | root:root | 0600 |
| `/usr/lib/delulu-vpn/sing-box` | root:root | 0755 |
| `/usr/bin/delulu-vpnd` | root:root | 0755 |

## Почему конфиг передаётся целиком

UI генерирует JSON через `delulu-core` и передаёт его строкой. Демон никогда не
читает БД и не знает про профили: его задача — проверить конфиг, запустить
процесс, следить за ним и держать firewall. Это же позволяет `Reload`
применять правила без участия демона в логике маршрутизации.
