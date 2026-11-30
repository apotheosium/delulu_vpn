/**
 * Minimal UI localisation layer.
 *
 * Only the Russian dictionary is filled in for now; the English one is kept as
 * an empty object so it can be added later without touching the components.
 */

export type Lang = "ru" | "en";

export const lang: Lang = "ru";

const dictionaries: Record<Lang, Record<string, string>> = {
  ru: {
    // Общее
    "app.nav.aria": "Разделы",
    "app.tab.dashboard": "Подключение",
    "app.tab.rules": "Правила",
    "app.tab.settings": "Настройки",
    "app.tab.logs": "Журнал",
    "app.error.dismiss": "Закрыть сообщение об ошибке",
    "app.footer": "демон: {state} · конфигурация создаётся локально, секреты хранятся в keyring",
    "app.footer.unknown": "неизвестно",

    // Диалоги
    "dialog.cancel": "Отмена",
    "dialog.save": "Сохранить",
    "dialog.delete": "Удалить",

    // Ошибки
    "error.prefix": "Ошибка: {message}",
    "error.unexpected": "Непредвиденная ошибка",

    // Состояния туннеля
    "state.disconnected": "Отключено",
    "state.connecting": "Подключение…",
    "state.connected": "Подключено",
    "state.stopping": "Остановка…",
    "state.error": "Ошибка",

    // Действия с трафиком
    "action.proxy": "Через VPN",
    "action.direct": "Напрямую",
    "action.block": "Блокировать",
    "action.option.proxy": "Через VPN (proxy)",
    "action.option.direct": "Напрямую (direct)",
    "action.option.block": "Блокировать (block)",

    // Типы правил
    "matchType.domain": "Домен (точное совпадение)",
    "matchType.suffix": "Суффикс домена",
    "matchType.keyword": "Ключевое слово в домене",
    "matchType.regex": "Regex домена",
    "matchType.ip_cidr": "IP-подсеть (CIDR)",
    "matchType.port": "Порт",
    "matchType.process": "Имя процесса",
    "matchType.rule_set": "Набор правил",
    "matchShort.domain": "домен",
    "matchShort.suffix": "суффикс",
    "matchShort.keyword": "ключевое слово",
    "matchShort.regex": "regex",
    "matchShort.ip_cidr": "CIDR",
    "matchShort.port": "порт",
    "matchShort.process": "процесс",
    "matchShort.rule_set": "набор",

    // Подключение
    "dashboard.title": "Подключение",
    "dashboard.subtitle": "Весь трафик идёт через ваш сервер, кроме исключений в правилах",
    "dashboard.ready.hint": "Нажмите, чтобы весь трафик пошёл через выбранный профиль",
    "dashboard.connected.hint": "Трафик защищён. Исключения задаются в разделе «Правила»",
    "dashboard.pid": "pid {pid}",
    "dashboard.since": " · с {time}",
    "dashboard.connect.aria": "Подключиться к VPN",
    "dashboard.disconnect.aria": "Отключиться от VPN",
    "dashboard.connect": "Подключиться",
    "dashboard.disconnect": "Отключиться",
    "dashboard.connect.hint": "Кнопка станет активной после импорта профиля.",
    "dashboard.setup.title": "С чего начать",
    "dashboard.setup.step1": "Вставьте ссылку vless:// в поле ниже и нажмите «Импортировать профиль».",
    "dashboard.setup.step2": "Профиль станет активным автоматически.",
    "dashboard.setup.step3": "Нажмите «Подключиться» — весь трафик пойдёт через сервер.",
    "dashboard.activeProfile": "Профиль: {name}",
    "dashboard.profile": "Профиль",
    "dashboard.noProfiles": "Профилей пока нет",
    "dashboard.profiles.title": "Профили",
    "dashboard.profiles.hint": "Нажмите на профиль, чтобы сделать его активным",
    "dashboard.profiles.empty.title": "Профилей пока нет",
    "dashboard.profiles.empty.text": "Вставьте ссылку vless:// в поле ниже — профиль появится в списке.",
    "dashboard.import.toggle": "Добавить профиль",
    "dashboard.import.cancel": "Отмена",
    "dashboard.profiles.active": "активен",
    "dashboard.profiles.rename.title": "Переименовать",
    "dashboard.profiles.rename.aria": "Переименовать профиль {name}",
    "dashboard.profiles.rename.prompt": "Новое имя профиля «{name}»:",
    "dashboard.profiles.delete.title": "Удалить",
    "dashboard.profiles.delete.dialog": "Удалить профиль?",
    "dashboard.profiles.delete.aria": "Удалить профиль {name}",
    "dashboard.profiles.delete.confirm":
      "Удалить профиль «{name}»? Его правила также будут удалены.",
    "dashboard.killSwitch": "Блокировка при обрыве (kill switch)",
    "dashboard.killSwitch.hint": "Блокировать трафик при обрыве туннеля (nftables)",
    "dashboard.profile.meta": "SNI {sni} · ключ Reality {key}… · транспорт tcp",
    "dashboard.import.label": "Ссылка vless://",
    "dashboard.import.name": "Имя профиля (необязательно)",
    "dashboard.import.name.placeholder": "Имя из ссылки",
    "dashboard.import.submit": "Импортировать профиль",
    "dashboard.preview.summary": "Конфигурация sing-box (секреты скрыты)",
    "dashboard.preview.loading": "Загрузка…",
    "dashboard.preview.note.before": "UUID VLESS заменён на",
    "dashboard.preview.note.after": ". Именно это получает демон.",
    "dashboard.error.noProfile": "Сначала импортируйте профиль.",

    // Правила
    "rules.title": "Правила",
    "rules.subtitle": "Что идёт через VPN, что напрямую и что блокируется",
    "rules.empty.title": "Правил пока нет",
    "rules.empty.text": "Добавьте правило ниже или выберите другой профиль.",
    "rules.add.title": "Новое правило",
    "rules.test.title": "Проверка домена",
    "rules.intro":
      "Проверяются сверху вниз, срабатывает первое совпадение. Встроенные наборы можно отключить, но нельзя удалить.",
    "rules.scope.priority":
      "Правила профиля имеют приоритет над глобальными и проверяются первыми.",
    "rules.scope.aria": "Область действия правил",
    "rules.scope.global": "Глобальные",
    "rules.scope.global.badge": "глобальное",
    "rules.scope.only": "только {name}",
    "rules.scope.unknownProfile": "неизвестный профиль",
    "rules.add.scope": "Правило будет добавлено: {scope}.",
    "rules.systemLocked": "встроенное правило",
    "rules.loading": "Загрузка правил…",
    "rules.enable.aria": "Включить правило {value}",
    "rules.action.aria": "Действие для правила {value}",
    "rules.preset": "встроенное",
    "rules.moveUp.aria": "Переместить правило вверх",
    "rules.moveDown.aria": "Переместить правило вниз",
    "rules.delete.aria": "Удалить правило",
    "rules.delete.preset": "Встроенные правила нельзя удалить",
    "rules.delete.title": "Удалить правило?",
    "rules.delete.confirm": "Правило «{value}» будет удалено без возможности отмены.",
    "rules.matchType": "Тип совпадения",
    "rules.value": "Значение",
    "rules.action": "Действие",
    "rules.add": "Добавить правило",
    "rules.test.domain": "Проверить домен",
    "rules.test.process": "Процесс (необязательно)",
    "rules.test.submit": "Проверить",
    "rules.test.noMatch": "Ни одно включённое правило не совпало.",
    "rules.test.match": "Совпадение:",
    "rules.test.note":
      "Локальная проверка охватывает точные домены, суффиксы, ключевые слова и имена процессов. Правила regex, CIDR, портов и наборов здесь пропускаются — их обрабатывает sing-box, а не интерфейс.",

    // Настройки
    "settings.title": "Настройки",
    "settings.subtitle": "Параметры туннеля, DNS и журналирования",
    "settings.group.connection": "Подключение",
    "settings.group.dns": "DNS",
    "settings.group.logs": "Журналирование",
    "settings.group.api": "Clash API",
    "settings.defaultAction.hint": "Куда идёт трафик, не попавший ни под одно правило",
    "settings.tunMtu.hint": "Размер пакета в туннеле; 1500 подходит почти всегда",
    "settings.dns.remote.hint": "Резолвер для доменов, которые идут через VPN",
    "settings.dns.local.hint": "Резолвер для доменов, которые идут напрямую",
    "settings.logLevel.hint": "Подробность журнала sing-box",
    "settings.clashPort.hint": "Локальный порт API статистики (только 127.0.0.1)",
    "settings.loading": "Загрузка настроек…",
    "settings.defaultAction": "Действие по умолчанию",
    "settings.logLevel": "Уровень логирования",
    "settings.dns.remote": "Внешний DNS (DoH)",
    "settings.dns.local": "Локальный DNS",
    "settings.dns.local.placeholder": "пусто — системный резолвер",
    "settings.tunMtu": "MTU TUN",
    "settings.clashPort": "Порт Clash API",
    "settings.ipv6": "IPv6",
    "settings.ipv6.hint": "Передавать IPv6 внутри туннеля и разрешать AAAA-записи",
    "settings.dnsSplit": "Раздельный DNS",
    "settings.dnsSplit.hint": "Разрешать прямые домены через локальный резолвер",
    "settings.killSwitch": "Блокировка при обрыве (kill switch)",
    "settings.killSwitch.hint":
      "По умолчанию для новых подключений; правила nftables предотвращают утечки",
    "settings.saving": "Сохранение…",
    "settings.save": "Сохранить",
    "settings.saved": "Сохранено",

    // Журнал
    "logs.title": "Журнал",
    "logs.subtitle": "События туннеля и sing-box",
    "logs.soon": "Живые логи появятся в следующей версии",
    "logs.refresh": "Обновить",
    "logs.auto": "Автообновление",
    "logs.count": "строк: {count}",
    "logs.filter.aria": "Фильтр по уровню",
    "logs.filter.all": "Все",
    "logs.filter.info": "INFO",
    "logs.filter.warn": "WARN",
    "logs.filter.error": "ERROR",
    "logs.loading": "Читаю журнал…",
    "logs.empty.title": "Записей нет",
    "logs.empty.text": "Демон пока ничего не записал. Подключитесь, чтобы увидеть события.",

  },
  en: {},
};

