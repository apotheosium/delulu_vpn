# Сервер (VPS)

`<IP сервера>`, Ubuntu 26.04.1 LTS, kernel 7.0.0-42-generic, 2 vCPU,
публичного IPv6 нет.

## Что там работает

| Сервис | Порт | Чей | Статус |
|---|---|---|---|
| SSH | 22 | системный | включён |
| Caddy (в docker) | 80, 443 (tcp+udp) | `tradeit-v2` | **не трогаем** |
| Панель/бот/проектор `tradeit-v2` | 8080–8083 (внутри docker) | `tradeit-v2` | **не трогаем** |
| Xray (VLESS + Reality) | 8443 | наш | `xray.service`, enabled |

Docker-стек бота публикует только 80/443; всё остальное у него внутри сети
docker. Наш Xray слушает отдельный порт **8443**, потому что 443 занят Caddy.
Никаких изменений в compose-файлах, контейнерах и Caddy не делалось.

`ufw` на сервере выключен (`Status: inactive`), наружу торчат только те порты,
которые слушают сервисы.

## Конфигурация Xray

```
/usr/local/etc/xray/config.json        0600 root, 827 байт
/root/xray-reality-secrets.txt         0600 root
/usr/local/bin/xray                    Xray 26.11.9
```

Содержимое `config.json` в общих чертах:

```json
{
  "log": { "loglevel": "warning" },
  "inbounds": [{
    "listen": "0.0.0.0",
    "port": 8443,
    "protocol": "vless",
    "settings": {
      "clients": [{ "id": "<UUID>", "flow": "xtls-rprx-vision" }],
      "decryption": "none"
    },
    "streamSettings": {
      "network": "tcp",
      "security": "reality",
      "realitySettings": {
        "dest": "www.microsoft.com:443",
        "serverNames": ["www.microsoft.com"],
        "privateKey": "<PRIVATE_KEY>",
        "shortIds": ["<SHORT_ID>"]
      }
    },
    "sniffing": { "enabled": true, "destOverride": ["http", "tls", "quic"] }
  }],
  "outbounds": [{ "protocol": "freedom", "tag": "direct" }]
}
```

В `/root/xray-reality-secrets.txt` продублированы UUID, приватный и публичный
ключи и shortId — это единственная копия, которую удобно читать руками.

## Ссылка для клиента

```
vless://<UUID>@<IP сервера>:8443?security=reality&encryption=none
  &type=tcp&flow=xtls-rprx-vision&sni=www.microsoft.com&fp=chrome
  &pbk=<PUBLIC_KEY>&sid=<SHORT_ID>#NL
```

| Параметр | Откуда берётся |
|---|---|
| UUID | `clients[].id` |
| `pbk` | вывод `xray x25519 -i <privateKey>`, строка `Password (PublicKey)` |
| `sid` | `shortIds[0]` |
| `sni`, `dest` | `serverNames[0]` / `realitySettings.dest` |
| `flow` | `clients[].flow` |

`pbk` и `sid` — публичная часть рукопожатия, их видит любой клиент. Секрет —
только UUID: кто знает ссылку, тот подключается.

## Как добавить второе устройство

Сейчас в `clients` один UUID, поэтому одна ссылка годится для всех устройств
сразу. Правильнее — по UUID на устройство: тогда отзыв одного не ломает
остальные, а в логах видно, кто есть кто.

```bash
# новый UUID и новое имя клиента
xray uuid
```

В `/usr/local/etc/xray/config.json`:

```json
"clients": [
  { "id": "<UUID-ноутбук>", "flow": "xtls-rprx-vision", "email": "laptop" },
  { "id": "<UUID-телефон>", "flow": "xtls-rprx-vision", "email": "phone" }
]
```

Затем:

```bash
systemctl restart xray     # или reload, если версия поддерживает
journalctl -u xray -n 30
```

Ссылка для второго устройства отличается только UUID. `pbk`, `sid`, `sni`,
порт остаются общими: это «личность» сервера, а не клиента.

Отзыв доступа — удалить `id` из `clients` и перезапустить Xray.

## Ротация ключей Reality

```bash
xray x25519                     # новая пара
```

Приватный ключ — в `privateKey`, публичный (`Password`) — в новые ссылки.
После ротации **все** старые ссылки перестают работать, поэтому менять ключи
стоит только вместе с перевыпуском ссылок на всех устройствах.

## Обслуживание

```bash
systemctl status xray
journalctl -u xray -f
ss -ltnp | grep 8443
```

Обновление Xray — по официальной инструкции проекта Xray; конфиг при
обновлении не меняется.

Резервная копия (без неё потеря ключа = потеря доступа ко всем устройствам):

```bash
tar czf /root/xray-backup-$(date +%F).tar.gz \
  /usr/local/etc/xray/config.json /root/xray-reality-secrets.txt
```

## Чего на сервере делать нельзя

- трогать `docker compose` стек `tradeit-v2` (бот, панель, проектор, Caddy);
- занимать порты 80/443 — там Caddy;
- удалять `/root/xray-reality-secrets.txt`, не перевыпустив ссылки.

Всё остальное в этом документе — только наш Xray на 8443.
