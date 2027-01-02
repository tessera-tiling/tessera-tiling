# Machine-assisted translation; pending native-speaker review.
#
# Russian messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = Русский
language-direction = ltr

ui-tray-state-on = Организация окон включена
ui-tray-state-off = Организация окон выключена
ui-tray-organize = Организовать окна
ui-tray-give-permission = Дать разрешение…
ui-tray-layout = Раскладка: { $layout }
ui-tray-layout-in = Раскладка на { $where }
ui-tray-profile = Профиль
ui-tray-profile-automatic = Автоматически
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = Организация окон приостановлена: нет разрешения «Универсальный доступ»
ui-feedback-open-permissions = Дать разрешение…
ui-tray-preferences = Параметры…
ui-tray-quit = Выйти из Tessera
ui-verbatim = { $value }
ui-tray-help = Справка
ui-tray-about = О программе и диагностика
ui-tray-copy-report = Копировать отчёт
ui-tray-reset-layouts = Восстановить раскладки из конфигурации…
ui-tray-relaunch = Перезапустить Tessera
error-ui-clipboard-failed = не удалось скопировать отчёт в буфер обмена ({ $reason })
error-ui-license-open-failed = не удалось открыть страницу лицензии ({ $reason })
error-ui-clipboard-no-display = не удалось скопировать отчёт в буфер обмена: нет дисплея
error-ui-clipboard-not-kept = не удалось скопировать отчёт в буфер обмена: композитор не сохранил скопированный текст
ui-tray-tooltip = Tessera: { $state }, раскладка { $layout }
ui-tray-tooltip-permission = Tessera: организация окон приостановлена, нет разрешения «Универсальный доступ»
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = системный лоток не поддерживается на платформе: { $platform }
error-tray-service-unavailable = служба системного лотка недоступна: { $reason }
error-tray-spawn-failed = не удалось запустить службу системного лотка: { $reason }

error-layout-empty-area = область пуста после применения полей
error-layout-invalid-main-pane-count = число окон в главной области должно быть не меньше 1
error-layout-invalid-main-pane-ratio = доля главной области должна быть конечным значением от 0 до 1
error-layout-degenerate-geometry = область слишком мала для запрошенной раскладки
error-layout-floors-exceed-area = окна не помещаются в область при своём минимальном размере
error-control-stored-no-room = значение сохранено, но ни одно окно не сдвинулось: окна дисплея не помещаются


ui-workspace-name = Рабочее пространство { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = файл конфигурации не является допустимым YAML
error-config-unknown-layout = в конфигурации указана раскладка, которой нет в этой сборке
error-config-unsupported-key = Tessera не знает эту настройку
error-config-missing-file = файл конфигурации не найден в ожидаемом месте
error-config-read-failed = не удалось прочитать файл конфигурации
error-config-save-failed = не удалось сохранить файл конфигурации
error-config-serialize-failed = не удалось преобразовать конфигурацию обратно в файл
error-config-save-not-editable = файл конфигурации нельзя изменить на месте. Он оставлен без изменений
error-config-saved-unsynced = файл конфигурации записан, но его сохранность на диске не подтверждена. Действует записанная конфигурация
error-config-changed-during-save = файл конфигурации изменился во время сохранения. Ничего не записано
error-config-invalid-regex = недопустимое регулярное выражение для заголовка окна
error-config-invalid-workspace-assignment = назначение окон рабочим пространствам задано неверно и не было применено
error-config-invalid-workspace-layout = параметр раскладки рабочего пространства вне допустимого диапазона или задан неверно и не был применён
error-config-layout-workspace-index = сохранённая раскладка рабочего пространства привязана не к номеру рабочего пространства
error-config-layout-unknown = в сохранённой раскладке рабочего пространства указана раскладка { $layout }, которой нет в этой сборке
error-config-layout-missing = в сохранённой записи раскладки рабочего пространства нет допустимой раскладки
error-config-layout-ratio = в сохранённой раскладке рабочего пространства доля главной области вне допустимого диапазона: { $got }
error-config-layout-count = в сохранённой раскладке рабочего пространства число окон главной области меньше 1: { $got }
error-config-layout-shape = сохранённая запись раскладки рабочего пространства должна быть именем раскладки или таблицей, найдено: { $got }
error-config-layout-outputs-shape = раскладки рабочего пространства по дисплеям должны сопоставлять имена дисплеев раскладкам, найдено: { $got }
error-config-layout-splits-shape = позиции разделения рабочего пространства должны сопоставлять имена дисплеев спискам, найдено: { $got }
error-config-layout-splits-range = позиции разделения должны быть целыми числами от { $low } до { $high }, найдено: { $got }
error-config-layout-flips-shape = перевёрнутые разделения рабочего пространства должны сопоставлять имена дисплеев спискам из true и false, найдено: { $got }
error-config-legacy-glob-window-title = шаблоны заголовков окон требуют регулярных выражений. Обновите устаревшие шаблоны glob вручную
error-config-unknown-language = в конфигурации указан язык, которого нет в этой сборке. Используется язык системы
error-config-unknown-preference-value = в конфигурации для параметра задано неизвестное этой сборке значение. Используется значение по умолчанию
error-config-unknown-layout-shortcut = Для сочетания клавиш { $field } нужна встроенная раскладка.
error-config-invalid-shortcut = конфигурация сочетаний клавиш недопустима
error-config-invalid-chord-empty = в сочетании клавиш для { $field } пустой модификатор, пустая клавиша или пустая группа модификаторов
error-config-invalid-chord-unknown-group = в сочетании клавиш для { $field } используется неопределённая группа модификаторов { $group }
error-config-invalid-chord-duplicate-group = в сочетании клавиш для { $field } группа модификаторов { $group } указана дважды
error-config-invalid-chord-unknown-key = в сочетании клавиш для { $field } используется неопределённая клавиша { $key }
error-config-invalid-expected-mod-and-key = для сочетания клавиш { $field } нужны группа модификаторов и клавиша, обе в виде текста
error-config-invalid-expected-binding-value = сочетание клавиш для { $field } должно быть false или отображением с группой модификаторов и клавишей
error-config-invalid-extension-shadows-chord = дополнительные поля { $field } не должны называться mod или key
error-config-invalid-expected-modifier-list = группа модификаторов { $field } должна быть списком
error-config-invalid-expected-modifier-strings = группа модификаторов { $field } должна содержать только текстовые значения
error-config-invalid-default-binding-removed = сочетание клавиш { $field } удалено. Отключите его вместо этого
error-config-invalid-unknown-command = { $field } — не команда этой сборки
error-config-invalid-duplicate-chord = сочетание клавиш для { $field } уже занято другой командой
error-config-invalid-expected-sequence = { $field } должно быть списком
error-config-invalid-expected-identity-or-mapping = каждая запись { $field } должна быть идентификатором или отображением
error-config-invalid-expected-window-title-strings = заголовки окон в { $field } должны быть текстом
error-config-invalid-expected-window-title-sequence = заголовки окон в { $field } должны быть списком
error-config-invalid-expected-identity = каждой записи { $field } нужен id или непустой идентификатор
error-config-invalid-unrecognized-identity-keys = в записи { $field } есть неизвестные ключи идентификации ({ $found }). Допустимые ключи: { $accepted }
error-config-invalid-unmatched-extension-template = у правила в { $field } есть дополнительные поля, поэтому оно может быть потеряно. Сначала явно удалите его
error-config-invalid-preference-type = у параметра { $field } значение неверного типа
error-config-invalid-preferences-unreadable = параметры { $field } не удаётся прочитать: { $detail }
error-config-invalid-percentage-out-of-range = параметр { $field } должен быть процентом от { $min } до { $max }
error-config-invalid-null-value = параметр { $field } не может быть null
error-config-invalid-resize-step-refused = параметр { $field } не принимает шаг изменения размера
error-config-invalid-layouts-refused = параметр { $field } не принимает раскладки
# --- Application startup and runtime diagnostics ---

error-app-config-path = не удалось определить путь к файлу конфигурации
error-app-config-migration = не удалось переместить конфигурацию в новую папку
error-app-config-load = не удалось загрузить файл конфигурации
error-app-config-save = не удалось сохранить файл конфигурации
error-app-config-save-open = Не удалось сохранить. Изменение действует сейчас, и Tessera повторит попытку. Если перезагрузить конфигурацию раньше, изменение пропадёт.
log-info-app-config-defaults = файл конфигурации не найден. Используются встроенные значения по умолчанию
log-info-app-config-migrated = конфигурация перемещена из { $from } в { $to }
log-info-app-config-linked = конфигурация связана из { $from } в { $to }
log-warning-app-config-duplicate = конфигурация найдена в { $former } и в { $current }: используется файл из { $current }
log-warning-app-language-override = запрошенный язык не поддерживается. Используется английский
error-app-backend = не удалось инициализировать бэкенд управления окнами
error-app-backend-runtime = бэкенд управления окнами не смог завершить операцию
error-app-backend-unsupported = бэкенд управления окнами не поддерживает эту операцию
error-app-output-without-window = на этом мониторе нет окна, на которое можно перевести фокус
error-app-backend-unsupported-picker = выбор окна
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = возможность для этой операции недоступна в этом сеансе
error-app-backend-missing-operation = бэкенд управления окнами не предоставляет операцию, необходимую для организации окон
error-app-tiling-needs-permission = Для организации окон нужно разрешение «Универсальный доступ», которое ещё не выдано.
error-app-kwin-service-name-taken = другой процесс уже владеет app.tesseratiling.Tessera.KWin на сеансовой шине, поэтому скрипт KWin общался бы с ним, а не с Tessera. Остановите этот процесс и перезапустите Tessera
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = не удаётся подключиться к дисплею X11
error-app-unavailable-x11-screen = в настройке X11 не указано ни одного экрана
error-app-unavailable-ewmh-atoms = не удалось прочитать атомы EWMH
error-app-unavailable-wm-check-absent = не запущен ни один оконный менеджер с поддержкой EWMH
error-app-unavailable-wrong-wm = оконный менеджер — { $found }, а не { $expected }
error-app-unavailable-wm-query-failed = не удалось прочитать имя оконного менеджера: { $detail }
error-app-unavailable-gnome-extension = Отсутствует интеграция с GNOME. Установите её командой `tessera gnome-extension install`, затем выйдите из сеанса и войдите снова
error-app-unavailable-gnome-extension-incompatible = расширение интеграции GNOME Shell с Wayland несовместимо: { $detail }
error-app-unavailable-gnome-extension-unverified = расширение интеграции GNOME Shell с Wayland не проверено: { $detail }
error-app-gnome-extension-drifted = установленное расширение GNOME Shell отличается от копии, поставляемой с Tessera: { $detail }
error-app-gnome-extension-missing = установленное расширение GNOME Shell не найдено, поэтому его нельзя сравнить с поставляемой копией: { $detail }
error-app-gnome-extension-unreadable = установленное расширение GNOME Shell нельзя прочитать: { $detail }
error-app-unavailable-gnome-extension-refused-peer = расширение интеграции GNOME Shell с Wayland отклонило этот процесс как контроллер: { $detail }
error-app-unavailable-kwin-script = Отсутствует интеграция с KDE Plasma. Установите её командой `tessera kwin-script install`
error-app-unavailable-kwin-script-incompatible = сценарий интеграции KWin с Wayland несовместим: { $detail }
error-app-unavailable-kwin-peer-unverified = вызывающая сторона интеграции KWin не подтверждена как KWin: { $detail }
error-app-unavailable-missing-operation = в сеансе нет операции { $operation }, необходимой для организации окон
error-app-unavailable-inspection-failed = не удалось открыть сеанс проверки: { $detail }
error-app-unavailable-win32-client = не удалось запустить клиент Win32: { $detail }
error-app-degraded-physical-outputs = Доступны только физические дисплеи. Группировка логических дисплеев недоступна.
error-app-degraded-shortcut-inventory = xfconf-query отсутствует: занятые сочетания клавиш XFCE прочитать нельзя
error-app-degraded-accessibility-permission = разрешение macOS на универсальный доступ не выдано: окна нельзя перемещать и изменять в размере
error-app-degraded-drag-drop-polled = отслеживание перетаскивания окон на этом дисплее менее эффективно
error-app-degraded-kwin-script-drifted = установленный скрипт KWin относится к другой версии Tessera: размещение окон работает, а обновление скрипта добавит недостающие функции, например возврат окон на свой монитор, подключённый к другому порту
error-app-degraded-gnome-extension-drifted = установленное расширение GNOME Shell относится к другой версии Tessera: размещение окон работает, а обновление расширения и повторный вход в сеанс добавят недостающие функции, например возврат окон на свой монитор, подключённый к другому порту
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = { $operation } не реализована в этом адаптере
error-app-unsupported-inspection-read-only = сеанс проверки только для чтения не создаёт снимки состояния
error-app-unsupported-output-not-connected = дисплей { $output } не подключён
error-app-unsupported-undocumented-com = это достижимо только через недокументированные интерфейсы COM, которые Tessera не использует
error-app-unsupported-permission-required = требуется разрешение, которое не было предоставлено
error-app-unsupported-no-public-workspace-api = у платформы нет публичного API рабочих пространств, а Tessera не использует закрытые
error-app-unsupported-no-public-maximize-api = у платформы нет публичного API для развёртывания окон
error-app-unsupported-attribute-not-settable = { $attribute } нельзя задать для этого окна
error-app-unsupported-attribute-unsupported = { $attribute } не поддерживается для этого окна
error-app-unsupported-platform-call = { $call } не поддерживается (код { $code })
error-app-unsupported-not-applied = операция не применена ({ $reason })
error-app-operation-permission-required = запрос отклонён: требуется разрешение
ui-autostart-approval-title = Требуется разрешение в разделе «Объекты входа»
error-app-autostart-requires-approval = Разрешите Tessera в Системных настройках › Объекты входа.
error-app-operation-request-failed = не удалось доставить запрос
error-app-autostart-failed = не удалось изменить запуск при входе
error-app-operation-confirmation-timeout = запрос не подтверждён до истечения срока
error-app-operation-incomplete-observation = запрос применён лишь частично
error-app-operation-superseded = запрос заменён более новым
error-app-operation-external-change = запрос перекрыт другим изменением
error-app-operation-decorations-refused = заголовок и рамку этого окна изменить нельзя
error-app-operation-window-fullscreen = окно в полноэкранном режиме нельзя перемещать или изменять в размере
error-app-operation-window-fixed = размер окна фиксирован, его нельзя перемещать или изменять в размере
error-app-operation-extension-disabled = интеграция с оконным менеджером была отключена, пока запрос ожидал выполнения
error-app-operation-stale-epoch = запрос относился к предыдущему подключению к интеграции с оконным менеджером
error-app-operation-window-not-found = окна больше не существует
error-app-operation-workspace-not-found = рабочего пространства не существует
error-app-lifecycle = не удалось завершить жизненный цикл приложения
error-app-decorations-restore = не удалось восстановить заголовок и рамку окна
error-app-windows-not-back = ещё не все окна вернулись на свои места. Окно медленного приложения может вернуться позже
error-app-logging-init = не удалось запустить вывод журнала
error-app-command = не удалось выполнить запрошенную команду организации
error-command-unavailable = эта сборка Tessera не содержит эту команду
error-app-application-id = у приложения неожиданный идентификатор приложения
error-app-already-running = Tessera уже запущена в этом сеансе
error-app-service-not-running = Tessera не запущена в этом сеансе, поэтому перезагружать нечего
error-app-not-running = Tessera не запущена в этом сеансе. Запустите её и повторите попытку
error-app-starting = Tessera ещё запускается и пока не может выполнить команду. Повторите попытку через несколько секунд
error-app-awaiting-desktop = Tessera ещё не подключена к рабочему столу и поэтому не может размещать окна. Она подключится сама; после сбоя это может занять полминуты. Если этого не произошло, выполните `tessera --debug-info`, чтобы узнать причину
ui-app-reopen-forwarded = Tessera уже запущена. Открываются параметры в работающем экземпляре
error-app-usage = недопустимые аргументы командной строки
error-app-platform-unsupported = эта платформа не поддерживает запрошенную возможность
error-app-tray = не удалось показать значок в системном лотке
error-app-platform-unsupported-backend = в этом сеансе рабочего стола нет бэкенда управления окнами
error-app-platform-unsupported-ui = на этой платформе нет поставщика пользовательского интерфейса
error-app-gui-exe-gui-only = этот исполняемый файл только запускает Tessera, для справки и других команд используйте команду tessera
error-app-command-unknown-output = в запрошенной команде организации указан неизвестный дисплей
error-app-command-no-window = нет активного окна, к которому можно применить команду
error-app-command-no-tiled-window = на активном дисплее нет организованных окон
error-app-command-no-output = ни один подключённый дисплей не соответствует запросу
error-app-command-monitor-without-workspaces = этот дисплей показывает одни и те же окна во всех рабочих пространствах, поэтому окно остаётся здесь
error-app-command-unsupported = эта команда не поддерживается на этой платформе
error-app-command-invalid-value = в команде передано значение, которое Tessera не может использовать
error-app-command-geometry-refused = раскладка не может разместить окна в доступной области
error-app-relaunch-current-exe = не удалось прочитать путь к запущенному исполняемому файлу
error-app-relaunch-exec = Tessera не смогла перезапустить себя
error-app-not-debug-mode = эта команда не является режимом диагностики
error-service-unit-status = systemd сообщил неожиданное состояние службы
error-service-timeout = менеджер служб не ответил вовремя
cli-debug-info-config-missing = отсутствует
cli-debug-info-config-loaded = загружена, { $diagnostics ->
        [one] { $diagnostics } диагностическое сообщение
        [few] { $diagnostics } диагностических сообщения
        [many] { $diagnostics } диагностических сообщений
       *[other] { $diagnostics } диагностического сообщения
    }
cli-debug-info-config-invalid = недопустима: { $error }
cli-debug-info-ui-provider-none = нет ({ $error })
cli-debug-info-ui-override-unused = { $forced } не используется
cli-debug-info-monitor-primary = (основной)
cli-debug-info-desktops = { $count } (текущий { $current })
cli-debug-info-desktops-unavailable = недоступно (в этой системе нет API рабочих столов)
cli-debug-info-hidden-controls-none = нет
cli-debug-info-not-implemented = не реализована в этом адаптере
cli-debug-info-stage-manager = Stage Manager включён: окна, скрытые на других сценах, могут не попасть в организацию окон.
cli-debug-info-ui-provider = пользовательский интерфейс использует поставщик { $provider }
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] пользовательский интерфейс переключился на поставщик { $provider }
       *[other] не удалось использовать { $forced }. Пользовательский интерфейс переключился на поставщик { $provider }
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    Использование: tessera [OPTIONS] [COMMAND]

    Параметры:
      -h, --help       Показать эту справку
      --version        Показать версию
      --preferences    Открыть параметры
      --autostart     Работать в фоновом режиме
      --debug-info    Показать диагностическую информацию
      --log, -v       Включить подробный журнал

    Команды:
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = не удалось успешно запустить приложение
error-service-command = не удалось выполнить команду службы
error-service-entry-exec = в записи автозапуска нет пригодной строки Exec
error-service-not-installed = LaunchAgent Tessera не установлен. Сначала выполните `tessera service install`
cli-mcp-disabled = сервер MCP отключён. Задайте mcp-enabled: true в конфигурации
cli-mcp-daemon-not-running = демон Tessera не запущен или его MCP-слушатель не стартовал, подключаться не к чему
cli-mcp-daemon-closed = демон Tessera закрыл соединение, не ответив. Возможно, он уже обслуживает максимальное число агентов MCP
cli-mcp-daemon-untrusted = сокету MCP Tessera нельзя доверять: его папка или сам сокет не является личным для вашего пользователя (владелец или права доступа), либо ответил процесс другого пользователя. Ничего не передано
error-service-exit-status = команда службы завершилась с кодом ошибки
error-service-terminated = команда службы была прервана до завершения
cli-service-status = LaunchAgent Tessera: { $plist ->
        [installed] установлен
       *[missing] не установлен
    }. { $state ->
        [running] загружен в launchd и запущен (PID { $pid })
        [loaded] загружен в launchd, остановлен
       *[unloaded] не загружен в launchd, остановлен
    }
