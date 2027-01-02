error-custom-layout-invalid-request = запрос пользовательской раскладки недопустим
error-custom-layout-protocol-version = рабочий процесс пользовательской раскладки использует несовместимую версию протокола
error-custom-layout-js-exception = сбой сценария пользовательской раскладки
error-custom-layout-invalid-geometry = пользовательская раскладка вернула недопустимую геометрию окон
error-custom-layout-timeout = пользовательская раскладка превысила предел времени выполнения
error-custom-layout-unsupported-operation = операция пользовательской раскладки не поддерживается
error-custom-layout-internal = сбой рабочего процесса пользовательской раскладки
error-custom-layout-sandbox-unavailable = песочница операционной системы для пользовательской раскладки недоступна
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = не удалось загрузить скрипт пользовательской раскладки
log-warning-custom-layout-too-large = скрипт пользовательской раскладки превышает ограничение по размеру
log-warning-mcp-allowed-tool-unknown = настроенный разрешённый инструмент MCP неизвестен в этой сборке
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = геометрия окна пуста
# A script extends a native layout this build does not know.
error-layout-unknown-extension = неизвестное расширение встроенной раскладки { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = недопустимый идентификатор окна { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = раскладка { $layout } не предоставляет { $command }
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = поток вычисления раскладки аварийно завершился
ui-tab-agents = ИИ-агенты
ui-header-desc-agents = Позвольте Claude, Codex или другому агенту работать с вашими окнами. Вы решаете, что он видит и меняет.
ui-search-entry-agents = ИИ-агенты (MCP)
ui-preferences-mcp-enabled-help = Подключаться могут только программы, которые вы открываете на этом компьютере.
ui-search-synonym-mcp = ИИ агенты MCP ассистент
ui-mcp-permission-title = Разрешение
ui-mcp-connect-title = Подключить агента
ui-mcp-command-copied = Текст скопирован.
ui-button-mcp-copy = Копировать
ui-mcp-activity-title = Действия агентов
ui-mcp-activity-undo-title = Последнее изменение раскладки
ui-mcp-connect-format-cli = Команда CLI
ui-mcp-connect-format-json = Конфигурация mcpServers JSON
ui-mcp-connect-format-label = Формат подключения
# Pro page
ui-tab-activate = Активировать
ui-header-desc-pro = Ваш лицензионный ключ и функции, которые он открывает.
error-license-malformed = Этот лицензионный ключ имеет недопустимый формат.
error-license-unknown-key-id = Этот лицензионный ключ подписан ключом, которого эта версия не знает. Обновите Tessera и повторите попытку.
error-license-bad-signature = Подпись этого лицензионного ключа недействительна.
error-license-unsupported-version = Этот лицензионный ключ использует формат, который эта версия не поддерживает. Обновите Tessera и повторите попытку.
error-license-id-not-allowed = Этот лицензионный ключ больше не принимается.
error-license-no-pro-entitlement = Этот лицензионный ключ не включает Tessera Pro.
error-license-too-large = Этот лицензионный ключ слишком длинный.
error-license-file-unreadable = Файл лицензии { $path } не читается или не содержит действительного ключа. Он не изменён.
error-license-file-write = Не удалось записать файл лицензии { $path }.
error-license-removed-meanwhile = Лицензия была удалена с этого компьютера во время активации, поэтому ключ не сохранён. Чтобы использовать Pro, активируйте ключ снова.
error-license-backup-exists = Не удалось отложить файл лицензии { $path }, потому что его резервная копия уже существует. Повторите попытку чуть позже.
cli-license-status = Tessera Pro: { $status ->
        [licensed] активна
       *[free] не активна
    } (файл лицензии { $path })
cli-license-mismatch = Предупреждение: эта команда читает { $path } и видит, что Tessera Pro { $status ->
        [licensed] активна
       *[free] не активна
    }, в отличие от запущенного Tessera. Возможно, они используют разные папки состояния.
# Pro page.
ui-pro-about-license-summary = На эту программу распространяется лицензионное соглашение Tessera с конечным пользователем. Её ядро — свободное программное обеспечение под лицензией GNU General Public License версии 3 или более поздней. Для сторонних компонентов действуют их собственные лицензии. Программа предоставляется «как есть», без каких-либо гарантий.
ui-pro-heading = Tessera Pro
ui-pro-description = Индивидуальная лицензия. Оплата один раз, без подписки.
ui-pro-features-heading = Что открывает Pro
ui-pro-feature-custom-layouts = Пользовательские раскладки на JavaScript
ui-pro-feature-mcp = MCP-сервер для ИИ-агентов
ui-pro-feature-presets = Именованные пресеты раскладок
ui-pro-feature-custom-layouts-detail = Пишите свои правила размещения окон.
ui-pro-feature-mcp-detail = Управляйте Tessera совместимыми агентами и инструментами.
ui-pro-feature-presets-detail = Сохраняйте сочетания раскладок, чтобы использовать их снова.
ui-pro-feature-context-profiles-detail = Переключайте настройки по контексту работы.
ui-pro-feature-sync-detail = Одинаковые настройки на всех ваших компьютерах через вашу папку.
ui-pro-feature-window-sessions-detail = Сохраните всё, что открыто, и место каждого окна, чтобы позже открыть всё снова.
ui-pro-license-heading = Ваша лицензия
ui-pro-status-free = Бесплатно: функции Pro заблокированы.
ui-pro-status-licensed = Лицензия выдана: { $name }
ui-pro-status-licensed-generic = Лицензировано
ui-pro-key-activate = Активировать
ui-pro-remove-confirm = Удалить лицензию с этого компьютера
ui-pro-remove-effect = Страницы Pro исчезнут, а их функции остановятся. Данные не удаляются.
ui-pro-buy = Купить Pro
ui-pro-recover = Восстановить ключ
cli-profile-list-empty = В конфигурации не задано ни одного профиля.
cli-profile-status-active = Активный профиль: { $name }
cli-profile-status-none = Ни один профиль не активен: действует базовая конфигурация.
cli-profile-status-manual = Выбран вручную. Выполните «tessera profile auto», чтобы снова выбирали условия.
cli-profile-status-automatic = Выбран автоматически по условиям профилей.
cli-profile-used = Профиль { $name } используется, пока вы не выполните «tessera profile auto».
cli-profile-auto = Активный профиль снова выбирают условия профилей.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = Профили
ui-header-desc-profiles = Профиль меняет часть настроек, пока выполняются его условия. Затем возвращается базовая конфигурация.
ui-profiles-heading = Профили контекста
ui-profiles-order-hint = В автоматическом режиме действует первый профиль, у которого выполнены все условия. Кнопки перемещения меняют порядок.
ui-profiles-use-now = Использовать сейчас
ui-profiles-active = Активный профиль: { $name }
ui-profiles-default = Нет активного профиля: действует базовая конфигурация.
ui-profiles-invalid = Недействителен: { $reason }
ui-profiles-in-use = Используется
ui-profiles-changes = Меняет { $changes }
ui-profiles-set = { $name }: { $value }
ui-profiles-reason = { $reason ->
        [manual] Выбран вами. Действует, пока вы не вернётесь к автоматическому режиму.
        [matched] Это первый в списке профиль, у которого сейчас выполнены все условия.
        [settling] Другой профиль применится, когда условия станут стабильными.
        [held] Другой профиль ждёт, пока активное приложение не устоится.
       *[none] Ни у одного профиля не выполнены все условия.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] Подключённые мониторы
        [time] Местное время
        [focused-app] Активное приложение
       *[network] Сеть
    } здесь прочитать нельзя, поэтому условия на это не выполняются.
ui-pro-feature-context-profiles = Профили контекста
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = Синхронизация: выключена
cli-sync-folder = Синхронизация: включена, через { $folder }
cli-sync-machine = Этот компьютер: { $label } ({ $machine })
cli-sync-last-export = Последний экспорт: { $when }
cli-sync-last-import = Последний импорт: { $when }
cli-sync-never = никогда
cli-sync-ago = { $seconds } с назад
cli-sync-machines = Замеченные компьютеры: { $machines }
cli-sync-waiting = Ожидание клиента синхронизации: { $machines }
cli-sync-conflict = Конфликт в { $key }: на этом компьютере { $local }, на { $label } { $remote }
cli-sync-absent = (нет)
cli-sync-last-error = Последняя ошибка: { $error }
ui-tab-sync = Синхронизация
ui-header-desc-sync = Одинаковые настройки на всех компьютерах через общую папку.
ui-sync-heading = Синхронизация между компьютерами
ui-sync-description = Используйте общие настройки в macOS, Windows и Linux через свою папку.
ui-sync-folder-unset = Папка не выбрана
ui-sync-disable = Отключить
ui-sync-status-idle = Всё актуально
ui-sync-status-waiting-client = Ожидание клиента синхронизации: { $machines }
ui-sync-take-local = Оставить это значение
ui-sync-take-remote = Взять с { $label }
ui-sync-restored = Эти файлы или папки отсутствовали, поэтому Tessera вернула то, что синхронизировала в последний раз.
ui-sync-conflict-notice = Ничего не потеряно. До вашего выбора каждый компьютер сохраняет своё значение. Остальные изменения с обоих компьютеров уже применены.
ui-sync-privacy-note = Папка хранит настройки в незашифрованных текстовых файлах. Сохранённые сеансы называют используемые приложения.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = Сеансы окон
ui-header-desc-window-sessions = Сохраните открытые приложения и положение каждого окна, чтобы восстановить их позже.
ui-window-sessions-heading = Сохранить текущий сеанс
ui-window-sessions-name = Имя
ui-window-sessions-name-help = Строчные буквы, цифры и дефисы.
ui-window-sessions-launch-missing-help = При восстановлении запускает установленные приложения, которые не открыты.
ui-window-sessions-saved-heading = Сохранённые сеансы
ui-window-sessions-empty = Нет сохранённых сеансов
ui-window-sessions-misnamed = Файлы не показаны в списке: { $files }. Имя сеанса может содержать только строчные буквы от a до z, цифры и дефисы, не более 64 символов.
ui-window-sessions-delete-confirm = Сеанс «{ $name }» будет удалён. Приложения и окна не изменятся.
ui-window-sessions-entries = { $count ->
    [one] { $count } окно
    [few] { $count } окна
    [many] { $count } окон
   *[other] { $count } окна
}
ui-window-sessions-saved-at = { $entries } · сохранён { $date }
ui-window-sessions-report = Последнее восстановление: { $name }
ui-window-sessions-outcome-placed = Размещено
ui-window-sessions-outcome-already-placed = Уже на месте
ui-window-sessions-outcome-launched = Запущено и размещено
ui-window-sessions-outcome-not-launchable = Не найдено для запуска
ui-window-sessions-outcome-not-running = Не запущено
ui-window-sessions-outcome-unmanaged = Это не окно приложения; пропущено
ui-window-sessions-outcome-timed-out = Не появилось вовремя
ui-window-sessions-outcome-output-missing = Монитор отсутствует; размещено на основном мониторе
ui-window-sessions-outcome-workspace-unsupported = Рабочее пространство не поддерживается в этой системе или на этом дисплее
ui-window-sessions-outcome-failed = Не удалось разместить
ui-tray-restore-session = Восстановить сеанс
cli-session-list-empty = Сохранённых сеансов окон нет.
error-lease-pending = Этот лицензионный ключ нужно активировать онлайн на этом компьютере.
error-lease-too-large = Аренда места слишком длинная.
error-lease-malformed = Аренда места имеет недопустимый формат. Активируйте ключ снова.
error-lease-unknown-key-id = Аренда места подписана ключом, который неизвестен этой версии. Обновите Tessera.
error-lease-bad-signature = У аренды места недействительная подпись. Активируйте ключ снова.
error-lease-unsupported-version = Аренда места использует формат, который эта версия не поддерживает. Обновите Tessera.
error-lease-seat-mismatch = Аренда места принадлежит другому компьютеру или месту. Активируйте ключ снова.
error-lease-lifetime-too-long = Аренда места действует дольше допустимого. Активируйте ключ снова.
error-lease-future-issued = Аренда места выдана в будущем. Проверьте системные часы.
error-lease-expired = Срок аренды места истёк. Подключитесь к интернету, чтобы Tessera могла её продлить.
error-lease-clock-rollback = Системные часы отстают от последнего доверенного времени. Исправьте часы. Если они уже идут верно, подключитесь к интернету, чтобы пользоваться Tessera Pro.
error-seat-damaged = Запись об установке повреждена. Активируйте ключ ещё раз.
error-seat-confirm = Активировать ключ повторно, даже если это может занять ещё одно из 3 мест лицензии?
ui-pro-install-yes = Да
error-seat-store-locked = Системное хранилище учётных данных заблокировано. Разблокируйте его и повторите попытку.
error-seat-store-waiting = Ожидание системного хранилища учётных данных. Ответьте на запрос доступа, если он появится.
error-seat-store-denied = Не удалось получить доступ к системному хранилищу учётных данных. Проверьте настройки доступа и повторите попытку.
error-seat-issuer-unreachable = Служба активации недоступна. Проверьте подключение к интернету и повторите попытку.
error-seat-issuer-uncertain = Служба активации не ответила вовремя. Повторите попытку: тот же запрос будет продолжен.
error-seat-issuer-unavailable = Служба активации временно недоступна. Повторите попытку позже.
error-seat-invalid-key = Служба активации не знает этот лицензионный ключ.
error-seat-update-required = Эта версия Tessera больше не может продлевать своё место. Обновите Tessera.
error-seat-rate-limited = Слишком много запросов на активацию. Повторите попытку через несколько минут.
error-seat-license-inactive = Эта лицензия больше не активна.
error-seat-exists = Этот компьютер уже занимает место для этого ключа, но его локальные учётные данные отсутствуют. Место освободится, когда закончится аренда; повторите попытку тогда или воспользуйтесь страницей восстановления.
error-seat-limit-reached = Все 3 места этой лицензии заняты. Деактивируйте Tessera на другом компьютере и повторите попытку, когда закончится его аренда, не раньше { $time }.
error-seat-cloned = Это место было скопировано на другой компьютер, поэтому оно приостановлено. Активируйте ключ снова на этом компьютере.
error-seat-inactive = Место этого компьютера освобождено. Активируйте ключ снова, чтобы пользоваться Tessera Pro здесь.
ui-pro-activation-note = Активация выполняется онлайн и занимает одно из 3 мест лицензии. Tessera продлевает место каждые 7 дней и работает офлайн.
ui-pro-license-waiting = Ожидание системного хранилища учётных данных или службы активации. Система может попросить вас разблокировать хранилище. Tessera продолжает упорядочивать окна.
ui-pro-lease-until = Аренда места действует до { $time }
ui-pro-deactivate-confirm = Освободить место этого компьютера
ui-pro-data-retained = Вы уже использовали Pro на этом компьютере? Ваши сеансы, профили, пользовательские раскладки и пресеты по-прежнему сохранены и снова станут доступны после активации.
ui-pro-remove-note = Удаление ключа работает офлайн и не освобождает место; сначала деактивируйте компьютер, чтобы место досталось другому.
cli-license-lease = Аренда места действует до { $time }

ui-mcp-tool-description-get-tiling-state = Текущая раскладка, пропорция и число главных окон, состояние мозаики.
ui-mcp-tool-description-list-windows = Управляемые окна и их расположение; заголовки не раскрываются.
ui-mcp-tool-description-list-workspaces = Рабочие пространства, известные серверу.
ui-mcp-tool-description-list-outputs = Подключённые экраны с идентификаторами и геометрией.
ui-mcp-tool-description-get-active-window = Окно в фокусе, если оно есть.
ui-mcp-tool-description-get-capabilities = Что запущенный сервер может наблюдать и изменять.
ui-mcp-tool-description-get-reconciliation = Совпадают ли наблюдаемые рамки окон с запрошенными позициями.
ui-mcp-tool-description-select-layout = Выбрать раскладку по ключу.
ui-mcp-tool-description-select-custom-layout = Выбрать пользовательскую раскладку по ключу.
ui-mcp-tool-description-cycle-layout = Переключить на следующую или предыдущую настроенную раскладку.
ui-mcp-tool-description-set-main-ratio = Задать пропорцию главной области.
ui-mcp-tool-description-adjust-main-pane = Увеличить или уменьшить главную область на заданный шаг.
ui-mcp-tool-description-focus-direction = Перевести фокус на соседнее окно в заданном направлении.
ui-mcp-tool-description-swap-direction = Поменять окно в фокусе с соседним в заданном направлении.
ui-mcp-tool-description-focus-main = Перевести фокус на главную область.
ui-mcp-tool-description-swap-main = Поменять окно в фокусе с главной областью или вернуть обратно.
ui-mcp-tool-description-swap-windows = Поменять местами два окна по идентификаторам. Два окна в мозаике на разных экранах меняются и экранами.
ui-mcp-tool-description-move-window-to-output = Переместить окно на другой экран.
ui-mcp-tool-description-throw-focused-to-workspace = Переместить окно в фокусе в рабочее пространство.
ui-mcp-tool-description-set-tiling = Включить или выключить мозаику.
ui-mcp-tool-description-focus-window = Перевести фокус на окно по идентификатору.
ui-mcp-tool-description-set-window-floating = Задать плавающий режим окна.
ui-mcp-tool-description-set-window-sticky = Показывать окно во всех рабочих пространствах.
ui-mcp-tool-description-move-window-to-workspace = Переместить окно в рабочее пространство.
ui-mcp-tool-description-restore-last-arrangement = Восстановить расположение до предыдущего изменения агента.
ui-mcp-tool-description-assign-scratchpad = Назначить окно в фокусе плавающим временным окном.
ui-mcp-tool-description-toggle-scratchpad = Показать или скрыть назначенное временное окно.
ui-mcp-tool-description-toggle-zoom-focused = Развернуть или восстановить окно в мозаике, находящееся в фокусе.
ui-mcp-tool-description-focus-previous-window = Перевести фокус на предыдущее окно.
ui-mcp-tool-description-select-previous-workspace = Вернуться в предыдущее активное рабочее пространство.
ui-mcp-tool-description-toggle-presentation-mode = Переключить режим презентации: отключить HUD, скрыть временное окно, включить умные промежутки.
ui-mcp-tool-description-list-presets = Показать сохранённые пресеты раскладок.
ui-mcp-tool-description-save-preset = Сохранить текущее расположение как именованный пресет.
ui-mcp-tool-description-apply-preset = Применить сохранённый пресет к активному рабочему пространству.
ui-mcp-tool-description-equalize-splits = Сбросить пропорции областей и разделений на равные значения.
ui-mcp-tool-description-flip-bsp-split = Перевернуть ориентацию разделения BSP в фокусе.
ui-mcp-tool-description-set-main-pane-count = Задать число окон главной области.
ui-mcp-tool-description-focus-same-app = Перевести фокус на следующее или предыдущее окно того же приложения.
ui-mcp-tool-description-save-focused-window-rule = Сохранить правило плавающего режима или мозаики для окна в фокусе.
ui-mcp-tool-description-apply-batch = Атомарно применить до 8 команд, изменяющих состояние.
ui-mcp-tool-description-session-rules = Правила плавающих окон и рабочих столов; шаблоны заголовков окон скрыты.
ui-mcp-tool-description-config-current = Действующие настройки.
ui-profiles-automatic = Выбирать профиль автоматически
ui-sync-folder = Папка
ui-sync-now = Синхронизировать сейчас
ui-sync-conflicts = Изменено на обоих компьютерах
ui-pro-feature-window-sessions = Сеансы окон
# The usage lines `tessera --help` lists for each subcommand of the official build. They are command syntax, the same in every language.
cli-help-license =
    license activate <file>|-
    license status|deactivate|remove
cli-help-layout =
    layout new <slug>
    layout check|watch <file>
cli-help-mcp = mcp
cli-help-profile = profile list|status|use <name>|auto
cli-help-session =
    session list|show <name>
    session save|restore|delete <name>
    session rename <old> <new>
cli-help-sync =
    sync status|disable|now
    sync set-folder <path>
    sync resolve <key> --take local|remote
ui-sync-change = Сменить папку…
ui-sync-start = Для начала выберите папку, которую уже копирует облачный сервис.
ui-sync-saved = Последнее сохранение { $date }
ui-sync-update-other = Обновите Tessera на том компьютере. До обновления данные не передаются и не теряются.
ui-sync-retire = Больше не используете тот компьютер? Удалите из { $path } папку, имя которой начинается с { $id }.
ui-sync-newer = Использует более новую версию Tessera
ui-sync-received = Последнее изменение получено { $minutes } мин назад
ui-sync-unreachable = Tessera не находит папку
ui-sync-missing-detail = Настройки действуют и будут синхронизированы, когда папка появится.
ui-sync-retry = Найти снова
ui-sync-out-of-reach = Недоступна
ui-sync-wait-folder = Ожидание папки
ui-sync-update-here = Обновите Tessera на этом компьютере. До обновления данные не передаются и не теряются.
ui-sync-wait-update = Ожидание обновления других компьютеров
ui-sync-computers = Компьютеры
ui-sync-alone = Выберите ту же папку на другом компьютере с Tessera Pro.
ui-sync-gap = Расстояние между окнами
ui-sync-layouts = Раскладки и их порядок
ui-sync-cycle = Ваш цикл раскладок
ui-sync-this = Этот компьютер · { $status }
ui-sync-choice = Выберите значения настроек, изменённых на обоих компьютерах
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = Базовое сочетание 1 использует нужную клавишу в каждой системе:
ui-sync-monitors-note = Какие мониторы используются и какая у каждого раскладка
ui-sync-edges-note = Расстояние для этого компьютера и каждого монитора
ui-sync-style-note = У каждой системы свой стиль
ui-sync-tiling-note = Включение или отключение здесь не влияет на другие компьютеры
ui-sync-unknown = Неизвестная раскладка
ui-sync-unknown-id = Неизвестная раскладка ({ $id })
ui-sync-empty-cycle = Нет раскладок
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = Других компьютеров пока нет
ui-sync-here = Здесь: { $value }
ui-sync-there = { $label }: { $value }
ui-sync-removed = Символы, которые нельзя показать, здесь пропущены. В сохранённом значении они остаются.
ui-sync-shared = На всех компьютерах
ui-sync-rules = Правила окон
ui-sync-shortcuts = Сочетания клавиш
ui-sync-sessions = Сеансы окон и профили контекста
ui-sync-local = Только на этом компьютере
ui-sync-monitors = Мониторы
ui-sync-edges = Отступ от краёв экрана
ui-sync-style = Стиль настроек
ui-sync-tiling = Упорядочивание окон
ui-sync-paths = Пути к папкам и файлам
ui-sync-permissions = Ключ лицензии и разрешения агентов
ui-mcp-action-apply-batch = Объединить изменения
ui-mcp-action-list-windows = Просмотр окон, без их заголовков
ui-mcp-action-get-active-window = Просмотр активного окна
ui-mcp-action-focus-window = Выбрать окно
ui-mcp-action-focus-direction = Выбрать соседнее окно
ui-mcp-action-focus-main = Выбрать главную область
ui-mcp-action-focus-previous-window = Вернуться к предыдущему окну
ui-mcp-action-focus-same-app = Выбрать другое окно приложения
ui-mcp-action-swap-direction = Поменять с соседним окном
ui-mcp-action-swap-main = Поменять с главной областью
ui-mcp-action-swap-windows = Поменять два окна местами
ui-mcp-action-set-window-floating = Сделать окно плавающим или уложить
ui-mcp-action-set-window-sticky = Закрепить на всех столах
ui-mcp-action-toggle-zoom-focused = Увеличить активное окно
ui-mcp-action-assign-scratchpad = Убрать окно в ящик
ui-mcp-action-toggle-scratchpad = Показать или скрыть ящик
ui-mcp-action-get-tiling-state = Просмотр текущей раскладки
ui-mcp-action-list-presets = Просмотр шаблонов
ui-mcp-action-get-reconciliation = Проверить позиции
ui-mcp-action-select-layout = Выбрать раскладку
ui-mcp-action-select-custom-layout = Выбрать свою раскладку
ui-mcp-action-cycle-layout = Сменить раскладку
ui-mcp-action-apply-preset = Применить шаблон
ui-mcp-action-set-main-ratio = Задать размер главной области
ui-mcp-action-adjust-main-pane = Изменить главную область
ui-mcp-action-set-main-pane-count = Задать число главных окон
ui-mcp-action-equalize-splits = Выровнять размеры
ui-mcp-action-flip-bsp-split = Повернуть разделитель
ui-mcp-action-restore-last-arrangement = Отменить последнее изменение агента
ui-mcp-action-list-workspaces = Просмотр рабочих столов
ui-mcp-action-list-outputs = Просмотр мониторов
ui-mcp-action-move-window-to-output = Переместить на другой монитор
ui-mcp-action-move-window-to-workspace = Переместить на другой стол
ui-mcp-action-throw-focused-to-workspace = Отправить активное окно на другой стол
ui-mcp-action-select-previous-workspace = Вернуться к предыдущему столу
ui-mcp-action-session-rules = Просмотр правил
ui-mcp-action-config-current = Просмотр настроек
ui-mcp-action-get-capabilities = Просмотр возможностей системы
ui-mcp-action-save-focused-window-rule = Создать правило для окна
ui-mcp-action-save-preset = Сохранить расположение
ui-mcp-action-set-tiling = Включить или выключить укладку
ui-mcp-action-toggle-presentation-mode = Режим презентации
ui-mcp-subject-windows = Окна
ui-mcp-subject-layouts = Раскладки
ui-mcp-subject-places = Рабочие столы и мониторы
ui-mcp-subject-settings = Настройки Tessera
ui-mcp-subject-monitors = Мониторы
ui-mcp-level-none = Нет
ui-mcp-level-see = Просмотр
ui-mcp-level-change = Изменение
ui-mcp-tools-title = Что может делать агент
ui-mcp-enabled-off = Выключено: ни один агент не может подключиться к Tessera.
ui-mcp-all-see = Агент видит эти разделы и ничего не меняет.
ui-mcp-all-see-off = После включения агент увидит эти разделы, но ничего не изменит.
ui-mcp-change-subject = Агент видит и меняет: { $subject }.
ui-mcp-change-off = После включения агент сможет видеть и менять: { $subject }.
ui-mcp-see-subject = Агент может только просматривать: { $subject }.
ui-mcp-see-off = После включения агент сможет только просматривать: { $subject }.
ui-mcp-only-see = Только просмотр: { $subject }.
ui-mcp-no-subject = Нет доступа: { $subject }.
ui-mcp-exceptions = С исключениями: { $subject }.
ui-mcp-partial = Доступна часть действий: { $count } из { $total }.
ui-mcp-word-windows = окна
ui-mcp-windows-none = Не видит ваши окна.
ui-mcp-windows-see = Видит открытые окна без заголовков.
ui-mcp-windows-change = Видит окна, переводит фокус, меняет окна местами, увеличивает и убирает их.
ui-mcp-word-layouts = раскладки
ui-mcp-layouts-none = Не видит текущую раскладку.
ui-mcp-layouts-see = Видит текущую раскладку и готовые наборы.
ui-mcp-layouts-change = Видит и переключает раскладку, меняет размеры.
ui-mcp-word-places = рабочие столы и мониторы
ui-mcp-places-none = Не видит рабочие столы и мониторы.
ui-mcp-places-see = Видит, какие из них доступны.
ui-mcp-places-change = Видит их и перемещает окна между ними.
ui-mcp-word-settings = настройки
ui-mcp-settings-none = Не видит ваши настройки.
ui-mcp-settings-see = Видит ваши правила и настройки.
ui-mcp-settings-change = Видит их, создаёт постоянные правила и наборы, приостанавливает размещение окон.
ui-mcp-word-monitors = мониторы
ui-mcp-monitors-none = Не видит ваши мониторы.
ui-mcp-monitors-change = Видит их и перемещает окна между мониторами.
ui-mcp-keep-one = Оставьте одно разрешение. Для полного запрета используйте переключатель вверху.
ui-mcp-batch-help = До 8 разрешённых изменений, кроме своих раскладок и отмены.
ui-mcp-unknown-title = Неизвестные имена
ui-mcp-no-access = Нет доступа
ui-mcp-remove = Удалить
ui-mcp-undo = Отменить
ui-mcp-undone = Отменено
ui-mcp-retry = Повторить
ui-mcp-choose = Выберите агента и скопируйте текст.
ui-mcp-connect-button = Подключить агента…
ui-mcp-which = Какой агент вы используете?
ui-mcp-other = Другой агент
ui-mcp-terminal = Выполните в терминале.
ui-mcp-open-claude = Откройте новый сеанс Claude Code.
ui-mcp-open-codex = Откройте новый сеанс Codex.
ui-mcp-file = В настройках Claude откройте раздел разработчика и редактор конфигурации. Добавьте текст в файл.
ui-mcp-open-desktop = Полностью закройте Claude и откройте снова.
ui-mcp-server = Вставьте в настройки сервера MCP агента.
ui-mcp-restart = Перезапустите агента.
ui-mcp-keep-others = Если mcpServers уже есть, добавьте только «tessera» и сохраните остальные записи.
ui-mcp-path-refused = Tessera находится в папке, в пути которой есть один из этих знаков: $ ` % “ ” „. Терминалы Windows изменяют их, поэтому команды для копирования нет. Переместите Tessera в папку без этих знаков.
ui-mcp-check = Для проверки подключения выполните
ui-mcp-active = Активно

ui-mcp-none-connected = Нет подключённых агентов
ui-mcp-connected = На связи: { $names }
ui-mcp-away = { $name } не на связи. Последний запрос { $time }. Подключится при следующем обращении.
ui-mcp-reported = Каждый агент сам сообщает своё имя.
ui-mcp-another = Подключить ещё…
ui-mcp-unnamed = Агент без имени
ui-mcp-now = только что
ui-mcp-minutes = { $count ->
    [one] { $count } минуту назад
    [few] { $count } минуты назад
    [many] { $count } минут назад
   *[other] { $count } минуты назад
    }
ui-mcp-wait = Ожидание подключения. Оно появится здесь.
ui-mcp-arrived = { $name } на связи. Окно можно закрыть.

ui-mcp-recent = { $count ->
    [one] { $count } недавнее действие
    [few] { $count } недавних действия
    [many] { $count } недавних действий
   *[other] { $count } недавнего действия
    }
ui-mcp-see-all = Показать все…
ui-mcp-done = Готово
ui-mcp-no-change = Уже было так
ui-mcp-refused = Отказано
ui-mcp-unconfirmed = Нет подтверждения
ui-mcp-history = Действия агентов
ui-mcp-history-note = Последние 50 действий с запуска Tessera. Заголовки окон не сохраняются.
ui-mcp-kept = Ваши последующие изменения сохраняются.
ui-mcp-refused-count = { $count ->
    [one] { $count } отклонено
    [few] { $count } отклонено
    [many] { $count } отклонено
   *[other] { $count } отклонено
}

ui-working-open = Открыть
ui-working-set = Задать сочетание
ui-working-change = Изменить
ui-working-remove = Удалить
ui-working-choose = Сохранить открытые окна…
ui-working-windows = Открытые окна
ui-working-windows-help = Выберите окна для сеанса.
ui-working-none = Нет открытых окон для сохранения.
ui-working-set-for = Задать сочетание клавиш для сеанса «{ $name }»
ui-working-change-for = Изменить сочетание клавиш для сеанса «{ $name }»
ui-working-remove-for = Удалить сочетание клавиш для сеанса «{ $name }»
ui-working-pick = Выберите окно
ui-working-one = Сохранить 1 окно
ui-working-save = Сохранить окна ({ $count })
ui-working-replace = Окна будут заменены, сочетание сохранится.
ui-working-space = Сеансы используют текущий рабочий стол.
ui-working-refused = Система отклонила сочетание.



ui-pe-new = Новый профиль…
ui-pe-edit = Изменить профиль
ui-pe-fix = Исправить…
ui-pe-up = Выше
ui-pe-down = Ниже
ui-pe-file = Посмотреть в файле настроек
ui-pe-empty = Профилей пока нет. Начните с текущих экранов, схем и отступов.
ui-pe-name = Имя
ui-pe-slug = В файле · { $value }
ui-pe-when = Когда все условия выполнены
ui-pe-connected = Экран { $value } подключён
ui-pe-missing = Экран { $value } отключён
ui-pe-monitors = Подключённые экраны
ui-pe-net = Сеть
ui-pe-network = Сеть · { $value }
ui-pe-mac = macOS скрывает имя Wi-Fi. Подходит любая сеть этого интерфейса.
ui-pe-windows = В Windows Tessera не видит сеть.
ui-pe-offline = Нет доступной сети
ui-pe-app = Активное приложение
ui-pe-time = Время
ui-pe-from = Начало (чч:мм)
ui-pe-to = Конец (чч:мм)
ui-pe-mon = Пн
ui-pe-tue = Вт
ui-pe-wed = Ср
ui-pe-thu = Чт
ui-pe-fri = Пт
ui-pe-sat = Сб
ui-pe-sun = Вс
ui-pe-changes = Изменения
ui-pe-layout = Схема на { $value }
ui-pe-gap = Интервал между окнами (пкс)
ui-pe-pad = Отступ от края (пкс)
ui-pe-kept = Введено вручную в файле
ui-pe-unknown = Tessera не знает эти поля. При сохранении они станут комментариями в файле:
ui-pe-preview = Что попадёт в файл
ui-pe-save = Сохранить профиль
ui-pe-delete = Удалить профиль
ui-pe-confirm = Удалить «{ $value }»?
ui-pe-warning = Ручные настройки также удалятся.
ui-pe-failed = Ничего не изменилось. { $value }
ui-pe-now = Применён сейчас
ui-pe-true = Условия выполнены
ui-pe-false = Условия не выполнены
ui-pe-manual = Выбран вручную вопреки условиям
ui-pe-first = «{ $value }» имеет приоритет
ui-pe-because = { $verdict }: { $reasons }.
ui-pe-and = { $first } и { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] подключено: { $names }
       *[other] подключено: { $names }
    }
ui-pe-not-connected =
    { $count ->
        [one] не подключено: { $names }
       *[other] не подключено: { $names }
    }
ui-pe-none-connected = ни один не подключён: { $names }
ui-pe-at-least = подключено экранов: { $count }, нужно не менее { $limit }
ui-pe-at-most = подключено экранов: { $count }, допустимо не более { $limit }
ui-pe-in-time = { $now } входит в { $range }
ui-pe-out-of-time = { $now } не входит в { $range }
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = каждый день
ui-pe-weekdays = с пн по пт
ui-pe-in-focus = { $name } в фокусе
ui-pe-not-in-focus = { $name } не в фокусе
ui-pe-on-network = сеть { $name }
ui-pe-other-network = сеть не { $name }
ui-pe-on-interface = сеть через { $name }
ui-pe-other-interface = сеть не через { $name }
ui-pe-no-network = нет сети
ui-pe-name-hidden = macOS не сообщает имя сети Wi-Fi ({ $name })
ui-pe-name-unread = Tessera не может прочитать имя Wi-Fi в этой системе ({ $name })
ui-pe-unread = { $fact } ({ $reason })
ui-pe-known = Известно
ui-pe-pending = Пока неизвестно
ui-pe-permission = Нет разрешения
ui-pe-service = Служба недоступна
ui-pe-unsupported = Недоступно в этой системе
ui-pe-need-name = Укажите имя.
ui-pe-long = Не более 64 символов.
ui-pe-duplicate = Имя уже используется.
ui-pe-bad-time = Укажите разное время начала и конца.
ui-pe-need-day = Выберите хотя бы один день.
ui-pe-need-when = Выберите условие.
ui-pe-need-set = Выберите изменение.
ui-pe-bad-px = От 0 до 100 пкс.
ui-pe-invalid = Проверьте ручные настройки.

ui-pe-range-overnight = с { $from } до { $to } следующего дня, начало: { $days }

ui-pe-in-range = время входит в { $range }

ui-pe-out-of-range = время не входит в { $range }