const warned = new Set<string>();

/** Translate `key`, substituting `{name}` placeholders from `vars`. */
export function t(key: string, vars?: Record<string, string | number>): string {
  const template = dictionaries[lang][key];
  if (template === undefined) {
    if (!warned.has(key)) {
      warned.add(key);
      console.warn(`[i18n] missing key: ${key}`);
    }
    return key;
  }
  if (!vars) return template;

  let text = template;
  for (const [name, value] of Object.entries(vars)) {
    text = text.split(`{${name}}`).join(String(value));
  }
  return text;
}

const STATE_KEYS: Record<string, string> = {
  disconnected: "state.disconnected",
  connecting: "state.connecting",
  connected: "state.connected",
  stopping: "state.stopping",
  error: "state.error",
};

/** Human-readable label for a tunnel state; unknown states pass through. */
export function stateLabel(state: string): string {
  const key = STATE_KEYS[state];
  return key ? t(key) : state;
}

const ACTION_KEYS: Record<string, string> = {
  proxy: "action.proxy",
  direct: "action.direct",
  block: "action.block",
};

/** Human-readable label for a rule action; unknown actions pass through. */
export function actionLabel(action: string): string {
  const key = ACTION_KEYS[action];
  return key ? t(key) : action;
}

const MATCH_TYPE_KEYS: Record<string, string> = {
  domain: "matchType.domain",
  suffix: "matchType.suffix",
  keyword: "matchType.keyword",
  regex: "matchType.regex",
  ip_cidr: "matchType.ip_cidr",
  port: "matchType.port",
  process: "matchType.process",
  rule_set: "matchType.rule_set",
};

/** Human-readable label for a rule match type; unknown types pass through. */
export function matchTypeLabel(matchType: string): string {
  const key = MATCH_TYPE_KEYS[matchType];
  return key ? t(key) : matchType;
}

/** Compact label for chips and tables. */
export function matchTypeShort(matchType: string): string {
  const key = MATCH_TYPE_KEYS[matchType];
  return key ? t(key.replace("matchType.", "matchShort.")) : matchType;
}