cli-service-status-systemd = Пользовательская служба Tessera: { $unit ->
        [installed] установлена
       *[missing] не установлена
    }. { $enabled ->
        [enabled] включена
       *[disabled] не включена
    }. { $state ->
        [running] запущена
        [failed] завершилась с ошибкой
        [starting] запускается
        [stopping] останавливается
       *[stopped] остановлена
    }
error-app-preferences-change = не удалось применить изменение параметров
error-app-preferences-partial = параметры применены частично. Рабочая или сохранённая конфигурация могла измениться
error-app-preferences-config = не удалось применить параметры к конфигурации

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Параметры Tessera
ui-section-layout = Раскладка
ui-section-scope = Область действия организации
ui-section-arrangement = Режим раскладок
ui-section-shortcuts = Сочетания клавиш
ui-section-actions = Действия
ui-label-layout = Раскладка по умолчанию
ui-label-scope = Область действия
ui-label-output = Дисплей
ui-label-independent-per-output = Своя раскладка для каждого дисплея
ui-label-padding = Отступ от краёв экрана
ui-label-padding-slider = Отступ от краёв экрана (ползунок)
ui-tooltip-padding = Одно значение для всех четырёх сторон.
ui-disabled-padding-uneven = У четырёх сторон разные значения. Меняйте их по одной в «{ ui-label-padding-sides }».
ui-label-padding-sides = Настроить каждую сторону
ui-tooltip-padding-sides = Чтобы оставить место для панели только с одной стороны.
ui-label-padding-each-side = Расстояние с каждой стороны
ui-label-padding-top = Сверху
ui-label-padding-right = Справа
ui-label-padding-bottom = Снизу
ui-label-padding-left = Слева
ui-label-hud-duration = Время на экране
ui-label-hud-duration-slider = Время на экране (ползунок)
ui-tooltip-hud-duration = От 600 до 5000 миллисекунд.
ui-label-main-pane-count = Число окон в главной области
ui-label-main-pane-ratio = Доля главной области
ui-section-main-pane = Главная область
ui-label-small-window-threshold = Ширина и высота меньше
ui-tooltip-small-window-threshold = И ширина, и высота должны быть меньше этого значения.
ui-disabled-small-window-threshold = Включите «{ ui-label-float-small-windows }», чтобы задать этот предел.
ui-limit-minimum = Минимум — { $value }.
ui-limit-maximum = Максимум — { $value }.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = окон
ui-unit-milliseconds = мс
ui-unit-percent = %
ui-caption-with-unit = { $label } ({ $unit })
ui-help-number-commit = Применяется после нажатия Enter или при уходе из поля.
ui-button-close = Закрыть
ui-window-minimize = Свернуть
ui-window-maximize = Развернуть
ui-label-rule-app = Приложение
ui-action-scope-all-outputs = Все дисплеи
ui-action-scope-output = Один дисплей
ui-action-scope-output-named = Дисплей { $name }
ui-monitor-fallback-name = Дисплей { $number }
ui-action-arrangement-shared = Общая раскладка для всех дисплеев
ui-action-arrangement-independent = Независимая раскладка для каждого дисплея
error-ui-margin-invalid = Поля принимают целые числа от 0 до 4294967295.
error-ui-padding-invalid = Отступ от краёв экрана принимает целые числа от 0 до 4294967295.
error-ui-main-pane-count-invalid = Главная область принимает от 1 до 32 окон.
error-ui-main-pane-ratio-invalid = Доля главной области принимает целые числа от { $min } до { $max }.
error-ui-small-window-threshold-invalid = Порог для маленьких окон принимает целые числа от { $min } до { $max }.
error-ui-shortcut-accelerator-invalid = Сочетание клавиш должно содержать клавишу-модификатор и клавишу, например <Alt>space.
error-ui-window-rule-invalid = Правила для окон — непустые шаблоны через запятую.
error-ui-accent-color-invalid = Цвет — это # и шесть шестнадцатеричных цифр, например #336699.

ui-layout-tall = Основная слева
ui-layout-tall-right = Основная справа
ui-layout-wide = Основная сверху
ui-layout-two-pane = Две области
ui-layout-two-pane-right = Две области справа
ui-layout-three-column-left = Три колонки слева
ui-layout-middle-wide = Основная по центру
ui-layout-three-column-right = Три колонки справа
ui-layout-four-column-left = Четыре колонки слева
ui-layout-four-column-right = Четыре колонки справа
ui-layout-maximized = Развёрнутое
ui-layout-column = Колонки
ui-layout-row = Ряды
ui-layout-floating = Плавающая
ui-layout-widescreen-tall = Основная слева для широких экранов
ui-layout-widescreen-tall-right = Основная справа для широких экранов
ui-layout-bsp = Двоичное разбиение
ui-layout-grid = Сетка
ui-layout-centered = По центру
ui-layout-adaptive-columns = Адаптивные колонки

