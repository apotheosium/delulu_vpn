# Runbook: диагностика и типовые поломки

## Быстрая проверка «всё ли живо»

```bash
systemctl is-active delulu-vpnd
busctl --system call org.delulu.vpn /org/delulu/vpn org.delulu.vpn.Manager Status
curl -s https://api.ipify.org; echo        # должен быть IP сервера при подключении
ip -brief addr show delulu0                # интерфейс туннеля
journalctl -u delulu-vpnd -n 30 -o cat
```

`Status` возвращает `(state, pid, since, last_error)`. Состояния:
`disconnected`, `connecting`, `connected`, `stopping`, `error`.

## Окно приложения: «Could not connect to localhost»

Dev-сервер Vite не отвечает или окно стучится не туда.

1. Проверить, что Vite слушает именно `127.0.0.1:1420`:

   ```bash
   ss -ltnp | grep 1420
   curl -o /dev/null -w '%{http_code}\n' http://127.0.0.1:1420/
   ```

2. Убедиться, что `src-tauri/tauri.conf.json` содержит
   `"devUrl": "http://127.0.0.1:1420"`, а не `localhost`. WebKitGTK может
   пойти по IPv6 (`::1`), где Vite не слушает, и показать эту ошибку.

3. Перезапустить окно после того, как сервер поднялся:

   ```bash
   systemctl --user restart delulu-app
   ```

## Подключение падает: `nft rejected the ruleset`

Демон отверг правила kill switch и не тронул сеть. Смотреть точный текст:

```bash
journalctl -u delulu-vpnd -n 20 -o cat
```

Что было: в правиле маски стояло `meta mark 0x80000/0xff0000`, а nft читает
`/` как длину префикса CIDR. Правильная форма — битовая:

```
meta mark and 0xff0000 == 0x80000 accept
```

Починено в `crates/daemon/src/firewall.rs`, покрыто тестом. После правки нужно
переустановить демон (см. [install.md](install.md)).

## Нет интернета даже без подключения

Скорее всего осталась «висячая» таблица kill switch: демон был убит до того,
как снял правила. Проверить и снять руками:

```bash
sudo nft list table inet delulu_ks        # если таблица есть — она и режет
sudo nft delete table inet delulu_ks
```

Затем `systemctl restart delulu-vpnd` и подключиться заново. Правильное
поведение: `Disconnect` снимает таблицу; аварийное завершение демона может
оставить её до следующего `Connect`/`Disconnect`.

## «Напрямую» не работает, `.ru` не открывается

Симптом в журнале:

```
ERROR router: process DNS packet: write udp …->8.8.4.4:53: write: operation not permitted
```

Kill switch дропал собственный трафик sing-box. Лечится строкой

```
meta mark and 0xff0000 == 0x80000 accept
```

в правилах kill switch. Если после обновления демона ошибка осталась — значит
установлен старый бинарник, проверьте:

```bash
strings /usr/bin/delulu-vpnd | grep 'meta mark'
```

## Журнал в приложении пуст

Экран «Журнал» читает `journalctl -u delulu-vpnd`. Проверить доступ из-под
пользователя:

```bash
journalctl -u delulu-vpnd -n 3 -o cat
```

Если команда требует root — пользователя нужно добавить в группу
`systemd-journal` (или `adm`) и перелогиниться.

## `org.delulu.vpn.NotAuthorized`

Polkit не разрешил действие. В активной локальной сессии пароль не нужен;
если запрос приходит из другой сессии — ввести пароль администратора.
Проверить политику:

```bash
pkaction --action-id org.delulu.vpn.manage --verbose
```

## Окно зависает на переименовании или удалении профиля

Так было, когда использовались `window.prompt` / `window.confirm`: WebKitGTK
в Tauri не показывает системный диалог и блокирует страницу. Сейчас
переименование — инлайн-поле, удаление — встроенный диалог (`Confirm.tsx`).
Если зависание вернулось, ищите новые вызовы `window.prompt`/`confirm`:

```bash
grep -rn 'window\.\(prompt\|confirm\)' src/
```

## Две копии приложения и общая база

Все экземпляры (основной и превью из worktree) используют один
`~/.local/share/delulu-vpn/delulu.db` и один демон. Это нормально для
разработки, но менять правила в двух окнах одновременно не стоит: последняя
запись побеждает.

## Проверить, что туннель действительно шифрует

```bash
curl -s https://api.ipify.org; echo                 # IP сервера
curl -s -o /dev/null -w '%{http_code}\n' --interface wlp4s0 https://api.ipify.org
# ожидаем 000 и код 28 (timeout): обход туннеля заблокирован kill switch
```

`--interface wlp4s0` может отличаться: подставьте имя своего физического
интерфейса (`ip -brief link`).

## Где смотреть маршрут конкретного соединения

Clash API (секрет лежит в настройках приложения):

```bash
SECRET=$(python3 - <<'PY'
import sqlite3, json
c = sqlite3.connect('/home/$USER/.local/share/delulu-vpn/delulu.db')
print(json.loads(c.execute("select value from settings where key='clash_secret'").fetchone()[0]))
PY
)
curl -s -H "Authorization: Bearer $SECRET" http://127.0.0.1:9090/connections | jq '.connections[].rule'
```
