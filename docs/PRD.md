# melori — PRD (продуктовая спецификация)

**Статус:** УТВЕРЖДЁН владельцем 2026-12-16 [owner 2026-12-16 «Ok» — на пять решений по умолчанию, § 9 «Решения
владельца»]. Пункты § 9, помеченные «ждёт владельца», остаются открытыми. · **Автор:** агент (Claude Code) по README,
спекам и коду.

**Как читать пометки.** Каждое утверждение помечено одной из трёх меток:

- **[код]** — есть в коде, рядом путь;
- **[спек]** — записано в спеке (решение владельца или согласованный дизайн), рядом путь спека;
- **[агент]** — предложение агента, ждёт решения владельца.

Спеки и планы лежат в `docs/superpowers/` — этот каталог в `.gitignore` («kept local, not published»), поэтому ссылки на
них открываются только в локальном рабочем дереве, не на GitHub. Беклог melori ведётся в `BACKLOG.md`
в корне репо (строки melori перенесены туда из NAUTILUS `BACKLOG.md` 2026-12-16).

## 1. Проблема и зачем

- Практик на консультации 1:1 по видеосвязи одновременно ведёт разговор, держит в голове историю клиента и потом
  пишет заметку. Перед встречей прошлую сессию вспоминают по памяти; найти, где клиент говорил о теме, можно только
  открывая сессии по одной. [спек: `docs/superpowers/specs/2026-09-29-melori-client-memory-design.md` §1]
- Во время встречи негде быстро свериться со сказанным, не видно, идёт ли звук, забытая запись пишет тишину.
  [спек: `docs/superpowers/specs/2026-09-30-melori-meeting-tools-design.md` §1]
- Готовые аналоги (Granola, Cluely, Read.ai) — облачные; melori делается как их аналог «с расширенным функционалом в
  режиме real time», но локальный и только с согласия клиента. [спек: `docs/superpowers/specs/2026-09-27-melori-skeleton-design.md` §1]
- Формулировка продукта (README): «a local-first copilot for one-to-one consultation work — coaching, counselling, and
  other practitioner sessions held over video calls». [код: `README.md`]

## 2. Пользователи и их задачи

| Кто | Основание | Задачи |
|---|---|---|
| Владелец как практик (консультации 1:1) | «Личный инструмент владельца на его машинах» [спек: skeleton §1] | вести встречу, получить заметку, вспомнить клиента, импортировать архив прошлых сессий [спек: `…/2026-09-30-melori-archive-import-design.md` §1] |
| Другие практики (коучи, консультанты), которые разворачивают melori у себя | аудитория «A + open source», код под MIT [спек: skeleton §1]; встроенное чтение `.docx` — «для остальных пользователей открытого приложения» [спек: archive-import §1a] | то же, на своей машине и со своей моделью |
| Клиент практика — **не пользователь интерфейса** | клиентской поверхности нет; письмо клиенту — только черновик в почтовом клиенте практика [код: `engine/melori_engine/practice/email.py`; README] | подписывает согласие, получает письмо от практика, может отозвать согласие и потребовать удаления [код: `engine/melori_engine/consent_template.py`] |