hud-layout-changed = Раскладка: { $name }
hud-layout-changed-in = Раскладка: { $name } ({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = Раскладка
hud-scope-changed = Область действия: { $name }
hud-arrangement-changed = Режим раскладок: { $name }
hud-geometry-adjusted = Оконный менеджер изменил { $requested } на { $effective }
hud-geometry-rejected = Оконный менеджер отклонил геометрию для раскладки { $layout }
hud-window-count = { $count ->
    [one] { $count } окно
    [few] { $count } окна
    [many] { $count } окон
   *[other] { $count } окна
}
hud-window-not-placed = Не удалось разместить { $app }
hud-mcp-agent-changed = Подключено ИИ-агентов: { $count }

hud-window-title = HUD Tessera
ui-no-output = Дисплеи не обнаружены

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = Приложение
ui-header-desc-application = Основные параметры Tessera: язык, запуск, значок и уведомления.
ui-tab-session = Пространства и окна
ui-header-desc-session = Что Tessera организует сейчас. Смените раскладку рабочего пространства или переместите окна прямо здесь.
ui-header-desc-session-monitors = Что Tessera организует на каждом мониторе. Смените раскладку или переместите окна прямо здесь.
ui-tab-layouts = Раскладки
ui-tab-shortcuts = Сочетания клавиш
ui-tab-mouse = Мышь

# General preferences pane
ui-label-window-margins = Использовать поля между окнами
ui-tooltip-window-margins = Выключение не сбрасывает выбранный размер.
ui-label-window-margin-size = Размер поля
ui-label-window-margin-size-slider = Размер поля (ползунок)
ui-tooltip-window-margin-size = Размер полей между окнами.
ui-label-smart-window-margins = Убирать поля, если окно одно
ui-tooltip-smart-window-margins = Использует всё пространство, когда окно только одно.
ui-disabled-smart-window-margins = Включите «{ ui-label-window-margins }», чтобы использовать этот параметр.
ui-label-window-minimum-width = Минимальная ширина
ui-tooltip-window-minimum-width = Ограничение для организованного окна. Чтобы делать маленькие окна плавающими, см. { ui-tab-rules } → { ui-label-float-small-windows }.
ui-label-window-minimum-height = Минимальная высота
ui-tooltip-window-minimum-height = Ограничение для организованного окна.
ui-label-window-max-count = Максимальное число окон
ui-tooltip-window-max-count = Наибольшее число окон, организуемых одновременно.
ui-label-new-windows-to-main = Открывать новые окна в главной области
ui-tooltip-new-windows-to-main = Новое окно попадает в главную область раскладки.
ui-section-return-monitors = Мониторы
ui-label-return-monitor = Возвращать окна при повторном подключении монитора
ui-return-monitor-workspace = Каждое открытое окно возвращается на прежний монитор, в прежнее рабочее пространство и на своё место.
ui-return-monitor-place = Каждое открытое окно возвращается на прежний монитор и на своё место.
ui-label-follow-space-thrown-windows = Переходить вместе с окном в рабочее пространство назначения
ui-tooltip-follow-space-thrown-windows = Выключено: вы остаётесь на месте, окно перемещается само.
ui-tooltip-independent-per-output = Выключено: на всех дисплеях одна и та же раскладка.
ui-tooltip-independent-per-output-on = Включено: на каждом дисплее своя раскладка.
ui-label-disable-padding-on-builtin-display = Убирать отступы на встроенном экране
ui-tooltip-disable-padding-on-builtin-display = Сохраняет отступы на внешних дисплеях.
ui-label-restore-layouts-on-launch = Восстанавливать раскладки при запуске
ui-tooltip-restore-layouts-on-launch = Восстанавливает организацию последнего сеанса.
ui-label-show-tray-icon = Показывать значок в трее
ui-label-autostart = Запускать при входе в сеанс
ui-tooltip-show-tray-icon = Без значка открывайте Tessera из меню приложений.
ui-label-show-menubar-icon = Показывать значок в строке меню
ui-tooltip-show-menubar-icon = Без значка открывайте Tessera из Finder или через Spotlight.
ui-tooltip-autostart = Автоматически запускает Tessera при входе в систему.
ui-label-ignore-menu-bar = Использовать область, занятую панелями
ui-label-ignore-menu-bar-gnome = Использовать область, занятую панелями GNOME
ui-label-ignore-menu-bar-plasma = Использовать область, занятую панелями Plasma
ui-label-ignore-menu-bar-xfce = Использовать область, занятую панелями XFCE
ui-label-ignore-menu-bar-windows = Использовать область, занятую панелями Windows
ui-tooltip-ignore-menu-bar = Окна могут оказаться под системными панелями и полосами.
ui-tooltip-ignore-menu-bar-macos = Может размещать окна под строкой меню и Dock.
ui-label-enables-layout-hud = При смене раскладки
ui-tooltip-enables-layout-hud = Показывает название и схему выбранной раскладки.
ui-label-enables-layout-hud-on-space-change = При смене рабочего пространства
ui-tooltip-enables-layout-hud-on-space-change = Показывает название активного рабочего пространства.
ui-label-enables-window-count-hud = Показывать число окон
ui-tooltip-enables-window-count-hud = Добавляет число окон к уведомлению.
ui-label-notification-style = Способ показа уведомлений
ui-notification-style-system-help = Они остаются в центре уведомлений.
ui-notification-style-system = Системные уведомления
ui-notification-style-system-macos = Уведомления macOS
ui-notification-style-system-windows = Уведомления Windows
ui-notification-style-system-gnome = Уведомления GNOME
ui-notification-style-system-plasma = Уведомления Plasma
ui-notification-style-system-xfce = Уведомления XFCE
ui-notification-style-overlay-help = Короткая карточка в центре монитора со схемой раскладки.
ui-notification-style-hud = Экранное сообщение (HUD)
ui-label-language = Язык
ui-tooltip-language = В автоматическом режиме используется язык системы.
ui-language-auto = Автоматически (как в системе)
ui-label-theme = Тема
ui-description-theme = Как в системе соответствует оформлению системы.
ui-choice-theme-auto = Как в системе
ui-choice-theme-light = Светлая
ui-choice-theme-dark = Тёмная
ui-label-accent-follow = Следовать цвету системы
ui-description-accent-follow = Использует акцентный цвет операционной системы. Отключите, чтобы выбрать цвет.
ui-label-accent-color = Акцентный цвет
ui-description-accent-color-locked = Отключите «Следовать цвету системы», чтобы выбрать цвет.
ui-description-accent-color = Цвет, который используют акценты и предпросмотр.
ui-label-window-decorations = Заголовки и рамки
ui-window-decorations-keep = Оставить у всех окон
ui-window-decorations-hide-tiled = Скрыть у организованных окон
ui-window-decorations-hide-tiled-help = Организованное окно занимает всю свою область. Плавающие окна сохраняют своё оформление.
ui-unavailable-workspace-move = В этой системе нет способа переместить окно на другое рабочее пространство, поэтому это недоступно.
ui-workspace-assignments-unsupported = Оконная система не позволяет Tessera отправлять окно на рабочее пространство, поэтому назначение рабочих пространств недоступно.
ui-decorations-refused-client-side = { $count ->
    [one] { $count } организованное окно сохраняет заголовок: оно рисует собственный заголовок.
    [few] { $count } организованных окна сохраняют заголовок: они рисуют собственный заголовок.
    [many] { $count } организованных окон сохраняют заголовок: они рисуют собственный заголовок.
   *[other] { $count } организованного окна сохраняют заголовок: они рисуют собственный заголовок.
}
ui-decorations-refused-fullscreen = { $count ->
    [one] { $count } организованное окно сохраняет оформление, пока находится в полноэкранном режиме. Позже оно будет скрыто.
    [few] { $count } организованных окна сохраняют оформление, пока находятся в полноэкранном режиме. Позже оно будет скрыто.
    [many] { $count } организованных окон сохраняют оформление, пока находятся в полноэкранном режиме. Позже оно будет скрыто.
   *[other] { $count } организованного окна сохраняют оформление, пока находятся в полноэкранном режиме. Позже оно будет скрыто.
}
ui-decorations-refused-shaped = { $count ->
    [one] { $count } организованное окно сохраняет оформление: оно имеет нестандартную форму, а оконный менеджер никогда не меняет оформление таких окон.
    [few] { $count } организованных окна сохраняют оформление: они имеют нестандартную форму, а оконный менеджер никогда не меняет оформление таких окон.
    [many] { $count } организованных окон сохраняют оформление: они имеют нестандартную форму, а оконный менеджер никогда не меняет оформление таких окон.
   *[other] { $count } организованного окна сохраняют оформление: они имеют нестандартную форму, а оконный менеджер никогда не меняет оформление таких окон.
}
ui-decorations-refused-window-type = { $count ->
    [one] { $count } организованное окно относится к типу, который оконный менеджер никогда не оформляет (рабочий стол, панель или заставка).
    [few] { $count } организованных окна относятся к типу, который оконный менеджер никогда не оформляет (рабочий стол, панель или заставка).
    [many] { $count } организованных окон относятся к типу, который оконный менеджер никогда не оформляет (рабочий стол, панель или заставка).
   *[other] { $count } организованного окна относятся к типу, который оконный менеджер никогда не оформляет (рабочий стол, панель или заставка).
}

# Layouts preferences pane
ui-label-add-layout = Добавить раскладку
ui-button-add-layout = Добавить раскладку…
ui-layouts-added = Раскладка { $name } добавлена в конец цикла.
ui-label-remove-layout = Убрать раскладку { $name } из цикла
ui-label-move-layout = Переместить { $name }
ui-layouts-move = Переместить…
ui-layouts-move-start = В начало
ui-layouts-move-earlier = Раньше
ui-layouts-move-later = Позже
ui-layouts-move-end = В конец
ui-label-open-custom-layouts-folder = Папка раскладок
ui-layouts-custom-error-title = Ошибка пользовательской раскладки
ui-button-open-custom-layouts-folder = Открыть папку
ui-button-relaunch-now = Перезапустить сейчас
ui-label-test-notification = Проверить уведомление
ui-help-test-notification = Показывает пробное уведомление прямо сейчас в выбранном месте.
ui-button-test-notification = Проверить уведомление
ui-test-notification-message = Так выглядят уведомления Tessera.
ui-label-window-resize-interval = Шаг изменения размера
ui-tooltip-window-resize-interval = Насколько каждое сочетание клавиш увеличивает или уменьшает главную область.
error-ui-window-resize-interval = Введите процент от 1 до 100.

# Floating preferences pane
ui-label-floating-is-blacklist = Окна без правил
ui-label-float-small-windows = Делать маленькие окна плавающими
ui-tooltip-float-small-windows = Действует для любого приложения. Ширина и высота должны быть меньше значения. Минимум для упорядочивания — в { ui-tab-layouts } → { ui-label-window-minimum-width }.

# Mouse preferences pane
ui-label-mouse-follows-focus = Перемещать указатель в активированное окно
ui-tooltip-mouse-follows-focus = При переключении окон с клавиатуры указатель переходит в центр окна.
ui-label-focus-follows-mouse = Активировать окно под указателем
ui-tooltip-focus-follows-mouse = Наведение указателя на окно переводит туда ввод с клавиатуры.
ui-label-mouse-swaps-windows = Менять окна местами при перетаскивании
ui-tooltip-mouse-swaps-windows = Если отпустить над другим окном, окна поменяются местами.
ui-label-mouse-resizes-windows = Менять разделение при перетаскивании границы
ui-button-open-shortcuts = Открыть «Сочетания клавиш»
ui-tooltip-mouse-resizes-windows = Граница между окнами следует за перетаскиванием.
ui-diagram-mouse-follows-focus = Указатель перемещается в центр активированного окна.
ui-diagram-focus-follows-mouse = Окно под указателем становится активным без щелчка.
ui-diagram-mouse-swaps-windows = Два окна меняются местами.
ui-diagram-mouse-resizes-windows = Граница между двумя окнами сдвигается.

# Debug preferences pane
ui-label-show-debug-info = Показывать данные отладки
ui-tooltip-show-debug-info = Дополнительные технические подробности в журнале.
ui-button-copy-debug-info = Копировать отчёт
ui-tooltip-copy-debug-info = Копировать в буфер обмена диагностические данные о системе, дисплее и раскладках
ui-preferences-unconnected = Эти параметры ещё не подключены к сеансу. Изменения не могут быть сохранены.
error-ui-preference-number = Введите целое число от 0 до 4294967295.
error-ui-adwaita-init-failed = не удалось инициализировать libadwaita: { $reason }
error-notification-unsupported-platform = системные уведомления не поддерживаются на этой платформе
error-notification-hud-unavailable = наложение уведомлений HUD недоступно
error-notification-delivery-failed = не удалось доставить уведомление ({ $reason })
error-notification-server-silent = сервер уведомлений не ответил на последнюю доставку
ui-hint-screen-padding-asymmetric = Отступы от краёв экрана различаются по сторонам, поэтому они показаны как настроено и не могут быть изменены здесь. Чтобы изменить их, отредактируйте файл конфигурации.
ui-label-floating-applications = Шаблоны классов приложений
error-ui-rule-empty = Введите непустой шаблон и выберите приложение, прежде чем добавлять заголовок.
ui-debug-no-snapshot = Этот сеанс не предоставил снимок состояния для диагностики.
ui-feedback-retry = Попробовать снова
ui-feedback-retry-saved = Сохранено.
ui-change-no-answer = Сеанс не ответил вовремя; изменение не применено.
ui-toast-tiling-on = Организация включена.
ui-toast-tiling-off = Организация отключена.
ui-feedback-retry-failed = По-прежнему не сохранено.
ui-feedback-not-saved = Не удалось сохранить
ui-feedback-not-saved-detail-hint = Изменение остаётся на экране, но ещё не сохранено. Причина — в разделе «О программе и диагностика».
ui-feedback-not-saved-toast = Не удалось сохранить. Изменение действует сейчас, но ещё не записано.
ui-feedback-rule-not-saved-toast = Не удалось сохранить. Правила остались прежними.
ui-preference-draft-not-saved = Не сохранено и не подтверждено. Показанное здесь значение — ещё не применённый черновик.
ui-preference-pending = { $control }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = Используйте сочетания клавиш в нотации GTK, например <Control><Alt>Return. Очистите поле, чтобы отключить команду.
ui-shortcut-disabled = Выключено
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = Шифт
ui-key-super = Super
ui-key-win = Win
ui-key-space = Пробел
ui-key-return = Ввод
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = Возврат
ui-key-delete = Удалить
ui-key-insert = Вставка
ui-key-home = Начало
ui-key-end = Конец
ui-key-page-up = Стр. вверх
ui-key-page-down = Стр. вниз
ui-shortcut-change = Изменить
ui-shortcut-disable = Отключить
ui-shortcut-dialog-restore = Восстановить по умолчанию
ui-shortcuts-filter = Найти сочетание
ui-shortcuts-filter-placeholder = Напр.: раскладка или пробел
ui-shortcuts-group-layouts = Раскладки
ui-shortcuts-group-windows = Окна
ui-shortcuts-group-monitors = Экраны
ui-shortcuts-group-areas = Рабочие пространства
ui-shortcuts-group-session = Сеанс
ui-shortcuts-group-conflicts = Конфликты
ui-shortcuts-not-registered-title = Сочетания клавиш не зарегистрированы
ui-shortcuts-not-registered = Сочетания клавиш не зарегистрированы в рабочей среде, поэтому конфликты проверить не удалось, и сочетания могут не работать.
ui-shortcuts-integration-disconnected = Интеграция с оконным менеджером отключена. Изменения сохранены, сочетания клавиш будут зарегистрированы снова после повторного подключения.
ui-shortcuts-filter-all = Все
ui-shortcuts-filter-primary = Основные
ui-shortcuts-filter-conflicts = Конфликты ({ $count })
ui-shortcuts-more = Ещё…
ui-shortcuts-bases-title = Базовые сочетания
ui-shortcuts-bases-summary = модификаторы, общие для сочетаний клавиш
ui-shortcuts-bases-hint = Каждое сочетание клавиш состоит из базового сочетания и одной клавиши. Изменение базового сочетания меняет все сочетания, которые его используют.
ui-shortcuts-base = Базовое сочетание { $number }
ui-shortcuts-base-uses = { $count ->
        [one] Используется в { $count } сочетании.
        [few] Используется в { $count } сочетаниях.
        [many] Используется в { $count } сочетаниях.
       *[other] Используется в { $count } сочетания.
    }
ui-shortcuts-base-unset = Не задано. Отметьте клавиши, чтобы создать.
error-ui-modifier-group-empty = Базовому сочетанию { $number } нужна хотя бы одна клавиша.
error-ui-modifier-group-in-use = Базовое сочетание { $number } всё ещё используется сочетаниями: { $count }.
error-ui-modifier-group-shift-only = Базовому сочетанию нужна клавиша Ctrl, Alt или Super.
ui-shortcuts-empty-title = Сочетания не найдены
ui-shortcuts-empty-hint = Попробуйте другое имя или клавишу.
ui-shortcuts-bases-note = модификаторы, общие для сочетаний клавиш
ui-shortcut-change-for = Изменить сочетание для «{ $action }»
ui-shortcut-disable-for = Отключить сочетание для «{ $action }»
ui-shortcut-restore-default-for = Вернуть сочетание по умолчанию для «{ $action }»
ui-shortcut-default-again = Снова сочетание по умолчанию, потому что клавиши использует другое действие: { $names }
ui-shortcut-announce-set = Сочетание для «{ $action }»: { $combination }
ui-shortcut-announce-disabled = Сочетание для «{ $action }» отключено
ui-shortcut-collision-occupied = Уже используется: { $owner }.
ui-shortcut-collision-occupied-unknown = Уже используется другим приложением.
ui-shortcut-collision-duplicate = То же сочетание назначено другому действию Tessera.
ui-shortcut-holder-other-app = Другое приложение
ui-shortcut-holder-tessera = Другое действие Tessera
ui-shortcut-collision-grabbed = Другое приложение уже заняло это сочетание, поэтому оно не работает.
ui-shortcut-collision-system = macOS резервирует это сочетание для системного действия, поэтому оно не работает.
ui-shortcut-collision-unmapped = Система не знает эту клавишу, поэтому сочетание не работает.
ui-shortcut-collision-absent = Этой клавиши нет в текущей раскладке клавиатуры, поэтому сочетание не работает.
ui-shortcut-collision-unmodified = Эта клавиша вводит текст, поэтому GNOME не разрешает её как глобальное сочетание без Ctrl, Alt или Super. Запись остаётся в конфигурации.
error-ui-shortcut-in-use = Это сочетание уже используется: { $owner }.
error-ui-page-control-untitled = Не удалось заново построить страницу: у элемента управления { $control } нет заголовка.
ui-command-cycle-layout = Следующая раскладка
ui-command-cycle-layout-backward = Предыдущая раскладка
ui-command-shrink-main = Сжать главную область
ui-command-expand-main = Расширить главную область
ui-command-increase-main = Больше окон в главной области
ui-command-decrease-main = Меньше окон в главной области
ui-command-increase-window-max-count = Увеличить максимальное число окон
ui-command-decrease-window-max-count = Уменьшить максимальное число окон
ui-command-custom = Команда пользовательской раскладки { $number }
ui-command-focus-ccw = Фокус на предыдущее окно
ui-command-focus-cw = Фокус на следующее окно
ui-command-focus-main = Фокус на главное окно
ui-command-focus-screen-ccw = Фокус на предыдущий дисплей
ui-command-focus-screen-cw = Фокус на следующий дисплей
ui-command-swap-screen-ccw = Переместить окно на предыдущий дисплей
ui-command-swap-screen-cw = Переместить окно на следующий дисплей
ui-command-swap-ccw = Поменять местами с предыдущим окном
ui-command-swap-cw = Поменять местами со следующим окном
ui-command-swap-main = Поменять местами с главным окном
ui-command-reevaluate-windows = Упорядочить окна сейчас
ui-command-throw-space-left = Переместить окно на рабочее пространство слева
ui-command-throw-space-right = Переместить окно на рабочее пространство справа
ui-command-throw-space = Переместить окно на рабочее пространство { $number }
ui-command-focus-screen = Фокус на дисплей { $number }
ui-command-throw-screen = Переместить окно на дисплей { $number }
ui-command-toggle-float = Сделать окно плавающим или организовать
ui-command-toggle-sticky = Переключить закрепление окна в фокусе на всех рабочих пространствах
ui-command-display-current-layout = Показать текущую раскладку
ui-command-toggle-focus-follows-mouse = Переключить «активировать окно под указателем»
ui-command-toggle-tiling = Переключить организацию
ui-command-enable-tiling = Включить организацию
ui-command-disable-tiling = Выключить организацию
ui-command-select-layout = Выбрать раскладку { $layout }
ui-command-select-tall-layout = Использовать «Основная слева»
ui-command-select-wide-layout = Использовать «Основная сверху»
ui-command-select-maximized-layout = Использовать «Развёрнутое»
ui-command-select-column-layout = Использовать «Колонки»
ui-command-relaunch = Перезапустить Tessera

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = Общие
ui-nav-label-organization = Организация
ui-nav-label-input = Ввод
ui-nav-search-placeholder = Поиск
ui-nav-search-label = Поиск по параметрам
ui-nav-sections-label = Разделы
ui-nav-section-label = Раздел
ui-nav-back = Назад
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = Отменить
ui-nav-search-no-results = Ничего не найдено.
ui-nav-search-no-results-hint = Попробуйте другое слово или посмотрите в разделе «О программе и диагностика», что позволяет эта система.
ui-nav-search-nothing-found = Ничего не найдено. Попробуйте другое слово или посмотрите в разделе «О программе и диагностика», что позволяет эта система.
ui-nav-search-clear = Очистить поиск
ui-nav-result-in-section = В разделе «{ $section }»
ui-nav-search-result-count = { $count ->
    [one] { $count } результат
    [few] { $count } результата
    [many] { $count } результатов
   *[other] { $count } результатов
}
ui-footer-autosave-notice = Корректные изменения сохраняются автоматически

# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = Ваш цикл раскладок и где используется каждая.
ui-header-desc-shortcuts = Любой команде Tessera можно назначить сочетание клавиш. Ищите по действию или клавише. Запись идёт прямо в строке.
ui-header-desc-mouse = У каждого параметра описано его действие. У каждого жеста есть клавиатурная команда.

# Where an adjustment ends up
ui-destination-saved = Сохранено
ui-destination-session = В этом сеансе
ui-destination-unavailable = Недоступно
ui-destination-saved-hint = Это изменение записывается в файл конфигурации и сохраняется после перезапуска.
ui-destination-session-hint = Это изменение действует только в текущем сеансе и забывается при следующем запуске.
ui-destination-unavailable-hint = Этот параметр пока нельзя изменить, поэтому он остаётся как есть.

# Разрешение «Универсальный доступ» в macOS
ui-permissions-title = Разрешения
ui-permission-accessibility-title = Универсальный доступ
ui-permission-accessibility-purpose = Tessera нужен универсальный доступ, чтобы перемещать окна других приложений и изменять их размер. Без него ни одно окно не затрагивается.
ui-permission-status = Состояние: { $state }
ui-permission-state-granted = Выдано
ui-permission-state-denied = Не выдано
ui-permission-state-revoked = Отозвано
ui-permission-state-unknown = Неизвестно
ui-permission-granted = Разрешение выдано
ui-permission-granted-tiling-on = Tessera упорядочивает ваши окна.
ui-permission-granted-tiling-off = Упорядочение окон выключено. Чтобы включить его, используйте переключатель в строке заголовка.
ui-permission-revoked-hint = Доступ отозван в Системных настройках. Управление окнами приостановлено, пока доступ не будет выдан снова.
ui-permission-denied-hint = Если вы уже разрешили Tessera, а доступ по-прежнему не выдан, в разделе «Конфиденциальность и безопасность» > «Универсальный доступ» удалите Tessera и добавьте её снова.
ui-permission-denied-hint-override = Если вы уже разрешили Tessera, а доступ по-прежнему не выдан, в разделе «Конфиденциальность и безопасность» > «Обход защиты системы и приложений» удалите Tessera и добавьте её снова.
ui-permission-request = Запросить доступ
ui-permission-open-settings = Открыть Системные настройки
ui-permission-benefit-arrange = Перемещает окна и меняет их размер по вашим раскладкам
ui-permission-benefit-no-recording = Никогда не записывает экран
ui-permission-benefit-local = Сведения об окнах остаются на вашем Mac

# Section groups and states
ui-section-mouse-focus = Фокус и указатель
ui-section-mouse-movement = Перетаскивание
ui-section-destination-group = { $title } ({ $destination })
ui-section-general-monitors = Дисплеи
ui-section-application-notifications = Уведомления
ui-section-application-language-look = Язык и оформление
ui-section-application-startup-tray = Запуск и трей
ui-section-spacing-between-windows = Между окнами
ui-section-spacing-screen-edges = Края экрана
ui-section-spacing-usable-area = Доступная область
ui-section-spacing-title-bars = Заголовки окон
ui-fold-more-options = Дополнительные параметры
ui-fold-spacing-more-summary = Умные отступы, встроенный экран
ui-spacing-preview-description = Иллюстрация отступов
ui-spacing-preview-alt = Предпросмотр: { $layout } с полем { $gap } { $unit } и отступом от края { $edge } { $unit }
ui-hint-window-margin-stored = Сохранено: { $px } { $unit }. Снова применяется при включении полей.
ui-debug-report-settings = Параметры
ui-section-debug-summary = Сеанс
ui-section-debug-details = Отчёт
ui-section-layouts-cycle = Ваш цикл
ui-section-layouts-initial = При запуске
ui-section-layouts-new-windows = Новые окна и настройки
ui-section-layouts-capacity = Когда окна не помещаются
ui-section-layouts-monitors = Экраны
ui-section-layouts-custom = Пользовательские раскладки
ui-layouts-fold-new-windows = где открываются и шаг сочетаний клавиш
ui-layouts-fold-capacity = пределы и что делать
ui-layouts-fold-custom = папка со скриптами
ui-label-initial-layout = Начальная раскладка
ui-tooltip-initial-layout = Используется, когда нет запомненной раскладки.
ui-layouts-in-use = Используется
ui-layouts-cycle-order = порядок: { $keys }
ui-layouts-add-row = + Добавить раскладку…
ui-section-layouts-available = Доступные раскладки
ui-layout-in-cycle = Уже в цикле раскладок
ui-layout-mark-default = По умолчанию
ui-layout-preview-description = Схема раскладки. Это не фактически применённая геометрия окон.
ui-section-layouts-preview = Предпросмотр
ui-layouts-in-use-in = Используется на { $areas }
ui-layout-tall-description = Главное окно слева, остальные выстроены справа.
ui-layout-tall-right-description = Главное окно справа, остальные выстроены слева.
ui-layout-wide-description = Главное окно сверху, остальные в ряд под ним.
ui-layout-two-pane-description = Два окна рядом. Остальные остаются позади второго.
ui-layout-two-pane-right-description = Главное окно справа, все остальные делят левую сторону.
ui-layout-three-column-left-description = Главное окно в левой колонке, остальные распределены по двум колонкам.
ui-layout-middle-wide-description = Главное окно посередине, остальные — в колонках по обе стороны.
ui-layout-three-column-right-description = Главное окно в правой колонке, остальные распределены по двум колонкам.
ui-layout-four-column-left-description = Четыре колонки, главное окно во второй.
ui-layout-four-column-right-description = Четыре колонки, главное окно в третьей.
ui-layout-maximized-description = Одно окно за раз занимает весь экран.
ui-layout-column-description = Окна рядом друг с другом; главная область задаёт ширину первых.
ui-layout-row-description = Окна друг над другом; главная область задаёт высоту первых.
ui-layout-floating-description = В этой раскладке Tessera не размещает окна.
ui-layout-widescreen-tall-description = Главные окна колонками во всю высоту слева, остальные выстроены справа.
ui-layout-widescreen-tall-right-description = Главные окна колонками во всю высоту справа, остальные выстроены слева.
ui-layout-bsp-description = Каждое новое окно делит пространство предыдущего окна пополам.
ui-layout-grid-description = Каждое окно получает равную часть экрана.
ui-layout-centered-description = Одно окно стоит по центру; при нескольких главное окно посередине.
ui-layout-adaptive-columns-description = Число колонок зависит от физической ширины монитора.
ui-section-empty-shortcuts = Для этой команды не задано ни одного сочетания клавиш.

# Diagnostics
ui-debug-refresh = Обновить диагностику
ui-debug-refreshed = Снимок состояния обновлён.
ui-debug-copy-confirmed = Отчёт скопирован в буфер обмена.
ui-debug-privacy-warning = Этот отчёт описывает текущий сеанс: версии, окружение, состояние сеанса, классы окон и геометрию. В него никогда не попадают заголовки окон и абсолютные пути.
ui-debug-snapshot-missing = Этот сеанс пока не предоставил снимок состояния.
ui-debug-snapshot-collected = Снимок состояния получен из текущего сеанса.
ui-debug-snapshot-failed = Не удалось получить снимок состояния. Подробности ниже описывают интерфейс.
ui-section-debug-problems = Проблемы
ui-section-debug-recovery = Восстановление
ui-section-debug-advanced = Расширенный журнал
ui-debug-recovery-relaunch-keeps = Настройки и сохранённые раскладки сохраняются. Окна возвращаются на свои места, и Tessera упорядочивает их заново.
ui-debug-recovery-reset-layouts-keeps = Возвращает раскладки к тем, что задаёт файл конфигурации, и заново упорядочивает окна. Ваши настройки и файл остаются прежними.
ui-reset-layouts-confirm-title = Восстановить раскладки?
ui-reset-layouts-confirm-body = Цикл и раскладки рабочих пространств вернутся к тому, что задаёт файл конфигурации. Правила и другие настройки останутся прежними.
ui-reset-layouts-confirm = Восстановить
ui-reset-layouts-cancel = Отмена
ui-reset-layouts-done = Раскладки восстановлены. Правила и другие настройки сохранены.
ui-debug-session-windows = Окна в этом сеансе: { $count }
ui-debug-session-row-layout = Раскладка
ui-debug-session-row-windows = Упорядоченные окна
ui-button-debug-open-shortcuts = Показать в сочетаниях клавиш
ui-debug-conflicts-count = { $count ->
    [one] { $count } конфликт сочетаний клавиш
    [few] { $count } конфликта сочетаний клавиш
    [many] { $count } конфликтов сочетаний клавиш
   *[other] { $count } конфликтов сочетаний клавиш
}
ui-debug-divergence-frame-mismatch = Окно { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } находится в { $observed } вместо { $requested }. { $exhausted ->
        [true] Tessera прекратила попытки после { $attempts ->
            [one] { $attempts } попытки
            [few] { $attempts } попыток
            [many] { $attempts } попыток
           *[other] { $attempts } попытки
        }.
       *[other] Попытка { $attempts }.
    }
ui-debug-divergence-still-mapped = Окно { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } всё ещё отображается на экране, хотя Tessera его свернула. { $exhausted ->
        [true] Tessera прекратила попытки после { $attempts ->
            [one] { $attempts } попытки
            [few] { $attempts } попыток
            [many] { $attempts } попыток
           *[other] { $attempts } попытки
        }.
       *[other] Попытка { $attempts }.
    }
ui-debug-divergence-wrong-workspace = Окно { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } находится на { $observed } вместо { $expected }. { $exhausted ->
        [true] Tessera прекратила попытки после { $attempts ->
            [one] { $attempts } попытки
            [few] { $attempts } попыток
            [many] { $attempts } попыток
           *[other] { $attempts } попытки
        }.
       *[other] Попытка { $attempts }.
    }
ui-debug-divergence-missing = Окно { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } имеет ожидающий запрос, но его больше нет в списке окон.
ui-debug-observation-stage-snapshot = Не удалось прочитать список окон: { $detail }
ui-debug-observation-stage-event-drain = Не удалось прочитать события оконного менеджера: { $detail }
ui-debug-observation-stage-workspace-data = Не удалось прочитать рабочие пространства: { $detail }
ui-debug-observation-stage-active-window = Не удалось прочитать активное окно: { $detail }
ui-debug-observation-stage-lock-modifier-masks = Не удалось прочитать клавиши-модификаторы блокировки (Caps Lock, Num Lock): { $detail }
ui-debug-observation-stage-window-metadata = Не удалось прочитать класс и тип окна: { $detail }
ui-debug-observation-stage-work-area = Не удалось прочитать рабочую область дисплея: { $detail }
ui-debug-observation-stage-settle = Не удалось прочитать ответ на запрос геометрии: { $detail }
ui-debug-observation-stage-integration = Интеграция с оконным менеджером недоступна, организация окон приостановлена до восстановления связи: { $detail }
ui-debug-observation-stage-window-list = У Tessera есть разрешение «Универсальный доступ», но окна ни одного другого приложения прочитать не удалось. Удалите Tessera в Системных настройках в разделе «Конфиденциальность и безопасность» > «Универсальный доступ», откройте Tessera снова и выдайте разрешение ещё раз.
ui-debug-observation-stage-window-list-override = У Tessera есть разрешение «Универсальный доступ», но окна ни одного другого приложения прочитать не удалось. Удалите Tessera в Системных настройках в разделе «Конфиденциальность и безопасность» > «Обход защиты системы и приложений», откройте Tessera снова и выдайте разрешение ещё раз.
ui-debug-observation-stage-window-read = Tessera не может прочитать окно, которое продолжает давать сбой ({ $detail }). Приложение перестало его ждать и теперь использует его последнюю известную позицию и размер. Обычно помогает закрыть и снова открыть окно.
ui-debug-operation-absent = Организация окон выключена. Возможность «{ $operation }» недоступна в этом сеансе.
ui-operation-window-enumerate = получение списка окон
ui-operation-window-observe = наблюдение за окнами
ui-operation-window-geometry-read = чтение геометрии окон
ui-operation-window-move = перемещение окон
ui-operation-window-resize = изменение размера окон
ui-operation-window-focus-read = чтение окна в фокусе
ui-operation-output-enumerate = получение списка дисплеев
ui-operation-output-geometry-read = чтение геометрии дисплеев
ui-operation-output-observe = наблюдение за дисплеями
ui-debug-config-preferences-undecodable = Сохранённые настройки не удалось прочитать, поэтому показаны значения по умолчанию. Сохранённые значения не изменены.
ui-debug-config-bindings-undecodable = Сохранённые сочетания клавиш не удалось прочитать, поэтому ни одно не показано. Сохранённые значения не изменены.
ui-debug-workspace-index-out-of-range = Сохранённая раскладка указывает рабочее пространство с индексом { $index }, которого нет на этом рабочем столе. Она игнорируется.
ui-debug-workspace-assignment-out-of-range = Окно { $window } назначено рабочему пространству с индексом { $index }, которого нет на этом рабочем столе.
ui-debug-workspace-assignment-without-workspaces = Окно { $window } назначено рабочему пространству, но его дисплей показывает одни и те же окна во всех рабочих пространствах.
ui-debug-rule-monitor-unavailable = Правило не смогло переместить окно { $window } на заданный монитор.
ui-debug-rule-workspace-unavailable = Правило не смогло переместить окно { $window } на заданное рабочее пространство.
ui-debug-rule-monitor-ambiguous = Правилу для окна { $window } соответствует несколько подключённых мониторов.

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = промежутки интервалы
ui-search-synonym-panels = панель полоса док перекрывает закрывает
ui-search-synonym-margins = поля поле
ui-search-synonym-monitors = мониторы монитор выходы выход
ui-search-synonym-layouts = раскладки раскладка
ui-search-synonym-shortcuts = сочетания сочетание комбинации комбинация клавиши клавиша
ui-search-synonym-floating = плавающие плавающий
ui-search-synonym-mouse = мышь
ui-search-synonym-debug = отладка
ui-search-synonym-padding = отступ отступы
ui-search-synonym-padding-sides = сверху справа снизу слева экран отступ от верхнего правого нижнего левого края экрана
ui-search-synonym-cycle = цикл
ui-search-synonym-language = язык локаль перевод
ui-search-synonym-notifications = уведомления уведомление hud
ui-search-synonym-overflow = переполнение поведение избыток
ui-search-synonym-overflow-warning = переполнение предупреждение оповещение сообщение
ui-search-synonym-tiling = мозаика тайлинг плитки
ui-search-synonym-main-area = основная область главная панель мастер
ui-search-synonym-workspaces = рабочий стол рабочее пространство рабочие столы

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = Перемещать окна между рабочими пространствами
ui-search-entry-move-between-monitors = Перемещать окна между дисплеями
ui-search-entry-follow-to-area = Переходить вместе в рабочее пространство назначения
ui-search-entry-layouts-cycle = Цикл раскладок
ui-search-entry-test-rule = Проверить правило на открытом окне
ui-search-entry-area-rules-order = Порядок правил рабочих пространств
ui-search-entry-window-margins = Поля между окнами
ui-search-entry-reserved-area = Область, занятая панелями
ui-search-entry-swap-on-drag = Менять местами при перетаскивании
ui-search-entry-tray-icon = Значок в трее
ui-search-entry-notices = Уведомления и экранные сообщения
ui-search-entry-notice-duration = Время экранного сообщения
ui-search-entry-version-environment = Версия и окружение
ui-search-entry-restore-layouts = Восстановить раскладки

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = Переместить на другой дисплей
ui-overflow-policy-float = Оставить плавающими
ui-overflow-policy-shrink-neighbors = Уменьшить соседние
ui-overflow-policy-minimize = Свернуть
ui-overflow-policy-label = При превышении лимита
ui-overflow-hud-warning-label = Предупреждать при достижении лимита
ui-overflow-policy-help = Что делать с лишними окнами.
ui-overflow-hud-warning-help = Показывает уведомление при применении.
hud-overflow-applied = Достигнут предел числа окон: { $policy } для окна { $window }
hud-size-limit-floated = Окно { $window } не помещается в свои пределы размера и теперь плавающее
hud-windows-do-not-fit = Окна дисплея { $output } не помещаются
hud-minimum-size-does-not-fit = Минимальный размер окна из настроек не помещается на дисплее { $output }
hud-resize-clamped = Окно { $window } достигло предела размера
hud-reorganized = { $count ->
    [one] { $count } окно на месте
    [few] { $count } окна на месте
    [many] { $count } окон на месте
   *[other] { $count } окна на месте
}
hud-reorganized-nothing = Окна уже на своих местах
hud-reorganized-returned = Снова в раскладке: { $windows }
hud-reorganized-waiting = Нет места в раскладке: { $windows }
hud-reorganized-blocked = Дисплей { $output } не упорядочен: { $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = Открытые окна не найдены.
ui-window-picker-unsupported = Эта оконная система не может перечислить открытые окна. Введите приложение (класс, bundle id или имя) вручную.
ui-window-picker-failed = Не удалось прочитать открытые окна. { $detail }
ui-window-list-error-window-gone = Окно закрылось во время чтения. Повторите попытку.
ui-window-list-error-protocol = Оконная система не ответила на запрос { $operation }: { $detail }
ui-window-list-error-malformed = Окно опубликовало недопустимое свойство { $property }: { $detail }
ui-window-list-error-other = Оконная система сообщила об ошибке: { $detail }
ui-window-picker-no-title = (заголовок не показан)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = Щёлкнуть по окну
ui-tooltip-pick-by-click = Щёлкните по любому окну, чтобы заполнить его класс приложения. Esc отменяет выбор. Через { $seconds ->
        [one] { $seconds } секунду
        [few] { $seconds } секунды
        [many] { $seconds } секунд
       *[other] { $seconds } секунды
    } выбор отменяется.
ui-click-pick-waiting = Щёлкните по нужному окну… Esc отменяет выбор.
ui-click-pick-cancelled = Окно не выбрано.
ui-click-pick-failed = Не удалось выбрать окно. { $detail }
ui-click-pick-unnamed = Окно не указывает своё приложение.
ui-click-pick-picked = Окно выбрано щелчком: { $app }. Esc отменил бы выбор.

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = конфликт сочетаний клавиш: { $chord } уже назначено для { $command }
log-warning-events-session-invalidated = сеанс признан недействительным. Организация окон приостановлена до получения проверенного снимка состояния
log-warning-effects-dropped-session-resync = Сейчас окна не упорядочиваются: Tessera ожидает повторного чтения окон после изменения сеанса. Работа возобновится автоматически.
log-warning-events-permission-revoked = разрешение универсального доступа отозвано. Управление окнами приостановлено, пока оно не будет выдано снова
log-info-events-permission-granted = разрешение универсального доступа выдано. Управление окнами возобновлено
log-warning-events-backend-reopen-failed = не удалось заново открыть бэкенд управления окнами после изменения разрешения
log-info-backend-experimental = этот бэкенд управления окнами экспериментальный и пока не поддерживается
log-warning-shortcut-collision-duplicate = конфликт сочетаний клавиш: { $chord } назначено нескольким действиям Tessera
log-warning-shortcut-collision-grabbed = конфликт сочетаний клавиш: { $chord } уже занято другим приложением
log-warning-shortcut-collision-system = конфликт сочетаний клавиш: { $chord } зарезервировано системным сочетанием
log-warning-shortcut-collision-unresolved = конфликт сочетаний клавиш: { $chord } нельзя зарегистрировать: { $reason }
log-warning-shortcut-unresolved-unmapped = у клавиши нет известного keysym
log-warning-shortcut-unresolved-absent = клавиши нет в текущей раскладке клавиатуры
log-warning-shortcut-unresolved-unmodified = клавиша вводит текст и не сочетается с Ctrl, Alt или Super (не поддерживается в GNOME)

ui-label-per-workspace-layouts = Запоминать раскладку для каждого рабочего пространства
ui-label-workspace-assignments = Назначение окон рабочим пространствам
ui-label-assignment-id = Приложение

ui-help-workspace-layouts = Каждое рабочее пространство возвращается к своему выбору.
ui-disabled-per-workspace-layouts = Включите «{ ui-label-per-workspace-layouts }», чтобы выбрать раскладку для этого рабочего пространства.
error-ui-provider-no-display = нет дисплея: DISPLAY и WAYLAND_DISPLAY не заданы
error-ui-provider-winui-runtime-files-missing = файлы среды выполнения WinUI 3 отсутствуют рядом с исполняемым файлом
error-ui-provider-winui-framework-not-installed = среда выполнения WinUI 3 не установлена
error-ui-provider-not-compiled = поставщик для этой платформы не включён в эту сборку
error-ui-provider-iced-renderers-failed = не удалось запустить ни графический, ни программный рендерер
error-ui-provider-adwaita-cannot-load = не удаётся загрузить { $path }: { $error }
error-ui-provider-adwaita-no-version = { $path } не сообщает версию: { $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } старше минимальной версии { $minimum }
error-ui-provider-adwaita-lacks = в libadwaita { $version } отсутствует { $name }
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } нет в системных каталогах библиотек, в которых только и ищет процесс с повышенными правами
error-ui-provider-adwaita-unsafe = расположение libadwaita { $path } не открыто, потому что { $fault ->
    [writable] в него может писать группа или любой пользователь
    [owner] оно принадлежит другому пользователю
   *[kind] это не тот тип объекта файловой системы
}
error-ui-provider-plugin-missing = плагин интерфейса { $path } не установлен
error-ui-provider-plugin-cannot-load = не удалось загрузить плагин интерфейса { $path }: { $error }
error-ui-provider-plugin-entry-no-header = функция входа плагина интерфейса не вернула заголовок
error-ui-provider-plugin-entry-unaligned-header = функция входа плагина интерфейса вернула невыравненный заголовок
error-ui-provider-plugin-entry-invalid-factories = функция входа плагина интерфейса вернула недопустимые фабрики
error-ui-provider-plugin-mismatch = плагин интерфейса { $path } — { $found }, а для этой сборки нужен { $expected }
error-ui-provider-plugin-unsafe = расположение плагина интерфейса { $path } не открыто, потому что { $fault ->
        [writable] в него может писать группа или любой пользователь
        [owner] оно принадлежит другому пользователю
       *[kind] это не тот тип объекта файловой системы
    }
error-ui-provider-not-desktop-toolkit = это не инструментарий рабочего стола { $desktop }
error-ui-provider-not-desktop-toolkit-unnamed = это не инструментарий этой сессии: она не указывает рабочий стол
error-ui-macos-preferences-open = не удалось открыть окно параметров: { $reason }
log-ui-windows-tray-menu-build-failed = не удалось создать меню системного лотка: { $detail }
error-ui-macos-preferences-main-thread = окну параметров нужен главный поток
error-ui-macos-preview-main-thread = для предпросмотра нужен главный поток
error-ui-macos-preview-bitmap = не удалось выделить растр предпросмотра
error-ui-macos-preview-png = не удалось закодировать PNG предпросмотра
error-ui-macos-preview-write = не удалось записать PNG предпросмотра ({ $reason })
error-ui-adwaita-no-color-scheme = у AdwStyleManager нет свойства color-scheme
error-ui-adwaita-no-color-scheme-value = у AdwColorScheme нет значения {$nick}
error-ui-adwaita-missing-symbol = в libadwaita нет символа {$symbol}
error-ui-win32-runtime-window-create = не удалось создать окно среды выполнения
error-ui-win32-no-runtime-window = нет окна среды выполнения, через которое можно разбудить интерфейс
error-ui-macos-pasteboard-refused = буфер обмена отклонил текст
error-ui-macos-pasteboard-unavailable = для буфера обмена нужен хост macOS
error-ui-macos-preferences-unavailable = окно параметров AppKit существует только в macOS
error-ui-macos-run-loop-descriptor = цикл выполнения не смог отслеживать дескриптор (CFFileDescriptorCreate завершилась ошибкой)
error-ui-macos-run-loop-source = цикл выполнения не смог отслеживать дескриптор (CFFileDescriptorCreateRunLoopSource завершилась ошибкой)
error-ui-macos-no-run-loop = нет текущего цикла выполнения
error-ui-macos-status-item-main-thread = элемент строки состояния требует основного потока
error-ui-macos-status-symbol-missing = не удалось прочитать изображение значка строки меню `{ $name }`
error-ui-macos-status-item-no-button = у элемента строки состояния нет кнопки
error-ui-win32-clipboard-lock = блок буфера обмена не удалось заблокировать
error-ui-qt-watch-refused = Qt не смог отслеживать дескриптор
error-ui-adwaita-gtk-not-initialized = GTK не инициализирован в этом потоке
error-ui-adwaita-style-manager-null = adw_style_manager_get_default вернула null
log-ui-provider-adwaita-left-out = оформление libadwaita не используется: { $reason }
log-ui-provider-portal-unavailable = портал оформления рабочего стола недоступен. Используется тема GTK
log-warning-app-descriptor-duplicate = дескриптор бэкенда нельзя дублировать. Вместо этого используется опрос
log-warning-app-descriptor-watch = дескриптор бэкенда нельзя отслеживать. Вместо этого используется опрос
log-warning-app-wake-channel-duplicate = канал пробуждения нельзя дублировать. Ввод из других потоков ждёт очередного такта
log-warning-app-wake-channel-watch = канал пробуждения нельзя отслеживать. Ввод из других потоков ждёт очередного такта
log-warning-app-backend-retry = согласование бэкенда не удалось. Повторная попытка
log-warning-app-tray-unavailable = системный лоток недоступен. Работа продолжается без него
log-warning-app-autostart-state-unreadable = не удалось прочитать состояние автозапуска
log-warning-decorations-change-failed = не удалось изменить оформление окна
log-warning-decorations-restore-forgotten-failed = не удалось восстановить оформление забытого окна
log-warning-decorations-release-failed = не удалось освободить оформление окна
log-warning-decorations-hold-frames-snapshot-failed = геометрия окон не удержана после восстановления оформления
log-warning-decorations-hold-frames-reconcile-failed = геометрия окон не удержана после восстановления оформления
log-warning-decorations-fullscreen-unfinished-at-exit = оформление полноэкранного окна не восстановлено к выходу
log-warning-decorations-restore-failed = не удалось восстановить оформление окна
log-warning-decorations-restore-no-frame = рамка окна не появилась вовремя. Сохранённые подсказки остаются для последующего восстановления
log-warning-preferences-create-dir-failed = не удалось создать папку раскладок
log-warning-preferences-open-folder-failed = не удалось открыть папку в файловом менеджере
log-warning-diagnostics-observation-failed = не удалось получить наблюдаемое состояние
log-warning-effects-transient-tiling-failed = не удался временный эффект организации
log-warning-events-shortcut-names-no-command = сочетание клавиш не указывает команду
log-warning-events-shortcut-reregister-failed = не удалось повторно зарегистрировать сочетания клавиш
log-warning-events-shortcut-needs-accessibility = сочетание проигнорировано: нет разрешения «Универсальный доступ» (Системные настройки > Конфиденциальность и безопасность > Универсальный доступ)
log-warning-events-shortcut-needs-accessibility-override = сочетание проигнорировано: нет разрешения «Универсальный доступ» (Системные настройки > Конфиденциальность и безопасность > Обход защиты системы и приложений)
log-warning-events-mouse-swap-failed = не удалось поменять окна местами мышью
log-warning-events-mouse-resize-failed = не удалось изменить размер окна мышью
log-debug-events-ignored-stale-shortcut-event = пропущено устаревшее событие сочетания клавиш
log-debug-events-ignored-stale-geometry-outcome = пропущен устаревший результат изменения геометрии
log-debug-events-ignored-focus-for-vanished-window = пропущен фокус для исчезнувшего окна
log-debug-events-pointer-resize-received = изменение размера указателем получено
log-debug-events-pointer-resize-ignored = изменение размера указателем проигнорировано: в пакете есть более позднее изменение окна
log-debug-events-pointer-resize-applied = изменение размера указателем применено к разделениям
log-debug-events-pointer-resize-ratio = изменение размера указателем рекомендует долю главной области
log-debug-events-pointer-resize-kept = ни одно соотношение не воспроизводит новый размер, раскладка сохранена
log-debug-hud-pointer-unreadable = не удалось определить положение указателя, поэтому экранное уведомление выбирает экран без учёта указателя
log-debug-overflow-learned-window-minimum-size = определён минимальный размер окна
log-debug-overflow-learned-window-size-ceiling = определён предел размера окна
log-debug-overflow-dropped-window-size-ceiling = обнаруженный предел размера окна сброшен
log-warning-overflow-ignored-move = пропущено перемещение из-за переполнения
log-warning-pick-cancel-failed = не удалось отменить выбор щелчком
log-warning-kwin-origin-uid-unreadable = проверка источника KWin не может прочитать uid этого процесса, поэтому интеграция с KWin остаётся недоступной
log-warning-shortcuts-action-unsupported = неизвестное действие сочетания клавиш
log-warning-startup-no-wake-channel = нет канала пробуждения. Системный лоток и сигналы ждут следующего такта
log-warning-hud-placement-unsupported = экранное уведомление нельзя разместить в этом сеансе. Оно появляется там, где его покажет композитор
log-warning-hud-above-unsupported = этот сеанс не может держать экранное уведомление поверх других окон. Оно располагается как любое другое окно
log-warning-startup-first-layout-pass-failed = первый проход раскладки не удался. Готовность ждёт следующей попытки
log-warning-kwin-hello-unverified = Hello скрипта KWin от { $peer } отклонён: вызывающий не признан KWin: { $detail }
log-warning-kwin-hello-incompatible = Hello скрипта KWin от { $peer } отклонён: несовместимый узел: { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = командная строка разобрана
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = коррекция пропущена: окно исчезло
log-debug-effects-divergence = зафиксировано расхождение согласования
log-debug-effects-correction-sent = коррекция отправлена оконному менеджеру
log-debug-effects-give-up = согласование прекратило попытки для команды окна
log-debug-effects-pending-confirmation = команда кадра доставлена, ожидается подтверждение
log-debug-effects-clamp-explained = ограничение рамки оконным менеджером объяснено
log-debug-effects-settle-outcome = запрос геометрии завершён оконным менеджером
log-debug-effects-relayout = повторная раскладка после наблюдаемого такта, переупорядочение всех дисплеев
log-debug-effects-output-plan = план рамок, назначенный дисплею
log-debug-feedback-relayout-rate = причины перекомпоновки за последнюю секунду
log-debug-feedback-output-change = окно сменило дисплей, пока его заказ рамки не выполнен
log-debug-feedback-short-lived = организованное окно исчезло вскоре после принятия
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = запрос геометрии не вернул пригодного наблюдаемого состояния
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = пространство идентификаторов дисплеев ядра исчерпано
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = в конфигурации сочетаний клавиш указана неопределённая группа модификаторов { $modifier }
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = в конфигурации сочетаний клавиш используется неизвестная клавиша-модификатор { $modifier }
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = операция «{ $operation }» над сочетанием клавиш ожидает подтверждения ({ $id })
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = операция «{ $operation }» над сочетанием клавиш отклонена ({ $reason })
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = операция «{ $operation }» над сочетанием клавиш не поддерживается ({ $reason })
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = операция «{ $operation }» над сочетанием клавиш выполнена частично ({ $detail })
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = недопустимое или неподдерживаемое сочетание клавиш
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = нет свободной группы модификаторов для этого сочетания клавиш без изменения других назначений
error-config-shortcut-update-failed = не удалось обновить сочетание клавиш: { $registration }. Откат конфигурации: { $config }. Откат активного сочетания клавиш: { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = Этот оконный менеджер не может регистрировать сочетания клавиш, поэтому сочетание не сохранено.
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = откат выполнен
# An observation record naming the output whose geometry failed.
error-observation-output-failed = дисплей { $id }: { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = окно { $id }: { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = бэкенд не сообщает метаданные окон, поэтому правила окон и назначения рабочих пространств не могут сработать
# A folder path does not name an existing directory.
error-ui-folder-not-directory = не является каталогом
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = доставка завершилась сбоем
error-app-ui-no-provider-available = нет поставщика интерфейса, способного обслужить этот сеанс
error-ui-winui-run = не удалось запустить интерфейс WinUI 3 ({ $reason })
error-ui-winui-callback-panicked = обратный вызов WinUI 3 завершился непредвиденной ошибкой ({ $reason })
error-ui-win32-hud-open = не удалось открыть окно HUD ({ $reason })
error-ui-qt-preferences-open = не удалось открыть окно параметров ({ $reason })
error-ui-qt-hud-open = не удалось открыть окно HUD ({ $reason })
error-ui-qt-qml-engine-not-running = движок QML не запущен

# About section
ui-tab-about-diagnostics = О программе и диагностика
ui-header-desc-about = Версия, что позволяет эта система и что делать, если что-то не работает.
ui-search-synonym-about = о программе версия лицензия
ui-search-synonym-environment = окружение среда wayland x11 композитор
ui-tab-spacing = Отступы
ui-header-desc-spacing = Отступы между окнами, края экрана и заголовки окон.
ui-header-desc-spacing-no-title-bars = Отступы между окнами и края экрана.
ui-search-synonym-appearance = внешний вид стиль тема интерфейс
ui-label-ui-style = Стиль настроек
ui-tooltip-ui-style = Набор элементов управления, используемый в этом окне.
ui-style-next-start = Вступит в силу при следующем запуске Tessera.
ui-ui-style-auto = Автоматически (лучший для этого рабочего стола)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = Версия
ui-label-about-license = Лицензия
ui-label-about-interface = Интерфейс
ui-label-about-session = Окружение
ui-label-about-window-manager = Оконный менеджер
ui-label-about-language = Язык
ui-section-about-system = Эта система
ui-button-about-view-license = Показать лицензию
ui-button-about-third-party-licenses = Лицензии третьих сторон
ui-button-about-copy = Копировать версию и окружение
ui-about-copy-confirmed = Версия и окружение скопированы в буфер обмена.
ui-about-unknown = Не сообщается
ui-about-gnome-shell-extension = GNOME Shell (расширение Tessera)
ui-about-kwin-script = KWin (скрипт Tessera)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — отчёт
ui-report-interface = Интерфейс: { $value }
ui-report-session = Сеанс: { $value }
ui-report-tiling-on = Организация окон: включена
ui-report-tiling-off = Организация окон: выключена
ui-report-monitors = Экраны: { $count }
ui-report-windows = Окна: { $count }
ui-report-rules = Правила: { $count }
ui-report-cycle = Цикл: { $layouts }
ui-report-capability-available = { $capability }: доступно
ui-report-capability-unavailable = { $capability }: недоступно
ui-report-capability-workspaces = Рабочие пространства (список и перемещение)
ui-report-capability-click-picker = Выбор окна одним щелчком
ui-report-capability-tray = Значок в трее
ui-report-capability-agents = Мост для ИИ-агентов
ui-report-privacy = Без заголовков окон и путей.
error-mcp-listen-failed = не удалось запустить MCP-слушатель
ui-preferences-mcp-enabled = Разрешить агентам подключаться
ui-preferences-mcp-off-hint = Tessera не открывает соединений для агентов.
ui-preferences-mcp-mode = Что могут делать агенты
ui-preferences-mcp-mode-read-only = Только чтение
ui-preferences-mcp-mode-control = Управление
ui-preferences-mcp-tools-title = Разрешённые инструменты
ui-preferences-mcp-tools-read = Чтение
ui-preferences-mcp-tools-control = Управление
ui-preferences-mcp-tools-count = { $chosen ->
    [one] { $chosen } инструмент разрешён из { $total }
    [few] { $chosen } инструмента разрешено из { $total }
    [many] { $chosen } инструментов разрешено из { $total }
   *[other] { $chosen } инструментов разрешено из { $total }
}
error-ui-preferences-mcp-tools-empty = Оставьте отмеченным хотя бы один инструмент. Чтобы отключить всё, используйте переключатель выше.
error-mcp-socket-unsafe = папка сокета MCP открыта для других пользователей, поэтому MCP-сервер не запущен
ui-preferences-mcp-status-on = Принимает подключения
ui-preferences-mcp-status-off = Выключено
ui-preferences-mcp-status-read-only = Режим «Только чтение»: агент только видит окна.
ui-preferences-mcp-status-control = Режим «Управление»: агент может перемещать, фокусировать и делать плавающими окна.
ui-preferences-mcp-status-running = MCP-сервер работает
ui-preferences-mcp-status-failed = Не удалось запустить MCP-сервер
ui-preferences-mcp-status-unsupported = MCP-сервер доступен только в Linux, macOS и Windows
ui-preferences-mcp-status-not-in-build = MCP-сервер не входит в эту сборку; он входит в Tessera Pro
error-config-invalid-output-layout = раскладки по дисплеям заданы неверно и не были применены
error-app-layout-malformed = раскладка не сохранена: в конфигурации задано неверное значение
error-config-rule-selector-unsupported = селектор правила { $field } никогда не заполняется бэкендом { $backend }, поэтому правило не совпадает ни с одним окном

# Страница правил
ui-tab-rules = Правила
ui-header-desc-rules = Что делать с открывающимися окнами. Сейчас ничего не сдвинется без вашей команды.
ui-search-synonym-rules = правило правила назначение
ui-label-rules-list = Правила для окон
ui-rules-mode-tile-unlisted = Упорядочивать
ui-rules-mode-tile-unlisted-hint = Попадают в раскладку, кроме исключений.
ui-rules-mode-float-unlisted = Оставлять плавающими
ui-rules-mode-float-unlisted-hint = Остаются свободными, кроме исключений.
ui-rules-condition-app = все окна
ui-rules-condition-title-contains = заголовок содержит «{ $title }»
ui-rules-condition-title-exact = заголовок — «{ $title }»
ui-rules-condition-regex = заголовок соответствует { $pattern }
ui-rules-effect-float = Оставить плавающим
ui-rules-effect-workspace = Открыть на { $workspace }
ui-rules-effect-both = Плавает на { $workspace }
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = Отменить
ui-rules-removed = Правило удалено.
ui-rules-picked-by-click = Окно выбрано щелчком: { $app }.
ui-rules-restored = Правило восстановлено со всеми полями и на прежнем месте.
ui-rule-disabled-kept = Правило отключено. Оно остаётся сохранённым.
ui-rules-empty-action = Выбрать окно…
ui-rules-card-all = Все окна { $app }
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = Рабочее пространство: { $area }
ui-rules-badge-float = Плавающее
ui-rules-dialog-new = Новое правило
ui-rules-dialog-pick = Выбрать открытое окно…
ui-rules-edit = Изменить правило
ui-rules-verdict-edit = Правка
ui-rules-edit-title = Текст заголовка
ui-rules-edit-for = Изменить правило для { $app }
ui-rules-remove-for = Удалить правило для { $app }
ui-rules-remove = Удалить правило
ui-rules-card-disabled = Отключено
ui-rules-row-disabled = { $sentence } (отключено: { $disabled })
ui-rules-enabled-for = Правило для { $app } действует
ui-rules-disabled-for = Правило для { $app } отключено
ui-rule-enabled = Правило действует для следующих окон.
ui-rules-new = Новое правило
ui-rule-editor-match-app = Все окна этого приложения
ui-rule-editor-match-contains = Заголовок содержит
ui-rule-editor-match-exact = Заголовок в точности
ui-rule-editor-preview-count = { $count ->
        [0] Ни одно открытое окно не совпадает
        [one] { $count } открытое окно совпадает
        [few] { $count } открытых окна совпадают
        [many] { $count } открытых окон совпадают
       *[other] { $count } открытого окна совпадают
    }
ui-rule-editor-preview-pick-app = Выберите приложение, чтобы увидеть, какие окна затрагивает правило.
ui-rule-editor-preview-future = Правило действует для следующих окон этого приложения.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = Какие окна
ui-rule-editor-title-hint = Буквальный текст: точки и скобки не становятся выражениями.
ui-rule-editor-area-label = Отправить на рабочее пространство
ui-rule-editor-area-keep = Оставить текущее рабочее пространство
ui-rule-editor-mode-label = Расположение
ui-rule-editor-apply-existing = Применить и к этим окнам сейчас
ui-rule-editor-apply-hint = Если не отмечено, правило действует только для окон, которые откроются.
ui-rule-editor-needs-effect = Выберите, что делает правило, перед сохранением.
ui-rule-editor-save = Сохранить правило
ui-rule-editor-cancel = Отмена

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = Установить расширение Tessera для GNOME Shell в { $path }? Оно позволяет Tessera перечислять, фокусировать, перемещать ваши окна и изменять их размер в GNOME Wayland. Tessera включит его в списке расширений GNOME (enabled-extensions). Если раскладка включена, окна будут упорядочены, как только расширение заработает. Больше ничего не меняется. Продолжить? [y/N]
cli-gnome-ext-consent-remove = Отключить расширение Tessera и удалить { $path }? Tessera перестанет управлять окнами в GNOME Wayland. Продолжить? [y/N]
cli-gnome-ext-declined = Ничего не изменено.
cli-gnome-ext-installed = Расширение Tessera установлено в { $path }.
cli-gnome-ext-enabled = Установлено и включено.
cli-gnome-ext-enable-pending = GNOME не включил расширение ({ $detail }). Включите его в настройках расширений GNOME или выполните: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Расширение Tessera удалено из { $path }. Выйдите из сеанса и войдите снова, чтобы выгрузить его из работающего GNOME Shell.
cli-gnome-ext-not-installed = Расширение Tessera не установлено ({ $path }).
cli-gnome-ext-status-current = Расширение Tessera установлено и соответствует этой сборке Tessera ({ $path }).
cli-gnome-ext-status-drifted = Установленное расширение Tessera отличается от копии этой сборки ({ $path }). Выполните `tessera gnome-extension install`, чтобы обновить его.
cli-gnome-ext-status-unreadable = Не удалось прочитать установленное расширение Tessera ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = Не удалось выполнить шаг очистки ({ $detail }). Проверьте настройки расширений GNOME.
error-app-gnome-extension-needs-consent = для изменения расширения GNOME Shell нужно ваше согласие, а терминала для вопроса нет. Выполните команду ещё раз с --yes, чтобы согласиться
error-app-gnome-extension-failed = не удалось изменить расширение GNOME Shell

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = Установить сценарий Tessera для KWin в { $path }? Он позволяет Tessera перечислять, фокусировать, перемещать ваши окна и изменять их размер в KDE Plasma Wayland. Tessera включит его в настройках KWin (kwinrc). Если раскладка включена, окна будут упорядочены сразу после этого. Больше ничего не меняется. Продолжить? [y/N]
cli-kwin-script-consent-remove = Отключить скрипт KWin Tessera и удалить { $path }? Tessera перестанет управлять окнами в KDE Plasma Wayland. Продолжить? [y/N]
cli-kwin-script-declined = Ничего не изменено.
cli-kwin-script-installed = Скрипт KWin Tessera установлен в { $path }.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] измеренная ширина
       *[estimated] оценочная ширина
    } { $mm } mm): { $outcome ->
        [suggest] предлагает { $layout }
        [off] нет предложения, предложения раскладки выключены
        [remembered] нет предложения, в конфигурации сохранена раскладка для этого монитора
        [chosen] нет предложения, для этого монитора выбрана раскладка
        [dismissed] нет предложения, оно отклонено для этой формы
        [fits] нет предложения, текущая раскладка подходит для этой формы
       *[seen] нет предложения, оно появляется только при подключении монитора или смене его формы
    }
cli-layout-suggest-applied = { $layout } применена к { $output }
cli-kwin-script-enabled = Установлено и включено.
cli-kwin-script-removed = Скрипт KWin Tessera удалён из { $path }.
cli-kwin-script-not-installed = Скрипт KWin Tessera не установлен ({ $path }).
cli-kwin-script-status-current = Скрипт KWin Tessera установлен и соответствует этой сборке Tessera ({ $path }).
cli-kwin-script-status-drifted = Установленный скрипт KWin Tessera отличается от копии этой сборки ({ $path }). Выполните `tessera kwin-script install`, чтобы обновить его.
cli-kwin-script-status-unreadable = Не удалось прочитать установленный скрипт KWin Tessera ({ $path }): { $detail }
error-app-kwin-script-needs-consent = Изменение скрипта KWin Tessera требует вашего согласия, а терминал недоступен. Выполните команду ещё раз с --yes, чтобы согласиться
error-app-kwin-script-failed = Не удалось изменить скрипт KWin Tessera

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = Интеграция с GNOME
ui-section-integration-script = Интеграция с KDE Plasma
ui-integration-gnome-title = Расширение GNOME Shell
ui-integration-gnome-description = Позволяет Tessera перечислять, фокусировать, перемещать и изменять размер окон в GNOME Wayland. Устанавливается только по вашей просьбе.
ui-integration-state-absent = Не установлено.
ui-integration-state-installed = Интеграция отключена.
ui-integration-state-outdated = Установлено, но от другой версии Tessera. Обновите его, чтобы получить все функции, например возврат окон на свой монитор, подключённый к другому порту.
ui-integration-state-unreadable = Не удалось прочитать установленную интеграцию ({ $detail }).
ui-integration-state-connected = Установлено и включено.
ui-integration-action-install = Установить…
ui-integration-action-update = Обновить…
ui-integration-action-remove = Удалить…
ui-integration-consent-install = Установить расширение Tessera для GNOME Shell в { $path }? Оно позволяет Tessera перечислять, фокусировать, перемещать ваши окна и изменять их размер в GNOME Wayland. Tessera включит его в списке расширений GNOME (enabled-extensions). Если раскладка включена, окна будут упорядочены, как только расширение заработает. Больше ничего не меняется.
ui-integration-consent-remove = Отключить расширение Tessera и удалить { $path }? Tessera перестанет упорядочивать окна в GNOME Wayland.
ui-integration-confirm-install = Установить
ui-integration-confirm-remove = Удалить
ui-integration-cancel = Отмена
ui-integration-working = Применение изменения…
ui-control-unavailable-mouse-resize = В этой системе нельзя менять разделение, перетаскивая границу.
ui-control-unavailable-unreachable = В этом сеансе Tessera не может связаться с оконным менеджером.
ui-mouse-native-tiling-title = Встроенное упорядочение окон macOS
ui-mouse-native-tiling-warning = Отключите собственное упорядочение окон macOS (Системные настройки → Рабочий стол и Dock → Окна: размещение у края, размещение с Option и Stage Manager). Иначе система изменит размер отпущенного окна, а Tessera вернёт его на своё место.
ui-integration-result-installed = Установлено. Чтобы включить интеграцию, выйдите из сеанса и войдите снова.
ui-integration-result-installed-unenabled = Установлено, но GNOME не включил расширение ({ $detail }). Включите его в настройках расширений GNOME.
ui-integration-result-all-off = Установлено, но в GNOME отключены все расширения. Включите их в настройках расширений GNOME.
ui-integration-script-result-unenabled = Установлено, но KWin не включил сценарий ({ $detail }). Включите его в Параметрах системы на странице «Сценарии KWin».
ui-integration-result-removed = Удалено. Чтобы выгрузить расширение из запущенного GNOME Shell, выйдите из сеанса и войдите снова.
ui-integration-script-result-removed = Удалено. KWin больше не выполняет сценарий.
ui-integration-result-removed-warning = Удалено, но шаг очистки не завершился ({ $detail }). Проверьте настройки расширений GNOME.
ui-integration-script-result-removed-warning = Удалено, но шаг очистки не завершился ({ $detail }). Проверьте страницу «Сценарии KWin» в Параметрах системы.
ui-integration-error-data-directory = Не удалось изменить интеграцию: каталог данных не найден ({ $detail }).
ui-integration-error-files = Не удалось изменить файлы интеграции ({ $detail }).
ui-integration-error-interrupted = Изменение прервано до завершения. Проверьте состояние, показанное здесь.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = Окна упорядочены
ui-header-tiling-off = Окна не упорядочены
ui-header-tiling-paused = Упорядочение приостановлено
ui-header-window-lists-unreadable = Окна недоступны
ui-header-window-lists-unreadable-hint = У Tessera есть разрешение «Универсальный доступ», но окна ни одного другого приложения прочитать не удалось, поэтому ничего не упорядочено. Удалите Tessera в Системных настройках в разделе «Конфиденциальность и безопасность» > «Универсальный доступ», откройте Tessera снова и выдайте разрешение ещё раз.
ui-header-window-lists-unreadable-hint-override = У Tessera есть разрешение «Универсальный доступ», но окна ни одного другого приложения прочитать не удалось, поэтому ничего не упорядочено. Удалите Tessera в Системных настройках в разделе «Конфиденциальность и безопасность» > «Обход защиты системы и приложений», откройте Tessera снова и выдайте разрешение ещё раз.
ui-header-tiling-switch = Упорядочивать окна
ui-header-tiling-switch-permission = Упорядочивать окна: нет разрешения «Универсальный доступ»

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = Рабочее пространство
ui-areas-layout-in-use = Текущая раскладка
ui-areas-layout-in-use-for = Текущая раскладка для { $area }
ui-areas-layout-in-use-for-on = Текущая раскладка для { $area } на мониторе { $monitor }
ui-areas-no-area = Рабочие пространства не найдены
ui-areas-unsupported = Эта оконная система не может перечислить открытые окна, поэтому отсюда нельзя переместить ни одно из них.
ui-areas-search = Поиск приложения или заголовка
ui-areas-search-placeholder = Фильтр по приложению или заголовку
ui-areas-filter-for = Фильтр окон в { $name }
ui-areas-select-hint = Выберите одно или несколько окон
ui-areas-selected = { $count ->
        [one] выбрано окон: { $count }
        [few] выбрано окон: { $count }
        [many] выбрано окон: { $count }
       *[other] выбрано окон: { $count }
    }
ui-areas-selected-hidden = { $count ->
        [one] выбрано окон: { $count }
        [few] выбрано окон: { $count }
        [many] выбрано окон: { $count }
       *[other] выбрано окон: { $count }
    } · вне фильтра: { $hidden }
ui-areas-move = Переместить
ui-areas-create-rule = Создать правило…
ui-areas-group = { $name } · { $count ->
        [one] { $count } окно
        [few] { $count } окна
        [many] { $count } окон
       *[other] { $count } окна
    }
ui-areas-empty-area = Здесь нет окон
ui-areas-empty-search = Ни одно окно не подходит под фильтр
ui-areas-empty-search-hint = Очистите фильтр, чтобы увидеть все окна.
ui-areas-heading = Окна в { $name }
ui-areas-window-label = { $app }, { $title }, рабочее пространство { $area }
ui-areas-window-label-untitled = { $app }, рабочее пространство { $area }
ui-areas-organized = Упорядочено
ui-areas-floating = Плавающее
ui-areas-full-screen = Полноэкранный режим
ui-areas-moved = { $moved ->
       *[1] { $app } перемещено в { $area }.
        [one] { $moved } окно перемещено в { $area }.
        [few] { $moved } окна перемещены в { $area }.
        [many] { $moved } окон перемещено в { $area }.
        [other] { $moved } окна перемещено в { $area }.
    }
ui-areas-moved-partial = { $moved ->
        [one] { $moved } окно перемещено в { $area }.
        [few] { $moved } окна перемещены в { $area }.
        [many] { $moved } окон перемещено в { $area }.
       *[other] { $moved } окна перемещено в { $area }.
    } { $failed ->
        [one] Не удалось переместить { $failed } окно. Оно остаётся выбранным.
        [few] Не удалось переместить { $failed } окна. Они остаются выбранными.
        [many] Не удалось переместить { $failed } окон. Они остаются выбранными.
       *[other] Не удалось переместить { $failed } окна. Они остаются выбранными.
    }
ui-areas-move-failed = { $failed ->
        [one] Не удалось переместить { $failed } окно в { $area }. Оно остаётся выбранным.
        [few] Не удалось переместить { $failed } окна в { $area }. Они остаются выбранными.
        [many] Не удалось переместить { $failed } окон в { $area }. Они остаются выбранными.
       *[other] Не удалось переместить { $failed } окна в { $area }. Они остаются выбранными.
    }
ui-areas-move-reason = { $result } Причина: { $reason }
ui-areas-undo = Отменить
ui-areas-move-undone = Перемещение отменено.
ui-areas-count = { $count ->
        [one] { $count } окно
        [few] { $count } окна
        [many] { $count } окон
       *[other] { $count } окна
    }
ui-areas-card-label = { $name }, упорядочено { $tiled }, плавающих { $floating }, раскладка { $layout }
ui-areas-card-tiled = { $count ->
        [one] { $count } окно в раскладке { $layout }
        [few] { $count } окна в раскладке { $layout }
        [many] { $count } окон в раскладке { $layout }
       *[other] { $count } окна в раскладке { $layout }
    }
ui-areas-card-floating = { $count ->
        [one] { $count } плавающее окно
        [few] { $count } плавающих окна
        [many] { $count } плавающих окон
       *[other] { $count } плавающих окна
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = Вы здесь
ui-areas-move-to = Переместить в…
ui-areas-move-to-for = Переместить { $app } в
ui-areas-clear-selection = Снять выделение
ui-areas-empty-hint = Окна, открытые здесь, появятся в этом списке.
ui-section-areas-on-move = При перемещении
ui-session-main-ratio-label = Размер главной области
log-warning-operation-trace-start-failed = не удалось запустить трассировку операции
log-warning-operation-trace-ndjson-write-failed = трассировка операции не смогла записать файл NDJSON
log-warning-operation-trace-csv-write-failed = трассировка операции не смогла записать файл CSV
log-warning-open-windows-snapshot-failed = не удалось определить расположение открытых окон: снимок бэкенда не удалось прочитать
ui-macos-menu-edit = Правка
ui-macos-menu-undo = Отменить
ui-macos-menu-redo = Повторить
ui-macos-menu-cut = Вырезать
ui-macos-menu-copy = Скопировать
ui-macos-menu-paste = Вставить
ui-macos-menu-select-all = Выбрать всё
ui-macos-menu-window = Окно
ui-macos-menu-close-window = Закрыть окно
ui-macos-menu-minimize = Свернуть
ui-macos-menu-hide = Скрыть Tessera
ui-macos-menu-hide-others = Скрыть остальные
ui-macos-menu-show-all = Показать все
ui-macos-fatal-title = Не удалось запустить Tessera
ui-windows-fatal-title = Не удалось запустить Tessera
log-error-app-panic = внутренняя ошибка: в Tessera произошёл непредвиденный сбой. Сообщите о нём вместе с этой строкой

# Notification permission, macOS
error-notification-permission-denied = Уведомления Tessera отключены в Системных настройках.
error-notification-permission-pending = Разрешение на уведомления ещё не получено.
error-notification-no-app-bundle = Для уведомлений Tessera должна быть установлена как приложение.
ui-label-open-notification-settings = Настройки уведомлений
ui-button-open-notification-settings = Открыть Системные настройки
ui-label-open-autostart-settings = Объекты входа
ui-button-open-autostart-settings = Разрешить в объектах входа…
ui-notification-access-title = Доступ к уведомлениям
ui-notification-access-not-determined = Ещё не запрошено
ui-notification-access-denied = Запрещены в Системных настройках
ui-notification-access-alerts-off = Разрешены, но оповещения выключены
hud-permission-revoked = Организация окон приостановлена: разрешение «Универсальный доступ» отозвано
hud-shortcut-needs-accessibility = Tessera нужен «Универсальный доступ»: { $path }
hud-permission-granted = Организация окон возобновлена: разрешение «Универсальный доступ» выдано
hud-focus-follows-mouse-on = Фокус следует за указателем: вкл.
hud-focus-follows-mouse-off = Фокус следует за указателем: выкл.
hud-tiling-off = Организация окон приостановлена
hud-tiling-on = Организация окон возобновлена
hud-new-windows-to-main-on = Новые окна в главной области: вкл.
hud-new-windows-to-main-off = Новые окна в главной области: выкл.
hud-presentation-mode-on = Режим презентации: вкл.
hud-presentation-mode-off = Режим презентации: выкл.
hud-rule-saved = Правило для { $app } сохранено
hud-rule-not-saved = Правило не сохранено: у этого окна нет имени приложения
hud-monitor-outside-scope = Ничего не изменено: дисплей вне области действия организации
hud-scratchpad-empty = Быстрое окно не назначено
hud-window-maximum = { $count ->
    [0] Максимальное число окон: без ограничений
   *[other] Максимальное число окон: { $count }
}
hud-scratchpad-assigned = Быстрое окно: { $app }
error-ui-freedesktop-tray-stopped = служба StatusNotifierItem остановлена
ui-macos-translocated-title = Переместите Tessera в папку «Программы»
ui-macos-translocated-message = Tessera запущена с образа диска или из карантинного расположения, где она доступна только для чтения и временна. Закройте её, перетащите Tessera.app в папку «Программы», откройте оттуда и затем разрешите доступ в разделе «Конфиденциальность и безопасность» > «Универсальный доступ».
ui-macos-translocated-message-override = Tessera запущена с образа диска или из карантинного расположения, где она доступна только для чтения и временна. Закройте её, перетащите Tessera.app в папку «Программы», откройте оттуда и затем разрешите доступ в разделе «Конфиденциальность и безопасность» > «Обход защиты системы и приложений».
ui-layouts-folder-label = Папка раскладок
ui-layouts-folder-hint = Скрипты раскладок хранятся в этой папке и появляются в «Добавить раскладку».
ui-label-about-license-named = Лицензия { $license }
ui-about-hidden-title = Чего эта система не предоставляет
ui-about-hidden-hint = То, что эта система не позволяет, не показано на других страницах. Причина указана здесь и в { $command }.
ui-about-hidden-none = Всё, что предлагает Tessera, работает в этой системе.
ui-about-hidden-reason-generic = В этой системе нет способа это сделать.
ui-about-hidden-area-rules = { $count ->
    [one] { $count } неактивное правило рабочего пространства
    [few] { $count } неактивных правила рабочих пространств
    [many] { $count } неактивных правил рабочих пространств
   *[other] { $count } неактивных правила рабочих пространств
}. Они остаются в файле конфигурации, но эта система не может открывать окна в выбранном рабочем пространстве.
ui-about-area-rules-title = { $count ->
    [one] { $count } неактивное правило рабочего пространства
    [few] { $count } неактивных правила рабочих пространств
    [many] { $count } неактивных правил рабочих пространств
   *[other] { $count } неактивных правила рабочих пространств
}
ui-about-area-rules-body = Они остаются в файле конфигурации, но эта система не может открывать окна в выбранном рабочем пространстве.
ui-about-warning-save-failed-title = Не удалось сохранить
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = Рабочие пространства (список и перемещение)
ui-about-cap-click-pick = Выбор окна одним щелчком
ui-about-cap-mcp-bridge = Мост для ИИ-агентов
ui-about-window-manager-macos = WindowServer (Универсальный доступ)
ui-about-fold-report-note = без заголовков окон и путей
ui-about-fold-recovery-note = восстановить раскладки, перезапустить или выйти
ui-about-fold-log-note = для поиска проблем
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = развёрнуто
ui-about-fold-collapsed = свёрнуто
ui-about-license-summary = Свободная программа под лицензией GNU General Public License версии 3 или более поздней. Сторонние компоненты сохраняют свои лицензии, они перечислены после текста лицензии. Программа предоставляется «как есть», без каких-либо гарантий.
ui-section-about-help = Справка
ui-debug-no-warnings = Предупреждений нет
ui-debug-recovery-hint = Восстановление раскладок возвращает цикл и раскладки рабочих пространств к тому, что задаёт файл конфигурации. Правила и другие настройки останутся прежними.
ui-button-reset-layouts = Восстановить раскладки…
ui-unavailable-workspaces = Эта система не позволяет приложению перечислять свои рабочие пространства.
ui-unavailable-workspaces-windows = Windows не позволяет приложению перечислять виртуальные рабочие столы и перемещать на них окна других приложений.
ui-unavailable-workspaces-macos = В macOS нет публичного API для перечисления Spaces и управления ими.
ui-unavailable-follow-space-thrown-windows-macos = В этом окне настроек macOS нельзя автоматически следовать за окном до целевой области.
ui-unavailable-usable-area = Система держит окна ниже строки меню.
ui-unavailable-builtin-display = У этого компьютера нет встроенного дисплея.
ui-unavailable-workspace-switches = Этот сеанс не сообщает о смене рабочего пространства.
ui-unavailable-window-pick = Этот оконный менеджер не может выбрать окно щелчком.
ui-unavailable-autostart-flatpak = Автозапуск при входе нельзя настроить из песочницы Flatpak.

ui-rules-test-label = Проверить на открытом окне
ui-rules-test-none = Нет открытых окон
ui-rules-verdict-float = Остаётся плавающим
ui-rules-verdict-tile = Входит в раскладку
ui-rules-verdict-area-open = Открывается на { $area }
ui-rules-verdict-area-current = Открывается на текущем рабочем пространстве
ui-rules-cause-rule = — исключение «{ $rule }»
ui-rules-cause-small = — окна меньше { $size } { $unit } плавают
ui-rules-cause-default = — значение по умолчанию для остальных окон
ui-rules-cause-area-rule = — правило рабочего пространства № { $position }: «{ $rule }»
ui-rules-cause-monitor-rule = — правило монитора № { $position }: «{ $rule }»
ui-rules-cause-area-none = — нет правила рабочего пространства
ui-rules-effect-tile = Упорядочивать
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = Приложение { $app}; условие: { $condition}; действие: { $effect}
ui-rules-regex-tag = регулярное выражение
ui-rules-row-condition = · { $condition }
ui-rules-area-title = Открывать на рабочем пространстве
ui-rules-area-hint = Первое подходящее правило определяет рабочее пространство.
ui-rules-monitor-title = Открывать на мониторе
ui-rules-monitor-hint = Первое подходящее правило определяет монитор.
ui-rules-order-moved = { $rule } теперь правило рабочего пространства № { $position }.
ui-rules-order-moved-monitor = { $rule } теперь правило монитора № { $position }.
ui-rules-move-earlier = Переместить правило { $rule } выше
ui-rules-move-later = Переместить правило { $rule } ниже
ui-rules-already-first = Это уже первое правило.
ui-rules-already-last = Это уже последнее правило.
ui-rules-only-rule = Это единственное правило.
ui-rules-order-keys = Чтобы изменить порядок, перетащите правило, используйте кнопки или, при фокусе на правиле, нажмите { $modifier } и стрелку вверх или вниз.
ui-rules-order-hint = Чтобы изменить порядок, перетащите правило, используйте кнопки или, при фокусе на правиле, нажмите { $alt }+{ $up } или { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = Исключения из значения по умолчанию
ui-rules-exceptions-hint = Окна, которые делают обратное тому, что указано ниже по умолчанию.
ui-rules-exceptions-today = Сейчас исключение — «{ $effect }».
ui-rules-exceptions-description = Окна, которые делают обратное тому, что указано ниже по умолчанию. Сейчас исключение — «{ $effect }».
ui-rules-others-title = Для всех остальных окон
ui-rules-default-flips = { $count ->
        [one] При этом выборе { $count } исключение означает «{ $effect }».
        [few] При этом выборе { $count } исключения означают «{ $effect }».
        [many] При этом выборе { $count } исключений означают «{ $effect }».
       *[other] При этом выборе { $count } исключения означают «{ $effect }».
    }
ui-rule-editor-when = Когда
ui-rule-editor-then = Тогда
ui-rule-editor-effect-area = Открывать на рабочем пространстве
ui-rule-editor-effect-monitor = Открывать на мониторе
ui-rule-editor-monitor-any = Любой монитор
ui-rule-editor-monitor-missing = Сохранённый монитор не подключён: { $monitor }
ui-rule-editor-monitor-ambiguous = Монитору { $monitor } соответствует несколько подключённых экранов
ui-rule-editor-current-workspace = Текущее рабочее пространство
ui-rules-badge-monitor = Монитор: { $monitor }
ui-rules-effect-on-monitor = { $effect } на { $monitor }
ui-rules-verdict-monitor-open = Открывается на { $monitor }
ui-rule-editor-effect-float-help = Окно остаётся вне раскладки.
ui-rule-editor-effect-tile-help = В отличие от остальных, окно входит в раскладку.
ui-rule-editor-needs-app = Укажите, для какого приложения правило.
ui-rule-editor-app-help = Класс окна. Выбор открытого окна заполнит поле за вас.
ui-rule-editor-app-placeholder = Например, Firefox
ui-rule-editor-needs-title = Введите заголовок окна, который ищет правило.
ui-rule-editor-regex-note = Написано вручную в файле. Tessera показывает и сохраняет выражение. Здесь меняется только действие правила.
ui-rules-saved = Правило сохранено. Открытые окна остались как были.
ui-rules-saved-applied = { $count ->
    [one] Правило сохранено и применено к { $count } открытому окну.
    [few] Правило сохранено и применено к { $count } открытым окнам.
    [many] Правило сохранено и применено к { $count } открытым окнам.
   *[other] Правило сохранено и применено к { $count } открытому окну.
}
ui-rule-editor-save-failed = Не удалось сохранить правило. Введённое осталось здесь. Попробуйте ещё раз.
ui-rule-editor-save-failed-reason = Не удалось сохранить правило. Введённое осталось здесь. Попробуйте ещё раз. { $reason }
ui-rule-editor-condition = Условие

ui-layouts-used-in = Используется на: { $places }
ui-layouts-where-title = Где использовать
ui-layouts-all-areas = Все рабочие пространства
ui-layouts-all-areas-inline = всех рабочих пространствах
ui-layouts-all-monitors = Все мониторы
ui-layouts-use-in = Использовать на: { $place }
ui-layouts-used-notice = { $layout } используется на { $place }. Порядок цикла не изменился.
ui-layouts-sample-windows = Примеры окон
ui-layouts-no-main-pane = В этой раскладке нет главной области: её количество и размер здесь ничего не меняют.
ui-layouts-main-pane-not-in-use = Используйте эту раскладку, чтобы изменить её главную область.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } теперь на позиции { $position } из { $count }.
ui-layouts-change-refused = Изменение не применено. { $reason }
ui-layouts-count-no-room-on = { $count } не помещаются: окнам на { $output } нужно больше места.
ui-layouts-count-no-room = { $count } не помещаются: окнам нужно больше места.
ui-layouts-add-title = Добавить в цикл
ui-layouts-gallery-count = Доступно для добавления { $available } из { $total } раскладок.
ui-layouts-gallery-count-custom = Доступно для добавления { $available } из { $total } раскладок, а также пользовательские раскладки.
ui-layouts-add-layout = Добавить раскладку…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = Перетащите раскладку, чтобы изменить её позицию, или нажмите { $alt } + ↑ или ↓, когда на ней фокус.
ui-layouts-reorder-hint-before-alt = Перетащите раскладку, чтобы изменить её позицию, или нажмите{ " " }
ui-layouts-reorder-hint-before-down = { " " }или{ " " }
ui-layouts-reorder-hint-after-down = , когда на ней фокус.
ui-layouts-main-area = Главная область
ui-layouts-row-label = Позиция { $position }: { $name }
ui-layouts-all-in-cycle = Все раскладки уже в цикле
ui-macos-menu-about = О программе Tessera
ui-shortcuts-filter-clear = Очистить поиск
ui-shortcuts-recording-prompt = Нажмите сочетание…
ui-shortcuts-recording-started = Запись. Нажмите сочетание; Esc отменяет.
ui-shortcut-cancel = Отмена
ui-shortcut-cancel-for = Отменить запись сочетания для «{ $action }»
ui-nav-result-opened = «{ $label }» находится в разделе { $section }.
ui-test-notification-shown = Пример уведомления показан на экране.
ui-test-notification-sent = Пример уведомления отправлен в системные уведомления.

# N-01b
ui-nav-section = Раздел
ui-rules-area-empty-title = Нет правил рабочих пространств
ui-rules-area-empty-hint = Создайте правило и выберите «Открывать на рабочем пространстве».
ui-rules-exceptions-empty-title = Нет исключений
ui-rules-exceptions-empty-hint = Начните с открытого окна: выберите приложение и укажите, что с ним делать.
ui-areas-create-rule-for = Создать правило для { $app }
ui-areas-move-selected-to = Переместить выбранные окна в
ui-shortcuts-conflict-system-uses = Система уже использует это сочетание.
ui-shortcuts-group-label = Показать
ui-shortcut-more-for = Дополнительно для «{ $action }»
ui-shortcut-needs-modifier = Добавьте в сочетание { $ctrl }, { $alt } или { $super }.
ui-shortcuts-bases-saved = Сохранено. { $count ->
       [one] Изменено { $count } сочетание.
       [few] Изменено { $count } сочетания.
       [many] Изменено { $count } сочетаний.
       *[other] Изменено { $count } сочетаний.
    }
ui-about-warning-shortcut = Конфликт сочетания клавиш: { $action }. { $owner } уже использует это сочетание.
ui-about-warning-save-failed = Не удалось выполнить последнее сохранение. { $detail }
ui-form-label = { $label }:

error-app-rule-floating-whitelist = Это правило не может оставлять окна плавающими, пока это поведение выбрано по умолчанию. Выберите упорядочивание окон по умолчанию, затем сохраните правило.
error-app-rule-unsupported = Это правило неполное или его действие недоступно в этом сеансе. Ничего не изменено.
log-debug-hud-background-requested-before-map = фон HUD запрошен до отображения окна

ui-shortcut-row-spoken = { $action }, сочетание { $combination }
ui-shortcuts-base-key-for = { $base }, клавиша { $key }
ui-shortcuts-count = { $count ->
    [one] { $count } сочетание
    [few] { $count } сочетания
    [many] { $count } сочетаний
   *[other] { $count } сочетания
}
ui-layouts-removed = Раскладка { $layout } удалена.
ui-shortcuts-empty-announcement = Сочетание клавиш не найдено. Попробуйте другое название или другую клавишу.

ui-rules-shadowed-warning = Более раннее правило уже соответствует этому приложению.
ui-layouts-family-main-stack = Основная область и стек
ui-layouts-family-grid-columns = Сетка и столбцы
ui-layouts-family-focus-full = Фокус и полный экран
ui-layouts-family-spiral-flow = Спираль и поток
ui-shortcut-swap = Поменять сочетание клавиш
ui-preferences-mcp-undo-last-action = Отменить последнее действие агента
hud-zoom-on = Масштабирование фокуса включено
hud-zoom-off = Масштабирование фокуса отключено
hud-profile-switched = Профиль: { $profile }
hud-profile-default = Профиль: по умолчанию
ui-rule-editor-effect-open-in-main = Открывать в главной области
ui-rule-editor-effect-sticky = Закрепить на всех рабочих пространствах
ui-rule-editor-effect-open-fullscreen = Открывать в полноэкранном режиме

ui-command-toggle-zoom-focused = Переключить масштаб окна в фокусе
ui-command-assign-scratchpad = Назначить окно в фокусе быстрым окном
ui-command-toggle-scratchpad = Показать или скрыть быстрое окно
ui-command-focus-left = Перевести фокус на окно слева
ui-command-focus-right = Перевести фокус на окно справа
ui-command-focus-up = Перевести фокус на окно сверху
ui-command-focus-down = Перевести фокус на окно снизу
ui-command-swap-left = Поменять окно в фокусе с окном слева
ui-command-swap-right = Поменять окно в фокусе с окном справа
ui-command-swap-up = Поменять окно в фокусе с окном сверху
ui-command-swap-down = Поменять окно в фокусе с окном снизу
ui-command-focus-previous-window = Перевести фокус на предыдущее окно
ui-command-select-previous-workspace = Переключиться на предыдущее рабочее пространство
ui-command-toggle-presentation-mode = Переключить режим презентации
ui-command-equalize-splits = Выровнять разделения
ui-command-flip-bsp-split = Перевернуть разделение BSP
ui-command-focus-mru-back = Фокус на предыдущее недавнее окно
ui-command-focus-next-same-app = Фокус на следующее окно этого приложения
ui-command-focus-prev-same-app = Фокус на предыдущее окно этого приложения
ui-command-save-focused-window-rule = Сохранить правило для активного окна
ui-label-smart-gaps = Умные внешние отступы
ui-tooltip-smart-gaps = Убирать внешние отступы экрана, когда видно только одно размещённое окно или окно увеличено.
ui-smart-gaps-off = Выключено
ui-smart-gaps-single-tiled = Одно размещённое окно
ui-smart-gaps-single-or-zoomed = Одно окно или увеличенное



ui-areas-monitor-topology = Топология мониторов
ui-areas-monitor-scope = Рабочие пространства на { $monitor }
ui-areas-main-pane = Главная область
ui-areas-sticky = Закреплено
ui-areas-scratchpad = Заметки
ui-areas-zoomed = Увеличено
ui-mouse-drag-modifier = Модификатор перетаскивания
ui-mouse-shortcuts-link = Изменить в сочетаниях
ui-about-health-title = Состояние сеанса
ui-about-health-compositor = Оконный композитор
ui-about-health-shortcuts = Глобальные клавиши
ui-about-health-reconciliation = Согласование
ui-about-health-autostart = Автозапуск
ui-about-health-ok = Исправно
ui-about-health-compositor-attention = Нужна интеграция
ui-about-health-compositor-unavailable = Недоступно
ui-about-health-shortcuts-collision = Конфликт клавиш
ui-about-health-shortcuts-unregistered = Не зарегистрировано
ui-about-health-shortcuts-disconnected = Интеграция отключена
ui-about-health-reconciliation-warn = Обнаружены расхождения
ui-about-health-reconciliation-unknown = Не проверено
ui-about-health-autostart-on = Включён
ui-about-health-autostart-off = Отключён
ui-about-health-autostart-unavailable = Недоступно


ui-shell-tiling-paused = Упорядочение окон приостановлено.
ui-shell-tiling-resume = Возобновить
ui-nav-search-showing-of = Показано { $shown } из { $total }
ui-permission-polling = Автоматическая проверка каждую секунду…
ui-permission-step-1 = 1. Нажмите «Открыть Системные настройки» или «Запросить доступ» ниже.
ui-permission-step-2 = 2. Включите Tessera в разделе Конфиденциальность и безопасность → Универсальный доступ.
ui-permission-step-2-override = 2. Включите Tessera в разделе Конфиденциальность и безопасность → Обход защиты системы и приложений.
ui-permission-step-3 = 3. Вернитесь сюда — Tessera определит разрешение автоматически.
ui-layouts-custom-fold-summary = Пользовательские скрипты: { $count }
ui-layouts-custom-status-valid = Корректный
ui-layouts-custom-status-error = Ошибка
ui-layouts-cli-new = Создать
ui-layouts-cli-check = Проверить
ui-layouts-cli-watch = Следить
ui-layouts-cli-copy = Копировать команду
ui-layouts-cli-title = JS-студия
ui-layouts-cli-description = Создавайте, проверяйте и отслеживайте скрипты раскладок из терминала.
ui-layouts-cli-copied = Команда скопирована в буфер обмена.
ui-shortcuts-cheat-sheet = Шпаргалка
ui-shortcuts-cheat-sheet-copy = Копировать Markdown
ui-shortcuts-cheat-sheet-copied = Сочетания клавиш скопированы в буфер обмена.



ui-label-workspace-auto-back-and-forth = Автоматический возврат на предыдущее рабочее пространство
ui-workspace-auto-back-and-forth-description = Повторный выбор текущего рабочего пространства переключает обратно на предыдущее рабочее пространство.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = Для этой функции нужен Tessera Pro. Активируйте лицензионный ключ, чтобы ею пользоваться.
error-access-platform-unavailable = Tessera Pro недоступен на этой платформе.
ui-pro-ended = Tessera Pro больше не активна.
ui-custom-layout-not-restored = Пользовательская раскладка не восстановлена, скрипт отсутствует или не читается: { $names }
ui-custom-layout-not-restored-without-pro = Пользовательская раскладка не восстановлена, для неё нужен Tessera Pro: { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = Попробуйте «{ $layout }» на мониторе { $output }
ui-layouts-suggestion-apply = Использовать
ui-layouts-reason-portrait = Монитор расположен вертикально.
ui-layouts-reason-ultrawide = Монитор сверхширокий.
ui-layouts-reason-super-ultrawide = Монитор сверхширокого формата 32∶9 или шире.
ui-layouts-reason-large = Монитор большой ({ $width } мм).
ui-layouts-reason-estimated = Монитор большой (около { $width } мм).
ui-layouts-suggestion-dismiss = Отклонить
ui-layouts-suggestions-switch = Предлагать раскладку для каждого монитора
ui-layouts-suggestions-switch-help = Когда монитор подключается или меняет форму, предлагается подходящая раскладка. Ничего не меняется, пока вы её не примените.
ui-layouts-suggestion-class-portrait = Портретный
ui-layouts-suggestion-class-ultrawide = Сверхширокий
ui-layouts-suggestion-class-super-ultrawide = Сверхсверхширокий
ui-layouts-suggestion-class-large = Большой
ui-layouts-width-measured = Ширина { $mm } мм
ui-layouts-width-estimated = Ширина около { $mm } мм (оценка)
ui-layouts-centered-max-width = Ширина раскладки «По центру»
ui-layouts-centered-max-width-help = Какую часть ширины монитора занимает раскладка «По центру».
ui-layouts-adaptive-min-column = Минимальная ширина столбца
ui-layouts-adaptive-min-column-help = Самый узкий столбец, который создаёт раскладка «Адаптивные столбцы».
ui-unit-millimeters = мм
hud-layout-suggestion = Предложение раскладки для { $output } ждёт в настройках
error-layout-suggestion-none = Для этого монитора нет ожидающего предложения раскладки.

ui-preferences-license-key-label = У вас уже есть ключ Pro?
ui-preferences-license-remove = Удалить лицензию
error-profile-not-found = в конфигурации нет профиля с именем { $name }
error-profile-invalid = профиль недействителен и не был использован
error-profile-overlay-key = Профиль { $name } задаёт { $key }, который профиль не может менять, поэтому профиль не использован.
error-profile-name-empty = У профиля нет имени.
error-profile-name-long = В name может быть не более { $max } символов.
error-profile-name-character = В name допустимы только a–z, 0–9 и «-», но не «{ $got }».
error-profile-name-taken = Другой профиль выше имеет такое же имя.
error-profile-range = Значение { $key } должно быть от { $min } до { $max }, а не { $got }.
error-profile-number = Значение { $key } должно быть целым числом от 0, а не { $got }.
error-profile-time = Значение { $key } должно быть временем от 00:00 до 23:59, а не { $got }.
error-profile-day = В days допустимы только mon, tue, wed, thu, fri, sat и sun, но не { $got }.
error-profile-same-times = Время from и to должно различаться.
error-profile-no-condition = У профиля нет ни одного условия в «when».
error-profile-empty = Поле { $key } пустое. Нужен хотя бы один элемент.
error-profile-rule-twice = Правило { $rule } указано и в rules-enabled, и в rules-disabled.
error-profile-malformed = Tessera не может прочитать значение { $key }.
error-profile-unknown-field = Tessera не знает поле { $key }.

ui-preferences-open-config-folder = Изменить в файле конфигурации


error-sync-off = синхронизация выключена: сначала выберите папку синхронизации
error-sync-folder-invalid = папка синхронизации должна быть существующей папкой, указанной полным путём
error-sync-folder-inside-tessera = папка синхронизации не может находиться в папке конфигурации или состояния Tessera
error-sync-folder-unwritable = папку синхронизации невозможно прочитать или записать
error-sync-symlink = в папке синхронизации вместо файла снимка находится символическая ссылка; по ней никогда не переходят
error-sync-file-too-large = файл в папке синхронизации слишком велик для чтения, поэтому тот компьютер не синхронизируется
error-sync-session-invalid = файл сеанса в папке синхронизации не является сохранённым сеансом, поэтому он не использован
error-sync-snapshot-invalid = у одного из компьютеров в папке синхронизации настройки невозможно прочитать, поэтому он не синхронизируется
error-sync-file-unread = этот файл или эту папку невозможно прочитать, размер слишком велик или это не текст, поэтому синхронизации нет, а другие компьютеры сохраняют свою версию
error-sync-file-name-taken = другой файл здесь уже носит это имя с другими прописными или строчными буквами, поэтому этот есть только на других компьютерах
error-sync-file-name-refused = Windows не допускает такое имя файла, поэтому файл есть только на других компьютерах, пока там ему не дадут другое имя
error-sync-conflict-not-found = для этого ключа конфликт не записан

ui-folder-chooser-title = Выбрать папку…
ui-folder-chooser-failed = Не удалось выбрать папку синхронизации.


ui-window-sessions-save = Сохранить
ui-window-sessions-restore = Восстановить
ui-window-sessions-launch-missing = Запускать недостающие приложения
ui-window-sessions-rename = Переименовать
ui-window-sessions-delete = Удалить
ui-window-sessions-restored = Сеанс восстановлен: { $name }
error-session-not-found = сохранённого сеанса с именем { $name } нет
error-session-exists = сохранённый сеанс с именем { $name } уже существует
error-session-corrupt = файл сеанса { $path } не читается, поэтому он оставлен без изменений
error-session-version = файл сеанса { $path } сохранён более новой версией Tessera
error-session-too-large = файл сеанса { $path } слишком велик для чтения
error-session-busy = сейчас восстанавливается другой сеанс; дождитесь его завершения
error-session-selection = Выберите хотя бы одно окно.
error-session-name = имя сеанса состоит из строчных латинских букв, цифр и дефисов, не длиннее 64 символов
error-session-write = не удалось сохранить файл сеанса { $path }; предыдущий файл сохранён
error-session-partial = сеанс { $name } восстановлен лишь частично

error-access-store-unavailable = Учётные данные места нельзя прочитать или сохранить на этом компьютере.
ui-preferences-license-deactivate = Деактивировать этот компьютер

ui-setting-on = вкл.
ui-setting-off = выкл.
ui-setting-changed = Изменено · { $label }: { $old } → { $value }
ui-setting-undone = Отменено{ $page }: { $label } → { $value }.
ui-setting-empty = Нечего отменять.
ui-restore-page = Сбросить эту страницу…
ui-restore-confirm = Сбросить ({ $count })
ui-restore-standard = Все параметры по умолчанию.
ui-restore-count = Изменённые параметры: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = Изменятся только эти параметры:
ui-restore-rules = Правила не сбрасываются.
ui-restore-done = { $page } — Восстановлены исходные значения ({ $count }).
ui-setting-undo-in-area = Вернитесь в «{ $area }», чтобы отменить это изменение.
ui-setting-stale = Более позднее изменение сохранено.
ui-restore-unreadable = Проверьте сочетания клавиш в файле.
ui-setting-unbound = Не назначено
ui-setting-cycle = Ваш цикл
ui-restore-safe = Правила, раскладки, сеансы и профили не удаляются.
ui-setting-cycle-removed = «{ $name }» удалено из цикла.
ui-setting-cycle-added = «{ $name }» добавлено в цикл.
ui-setting-cycle-moved = «{ $name }» перемещено на позицию { $position } в цикле.


ui-command-restore-window-positions = Прекратить организацию и вернуть окна на место
hud-windows-restored =
    Окна возвращены на место
    Tessera больше не организует окна.
hud-windows-already =
    Окна уже на месте
    Tessera больше не организует окна.
hud-windows-empty =
    Нет окон для возврата
    Tessera больше не организует окна.
hud-windows-unavailable =
    Окна ещё не возвращены на место
    Tessera больше не организует окна, но сейчас не может их прочитать. Повторите попытку чуть позже.
ui-arrange-again = Расположить снова
hud-arrange-tray = В трее выберите «{ $entry }».

ui-working-progress = { $name } — на месте { $placed } из { $total }
ui-working-moving = Перемещение { $app }
ui-working-opening = Запуск { $app }
ui-working-checking = Проверка окон
ui-working-cancel = Отменить
ui-working-done = Все окна на месте.
ui-working-stopped = Отменено. Перемещённые окна остаются на месте.
ui-working-monitor = Монитор отключён. Используется основной.
ui-working-closed = Закрыто, запуск отключён.
ui-working-missing = Приложение не установлено.
ui-working-timeout = Окно не появилось вовремя.
ui-working-workspace = Рабочий стол недоступен.
ui-working-failed = Не удалось открыть или переместить окно.
ui-working-canceled = Отменено до этого окна.
ui-working-moved-by-user = Вы переместили это окно, поэтому оно останется там.
ui-working-retry = Повторить
ui-working-license = Нужна Tessera Pro. Окна не изменены. Сеанс сохранён.
ui-working-close = Закрыть



ui-section-application-updates = Обновления
ui-label-notify-new-version = Сообщать о новых версиях
ui-help-notify-new-version = Раз в день Tessera читает открытый список версий. Идентификаторы не передаются. Как и на любом сайте, сервер видит ваш интернет-адрес.
ui-label-running-version = Версия { $version }
ui-button-check-new-version = Проверить сейчас
ui-new-version-never = Проверок ещё не было.
ui-new-version-reading = Проверка…
ui-new-version-none = У вас последняя версия.
ui-new-version-failed = Не удалось прочитать список версий. Проверьте подключение к интернету и повторите попытку.
ui-new-version-available = Доступна Tessera { $version }
ui-new-version-card = Вы используете версию { $version }. Страница изменений откроется в браузере.
ui-button-new-version-notes = Что нового
hud-new-version = Вы используете версию { $version }. Tessera ничего не скачивает и не устанавливает. См. «О программе и диагностика».
ui-unavailable-new-version-flatpak = У Tessera в формате Flatpak нет доступа к сети, поэтому поиск новых версий отключён.

error-config-paused = Исправьте файл, чтобы изменить настройки
error-window-stopped = Tessera прекратила раскладку: потеряна связь с оконной системой
ui-config-back = Конфигурация прочитана: раскладка возобновлена. Tessera прочитала исправленный файл без перезапуска.
ui-config-off = Конфигурация прочитана. Раскладка остаётся отключённой: в файле указано «tiling-enabled: false».
ui-config-paused = Раскладка приостановлена
ui-config-line = Ошибка конфигурации в строке { $line }
ui-config-setting = В файле конфигурации недопустимое значение { $setting }
ui-config-read = Tessera не может прочитать настройки
ui-config-paused-detail = Раскладка приостановлена.
ui-config-unchanged = Файл не изменён.
ui-config-open = Открыть файл
ui-config-preferences = Открыть настройки
ui-config-unmoved = Окна не перемещены. Файл не изменён.
ui-config-tray = Раскладка приостановлена: ошибка в строке { $line }
ui-config-resumed = Tessera снова размещает окна
ui-config-restarted = Tessera перезапущена
ui-config-still = Окна остаются на месте.
ui-config-retry = Файл прочитан снова, в нём всё ещё есть ошибка.
ui-config-retry-line = Файл прочитан снова. Ошибка в строке { $line } осталась.
ui-config-detail = Tessera не понимает эту строку: { $detail }
ui-config-lost = Нет связи с оконной системой: раскладка остановлена. Перезапустите Tessera.
ui-config-no-contact = Нет связи
ui-config-state-paused = Приостановлена
ui-config-stopped = Раскладка остановлена
ui-config-tray-stopped = Раскладка остановлена: нет связи с оконной системой
ui-config-login-read = Раскладка приостановлена: Tessera не может прочитать конфигурацию
ui-config-login-setting = Раскладка приостановлена: недопустимое значение { $setting }
ui-config-login-line = Раскладка приостановлена: ошибка в строке { $line } конфигурации


hud-problem-sizes = Не удалось сохранить размеры окон.
hud-problem-disk = Диск заполнен или запись в папку запрещена.
hud-problem-keys = Система отклонила сочетания клавиш ({ $count }).
hud-problem-held = Возможно, другая программа уже использует эти клавиши.
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera, предупреждение: { $text }
hud-spoken-error = Tessera, ошибка: { $text }
hud-notified-error = Ошибка: { $text }
hud-problem-settings = Неиспользованных настроек в файле — { $count }
hud-problem-first = Не удалось расположить окна при запуске.
hud-problem-start = Уведомлений при запуске — { $count }
hud-problem-held-count = Уведомлений во время презентации — { $count }
hud-problem-count = Уведомлений — { $count }
hud-problem-see = См. «О программе и диагностика».
ui-problem-view = Показать проблемы
ui-problem-unknown = Tessera не знает «{ $setting }».
ui-problem-unknown-title = Неизвестная настройка в файле конфигурации
ui-problem-value = Tessera не может использовать значение «{ $setting }».
ui-problem-value-title = Недопустимое значение в файле конфигурации
ui-problem-rest = { $text } Остальные настройки действуют.
ui-problem-retry = Повторить
ui-problem-file = Показать в файле
ui-problem-arrange = Расположить снова
ui-problem-log = Журнал Tessera
ui-problem-open = Открыть папку журнала
ui-problem-register = Зарегистрировать снова
ui-problem-reread = Исправлено, перечитать
ui-problem-saved = Размеры и раскладки сохранены.
ui-problem-failed = Сохранить по-прежнему не удалось.
ui-problem-registered = Сочетания зарегистрированы.
ui-problem-read = Файл прочитан без ошибок.
ui-problem-arranged = Окна расположены.
ui-problem-no-answer = Окно не ответило вовремя. Окна остались на своих местах.

ui-integration-action-enable = Включить…
ui-integration-retry = Повторить…
ui-integration-result-on = Установлено и включено.
ui-integration-script-title = Сценарий KWin (KDE Plasma)
ui-integration-script-description = Позволяет Tessera перечислять, фокусировать, перемещать окна и изменять их размер в KDE Plasma Wayland. Устанавливается только по вашей просьбе.
ui-integration-script-missing = Отсутствует интеграция с KDE Plasma
ui-integration-script-question-enable = Включить интеграцию с KDE Plasma?
ui-integration-script-question-install = Установить интеграцию с KDE Plasma?
ui-integration-script-question-remove = Удалить интеграцию с KDE Plasma?
ui-integration-script-question-update = Обновить интеграцию с KDE Plasma?
ui-integration-script-old = Интеграция с KDE Plasma не соответствует этой версии Tessera
ui-integration-script-off = Интеграция с KDE Plasma отключена
ui-integration-script-waiting = Ожидание ответа от KWin.
ui-integration-script-consent-install = Установить сценарий Tessera для KWin в { $path }? Он позволяет Tessera перечислять, фокусировать, перемещать ваши окна и изменять их размер в KDE Plasma Wayland. Tessera включит его в настройках KWin (kwinrc). Если раскладка включена, окна будут упорядочены сразу после этого. Больше ничего не меняется.
ui-integration-shell-missing = Отсутствует интеграция с GNOME
ui-integration-shell-question-enable = Включить интеграцию с GNOME?
ui-integration-shell-question-install = Установить интеграцию с GNOME?
ui-integration-shell-question-remove = Удалить интеграцию с GNOME?
ui-integration-shell-question-update = Обновить интеграцию с GNOME?
ui-integration-shell-old = Интеграция с GNOME не соответствует этой версии Tessera
ui-integration-shell-off = Интеграция с GNOME отключена
ui-integration-shell-waiting = Ожидание ответа от GNOME Shell.
ui-integration-script-consent-remove = Отключить сценарий Tessera для KWin и удалить { $path }? Tessera перестанет упорядочивать окна в KDE Plasma Wayland.
cli-kwin-script-enable-failed = KWin не включил сценарий ({ $detail }). Включите его в Параметрах системы на странице «Сценарии KWin».
cli-kwin-script-cleanup-warning = Не удалось выполнить шаг очистки ({ $detail }). Проверьте страницу «Сценарии KWin» в Параметрах системы.
cli-gnome-ext-next-login = Чтобы включить его, выйдите из сеанса и войдите снова.
ui-control-unavailable-integration = Tessera пока не может связаться с оконным менеджером. Что отсутствует, показано на странице «Пространства и окна».
ui-integration-paused = Упорядочение окон приостановлено.
cli-kwin-script-next-login = Чтобы включить его, выйдите из сеанса и войдите снова.
ui-integration-missing-detail = Без интеграции Tessera не может перемещать окна.
ui-integration-old-detail = С установленной версией Tessera не может перемещать окна.
ui-integration-off-detail = Пока интеграция выключена, Tessera не может перемещать окна.
ui-integration-installing = Установка интеграции…
ui-integration-updating = Обновление интеграции…
ui-integration-enabling = Включение интеграции…
ui-integration-install-failed = Не удалось установить интеграцию
ui-integration-update-failed = Не удалось обновить интеграцию
ui-integration-enable-failed = Не удалось включить интеграцию
ui-integration-tray-install = Установить интеграцию…
ui-integration-tray-update = Обновить интеграцию…
ui-integration-tray-enable = Включить интеграцию…
ui-integration-confirm-update = Обновить
ui-integration-confirm-enable = Включить

ui-command-show-shortcuts = Показать сочетания клавиш на экране
ui-tray-shortcuts = Сочетания клавиш на экране
ui-panel-hold = Удерживайте и нажмите
ui-panel-toggle = открывает и закрывает
ui-panel-close = закрывает
ui-panel-change = Изменить сочетания…
ui-panel-active = активна
ui-panel-title = Сочетания клавиш
ui-panel-layouts = Раскладки
ui-panel-windows = Окна
ui-panel-monitors = Мониторы
ui-panel-areas = Мониторы и рабочие столы
ui-panel-line-size = Главная область: меньше · больше
ui-panel-line-count = Главные окна: больше · меньше
ui-panel-line-focus = Фокус: предыдущее · следующее
ui-panel-line-swap = Обмен: предыдущее · следующее
ui-panel-line-focus-main = Фокус на главное
ui-panel-line-swap-main = Обмен с главным
ui-panel-line-float = Сделать плавающим или упорядочить
ui-panel-line-tiling = Включить или приостановить Tessera
ui-panel-line-focus-side = Фокус: предыдущий · следующий
ui-panel-line-focus-number = { $count ->
        [2] Фокус на монитор { $first } или { $last }
       *[other] Фокус на монитор от { $first } до { $last }
    }
ui-panel-line-move-side = Перенос: предыдущий · следующий
ui-panel-line-move-number = { $count ->
        [2] Перенести на монитор { $first } или { $last }
       *[other] Перенести на монитор от { $first } до { $last }
    }
ui-panel-line-area-side = Перенести на соседний рабочий стол
ui-panel-line-area-number = { $count ->
        [2] Перенести на рабочий стол { $first } или { $last }
       *[other] Перенести на рабочий стол от { $first } до { $last }
    }



ui-welcome-title = Добро пожаловать в Tessera
ui-welcome-intro = Tessera размещает открытые окна так, чтобы они не перекрывались.
ui-welcome-before = До
ui-welcome-after = После: { $layout }
ui-welcome-five = Пять сочетаний клавиш для начала
ui-welcome-all = Все сочетания клавиш
ui-welcome-login = Открывать Tessera при входе
ui-welcome-arrange = Расположить окна
ui-welcome-later = Не сейчас
ui-welcome-permission = Разрешить…
ui-welcome-missing = Нет разрешения на универсальный доступ
ui-welcome-missing-detail = Без него Tessera не может перемещать окна.
ui-welcome-missing-asked = В Системных настройках включите Tessera в разделе Конфиденциальность и безопасность → Универсальный доступ.
ui-welcome-missing-asked-override = В Системных настройках включите Tessera в разделе Конфиденциальность и безопасность → Обход защиты системы и приложений.
ui-welcome-connecting = Ожидание ответа оконного менеджера.
ui-welcome-wait = Ожидание ответа
ui-welcome-granted = Окна ещё не перемещались. Tessera ждёт вашего ответа.
hud-tiling-left-off = Tessera работает, размещение окон отключено
hud-first-arrangement = Окна расположены
ui-welcome-tray = Меню Tessera в области уведомлений
ui-welcome-menu = Меню Tessera в строке меню
ui-welcome-tooltip = Tessera ждёт вашего ответа, прежде чем упорядочить окна
ui-welcome-unavailable = Автозапуск недоступен.
ui-welcome-installed = Интеграция установлена
ui-welcome-relogin = Выйдите из системы и войдите снова для активации. Затем откройте Tessera, чтобы упорядочить окна.
ui-welcome-open = Открыть приветствие
ui-swap-offer-title = Здесь нельзя поменять эти окна местами
ui-swap-conflict-column = { $first } и { $second } не помещаются в одном столбце.
ui-swap-conflict-row = { $first } и { $second } не помещаются в одной строке.
ui-swap-conflict-one-column = Окна { $app } не помещаются в одном столбце.
ui-swap-conflict-one-row = Окна { $app } не помещаются в одной строке.
ui-swap-conflict-anonymous = Приложение
ui-swap-conflict-single = { $app } не помещается в выделенном пространстве.
ui-swap-conflict-unknown = Эти окна не помещаются здесь вместе.
ui-swap-offer-fits = В другом расположении они поместятся.
ui-swap-offer-outside = Этого расположения нет в вашем цикле.
ui-swap-offer-incomplete = Tessera не удалось завершить проверку других расположений.
ui-swap-offer-no-fit = { $count ->
    [one] Ни в одном другом расположении нет места для { $count } окна.
    [few] Ни в одном другом расположении нет места для { $count } окон.
    [many] Ни в одном другом расположении нет места для { $count } окон.
   *[other] Ни в одном другом расположении нет места для { $count } окна.
    }
ui-swap-offer-apply = Использовать это расположение и поменять местами
ui-swap-offer-dismiss = Отклонить
ui-swap-offer-undo = Отменить
ui-swap-offer-receipt = { $first } и { $second } поменялись местами.
ui-swap-offer-receipt-one = Окна { $app } поменялись местами.
ui-swap-offer-now = Сейчас
ui-swap-offer-suggested = Предлагается
ui-swap-offer-description-now = Текущее расположение: { $layout }.
ui-swap-offer-description-suggested = Предлагаемое расположение: { $layout }.
ui-swap-offer-open-layouts = Откройте раздел «Расположения», чтобы ответить.

error-profile-time-missing = В интервале времени отсутствует { $key }.