Пробелы (см. § 9): какие именно практики (коучи / психологи / психотерапевты с лицензией, США / РФ / другое) —
целевой сегмент для открытой версии, в источниках не определено; намёк на HIPAA-практиков есть только в спеке места
хранения и в строке NAUTILUS BACKLOG «Score your stack» (intake NAUTILUS#396).

## 3. Цели, не-цели, анти-цели

### Цели

1. Встреча с клиентом: живой транскрипт обеих сторон звонка на устройстве. [код: `src-tauri/src/meeting/capture.rs`, `transcribe.rs`]
2. Заметка по шаблону (SOAP / DAP / GROW / свой) из транскрипта; каждая версия модели и правка практика хранится
   отдельно. [код: `engine/melori_engine/practice/notes.py`, `templates.py`; спек: `…/2026-09-28-melori-structured-sessions-design.md`]
3. Разбор сессии советом психологических линз (11 линз: CBT, RO-DBT, EMDR, гештальт, юнгианская, трансперсональная,
   эриксоновская, соматическая/травма, синергийная, символдрама, бодинамика). [код: `engine/melori_engine/council/specialists.py`]
4. Память о клиенте: «В прошлый раз», поиск словом и смыслом, чат по записям одного клиента со ссылками на сессии.
   [код: `engine/melori_engine/practice/recap.py`, `search.py`, `chat.py`, `index.py`; спек: client-memory]
5. Инструменты встречи: Ask по ходу встречи, огоньки «кто говорит», автостоп по тишине, 10 хоткеев, отметка момента.
   [код: `engine/melori_engine/practice/asks.py`, `src-tauri/src/meeting/`; спек: meeting-tools]
6. Вся история клиента в хронологии — импорт архива с исходной датой. [код: `engine/melori_engine/practice/importer.py`, `src-tauri/src/consult/import_media.rs`]
7. Данные клиента под контролем практика: согласие по видам, выбор места хранения, маскировка имён перед удалённой
   моделью. [код: `engine/melori_engine/practice/models.py`, `src-tauri/crates/melori-consult`, `engine/melori_engine/pseudonymize.py`]
8. Живое считывание видео (поведение и вектор эмоций 2–5 к/с) — **запланировано, не построено**: пакет
   `engine/melori_engine/vision/` пуст («Reserved: subproject 2»), вид согласия `video` уже есть. [спек: skeleton §2; код: `engine/melori_engine/vision/__init__.py`]

### Не-цели (сознательно вне объёма)

- Календарь, мобильные и веб-клиенты, многопользовательский режим. [спек: skeleton §7; structured-sessions §9]
- Поиск и чат по всем клиентам сразу; индексация встреч без клиента. [спек: client-memory §1]
- Ask во встрече без клиента; правка транскрипта; «Продолжить» прерванную сессию; адресная книга. [спек: meeting-tools §1, `…/2026-09-29-melori-session-page-design.md` §1]
- Шифрование транскриптов и заметок самим melori — «отдельное решение позже»; сейчас опора на шифрование диска ОС.
  [спек: skeleton §5, `…/2026-10-01-melori-name-maps-design.md` §8]
- Слияние двух наборов клиентов при смене папки. [спек: `…/2026-10-01-melori-data-location-design.md` §6]
- Групповые и рабочие звонки — только 1:1. [NAUTILUS `BACKLOG.md`, «Этап 2 — живое считывание», владелец 2026-09-27]

### Анти-цели (melori никогда не делает)

- Тайная запись: «It never records the other party covertly and never stores audio or video.» [код: `README.md`]
  «Невидимость» Cluely не копируется — клиент знает о считывании и согласился. [спек: skeleton §1]
- Хранение звука и видео: «Audio and video are never stored — only text, notes and numeric series.» [код: `README.md`]
- Аккаунт и телеметрия: «No account, no telemetry.» [код: `README.md`]
- Суфлёр реплик и «что сказать клиенту». [спек: meeting-tools §1, §2]
- Диагнозы: заметка описывает сказанное; фразы, похожие на диагноз, помечаются, текст не меняется. [код: `engine/melori_engine/practice/diagnosis.py`]
- Отправка почты самим приложением: «melori never sends mail itself.» [код: `README.md`]
- Замена практику (чатбот-терапевт). [спек: skeleton §1 — инструмент для консультаций практика; intake NAUTILUS#564 — «не брать»]

## 4. Функциональные требования

| # | Требование | Статус |
|---|---|---|
| F1 | Клиентская встреча стартует только для клиента с записанным согласием; отказ проверяет движок, не UI | [код: `engine/melori_engine/practice/store.py`; README] |
| F2 | Согласие по видам `transcript`, `video`, `council`, `retain`; проверка в точке использования | [код: `engine/melori_engine/practice/models.py`] |
| F3 | Версионированный текст согласия; подписанная копия — в карточке с SHA-256 | [код: `engine/melori_engine/consent_template.py`, `templates/consent-v1.md`] |
| F4 | Захват обеих сторон звонка (микрофон + системный звук), локальное распознавание, транскрипт «Я / Клиент» | [код: `src-tauri/src/meeting/` — наследие echo Meeting Copilot] |
| F5 | Сессия = каталог (`meta.json`, `transcript.jsonl`, `notes/NNN.json`, `runs/`, `email.json`, `session.md`); старые сессии мигрируют с `legacy.md` | [код: `engine/melori_engine/practice/sessions.py`, `migrate.py`] |
| F6 | Шаблоны заметок: встроенные SOAP/DAP/GROW + свои в Настройках, шаблон по умолчанию у клиента | [код: `engine/melori_engine/practice/templates.py`, `src/consult/templates.ts`] |
| F7 | Страница сессии: Заметки (правка, перегенерация, все версии), Транскрипт, Вопросы, Письмо | [код: `src/consult/session/`] |
| F8 | Чип «что видела модель»: что ушло в модель и ушло ли с компьютера; сам текст не показывается | [спек: session-page §4; код: `src/consult/session/`] |
| F9 | Черновик письма клиенту только из текущей заметки (без транскрипта и совета), открытие через `mailto:` | [код: `engine/melori_engine/practice/email.py`] |
| F10 | Совет линз под `council`, параллельно 4 по умолчанию, потолок 6 (`MELORI_COUNCIL_CONCURRENCY`), ответ на языке транскрипта | [код: `engine/melori_engine/api.py`, `council/language.py`] |
| F11 | «В прошлый раз» без модели + сводка модели по кнопке; поиск слова/смысл/оба (FTS5 по основам + эмбеддинги); чат только по записям клиента, «в записях этого нет» | [код: `engine/melori_engine/practice/recap.py`, `index.py`, `search.py`, `chat.py`] |
| F12 | Ask во время встречи: свободный вопрос и кнопки «последние 5 минут», «что я мог упустить», «к чему договорились»; только по транскрипту | [код: `engine/melori_engine/practice/asks.py`] |
| F13 | Огоньки «кто говорит», автостоп по тишине (5 мин по умолчанию, отсчёт 60 с), 10 действий встречи на хоткеях, отметка момента | [код: `src-tauri/src/meeting/`, `src-tauri/crates/melori-consult`] |
| F14 | Пометка «похоже на диагноз» у раздела заметки; текст не меняется | [код: `engine/melori_engine/practice/diagnosis.py`] |
| F15 | Импорт архива: `.docx`, `.md` с frontmatter md-pipeline, записи `.mp4 .webm .m4a .flac .mp3 .wav` (локальное распознавание, хранится только текст); дата по цепочке источников; дубли по SHA-256 | [код: `engine/melori_engine/practice/importer.py`, `src-tauri/src/consult/import_media.rs`] |
| F16 | Импортированные записи без разделения голосов — все реплики «Клиент»; диаризация отложена владельцем до 2027-01-15 | [NAUTILUS `BACKLOG.md`, «echo (апстрим): диаризация…»] |
| F17 | Выбор папки данных на первом запуске и в Настройках; проверка шифрования диска и облачной синхронизации с явным подтверждением; перенос с проверкой SHA-256 и откатом; журнал `storage-log.jsonl` без имён клиентов | [код: `src-tauri/crates/melori-consult` (`storage_move`), `engine/melori_engine/storage.py`, `diskcrypt.py`] |
| F18 | Шифрованная карта имён на клиента (`names.enc`), метки `⟦Клиент⟧`, `⟦Человек-N⟧` для удалённой модели, ответ — с настоящими именами в нужном падеже; ключ в хранилище ОС, экспорт под паролем | [код: `engine/melori_engine/practice/names.py`, `pseudonymize.py`, `src-tauri/src/consult/names_key.rs`] |
| F19 | Экспорт сессии в Markdown (синтез совета — по флажку) | [код: `engine/melori_engine/api.py` `export_session`]. В спеке каркаса — «markdown/PDF» [спек: skeleton §5]; PDF в коде не найден |
| F20 | Защита окна заметок от показа экрана (по умолчанию выкл.) | [код: `src-tauri/src/meeting/window.rs`] |
| F21 | Видео-считывание (UniFace/RetinaFace + DDAMFN), панель во время, график после | [спек: skeleton §2; NAUTILUS `BACKLOG.md` «Этап 2»] — не построено |
| F22 | Клиент видит свой график (видео-ряд) | [NAUTILUS `BACKLOG.md` «Этап 2», условие (5)] — не построено, клиентской поверхности нет |

## 5. Нефункциональные требования

### Приватность и согласие (формулировки README)

- «Everything runs on the practitioner's machine. Speech recognition is local; the engine listens only on loopback
  with a per-run token; language-model calls go only to an endpoint the practitioner configures (a local server by
  default), with a warning before session content leaves the machine.» [код: `README.md`; `engine/melori_engine/config.py` — по умолчанию `http://127.0.0.1:11434/v1`]
- «melori is meant for sessions where the client has given written consent.» [код: `README.md`]
- «Without `retain`, nothing about the session remains on disk after it ends.» [код: `README.md`]
- «Revoking consent stops the running meeting and blocks new sessions; deleting a client removes their folder
  entirely.» [код: `README.md`]
- Просроченное по `retain` удаляется при запуске, UI показывает, что удалено. [код: `engine/melori_engine/app.py` → `purge_expired`; `/api/purge-report`]
- «If the key or the map cannot be read, nothing is sent to a remote model.» [код: `README.md`; `engine/melori_engine/api.py` `_guard_llm` / `_guard_embed`]
- Честная граница маскировки: маскируются имена, совпавшие с картой; запрос к удалённой модели может содержать
  имена вне карты и другие идентификаторы. [NAUTILUS `docs/cheatsheets/56-melori.md`]
- Тексты сессий, запросы поиска и вопросы чата в логи не пишутся. [спек: client-memory §3, session-page §3]
- «This supports a practice's HIPAA safeguards; it does not by itself make a practice compliant.» [код: `README.md`]

### Данные

- Данные клиентов — никогда в репозитории; папка по умолчанию `%APPDATA%\melori` / `~/Library/Application
  Support/melori` / `~/.local/share/melori`, `MELORI_DATA_DIR` перекрывает. [код: `README.md`, `AGENTS.md`]
- Транскрипты и заметки на диске — открытым текстом под шифрованием диска ОС. [спек: name-maps §1]
- Вне сессий хранятся только тексты, заметки и числовые ряды. [код: `README.md`]

### Платформа

- Rust/Tauri 2 + React + локальный Python-движок (FastAPI) на loopback. [код: `AGENTS.md`]
- Windows, macOS, Linux; ключ карт: DPAPI / Keychain / файл `0600` на Linux (помечен в Настройках как слабое место).
  [код: `README.md`]
- Модели с официальным источником качаются по manifest и проверяются по контрольной сумме; без источника — только
  через зеркало, заданное пользователем. [код: `README.md`, `src-tauri/resources/models.json`]
- Интерфейс: все строки через i18next во всех локалях, ru и en — настоящий перевод; дизайн «журнал практика», цвета
  только из токенов, контраст по WCAG проверяется скриптом. [код: `DESIGN.md`, `scripts/check-contrast.mjs`]

## 6. Наследие форка и расхождение с echo-sovrn

- **Происхождение:** «melori is a fork of Echo, which is derived from Handy» (MIT, © CJ Pais). [код: `NOTICE`]
  Апстрим — приватный `echo-sovrn` (remote `upstream`); улучшения ASR и захвата приходят `git merge upstream/main`.
  [спек: skeleton §3]
- **Наследует:** ASR-движки, захват звука (микрофон + системный звук), Meeting Copilot (транскрипт me/others),
  загрузку и проверку моделей, зеркало моделей, настройки и хоткеи, голосовые крейты. [код: `src-tauri/crates/echo-*`, `src-tauri/src/meeting/`]
- **Правило форка:** ядро echo меняется только добавлением; своё — в `engine/`, `src-tauri/crates/melori-consult`,
  `src-tauri/src/consult`, `src/consult`. [код: `AGENTS.md`]
- **Расходится:**
  - модули echo (`dictate`, `assistant`, `vocal`, `language`, `clone`, `studio`) скрыты — в навигации один модуль
    `consult`; код не удалён [код: `src/shell/modules.ts`; спек: `…/2026-09-27-melori-journal-skin-design.md` §2];
  - дизайн «Warm Studio» заменён на «журнал практика» (Literata + IBM Plex, royal blue, радиус 0) [код: `DESIGN.md`];
  - добавлен Python-движок: клиенты, согласие, сессии, совет (вендоринг wellbeing `practice/` и психосовета один раз,
    без EMR, корпусов и графа владельца; улучшения совета из wellbeing сами не приходят) [спек: skeleton §3; код: `engine/melori_engine/council/specialists.py`, шапка файла];
  - лицензия — MIT на весь код; несвободные веса (DDAMFN/AffectNet, InsightFace, Supertonic) в репо не лежат.
    [код: `LICENSE`, `THIRD_PARTY.md`; спек: skeleton §3]

## 7. Метрики успеха

Продуктовых метрик (активация, удержание, число практиков, время на заметку) в источниках **нет** — вынесено в § 9.
Что есть:

- Приёмочные критерии каждого подпроекта (например, «сессия по DAP на local-floor», «0 фраз в логах», «повторный
  импорт отклоняется») — в разделах «Критерии успеха» и «Проверка» каждого спека. [спек: все 9]
- Инварианты, которые проверяются тестами: отказ без согласия с «достижимым близнецом», на диске пусто без `retain`,
  ни одного настоящего имени в запросе к удалённой модели. [код: `engine/tests/`, в т.ч. `test_names_sweep.py`]
- В NAUTILUS `INTENT.md` melori / echo-sovrn — строка 6 «Ближе всего к выручке», путь к деньгам «Продукт практикам»;
  цифра 30 дней там — активность в репо, не продуктовая метрика.

## 8. Ограничения

- Модель выбирает практик (любой OpenAI-совместимый адрес); провайдеров и ключей в коде нет. Лабораторное правило
  «LLM только через гейтвей» к выбору пользователя продукта не применяется, но применяется к дефолтам и коду лаборатории
  внутри продукта. [лабораторный `AGENTS.md`, правило 1 «Product boundary»; спек: skeleton §4]
- Публикация: открытый `origin/main` обновляется отдельной веткой `public` после предпубликационного аудита
  (`scripts/prepublish_audit.py`, fail-closed); внутренняя история `main` не публикуется. [код: `scripts/prepublish_audit.py`; NAUTILUS `docs/cheatsheets/56-melori.md`]
- Тесты app-крейта `echo` не стартуют на Windows (`STATUS_ENTRYPOINT_NOT_FOUND`) — тестируемая логика живёт в
  leaf-крейтах. [код: `AGENTS.md`]
- Живые проверки, меняющие настройки, — только в портативном режиме. [код: `AGENTS.md`]
- Лицензии весов: DDAMFN без лицензии, AffectNet non-commercial — видео-подпроект ограничен личным использованием,
  пока это не решено. [NAUTILUS `BACKLOG.md` «Эмоции — берём»]
- Известные дефекты: главное окно Tauri иногда не создаётся (`0x80070057`); CI публичной ветки красный (Windows-сборка
  `ort-sys`, Prettier); разбор Dependabot открыт. [NAUTILUS `BACKLOG.md`, строки melori]

## 9. Открытые вопросы и кандидаты в объём

### Решения владельца 2026-12-16 [owner 2026-12-16 «Ok» на варианты по умолчанию]

- **Сегмент (п. 4):** коучи и консультанты без лицензии терапевта; базовая планка регулирования — GDPR. Лицензированные
  терапевты и HIPAA — вне объёма до отдельного слова.
- **Метрики (п. 5):** собственная практика владельца — сессий в неделю через melori и время от конца сессии до готовой
  заметки; считаются вручную, телеметрии нет. Модель денег (п. 6) — открытый вопрос.
- **Видео (п. 7):** вне объёма продукта до отдельного слова владельца (лицензии весов — только личное использование).
- **Intake NAUTILUS#564 (пп. 1–3):** одобрены [owner 2026-12-16 «да все три»]; согласие для шкал — существующие `transcript` и `retain`, без нового вида [owner 2026-12-16 «3 без»].
- **Спеки (п. 10):** в репо публикуется только PRD; спеки остаются локальными, ссылки на них даются текстом.

### Из intake NAUTILUS#564 (TechCult «15 Best AI Mental Health Chatbots», `pattern-only`) — одобрено [owner 2026-12-16]

1. **Шкалы PHQ-9 / GAD-7, вводимые практиком, на карточке клиента** — **одобрено, в работе.** Практик вводит ответы или
   внешний балл на сессии (клиентского канала нет); балл и пороги с источником — числовой ряд в папке клиента под
   `retain`, подпись «скрининг, не диагноз», подсчёт локальный, ответы в модель не уходят. Опора: structured-sessions
   (карточка, шаблоны) и client-memory («что было в прошлый раз»). Вопросы: новый вид согласия или часть `transcript`;
   лицензии шкал — сверить. [агент; intake NAUTILUS#564]
2. **Обзор литературы по голосовым биомаркерам до любой фичи** — **сделано 2026-12-16: «пока нет»** (диагностический ряд не показывать; максимум — описательная просодия против своей базы клиента после своей валидации ru/en; отчёт локально в `docs/superpowers/research/`). Сначала валидность «голос →
   депрессия/тревога», наборы, размер эффекта, открытые модели без облака; выход — да/нет просодическому ряду рядом с
   видео-рядом. Без API вендоров; голос клиента — биометрия, нужен отдельный вид согласия (как `video`).
   Опора: skeleton, подпроект 1 «звук». [агент; intake NAUTILUS#564]
3. **Пометки риска рядом с пометками «похоже на диагноз»** — **сделано 2026-12-16** (`engine/melori_engine/practice/risk.py`; ложные срабатывания — замерить на архиве до выпуска). Словарь ru/en (суицидальные мысли,
   план, средство, вред другим, психотика), локально, без модели; строка «звучит риск: «…» — проверьте» у раздела,
   текст не меняется, 0 фраз в логах; решение и маршрут — за практиком, melori ничего не отправляет. Опора:
   meeting-tools §7. [агент; intake NAUTILUS#564]

Там же решено «не брать сейчас»: клиентский дневник-домашка и досессионный триаж (нет клиентского канала), стрики,
чатбот-терапевт. [intake NAUTILUS#564]

### Пробелы PRD (источники молчат) — ждут владельца

4. **Целевой сегмент открытой версии:** коучи, психологи, лицензированные терапевты; страна и регулирование (HIPAA,
   GDPR ст. 9, BIPA/CUBI, 152-ФЗ)? [агент]
5. **Метрики успеха:** что считать успехом — для владельца-практика (например, время до готовой заметки, доля
   сессий с заметкой) и для открытой версии (установки, практики в работе, выручка)? Телеметрии нет по анти-цели —
   метрики только ручные или добровольные. [агент]
6. **Модель денег:** INTENT ставит melori в «ближе к выручке» («Продукт практикам»), но ни цены, ни формы (лицензия,
   поддержка, услуга установки) в источниках нет. Строка «Score your stack» (intake NAUTILUS#396) — довод продаж
   без решения о публикации. [агент]
7. **Видео-подпроект (F21):** остаётся ли в объёме при лицензиях DDAMFN/AffectNet только для личного использования;
   порядок «точность на себе → согласие → клиенты». [спек: skeleton §2; NAUTILUS `BACKLOG.md`]
8. **Клиентская поверхность:** «клиент видит свой график» (BACKLOG) и экспорт «сессия для клиента» в PDF (skeleton §5)
   требуют канала к клиенту, которого в коде нет. Строить ли его? [агент]
9. **Шифрование на уровне приложения** транскриптов и заметок — отложено «на потом» без срока. [спек: skeleton §5]
10. **Каталог спеков вне git:** `docs/superpowers/` не публикуется — открытые пользователи видят PRD со ссылками на
    файлы, которых у них нет. Публиковать спеки, их выжимку или оставить как есть? [агент]

## 10. Ссылки

**Спеки и планы** (локально, `docs/superpowers/`; порядок подпроектов — skeleton §2):

| Подпроект | Спек | План |
|---|---|---|
| 0 Каркас | `specs/2026-09-27-melori-skeleton-design.md` | `plans/2026-09-27-melori-skeleton.md` |
| Шкурка «журнал практика» | `specs/2026-09-27-melori-journal-skin-design.md` | `plans/2026-09-27-melori-journal-skin.md` |
| A Структурированная сессия и шаблоны | `specs/2026-09-28-melori-structured-sessions-design.md` | `plans/2026-09-28-melori-structured-sessions.md` |
| B Страница сессии, чип, письмо | `specs/2026-09-29-melori-session-page-design.md` | `plans/2026-09-29-melori-session-page.md` |
| D Память клиента: поиск, чат, «в прошлый раз» | `specs/2026-09-29-melori-client-memory-design.md` | `plans/2026-09-29-melori-client-memory.md` |
| Импорт архива | `specs/2026-09-30-melori-archive-import-design.md` | `plans/2026-09-30-melori-archive-import.md` |
| C Инструменты встречи, пометки диагноза | `specs/2026-09-30-melori-meeting-tools-design.md` | `plans/2026-09-30-melori-meeting-tools.md` |
| Место хранения данных | `specs/2026-10-01-melori-data-location-design.md` | `plans/2026-10-01-melori-data-location.md` |
| Карты имён | `specs/2026-10-01-melori-name-maps-design.md` | `plans/2026-10-01-melori-name-maps.md` |

Базовая линия тестов форка — `plans/baseline-tests.md`.

**Репо:** `README.md`, `AGENTS.md`, `DESIGN.md`, `BUILD.md` (унаследован от echo, говорит «Echo»), `NOTICE`,
`THIRD_PARTY.md`, `design/mockups/`.

**Лаборатория:** NAUTILUS `BACKLOG.md` (строки melori и «Этап 2 — живое считывание»), NAUTILUS
`docs/cheatsheets/56-melori.md`, NAUTILUS `INTENT.md` §9 A п. 6, intake NAUTILUS#564 и NAUTILUS#396.
