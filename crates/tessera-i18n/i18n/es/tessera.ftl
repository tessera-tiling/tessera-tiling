# Machine-assisted translation; pending native-speaker review.
#
# Spanish messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = Español
language-direction = ltr

ui-tray-state-on = Organización activa
ui-tray-state-off = Organización desactivada
ui-tray-organize = Organizar ventanas
ui-tray-give-permission = Dar permiso…
ui-tray-layout = Disposición: { $layout }
ui-tray-layout-in = Disposición en { $where }
ui-tray-profile = Perfil
ui-tray-profile-automatic = Automático
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = Organización en pausa: falta el permiso de Accesibilidad
ui-feedback-open-permissions = Dar permiso…
ui-tray-preferences = Preferencias…
ui-tray-quit = Salir de Tessera
ui-verbatim = { $value }
ui-tray-help = Ayuda
ui-tray-about = Acerca de y diagnóstico
ui-tray-copy-report = Copiar informe
ui-tray-reset-layouts = Restaurar disposiciones desde la configuración…
ui-tray-relaunch = Reiniciar Tessera
error-ui-clipboard-failed = no se pudo copiar el informe al portapapeles ({ $reason })
error-ui-license-open-failed = no se pudo abrir la página de la licencia ({ $reason })
error-ui-clipboard-no-display = no se pudo copiar el informe al portapapeles: no hay pantalla disponible
error-ui-clipboard-not-kept = no se pudo copiar el informe al portapapeles: el compositor no conservó el texto copiado
ui-tray-tooltip = Tessera: { $state }, disposición { $layout }
ui-tray-tooltip-permission = Tessera: organización en pausa, falta el permiso de Accesibilidad
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = la bandeja no es compatible con la plataforma: { $platform }
error-tray-service-unavailable = servicio de la bandeja no disponible: { $reason }
error-tray-spawn-failed = no se pudo iniciar el servicio de la bandeja: { $reason }

error-layout-empty-area = el área queda vacía tras aplicar los márgenes
error-layout-invalid-main-pane-count = el número de ventanas del panel principal debe ser al menos 1
error-layout-invalid-main-pane-ratio = la proporción del panel principal debe ser un valor finito entre 0 y 1
error-layout-degenerate-geometry = el área es demasiado pequeña para la disposición solicitada
error-layout-floors-exceed-area = las ventanas no caben en el área con su tamaño mínimo
error-control-stored-no-room = el valor se guardó, pero no se movió ninguna ventana: las ventanas de la pantalla no caben


ui-workspace-name = Espacio de trabajo { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = el archivo de configuración no es YAML válido
error-config-unknown-layout = la configuración menciona una disposición que esta compilación no incluye
error-config-unsupported-key = Tessera no conoce este ajuste
error-config-missing-file = no se encontró ningún archivo de configuración en la ubicación esperada
error-config-read-failed = no se pudo leer el archivo de configuración
error-config-save-failed = no se pudo guardar el archivo de configuración
error-config-serialize-failed = no se pudo convertir la configuración de nuevo en un archivo
error-config-save-not-editable = el archivo de configuración no se puede editar en su sitio; se dejó sin cambios
error-config-saved-unsynced = el archivo de configuración se escribió, pero no se pudo confirmar que quede guardado de forma duradera; rige lo escrito
error-config-changed-during-save = el archivo de configuración cambió mientras se guardaba; no se escribió nada
error-config-invalid-regex = la expresión regular del título de la ventana no es válida
error-config-invalid-workspace-assignment = una asignación de ventanas a espacios de trabajo está mal formada y no se aplicó
error-config-invalid-workspace-layout = una opción de disposición de espacio de trabajo está fuera de rango o mal formada y no se aplicó
error-config-layout-workspace-index = una disposición de espacio de trabajo almacenada tiene como clave algo que no es un número de espacio de trabajo
error-config-layout-unknown = una disposición de espacio de trabajo almacenada nombra la disposición { $layout }, que esta compilación no incluye
error-config-layout-missing = una entrada de disposición de espacio de trabajo almacenada no tiene una disposición válida
error-config-layout-ratio = una disposición de espacio de trabajo almacenada tiene una proporción del panel principal fuera de rango: { $got }
error-config-layout-count = una disposición de espacio de trabajo almacenada tiene un número de paneles principales menor que 1: { $got }
error-config-layout-shape = una entrada de disposición de espacio de trabajo almacenada debe ser un nombre de disposición o un mapa, se encontró { $got }
error-config-layout-outputs-shape = las disposiciones por pantalla de un espacio de trabajo deben asociar nombres de pantalla con disposiciones, se encontró { $got }
error-config-layout-splits-shape = las posiciones de división de un espacio de trabajo deben asociar nombres de pantalla con listas, se encontró { $got }
error-config-layout-splits-range = las posiciones de división deben ser números enteros de { $low } a { $high }, se encontró { $got }
error-config-layout-flips-shape = las divisiones invertidas de un espacio de trabajo deben asociar nombres de pantalla con listas de true y false, se encontró { $got }
error-config-legacy-glob-window-title = los patrones de título de ventana requieren expresiones regulares; actualiza manualmente los patrones glob heredados
error-config-unknown-language = la configuración indica un idioma que esta compilación no incluye; se usará el idioma del sistema
error-config-unknown-preference-value = la configuración da a un ajuste un valor que esta compilación no conoce; se usará el predeterminado
error-config-unknown-layout-shortcut = El atajo { $field } requiere un diseño integrado.
error-config-invalid-shortcut = la configuración de atajos no es válida
error-config-invalid-chord-empty = el atajo de { $field } tiene un modificador, una tecla o un grupo de modificadores vacío
error-config-invalid-chord-unknown-group = el atajo de { $field } usa el grupo de modificadores no definido { $group }
error-config-invalid-chord-duplicate-group = el atajo de { $field } usa el grupo de modificadores { $group } dos veces
error-config-invalid-chord-unknown-key = el atajo de { $field } usa la tecla no definida { $key }
error-config-invalid-expected-mod-and-key = el atajo de { $field } necesita un grupo de modificadores y una tecla, ambos como texto
error-config-invalid-expected-binding-value = el atajo de { $field } debe ser false o un mapa con grupo de modificadores y tecla
error-config-invalid-extension-shadows-chord = los campos adicionales de { $field } no pueden usar los nombres mod o key
error-config-invalid-expected-modifier-list = el grupo de modificadores { $field } debe ser una lista
error-config-invalid-expected-modifier-strings = el grupo de modificadores { $field } solo puede contener valores de texto
error-config-invalid-default-binding-removed = se quitó el atajo { $field }; desactívalo en su lugar
error-config-invalid-unknown-command = { $field } no es un comando de esta compilación
error-config-invalid-duplicate-chord = el atajo de { $field } ya lo usa otro comando
error-config-invalid-expected-sequence = { $field } debe ser una lista
error-config-invalid-expected-identity-or-mapping = cada entrada de { $field } debe ser un identificador o un mapa
error-config-invalid-expected-window-title-strings = los títulos de ventana de { $field } deben ser texto
error-config-invalid-expected-window-title-sequence = los títulos de ventana de { $field } deben ser una lista
error-config-invalid-expected-identity = cada entrada de { $field } necesita un id o una identidad no vacía
error-config-invalid-unrecognized-identity-keys = una entrada de { $field } usa claves de identidad desconocidas ({ $found }); claves admitidas: { $accepted }
error-config-invalid-unmatched-extension-template = una regla de { $field } tiene campos adicionales y se perdería; quítala explícitamente antes
error-config-invalid-preference-type = el ajuste { $field } tiene un valor de tipo incorrecto
error-config-invalid-preferences-unreadable = no se pueden leer los ajustes de { $field }: { $detail }
error-config-invalid-percentage-out-of-range = el ajuste { $field } debe ser un porcentaje de { $min } a { $max }
error-config-invalid-null-value = el ajuste { $field } no puede ser nulo
error-config-invalid-resize-step-refused = el ajuste { $field } no admite paso de redimensionado
error-config-invalid-layouts-refused = el ajuste { $field } no admite disposiciones
# --- Application startup and runtime diagnostics ---

error-app-config-path = no se pudo determinar la ruta del archivo de configuración
error-app-config-migration = No se pudo mover la configuración a su nueva carpeta
error-app-config-load = no se pudo cargar el archivo de configuración
error-app-config-save = no se pudo guardar el archivo de configuración
error-app-config-save-open = No se pudo guardar. El cambio se aplica ahora y Tessera lo intenta de nuevo. Si recargas la configuración antes, el cambio se pierde.
log-info-app-config-defaults = no se encontró ningún archivo de configuración; se usan los valores predeterminados integrados
log-info-app-config-migrated = configuración movida de { $from } a { $to }
log-info-app-config-linked = configuración enlazada de { $from } a { $to }
log-warning-app-config-duplicate = configuración encontrada en { $former } y en { $current }: se mantiene la de { $current }
log-warning-app-language-override = el idioma solicitado no es compatible; se usará inglés
error-app-backend = no se pudo inicializar el backend de gestión de ventanas
error-app-backend-runtime = el backend de gestión de ventanas no pudo completar la operación
error-app-backend-unsupported = el backend de gestión de ventanas no admite esta operación
error-app-output-without-window = esa pantalla no tiene ninguna ventana que enfocar
error-app-backend-unsupported-picker = selector de ventanas
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = la capacidad para esta operación no está disponible en esta sesión
error-app-backend-missing-operation = el backend de gestión de ventanas no ofrece una operación que necesita la organización
error-app-tiling-needs-permission = La organización necesita el permiso de Accesibilidad, que aún no se ha concedido.
error-app-kwin-service-name-taken = otro proceso ya posee app.tesseratiling.Tessera.KWin en el bus de sesión, así que el script de KWin hablaría con él en lugar de con Tessera; detén ese proceso y reinicia Tessera
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = no se puede conectar con el display de X11
error-app-unavailable-x11-screen = la configuración de X11 no lista ninguna pantalla
error-app-unavailable-ewmh-atoms = no se pudieron leer los átomos EWMH
error-app-unavailable-wm-check-absent = no se está ejecutando ningún gestor de ventanas compatible con EWMH
error-app-unavailable-wrong-wm = el gestor de ventanas es { $found }, no { $expected }
error-app-unavailable-wm-query-failed = no se pudo leer el nombre del gestor de ventanas: { $detail }
error-app-unavailable-gnome-extension = Falta la integración con GNOME. Instálala con `tessera gnome-extension install`, luego cierra la sesión y vuelve a entrar
error-app-unavailable-gnome-extension-incompatible = la extensión de integración Wayland de GNOME Shell es incompatible: { $detail }
error-app-unavailable-gnome-extension-unverified = la extensión de integración Wayland de GNOME Shell no está verificada: { $detail }
error-app-gnome-extension-drifted = la extensión de GNOME Shell instalada difiere de la copia incluida con Tessera: { $detail }
error-app-gnome-extension-missing = no se encontró la extensión de GNOME Shell instalada, así que no se puede comparar con la copia incluida: { $detail }
error-app-gnome-extension-unreadable = no se puede leer la extensión de GNOME Shell instalada: { $detail }
error-app-unavailable-gnome-extension-refused-peer = la extensión de integración Wayland de GNOME Shell rechazó este proceso como controlador: { $detail }
error-app-unavailable-kwin-script = Falta la integración con KDE Plasma. Instálala con `tessera kwin-script install`
error-app-unavailable-kwin-script-incompatible = el script de integración de Wayland de KWin es incompatible: { $detail }
error-app-unavailable-kwin-peer-unverified = el emisor de la integración de KWin no está verificado como KWin: { $detail }
error-app-unavailable-missing-operation = la sesión no ofrece la operación { $operation } que necesita la organización
error-app-unavailable-inspection-failed = no se pudo abrir la sesión de inspección: { $detail }
error-app-unavailable-win32-client = no se pudo iniciar el cliente Win32: { $detail }
error-app-degraded-physical-outputs = Solo están disponibles las pantallas físicas; la agrupación de pantallas lógicas no está disponible.
error-app-degraded-shortcut-inventory = falta xfconf-query: no se pueden leer los atajos de XFCE ya ocupados
error-app-degraded-accessibility-permission = permiso de Accesibilidad de macOS no concedido: no se pueden mover ni redimensionar las ventanas
error-app-degraded-drag-drop-polled = el seguimiento del arrastre de ventanas es menos eficiente en esta pantalla
error-app-degraded-kwin-script-drifted = el script de KWin instalado es de otra versión de Tessera: la organización de ventanas funciona, y actualizar el script añade las funciones que faltan, como las ventanas que vuelven a su monitor en otro puerto
error-app-degraded-gnome-extension-drifted = la extensión de GNOME Shell instalada es de otra versión de Tessera: la organización de ventanas funciona, y actualizar la extensión y volver a iniciar sesión añade las funciones que faltan, como las ventanas que vuelven a su monitor en otro puerto
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = { $operation } no está implementada en este adaptador
error-app-unsupported-inspection-read-only = una sesión de inspección de solo lectura no toma instantáneas
error-app-unsupported-output-not-connected = la pantalla { $output } no está conectada
error-app-unsupported-undocumented-com = solo se puede acceder a esto mediante interfaces COM no documentadas, que Tessera no usa
error-app-unsupported-permission-required = necesita un permiso que no se ha concedido
error-app-unsupported-no-public-workspace-api = la plataforma no tiene una API pública de espacios de trabajo, y Tessera no usa las privadas
error-app-unsupported-no-public-maximize-api = la plataforma no tiene una API pública para maximizar ventanas
error-app-unsupported-attribute-not-settable = { $attribute } no se puede establecer en esta ventana
error-app-unsupported-attribute-unsupported = { $attribute } no es compatible con esta ventana
error-app-unsupported-platform-call = { $call } no es compatible (código { $code })
error-app-unsupported-not-applied = la operación no se aplicó ({ $reason })
error-app-operation-permission-required = la solicitud fue rechazada: se necesita un permiso
ui-autostart-approval-title = Se requiere aprobación en Ítems de inicio
error-app-autostart-requires-approval = Permite Tessera en Ajustes del Sistema › Ítems de inicio.
error-app-operation-request-failed = no se pudo entregar la solicitud
error-app-autostart-failed = no se pudo cambiar el inicio al iniciar sesión
error-app-operation-confirmation-timeout = la solicitud no se confirmó antes del plazo
error-app-operation-incomplete-observation = la solicitud solo se aplicó en parte
error-app-operation-superseded = la solicitud fue sustituida por otra más reciente
error-app-operation-external-change = la solicitud fue superada por otro cambio
error-app-operation-decorations-refused = no se pueden cambiar la barra de título y el borde de esta ventana
error-app-operation-window-fullscreen = una ventana a pantalla completa no se puede mover ni redimensionar
error-app-operation-window-fixed = la ventana tiene tamaño fijo y no se puede mover ni redimensionar
error-app-operation-extension-disabled = la integración con el gestor de ventanas se desactivó mientras la solicitud estaba pendiente
error-app-operation-stale-epoch = la solicitud pertenecía a una conexión anterior con la integración del gestor de ventanas
error-app-operation-window-not-found = la ventana ya no existe
error-app-operation-workspace-not-found = el espacio de trabajo no existe
error-app-lifecycle = no se pudo completar el ciclo de vida de la aplicación
error-app-decorations-restore = no se pudieron restaurar la barra de título y el borde de una ventana
error-app-windows-not-back = todavía no todas las ventanas han vuelto a su lugar. La ventana de una aplicación lenta aún puede llegar
error-app-logging-init = no se pudo iniciar la salida del registro
error-app-command = no se pudo completar el comando de organización solicitado
error-command-unavailable = esta compilación de Tessera no incluye este comando
error-app-application-id = la aplicación tiene un ID de aplicación inesperado
error-app-already-running = Tessera ya se está ejecutando en esta sesión
error-app-service-not-running = Tessera no se está ejecutando en esta sesión, así que no hay nada que recargar
error-app-not-running = Tessera no se está ejecutando en esta sesión. Inícialo e inténtalo de nuevo
error-app-starting = Tessera todavía se está iniciando y aún no pudo ejecutar el comando. Inténtalo de nuevo en unos segundos
error-app-awaiting-desktop = Tessera todavía no está conectado al escritorio, así que no puede organizar las ventanas. Se conecta por sí solo; después de un fallo puede tardar medio minuto. Si no lo hace, ejecuta `tessera --debug-info` para ver el motivo
ui-app-reopen-forwarded = Tessera ya se está ejecutando. Abriendo Preferencias en la instancia en ejecución.
error-app-usage = los argumentos de la línea de comandos no son válidos
error-app-platform-unsupported = esta plataforma no admite la función solicitada
error-app-tray = no se pudo mostrar el icono de la bandeja
error-app-platform-unsupported-backend = esta sesión de escritorio no tiene un backend de gestión de ventanas
error-app-platform-unsupported-ui = esta plataforma no tiene un proveedor de interfaz de usuario
error-app-gui-exe-gui-only = este ejecutable solo inicia Tessera, usa el comando tessera para la ayuda y los demás comandos
error-app-command-unknown-output = el comando de organización solicitado menciona una pantalla desconocida
error-app-command-no-window = no hay ninguna ventana activa sobre la que actuar
error-app-command-no-tiled-window = no hay ninguna ventana organizada en la pantalla activa
error-app-command-no-output = ninguna pantalla conectada coincide con la solicitud
error-app-command-monitor-without-workspaces = esta pantalla muestra las mismas ventanas en todos los espacios de trabajo, así que la ventana se queda aquí
error-app-command-unsupported = este comando no es compatible con esta plataforma
error-app-command-invalid-value = el comando recibió un valor que Tessera no puede usar
error-app-command-geometry-refused = la disposición no puede acomodar las ventanas en el área disponible
error-app-relaunch-current-exe = no se pudo leer la ruta del ejecutable en ejecución
error-app-relaunch-exec = Tessera no pudo reiniciarse a sí mismo
error-app-not-debug-mode = este comando no es un modo de diagnóstico
error-service-unit-status = systemd informó de un estado de servicio inesperado
error-service-timeout = el gestor de servicios no respondió a tiempo
cli-debug-info-config-missing = no encontrada
cli-debug-info-config-loaded = cargada, { $diagnostics ->
        [one] { $diagnostics } diagnóstico
       *[other] { $diagnostics } diagnósticos
    }
cli-debug-info-config-invalid = no válida: { $error }
cli-debug-info-ui-provider-none = ninguno ({ $error })
cli-debug-info-ui-override-unused = { $forced } no usado
cli-debug-info-monitor-primary = (principal)
cli-debug-info-desktops = { $count } (actual { $current })
cli-debug-info-desktops-unavailable = no disponible (este sistema no tiene API de escritorios)
cli-debug-info-hidden-controls-none = ninguno
cli-debug-info-not-implemented = no implementada en este adaptador
cli-debug-info-stage-manager = Stage Manager está activado: las ventanas ocultas en otras escenas pueden faltar en la organización.
cli-debug-info-ui-provider = la interfaz de usuario usa el proveedor { $provider }
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] la interfaz de usuario recurrió al proveedor { $provider }
       *[other] no se pudo usar { $forced }; la interfaz de usuario recurrió al proveedor { $provider }
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    Uso: tessera [OPCIONES] [COMANDO]

    Opciones:
      -h, --help       Muestra este mensaje de ayuda
      --version        Muestra la versión
      --preferences    Abre las preferencias
      --autostart      Se ejecuta en segundo plano
      --debug-info     Muestra información de diagnóstico
      --log, -v        Activa el registro detallado

    Comandos:
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = la aplicación no pudo iniciarse correctamente
error-service-command = no se pudo completar el comando del servicio
error-service-entry-exec = la entrada de inicio automático no tiene una línea Exec utilizable
error-service-not-installed = el LaunchAgent de Tessera no está instalado; ejecuta primero "tessera service install"
cli-mcp-disabled = el servidor MCP está desactivado; establece mcp-enabled: true en la configuración
cli-mcp-daemon-not-running = el demonio de Tessera no se está ejecutando o su oyente MCP no pudo iniciarse, así que no hay nada a lo que conectarse
cli-mcp-daemon-closed = el demonio de Tessera cerró la conexión sin responder; puede que ya atienda el número máximo de agentes MCP
cli-mcp-daemon-untrusted = no se confía en el socket MCP de Tessera: su carpeta o el socket no es privado de tu usuario (propietario o permisos), o respondió el proceso de otro usuario; no se retransmitió nada
error-service-exit-status = el comando del servicio terminó con un estado de error
error-service-terminated = el comando del servicio se terminó antes de finalizar
cli-service-status = LaunchAgent de Tessera: { $plist ->
        [installed] instalado
       *[missing] no instalado
    }; { $state ->
        [running] cargado en launchd y en ejecución (PID { $pid })
        [loaded] cargado en launchd, detenido
       *[unloaded] no cargado en launchd, detenido
    }
cli-service-status-systemd = Servicio de usuario de Tessera: { $unit ->
        [installed] instalado
       *[missing] no instalado
    }; { $enabled ->
        [enabled] habilitado
       *[disabled] no habilitado
    }; { $state ->
        [running] en ejecución
        [failed] con error
        [starting] iniciándose
        [stopping] deteniéndose
       *[stopped] detenido
    }
error-app-preferences-change = no se pudo aplicar el cambio de las preferencias
error-app-preferences-partial = las preferencias se aplicaron parcialmente; la configuración guardada o el estado en ejecución pueden haber cambiado
error-app-preferences-config = no se pudieron aplicar las preferencias a la configuración

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Preferencias de Tessera
ui-section-layout = Disposición
ui-section-scope = Ámbito de la organización
ui-section-arrangement = Distribución
ui-section-shortcuts = Atajos de teclado
ui-section-actions = Acciones
ui-label-layout = Disposición predeterminada
ui-label-scope = Ámbito
ui-label-output = Pantalla
ui-label-independent-per-output = Una disposición para cada pantalla
ui-label-padding = Distancia a los bordes de la pantalla
ui-label-padding-slider = Distancia a los bordes de la pantalla (control deslizante)
ui-tooltip-padding = El mismo valor en los cuatro lados.
ui-disabled-padding-uneven = Los cuatro lados tienen valores distintos. Cámbialos uno por uno en «{ ui-label-padding-sides }».
ui-label-padding-sides = Ajustar cada lado
ui-tooltip-padding-sides = Para dejar espacio a una barra o a un panel solo en un lado.
ui-label-padding-each-side = Distancia en cada lado
ui-label-padding-top = Arriba
ui-label-padding-right = Derecha
ui-label-padding-bottom = Abajo
ui-label-padding-left = Izquierda
ui-label-hud-duration = Tiempo en pantalla
ui-label-hud-duration-slider = Tiempo en pantalla (control deslizante)
ui-tooltip-hud-duration = De 600 a 5000 milisegundos.
ui-label-main-pane-count = Ventanas en el panel principal
ui-label-main-pane-ratio = Tamaño del panel principal
ui-section-main-pane = Panel principal
ui-label-small-window-threshold = Ancho y alto menores que
ui-tooltip-small-window-threshold = El ancho y el alto deben estar por debajo del valor.
ui-disabled-small-window-threshold = Activa «{ ui-label-float-small-windows }» para fijar este límite.
ui-limit-minimum = El mínimo es { $value }.
ui-limit-maximum = El máximo es { $value }.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = ventanas
ui-unit-milliseconds = ms
ui-unit-percent = %
ui-caption-with-unit = { $label } ({ $unit })
ui-help-number-commit = Se aplica al pulsar Intro o al salir del campo.
ui-button-close = Cerrar
ui-window-minimize = Minimizar
ui-window-maximize = Maximizar
ui-label-rule-app = Aplicación
ui-action-scope-all-outputs = Todas las pantallas
ui-action-scope-output = Una pantalla
ui-action-scope-output-named = Pantalla { $name }
ui-monitor-fallback-name = Pantalla { $number }
ui-action-arrangement-shared = Disposición compartida entre pantallas
ui-action-arrangement-independent = Disposición independiente por pantalla
error-ui-margin-invalid = Los márgenes aceptan números enteros de 0 a 4294967295.
error-ui-padding-invalid = La distancia a los bordes de la pantalla acepta números enteros de 0 a 4294967295.
error-ui-main-pane-count-invalid = El panel principal acepta de 1 a 32 ventanas.
error-ui-main-pane-ratio-invalid = El tamaño del panel principal acepta números enteros de { $min } a { $max }.
error-ui-small-window-threshold-invalid = El umbral de ventanas pequeñas acepta números enteros de { $min } a { $max }.
error-ui-shortcut-accelerator-invalid = Los atajos necesitan un modificador y una tecla, como <Alt>space.
error-ui-window-rule-invalid = Las reglas de ventanas son patrones no vacíos separados por comas.
error-ui-accent-color-invalid = Los colores son un # y seis dígitos hexadecimales, como #336699.

ui-layout-tall = Principal a la izquierda
ui-layout-tall-right = Principal a la derecha
ui-layout-wide = Principal arriba
ui-layout-two-pane = Dos paneles
ui-layout-two-pane-right = Dos paneles a la derecha
ui-layout-three-column-left = Tres columnas a la izquierda
ui-layout-middle-wide = Principal al centro
ui-layout-three-column-right = Tres columnas a la derecha
ui-layout-four-column-left = Cuatro columnas a la izquierda
ui-layout-four-column-right = Cuatro columnas a la derecha
ui-layout-maximized = Maximizada
ui-layout-column = Columnas
ui-layout-row = Filas
ui-layout-floating = Flotante
ui-layout-widescreen-tall = Principal a la izquierda en pantalla panorámica
ui-layout-widescreen-tall-right = Principal a la derecha en pantalla panorámica
ui-layout-bsp = División binaria
ui-layout-grid = Cuadrícula
ui-layout-centered = Centrado
ui-layout-adaptive-columns = Columnas adaptables

hud-layout-changed = Disposición: { $name }
hud-layout-changed-in = Disposición: { $name } ({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = Disposición
hud-scope-changed = Ámbito: { $name }
hud-arrangement-changed = Distribución: { $name }
hud-geometry-adjusted = El gestor de ventanas ajustó { $requested } a { $effective }
hud-geometry-rejected = El gestor de ventanas rechazó la geometría de { $layout }
hud-window-count = { $count ->
    [one] { $count } ventana
   *[other] { $count } ventanas
}
hud-window-not-placed = No se pudo colocar { $app }
hud-mcp-agent-changed = Agentes de IA conectados: { $count }

hud-window-title = HUD de Tessera
ui-no-output = No se detectó ninguna pantalla

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = Aplicación
ui-header-desc-application = Cómo se presenta Tessera: idioma, inicio, icono y avisos.
ui-tab-session = Espacios de trabajo y ventanas
ui-header-desc-session = Lo que Tessera está organizando ahora. Cambia la disposición de un espacio de trabajo o mueve ventanas desde aquí mismo.
ui-header-desc-session-monitors = Lo que Tessera está organizando en cada pantalla. Cambia la disposición o mueve ventanas desde aquí mismo.
ui-tab-layouts = Disposiciones
ui-tab-shortcuts = Atajos
ui-tab-mouse = Ratón

# General preferences pane
ui-label-window-margins = Usar márgenes entre ventanas
ui-tooltip-window-margins = Desactivar no borra el tamaño elegido.
ui-label-window-margin-size = Tamaño del margen
ui-label-window-margin-size-slider = Tamaño del margen (control deslizante)
ui-tooltip-window-margin-size = Tamaño de los márgenes entre las ventanas.
ui-label-smart-window-margins = Quitar márgenes con una sola ventana
ui-tooltip-smart-window-margins = Usa todo el espacio cuando hay una sola ventana.
ui-disabled-smart-window-margins = Activa «{ ui-label-window-margins }» para usar esta opción.
ui-label-window-minimum-width = Ancho mínimo
ui-tooltip-window-minimum-width = Límite para una ventana organizada. Para hacer flotar ventanas pequeñas, consulta { ui-tab-rules } → { ui-label-float-small-windows }.
ui-label-window-minimum-height = Alto mínimo
ui-tooltip-window-minimum-height = Límite para una ventana organizada.
ui-label-window-max-count = Número máximo de ventanas
ui-tooltip-window-max-count = Máximo de ventanas organizadas a la vez.
ui-label-new-windows-to-main = Abrir ventanas nuevas en el panel principal
ui-tooltip-new-windows-to-main = La ventana nueva entra en el panel principal de la disposición.
ui-section-return-monitors = Monitores
ui-label-return-monitor = Devolver las ventanas al reconectar un monitor
ui-return-monitor-workspace = Cada ventana abierta vuelve a su monitor, espacio de trabajo y posición anteriores.
ui-return-monitor-place = Cada ventana abierta vuelve a su monitor y posición anteriores.
ui-label-follow-space-thrown-windows = Ir con la ventana al espacio de trabajo de destino
ui-tooltip-follow-space-thrown-windows = Desactivado, te quedas donde estás y la ventana se mueve sola.
ui-tooltip-independent-per-output = Desactivado, todas las pantallas usan la misma disposición.
ui-tooltip-independent-per-output-on = Activado, cada pantalla tiene su propia disposición.
ui-label-disable-padding-on-builtin-display = Quitar bordes en la pantalla integrada
ui-tooltip-disable-padding-on-builtin-display = Mantiene el espaciado en las pantallas externas.
ui-label-restore-layouts-on-launch = Restaurar disposiciones al iniciar
ui-tooltip-restore-layouts-on-launch = Recupera la organización de la última sesión.
ui-label-show-tray-icon = Mostrar el icono en la bandeja
ui-label-autostart = Iniciar al entrar en la sesión
ui-tooltip-show-tray-icon = Sin el icono, abre Tessera desde el menú de aplicaciones.
ui-label-show-menubar-icon = Mostrar el icono en la barra de menús
ui-tooltip-show-menubar-icon = Sin el icono, abre Tessera desde Finder o Spotlight.
ui-tooltip-autostart = Abre Tessera automáticamente al entrar en el escritorio.
ui-label-ignore-menu-bar = Usar el área reservada por los paneles
ui-label-ignore-menu-bar-gnome = Usar el área reservada por los paneles de GNOME
ui-label-ignore-menu-bar-plasma = Usar el área reservada por los paneles de Plasma
ui-label-ignore-menu-bar-xfce = Usar el área reservada por los paneles de XFCE
ui-label-ignore-menu-bar-windows = Usar el área reservada por los paneles de Windows
ui-tooltip-ignore-menu-bar = Las ventanas pueden quedar bajo los paneles y barras del sistema.
ui-tooltip-ignore-menu-bar-macos = Puede colocar ventanas bajo la barra de menús y el Dock.
ui-label-enables-layout-hud = Al cambiar de disposición
ui-tooltip-enables-layout-hud = Muestra el nombre y el dibujo de la disposición elegida.
ui-label-enables-layout-hud-on-space-change = Al cambiar de espacio de trabajo
ui-tooltip-enables-layout-hud-on-space-change = Muestra el nombre del espacio activo.
ui-label-enables-window-count-hud = Incluir cantidad de ventanas
ui-tooltip-enables-window-count-hud = Añade el recuento al aviso.
ui-label-notification-style = Mostrar avisos en
ui-notification-style-system-help = Permanecen en el centro de notificaciones.
ui-notification-style-system = Notificaciones del sistema
ui-notification-style-system-macos = Notificaciones de macOS
ui-notification-style-system-windows = Notificaciones de Windows
ui-notification-style-system-gnome = Notificaciones de GNOME
ui-notification-style-system-plasma = Notificaciones de Plasma
ui-notification-style-system-xfce = Notificaciones de XFCE
ui-notification-style-overlay-help = Una tarjeta breve en el centro de la pantalla, con el dibujo de la disposición.
ui-notification-style-hud = Aviso en pantalla (HUD)
ui-label-language = Idioma
ui-tooltip-language = Automático sigue el idioma del sistema.
ui-language-auto = Automático (seguir el sistema)
ui-label-theme = Tema
ui-description-theme = Seguir el sistema coincide con la apariencia del sistema.
ui-choice-theme-auto = Seguir el sistema
ui-choice-theme-light = Claro
ui-choice-theme-dark = Oscuro
ui-label-accent-follow = Seguir el color del sistema
ui-description-accent-follow = Usa el color de énfasis del sistema operativo. Desactívalo para elegir un color.
ui-label-accent-color = Color de énfasis
ui-description-accent-color-locked = Desactiva «Seguir el color del sistema» para elegir un color.
ui-description-accent-color = El color que usan los énfasis y las vistas previas.
ui-label-window-decorations = Barras de título y bordes
ui-window-decorations-keep = Mantener en todas las ventanas
ui-window-decorations-hide-tiled = Ocultar en las ventanas organizadas
ui-window-decorations-hide-tiled-help = La ventana organizada ocupa todo el espacio. Las flotantes conservan las suyas.
ui-unavailable-workspace-move = Este sistema no ofrece forma de mover una ventana a otra área de trabajo, por lo que no está disponible.
ui-workspace-assignments-unsupported = El sistema de ventanas no permite a Tessera enviar una ventana a un espacio de trabajo, por lo que no se ofrecen las asignaciones de espacio.
ui-decorations-refused-client-side = { $count ->
    [one] Una ventana organizada conserva su barra de título: dibuja su propia barra de título.
   *[other] { $count } ventanas organizadas conservan su barra de título: dibujan su propia barra de título.
}
ui-decorations-refused-fullscreen = { $count ->
    [one] Una ventana organizada conserva sus decoraciones mientras está en pantalla completa; se ocultan después.
   *[other] { $count } ventanas organizadas conservan sus decoraciones mientras están en pantalla completa; se ocultan después.
}
ui-decorations-refused-shaped = { $count ->
    [one] Una ventana organizada conserva sus decoraciones: tiene forma propia y el gestor de ventanas nunca cambia las decoraciones de una ventana así.
   *[other] { $count } ventanas organizadas conservan sus decoraciones: tienen forma propia y el gestor de ventanas nunca cambia las decoraciones de ventanas así.
}
ui-decorations-refused-window-type = { $count ->
    [one] Una ventana organizada es de un tipo que el gestor de ventanas nunca decora (escritorio, panel o pantalla de bienvenida).
   *[other] { $count } ventanas organizadas son de un tipo que el gestor de ventanas nunca decora (escritorio, panel o pantalla de bienvenida).
}

# Layouts preferences pane
ui-label-add-layout = Añadir disposición
ui-button-add-layout = Añadir disposición…
ui-layouts-added = { $name } añadida al final del ciclo.
ui-label-remove-layout = Quitar { $name } del ciclo
ui-label-move-layout = Mover { $name }
ui-layouts-move = Mover…
ui-layouts-move-start = Mover al principio
ui-layouts-move-earlier = Mover antes
ui-layouts-move-later = Mover después
ui-layouts-move-end = Mover al final
ui-label-open-custom-layouts-folder = Carpeta de disposiciones
ui-layouts-custom-error-title = Error en una disposición personalizada
ui-button-open-custom-layouts-folder = Abrir carpeta
ui-button-relaunch-now = Reiniciar ahora
ui-label-test-notification = Probar aviso
ui-help-test-notification = Muestra un aviso de ejemplo ahora, en el lugar elegido.
ui-button-test-notification = Probar aviso
ui-test-notification-message = Los avisos de Tessera se ven así.
ui-label-window-resize-interval = Paso de redimensionamiento
ui-tooltip-window-resize-interval = Cuánto agranda o reduce el panel principal cada atajo.
error-ui-window-resize-interval = Introduce un porcentaje entre 1 y 100.

# Floating preferences pane
ui-label-floating-is-blacklist = Ventanas sin regla
ui-label-float-small-windows = Hacer flotantes las ventanas pequeñas
ui-tooltip-float-small-windows = Se aplica a cualquier aplicación. El ancho y el alto deben estar por debajo del valor. El mínimo para organizar está en { ui-tab-layouts } → { ui-label-window-minimum-width }.

# Mouse preferences pane
ui-label-mouse-follows-focus = Mover el puntero a la ventana activada
ui-tooltip-mouse-follows-focus = Al cambiar de ventana con el teclado, el puntero va a su centro.
ui-label-focus-follows-mouse = Activar la ventana bajo el puntero
ui-tooltip-focus-follows-mouse = Pasar el puntero sobre una ventana cambia dónde escribes.
ui-label-mouse-swaps-windows = Intercambiar posiciones al arrastrar una ventana
ui-tooltip-mouse-swaps-windows = Soltar sobre otra ventana intercambia las dos.
ui-label-mouse-resizes-windows = Ajustar la división al arrastrar un borde
ui-button-open-shortcuts = Abrir Atajos
ui-tooltip-mouse-resizes-windows = La división entre las ventanas sigue al arrastre.
ui-diagram-mouse-follows-focus = El puntero salta al centro de la ventana activada.
ui-diagram-focus-follows-mouse = La ventana bajo el puntero pasa a ser la activa, sin hacer clic.
ui-diagram-mouse-swaps-windows = Dos ventanas intercambian sus lugares.
ui-diagram-mouse-resizes-windows = La división entre dos ventanas se mueve.

# Debug preferences pane
ui-label-show-debug-info = Mostrar información de depuración
ui-tooltip-show-debug-info = Detalles técnicos adicionales en el registro.
ui-button-copy-debug-info = Copiar informe
ui-tooltip-copy-debug-info = Copia al portapapeles los datos de diagnóstico del sistema, la pantalla y las disposiciones
ui-preferences-unconnected = Estos ajustes aún no están conectados a esta sesión. No se pueden guardar los cambios.
error-ui-preference-number = Introduce un número entero entre 0 y 4294967295.
error-ui-adwaita-init-failed = libadwaita no se pudo inicializar: { $reason }
error-notification-unsupported-platform = las notificaciones del sistema no son compatibles con esta plataforma
error-notification-hud-unavailable = la superposición de notificaciones del HUD no está disponible
error-notification-delivery-failed = no se pudo entregar la notificación ({ $reason })
error-notification-server-silent = el servidor de notificaciones no respondió a la última entrega
ui-hint-screen-padding-asymmetric = El margen de la pantalla difiere según el lado, por lo que se muestra tal como está configurado y no se puede editar aquí. Edita el archivo de configuración para cambiarlo.
ui-label-floating-applications = Patrones de clase de las aplicaciones
error-ui-rule-empty = Introduce un patrón no vacío y selecciona una aplicación antes de añadir un título.
ui-debug-no-snapshot = Esta sesión no ha proporcionado ninguna instantánea de diagnóstico.
ui-feedback-retry = Intentar de nuevo
ui-feedback-retry-saved = Guardado.
ui-change-no-answer = La sesión no respondió a tiempo; el cambio no se aplicó.
ui-toast-tiling-on = Organización activada.
ui-toast-tiling-off = Organización desactivada.
ui-feedback-retry-failed = Sigue sin guardarse.
ui-feedback-not-saved = No se pudo guardar
ui-feedback-not-saved-detail-hint = Tu cambio sigue en pantalla, pero aún no se guardó. El motivo está en Acerca de y diagnóstico.
ui-feedback-not-saved-toast = No se pudo guardar. El cambio se aplica ahora, pero aún no se ha escrito.
ui-feedback-rule-not-saved-toast = No se pudo guardar. Las reglas siguen como estaban.
ui-preference-draft-not-saved = No guardado ni confirmado; el valor mostrado en este control es un borrador sin aplicar.
ui-preference-pending = { $control }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = Usa combinaciones de teclas de GTK como <Control><Alt>Return. Vacía un campo para desactivar el comando.
ui-shortcut-disabled = Desactivado
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = Mayús
ui-key-super = Super
ui-key-win = Win
ui-key-space = Espacio
ui-key-return = Intro
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = Retroceso
ui-key-delete = Supr
ui-key-insert = Insert
ui-key-home = Inicio
ui-key-end = Fin
ui-key-page-up = Re Pág
ui-key-page-down = Av Pág
ui-shortcut-change = Cambiar
ui-shortcut-disable = Desactivar
ui-shortcut-dialog-restore = Restablecer predeterminado
ui-shortcuts-filter = Buscar atajo
ui-shortcuts-filter-placeholder = Ej.: disposición o espacio
ui-shortcuts-group-layouts = Disposiciones
ui-shortcuts-group-windows = Ventanas
ui-shortcuts-group-monitors = Pantallas
ui-shortcuts-group-areas = Espacios de trabajo
ui-shortcuts-group-session = Sesión
ui-shortcuts-group-conflicts = Conflictos
ui-shortcuts-not-registered-title = Atajos no registrados
ui-shortcuts-not-registered = Los atajos no están registrados en el escritorio, por lo que no se pudieron comprobar los conflictos y es posible que las combinaciones no funcionen.
ui-shortcuts-integration-disconnected = La integración con el gestor de ventanas está desconectada. Los cambios se han guardado y los atajos se volverán a registrar cuando se reconecte.
ui-shortcuts-filter-all = Todos
ui-shortcuts-filter-primary = Principales
ui-shortcuts-filter-conflicts = Conflictos ({ $count })
ui-shortcuts-more = Más…
ui-shortcuts-bases-title = Combinaciones base
ui-shortcuts-bases-summary = los modificadores que comparten los atajos
ui-shortcuts-bases-hint = Cada atajo es una combinación base más una tecla. Cambiar una combinación base cambia a la vez todos los atajos que la usan.
ui-shortcuts-base = Combinación base { $number }
ui-shortcuts-base-uses = { $count ->
        [one] La usa { $count } atajo.
       *[other] La usan { $count } atajos.
    }
ui-shortcuts-base-unset = Sin definir. Marca las teclas para crear.
error-ui-modifier-group-empty = La combinación base { $number } necesita al menos una tecla.
error-ui-modifier-group-in-use = La combinación base { $number } todavía la usan atajos: { $count }.
error-ui-modifier-group-shift-only = Una combinación base necesita Ctrl, Alt o Super.
ui-shortcuts-empty-title = Ningún atajo encontrado
ui-shortcuts-empty-hint = Prueba otro nombre u otra tecla.
ui-shortcuts-bases-note = los modificadores que comparten los atajos
ui-shortcut-change-for = Cambiar el atajo de { $action }
ui-shortcut-disable-for = Desactivar el atajo de { $action }
ui-shortcut-restore-default-for = Restablecer el atajo predeterminado de { $action }
ui-shortcut-default-again = Vuelve al atajo predeterminado, porque otra acción usa las teclas: { $names }
ui-shortcut-announce-set = Atajo de { $action }: { $combination }
ui-shortcut-announce-disabled = Atajo de { $action } desactivado
ui-shortcut-collision-occupied = Ya la usa { $owner }.
ui-shortcut-collision-occupied-unknown = Ya la usa otra aplicación.
ui-shortcut-collision-duplicate = Otra acción de Tessera usa la misma combinación.
ui-shortcut-holder-other-app = Otra aplicación
ui-shortcut-holder-tessera = Otra acción de Tessera
ui-shortcut-collision-grabbed = Otra aplicación ya tiene esta combinación, así que no funciona.
ui-shortcut-collision-system = macOS reserva esta combinación para un atajo del sistema, así que no funciona.
ui-shortcut-collision-unmapped = El sistema no reconoce esta tecla, así que el atajo no funciona.
ui-shortcut-collision-absent = Esta tecla no existe en la distribución de teclado actual, así que el atajo no funciona.
ui-shortcut-collision-unmodified = Esta tecla escribe texto, así que GNOME no la permite como atajo global sin Ctrl, Alt o Super. La entrada se mantiene en la configuración.
error-ui-shortcut-in-use = Esta combinación ya la usa { $owner }.
error-ui-page-control-untitled = No se pudo volver a crear la página: el control { $control } no tiene título.
ui-command-cycle-layout = Recorrer disposiciones hacia delante
ui-command-cycle-layout-backward = Recorrer disposiciones hacia atrás
ui-command-shrink-main = Reducir el panel principal
ui-command-expand-main = Ampliar el panel principal
ui-command-increase-main = Más ventanas en el panel principal
ui-command-decrease-main = Menos ventanas en el panel principal
ui-command-increase-window-max-count = Aumentar el número máximo de ventanas
ui-command-decrease-window-max-count = Disminuir el número máximo de ventanas
ui-command-custom = Comando de disposición personalizada { $number }
ui-command-focus-ccw = Enfocar la ventana anterior
ui-command-focus-cw = Enfocar la ventana siguiente
ui-command-focus-main = Enfocar la ventana principal
ui-command-focus-screen-ccw = Enfocar la pantalla anterior
ui-command-focus-screen-cw = Enfocar la pantalla siguiente
ui-command-swap-screen-ccw = Mover la ventana a la pantalla anterior
ui-command-swap-screen-cw = Mover la ventana a la pantalla siguiente
ui-command-swap-ccw = Intercambiar con la ventana anterior
ui-command-swap-cw = Intercambiar con la ventana siguiente
ui-command-swap-main = Intercambiar con la ventana principal
ui-command-reevaluate-windows = Reorganizar ventanas ahora
ui-command-throw-space-left = Mover la ventana al espacio de trabajo de la izquierda
ui-command-throw-space-right = Mover la ventana al espacio de trabajo de la derecha
ui-command-throw-space = Mover la ventana al espacio de trabajo { $number }
ui-command-focus-screen = Enfocar la pantalla { $number }
ui-command-throw-screen = Mover la ventana a la pantalla { $number }
ui-command-toggle-float = Hacer flotante u organizar la ventana
ui-command-toggle-sticky = Alternar fijación para la ventana con el foco
ui-command-display-current-layout = Mostrar la disposición actual
ui-command-toggle-focus-follows-mouse = Alternar «activar la ventana bajo el puntero»
ui-command-toggle-tiling = Alternar organización
ui-command-enable-tiling = Activar organización
ui-command-disable-tiling = Desactivar organización
ui-command-select-layout = Seleccionar la disposición { $layout }
ui-command-select-tall-layout = Usar Principal a la izquierda
ui-command-select-wide-layout = Usar Principal arriba
ui-command-select-maximized-layout = Usar Maximizada
ui-command-select-column-layout = Usar Columnas
ui-command-relaunch = Reiniciar Tessera

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = General
ui-nav-label-organization = Organización
ui-nav-label-input = Entrada
ui-nav-search-placeholder = Buscar
ui-nav-search-label = Buscar en las preferencias
ui-nav-sections-label = Secciones
ui-nav-section-label = Sección
ui-nav-back = Atrás
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = Deshacer
ui-nav-search-no-results = No se encontró nada.
ui-nav-search-no-results-hint = Prueba con otra palabra o consulta en Acerca de y diagnóstico lo que permite este sistema.
ui-nav-search-nothing-found = No se encontró nada. Prueba con otra palabra o consulta en Acerca de y diagnóstico lo que permite este sistema.
ui-nav-search-clear = Borrar búsqueda
ui-nav-result-in-section = En { $section }
ui-nav-search-result-count = { $count ->
    [one] 1 resultado
   *[other] { $count } resultados
}
ui-footer-autosave-notice = Los cambios válidos se guardan automáticamente
# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = Tu ciclo de disposiciones y dónde se usa cada una.
ui-header-desc-shortcuts = Cada comando de Tessera puede tener un atajo. Busca por acción o tecla. La grabación se hace en la propia fila.
ui-header-desc-mouse = Cada opción dice lo que ocurre. Cada gesto tiene un equivalente en el teclado.

# Where an adjustment ends up
ui-destination-saved = Guardado
ui-destination-session = Esta sesión
ui-destination-unavailable = No disponible
ui-destination-saved-hint = Este cambio se escribe en el archivo de configuración y se mantiene tras un reinicio.
ui-destination-session-hint = Este cambio solo se aplica a la sesión en curso y se olvida en el próximo inicio.
ui-destination-unavailable-hint = Esta opción aún no se puede cambiar, así que se queda como está.

# Permiso de Accesibilidad de macOS
ui-permissions-title = Permisos
ui-permission-accessibility-title = Accesibilidad
ui-permission-accessibility-purpose = Tessera necesita acceso de Accesibilidad para mover y redimensionar las ventanas de otras apps. Sin él, no se toca ninguna ventana.
ui-permission-status = Estado: { $state }
ui-permission-state-granted = Concedido
ui-permission-state-denied = No concedido
ui-permission-state-revoked = Revocado
ui-permission-state-unknown = Desconocido
ui-permission-granted = Permiso concedido
ui-permission-granted-tiling-on = Tessera está organizando tus ventanas.
ui-permission-granted-tiling-off = La organización de ventanas está desactivada. Para activarla, usa el interruptor de la barra de título.
ui-permission-revoked-hint = El acceso se retiró en Ajustes del Sistema. La gestión de ventanas queda en pausa hasta que se conceda de nuevo.
ui-permission-denied-hint = Si ya permitiste Tessera y el acceso sigue sin concederse, en Privacidad y seguridad > Accesibilidad quita Tessera y vuelve a añadirlo.
ui-permission-denied-hint-override = Si ya permitiste Tessera y el acceso sigue sin concederse, en Privacidad y seguridad > Anulación de las protecciones del sistema y las apps quita Tessera y vuelve a añadirlo.
ui-permission-request = Solicitar acceso
ui-permission-open-settings = Abrir Ajustes del Sistema
ui-permission-benefit-arrange = Mueve y redimensiona ventanas según tus disposiciones
ui-permission-benefit-no-recording = Nunca graba tu pantalla
ui-permission-benefit-local = La información de las ventanas se queda en tu Mac

# Section groups and states
ui-section-mouse-focus = Foco y puntero
ui-section-mouse-movement = Arrastrar
ui-section-destination-group = { $title } ({ $destination })
ui-section-general-monitors = Pantallas
ui-section-application-notifications = Avisos
ui-section-application-language-look = Idioma y aspecto
ui-section-application-startup-tray = Inicio y bandeja
ui-section-spacing-between-windows = Entre ventanas
ui-section-spacing-screen-edges = Bordes de la pantalla
ui-section-spacing-usable-area = Área utilizable
ui-section-spacing-title-bars = Barras de título
ui-fold-more-options = Más opciones
ui-fold-spacing-more-summary = Espaciado inteligente, pantalla integrada
ui-spacing-preview-description = Vista previa ilustrativa del espaciado
ui-spacing-preview-alt = Vista previa: { $layout } con un margen de { $gap } { $unit } y un borde de { $edge } { $unit }
ui-hint-window-margin-stored = Guardado en { $px } { $unit }. Vuelve a aplicarse cuando se activen los márgenes.
ui-debug-report-settings = Ajustes
ui-section-debug-summary = Sesión
ui-section-debug-details = Informe
ui-section-layouts-cycle = Tu ciclo
ui-section-layouts-initial = Al iniciar
ui-section-layouts-new-windows = Ventanas nuevas y ajustes
ui-section-layouts-capacity = Cuando las ventanas no caben
ui-section-layouts-monitors = Pantallas
ui-section-layouts-custom = Disposiciones personalizadas
ui-layouts-fold-new-windows = dónde se abren y paso de los atajos
ui-layouts-fold-capacity = límites y qué hacer
ui-layouts-fold-custom = carpeta de scripts
ui-label-initial-layout = Disposición inicial
ui-tooltip-initial-layout = Se usa cuando no hay una disposición memorizada.
ui-layouts-in-use = En uso
ui-layouts-cycle-order = orden de { $keys }
ui-layouts-add-row = + Añadir disposición…
ui-section-layouts-available = Disposiciones disponibles
ui-layout-in-cycle = Ya está en el ciclo de disposiciones
ui-layout-mark-default = Predeterminado
ui-layout-preview-description = Un esquema de la disposición, no la geometría real de las ventanas.
ui-section-layouts-preview = Vista previa
ui-layouts-in-use-in = En uso en { $areas }
ui-layout-tall-description = Ventana principal a la izquierda y las demás apiladas a la derecha.
ui-layout-tall-right-description = Ventana principal a la derecha y las demás apiladas a la izquierda.
ui-layout-wide-description = Ventana principal arriba y las demás en una fila debajo.
ui-layout-two-pane-description = Dos ventanas una junto a otra y las demás detrás de la segunda.
ui-layout-two-pane-right-description = Ventana principal a la derecha y todas las demás compartiendo el lado izquierdo.
ui-layout-three-column-left-description = Ventana principal en la columna izquierda y las demás repartidas en dos columnas.
ui-layout-middle-wide-description = Ventana principal en el centro y las demás en columnas a ambos lados.
ui-layout-three-column-right-description = Ventana principal en la columna derecha y las demás repartidas en dos columnas.
ui-layout-four-column-left-description = Cuatro columnas, con la ventana principal en la segunda.
ui-layout-four-column-right-description = Cuatro columnas, con la ventana principal en la tercera.
ui-layout-maximized-description = Una ventana a la vez ocupa toda la pantalla.
ui-layout-column-description = Ventanas una junto a otra; el área principal define el ancho de las primeras.
ui-layout-row-description = Ventanas apiladas; el área principal define el alto de las primeras.
ui-layout-floating-description = Tessera no coloca las ventanas en esta disposición.
ui-layout-widescreen-tall-description = Ventanas principales como columnas de altura completa a la izquierda y las demás apiladas a la derecha.
ui-layout-widescreen-tall-right-description = Ventanas principales como columnas de altura completa a la derecha y las demás apiladas a la izquierda.
ui-layout-bsp-description = Cada ventana nueva divide por la mitad el espacio de la anterior.
ui-layout-grid-description = Cada ventana recibe una parte igual de la pantalla.
ui-layout-centered-description = Una ventana sola queda centrada; con más ventanas, la principal va en el centro.
ui-layout-adaptive-columns-description = El número de columnas sigue el ancho físico del monitor.
ui-section-empty-shortcuts = No hay ningún atajo definido para este comando.

# Diagnostics
ui-debug-refresh = Actualizar diagnóstico
ui-debug-refreshed = Se actualizó la instantánea.
ui-debug-copy-confirmed = El informe se copió al portapapeles.
ui-debug-privacy-warning = Este informe describe la sesión en curso: versiones, entorno, estado de la sesión, clases de ventanas y geometría. Nunca incluye títulos de ventanas ni rutas absolutas.
ui-debug-snapshot-missing = Esta sesión aún no ha proporcionado una instantánea.
ui-debug-snapshot-collected = La instantánea se obtuvo de la sesión en curso.
ui-debug-snapshot-failed = No se pudo obtener la instantánea. Los detalles de abajo describen la interfaz.
ui-section-debug-problems = Problemas
ui-section-debug-recovery = Recuperación
ui-section-debug-advanced = Registro avanzado
ui-debug-recovery-relaunch-keeps = Conserva tus ajustes y disposiciones guardadas; las ventanas vuelven a su sitio y Tessera las organiza de nuevo.
ui-debug-recovery-reset-layouts-keeps = Devuelve las disposiciones a lo que define el archivo de configuración y organiza las ventanas de nuevo; tus ajustes y el archivo no cambian.
ui-reset-layouts-confirm-title = ¿Restaurar las disposiciones?
ui-reset-layouts-confirm-body = El ciclo y las disposiciones de las áreas de trabajo vuelven a lo que define el archivo de configuración. Las reglas y las demás preferencias quedan como están.
ui-reset-layouts-confirm = Restaurar
ui-reset-layouts-cancel = Cancelar
ui-reset-layouts-done = Disposiciones restauradas. Las reglas y las demás preferencias se conservaron.
ui-debug-session-windows = Ventanas en esta sesión: { $count }
ui-debug-session-row-layout = Disposición
ui-debug-session-row-windows = Ventanas organizadas
ui-button-debug-open-shortcuts = Ver en Atajos
ui-debug-conflicts-count = { $count ->
    [one] { $count } conflicto de atajo
   *[other] { $count } conflictos de atajo
}
ui-debug-divergence-frame-mismatch = La ventana { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } está en { $observed } en lugar de { $requested }. { $exhausted ->
        [true] Tessera se rindió tras { $attempts ->
            [one] { $attempts } intento
           *[other] { $attempts } intentos
        }.
       *[other] Intento { $attempts }.
    }
ui-debug-divergence-still-mapped = La ventana { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } sigue visible en la pantalla aunque Tessera la minimizó. { $exhausted ->
        [true] Tessera se rindió tras { $attempts ->
            [one] { $attempts } intento
           *[other] { $attempts } intentos
        }.
       *[other] Intento { $attempts }.
    }
ui-debug-divergence-wrong-workspace = La ventana { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } está en { $observed } en lugar de { $expected }. { $exhausted ->
        [true] Tessera se rindió tras { $attempts ->
            [one] { $attempts } intento
           *[other] { $attempts } intentos
        }.
       *[other] Intento { $attempts }.
    }
ui-debug-divergence-missing = La ventana { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } tiene una orden pendiente, pero ya no está en la lista de ventanas.
ui-debug-observation-stage-snapshot = Error al leer la lista de ventanas: { $detail }
ui-debug-observation-stage-event-drain = Error al leer los eventos del gestor de ventanas: { $detail }
ui-debug-observation-stage-workspace-data = Error al leer los espacios de trabajo: { $detail }
ui-debug-observation-stage-active-window = Error al leer la ventana activa: { $detail }
ui-debug-observation-stage-lock-modifier-masks = Error al leer los modificadores de bloqueo (Bloq Mayús, Bloq Num): { $detail }
ui-debug-observation-stage-window-metadata = Error al leer la clase y el tipo de una ventana: { $detail }
ui-debug-observation-stage-work-area = Error al leer el área útil de una pantalla: { $detail }
ui-debug-observation-stage-settle = Error al leer la respuesta a una solicitud de geometría: { $detail }
ui-debug-observation-stage-integration = La integración con el gestor de ventanas no responde y la organización queda suspendida hasta que vuelva a responder: { $detail }
ui-debug-observation-stage-window-list = Tessera tiene acceso a Accesibilidad pero no pudo leer las ventanas de ninguna otra app. Quita Tessera en Ajustes del Sistema > Privacidad y seguridad > Accesibilidad, vuelve a abrir Tessera y concede el acceso de nuevo.
ui-debug-observation-stage-window-list-override = Tessera tiene acceso a Accesibilidad pero no pudo leer las ventanas de ninguna otra app. Quita Tessera en Ajustes del Sistema > Privacidad y seguridad > Anulación de las protecciones del sistema y las apps, vuelve a abrir Tessera y concede el acceso de nuevo.
ui-debug-observation-stage-window-read = Tessera no puede leer una ventana que sigue fallando ({ $detail }); dejó de esperarla y ahora la juzga por su última posición y tamaño conocidos. Cerrar y volver a abrir la ventana suele solucionarlo.
ui-debug-operation-absent = La organización de ventanas está desactivada. La función «{ $operation }» no está disponible en esta sesión.
ui-operation-window-enumerate = listar ventanas
ui-operation-window-observe = observar ventanas
ui-operation-window-geometry-read = leer la geometría de las ventanas
ui-operation-window-move = mover ventanas
ui-operation-window-resize = cambiar el tamaño de las ventanas
ui-operation-window-focus-read = leer la ventana enfocada
ui-operation-output-enumerate = listar pantallas
ui-operation-output-geometry-read = leer la geometría de las pantallas
ui-operation-output-observe = observar pantallas
ui-debug-config-preferences-undecodable = No se pudieron leer las preferencias guardadas, así que se muestran los valores por defecto; los valores guardados se conservan.
ui-debug-config-bindings-undecodable = No se pudieron leer los atajos guardados, así que no se muestra ninguno; los valores guardados se conservan.
ui-debug-workspace-index-out-of-range = Una disposición guardada menciona el espacio de trabajo con índice { $index }, que este escritorio no tiene; se ignora.
ui-debug-workspace-assignment-out-of-range = La ventana { $window } está asignada al espacio de trabajo con índice { $index }, que este escritorio no tiene.
ui-debug-workspace-assignment-without-workspaces = La ventana { $window } está asignada a un espacio de trabajo, pero su pantalla muestra las mismas ventanas en todos.
ui-debug-rule-monitor-unavailable = La regla no pudo mover la ventana { $window } a su monitor.
ui-debug-rule-workspace-unavailable = La regla no pudo mover la ventana { $window } a su espacio de trabajo.
ui-debug-rule-monitor-ambiguous = Más de un monitor conectado coincide con la regla de la ventana { $window }.

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = espaciado separación
ui-search-synonym-panels = barra panel dock superpone cubre
ui-search-synonym-margins = márgenes margen
ui-search-synonym-monitors = monitores monitor pantallas pantalla salida salidas
ui-search-synonym-layouts = disposiciones disposición diseños diseño
ui-search-synonym-shortcuts = atajos atajo
ui-search-synonym-floating = flotante flotantes
ui-search-synonym-mouse = ratón
ui-search-synonym-debug = depuración
ui-search-synonym-padding = relleno rellenos
ui-search-synonym-padding-sides = superior derecha inferior izquierda pantalla relleno margen derecho izquierdo de la
ui-search-synonym-cycle = ciclo
ui-search-synonym-language = idioma traducción
ui-search-synonym-notifications = notificaciones notificación hud
ui-search-synonym-overflow = desbordamiento política exceso
ui-search-synonym-overflow-warning = desbordamiento aviso alerta anuncio
ui-search-synonym-tiling = mosaico teselado
ui-search-synonym-main-area = área principal panel principal maestro
ui-search-synonym-workspaces = espacio de trabajo espacios de trabajo escritorio

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = Mover ventanas entre áreas
ui-search-entry-move-between-monitors = Mover ventanas entre pantallas
ui-search-entry-follow-to-area = Ir también al área de destino
ui-search-entry-layouts-cycle = Ciclo de disposiciones
ui-search-entry-test-rule = Probar una regla con una ventana abierta
ui-search-entry-area-rules-order = Orden de las reglas de área
ui-search-entry-window-margins = Márgenes entre ventanas
ui-search-entry-reserved-area = Área reservada por los paneles
ui-search-entry-swap-on-drag = Intercambiar posiciones al arrastrar
ui-search-entry-tray-icon = Icono en la bandeja
ui-search-entry-notices = Avisos y aviso en pantalla
ui-search-entry-notice-duration = Tiempo del aviso en pantalla
ui-search-entry-version-environment = Versión y entorno
ui-search-entry-restore-layouts = Restaurar disposiciones

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = Mover a otra pantalla
ui-overflow-policy-float = Dejar flotantes
ui-overflow-policy-shrink-neighbors = Reducir las vecinas
ui-overflow-policy-minimize = Minimizar
ui-overflow-policy-label = Al superar el límite
ui-overflow-hud-warning-label = Avisar al alcanzar el límite
ui-overflow-policy-help = Qué hacer con las ventanas sobrantes.
ui-overflow-hud-warning-help = Muestra un aviso al aplicar este comportamiento.
hud-overflow-applied = Límite de ventanas alcanzado: { $policy } aplicado a { $window }
hud-size-limit-floated = La ventana { $window } no cabe en sus límites de tamaño y ahora flota
hud-windows-do-not-fit = Las ventanas de la pantalla { $output } no caben
hud-minimum-size-does-not-fit = El tamaño mínimo de ventana de las preferencias no cabe en la pantalla { $output }
hud-resize-clamped = La ventana { $window } alcanzó su límite de tamaño
hud-reorganized = { $count ->
    [one] { $count } ventana en su lugar
   *[other] { $count } ventanas en su lugar
}
hud-reorganized-nothing = Las ventanas ya están en su lugar
hud-reorganized-returned = De vuelta en la disposición: { $windows }
hud-reorganized-waiting = Sin espacio en la disposición: { $windows }
hud-reorganized-blocked = Pantalla { $output } sin organizar: { $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = No se encontró ninguna ventana abierta.
ui-window-picker-unsupported = Este sistema de ventanas no puede listar las ventanas abiertas. Escribe la aplicación (clase, id de paquete o nombre) a mano.
ui-window-picker-failed = No se pudieron leer las ventanas abiertas. { $detail }
ui-window-list-error-window-gone = Una ventana se cerró mientras se leía; inténtalo de nuevo.
ui-window-list-error-protocol = El sistema de ventanas no respondió a la solicitud { $operation }: { $detail }
ui-window-list-error-malformed = Una ventana publicó una propiedad { $property } no válida: { $detail }
ui-window-list-error-other = El sistema de ventanas notificó un error: { $detail }
ui-window-picker-no-title = (sin título visible)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = Seleccionar con un clic
ui-tooltip-pick-by-click = Haz clic en cualquier ventana para rellenar su clase de aplicación. Escape cancela; pasados { $seconds ->
        [one] { $seconds } segundo
       *[other] { $seconds } segundos
    } la selección se abandona.
ui-click-pick-waiting = Haz clic en la ventana que quieras seleccionar… Escape cancela.
ui-click-pick-cancelled = No se seleccionó ninguna ventana.
ui-click-pick-failed = No se pudo seleccionar la ventana. { $detail }
ui-click-pick-unnamed = La ventana no indica su aplicación.
ui-click-pick-picked = Ventana elegida con un clic: { $app }. Esc habría cancelado la selección.

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = conflicto de atajos: { $chord } ya está asignado a { $command }
log-warning-events-session-invalidated = la sesión se invalidó; la organización queda suspendida hasta que llegue una instantánea validada
log-warning-effects-dropped-session-resync = Las ventanas no se están organizando ahora: Tessera espera volver a leerlas tras un cambio en la sesión. Se reanuda solo.
log-warning-events-permission-revoked = se retiró el permiso de Accesibilidad; la gestión de ventanas queda en pausa hasta que se conceda de nuevo
log-info-events-permission-granted = se concedió el permiso de Accesibilidad; la gestión de ventanas se reanuda
log-warning-events-backend-reopen-failed = no se pudo reabrir el backend de gestión de ventanas tras el cambio de permiso
log-info-backend-experimental = este backend de gestión de ventanas es experimental y aún no es compatible
log-warning-shortcut-collision-duplicate = conflicto de atajos: { $chord } está asignado a más de una acción de Tessera
log-warning-shortcut-collision-grabbed = conflicto de atajos: { $chord } ya lo usa otra aplicación
log-warning-shortcut-collision-system = conflicto de atajos: { $chord } está reservado por un atajo del sistema
log-warning-shortcut-collision-unresolved = conflicto de atajos: no se puede registrar { $chord }: { $reason }
log-warning-shortcut-unresolved-unmapped = la tecla no tiene ningún keysym conocido
log-warning-shortcut-unresolved-absent = la tecla no existe en el mapa de teclado actual
log-warning-shortcut-unresolved-unmodified = la tecla escribe texto y no lleva Ctrl, Alt ni Super (no compatible con GNOME)

ui-label-per-workspace-layouts = Recordar una disposición por espacio de trabajo
ui-label-workspace-assignments = Asignación de ventanas a espacios de trabajo
ui-label-assignment-id = Aplicación

ui-help-workspace-layouts = Cada espacio de trabajo retoma su propia elección.
ui-disabled-per-workspace-layouts = Activa «{ ui-label-per-workspace-layouts }» para elegir una disposición para este espacio de trabajo.
error-ui-provider-no-display = sin pantalla: DISPLAY y WAYLAND_DISPLAY no están definidas
error-ui-provider-winui-runtime-files-missing = faltan los archivos del runtime de WinUI 3 junto al ejecutable
error-ui-provider-winui-framework-not-installed = el runtime de WinUI 3 no está instalado
error-ui-provider-not-compiled = el proveedor de esta plataforma no está compilado en esta versión
error-ui-provider-iced-renderers-failed = no se pudo iniciar ningún renderizador, ni el de GPU ni el de software
error-ui-provider-adwaita-cannot-load = no se puede cargar { $path }: { $error }
error-ui-provider-adwaita-no-version = { $path } no indica la versión: { $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } es anterior al mínimo { $minimum }
error-ui-provider-adwaita-lacks = libadwaita { $version } no tiene { $name }
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } no está en los directorios de bibliotecas del sistema, que un proceso elevado busca solo allí
error-ui-provider-adwaita-unsafe = no se abrió la ubicación de libadwaita { $path } porque { $fault ->
    [writable] su grupo o cualquier usuario puede escribir en ella
    [owner] pertenece a otro usuario
   *[kind] no es del tipo de objeto del sistema de archivos que debe ser
}
error-ui-provider-plugin-missing = el complemento de interfaz { $path } no está instalado
error-ui-provider-plugin-cannot-load = no se puede cargar el complemento de interfaz { $path }: { $error }
error-ui-provider-plugin-entry-no-header = la función de entrada del complemento de interfaz devolvió un encabezado vacío
error-ui-provider-plugin-entry-unaligned-header = la función de entrada del complemento de interfaz devolvió un encabezado desalineado
error-ui-provider-plugin-entry-invalid-factories = la función de entrada del complemento de interfaz devolvió fábricas no válidas
error-ui-provider-plugin-mismatch = el complemento de interfaz { $path } es { $found }, pero esta compilación necesita { $expected }
error-ui-provider-plugin-unsafe = no se abrió la ubicación del complemento de interfaz { $path } porque { $fault ->
        [writable] su grupo o cualquier usuario puede escribir en ella
        [owner] pertenece a otro usuario
       *[kind] no es del tipo de objeto del sistema de archivos que debe ser
    }
error-ui-provider-not-desktop-toolkit = este no es el toolkit del escritorio { $desktop }
error-ui-provider-not-desktop-toolkit-unnamed = este no es el toolkit de esta sesión, que no indica ningún escritorio
error-ui-macos-preferences-open = no se pudo abrir la ventana de preferencias: { $reason }
log-ui-windows-tray-menu-build-failed = no se pudo crear el menú de la bandeja: { $detail }
error-ui-macos-preferences-main-thread = la ventana de preferencias necesita el hilo principal
error-ui-macos-preview-main-thread = la vista previa necesita el hilo principal
error-ui-macos-preview-bitmap = no se pudo reservar el mapa de bits de la vista previa
error-ui-macos-preview-png = no se pudo codificar el PNG de la vista previa
error-ui-macos-preview-write = no se pudo escribir el PNG de la vista previa ({ $reason })
error-ui-adwaita-no-color-scheme = AdwStyleManager no tiene la propiedad color-scheme
error-ui-adwaita-no-color-scheme-value = AdwColorScheme no tiene el valor {$nick}
error-ui-adwaita-missing-symbol = libadwaita no tiene el símbolo {$symbol}
error-ui-win32-runtime-window-create = no se pudo crear la ventana de ejecución
error-ui-win32-no-runtime-window = no hay ventana de ejecución por la que despertar la interfaz
error-ui-macos-pasteboard-refused = el portapapeles rechazó el texto
error-ui-macos-pasteboard-unavailable = el portapapeles necesita un host macOS
error-ui-macos-preferences-unavailable = la ventana de preferencias de AppKit solo existe en macOS
error-ui-macos-run-loop-descriptor = el bucle de ejecución no pudo vigilar el descriptor (CFFileDescriptorCreate falló)
error-ui-macos-run-loop-source = el bucle de ejecución no pudo vigilar el descriptor (CFFileDescriptorCreateRunLoopSource falló)
error-ui-macos-no-run-loop = no hay un bucle de ejecución actual
error-ui-macos-status-item-main-thread = el elemento de la barra de estado necesita el hilo principal
error-ui-macos-status-symbol-missing = no se pudo leer la imagen del icono de la barra de menús `{ $name }`
error-ui-macos-status-item-no-button = el elemento de la barra de estado no tiene botón
error-ui-win32-clipboard-lock = no se pudo bloquear el bloque del portapapeles
error-ui-qt-watch-refused = Qt no pudo vigilar el descriptor
error-ui-adwaita-gtk-not-initialized = GTK no está inicializado en este hilo
error-ui-adwaita-style-manager-null = adw_style_manager_get_default devolvió nulo
log-ui-provider-adwaita-left-out = se omite el aspecto de libadwaita: { $reason }
log-ui-provider-portal-unavailable = el portal de apariencia del escritorio no está disponible; se usa el tema de GTK
log-warning-app-descriptor-duplicate = no se puede duplicar el descriptor del backend; se consulta periódicamente
log-warning-app-descriptor-watch = no se puede vigilar el descriptor del backend; se consulta periódicamente
log-warning-app-wake-channel-duplicate = no se puede duplicar el canal de activación; la entrada de otros hilos espera al latido
log-warning-app-wake-channel-watch = no se puede vigilar el canal de activación; la entrada de otros hilos espera al latido
log-warning-app-backend-retry = la conciliación del backend falló; se reintenta
log-warning-app-tray-unavailable = la bandeja no está disponible; se continúa sin ella
log-warning-app-autostart-state-unreadable = no se pudo leer el estado del inicio automático
log-warning-decorations-change-failed = falló el cambio de decoraciones
log-warning-decorations-restore-forgotten-failed = falló la restauración de las decoraciones de una ventana olvidada
log-warning-decorations-release-failed = falló la liberación de las decoraciones
log-warning-decorations-hold-frames-snapshot-failed = marcos no mantenidos tras restaurar las decoraciones
log-warning-decorations-hold-frames-reconcile-failed = marcos no mantenidos tras restaurar las decoraciones
log-warning-decorations-fullscreen-unfinished-at-exit = decoraciones de una ventana en pantalla completa sin terminar al salir
log-warning-decorations-restore-failed = no se pudieron restaurar las decoraciones de una ventana
log-warning-decorations-restore-no-frame = no apareció ningún marco en una ventana a tiempo; las indicaciones guardadas quedan para una restauración posterior
log-warning-preferences-create-dir-failed = no se pudo crear la carpeta de disposiciones
log-warning-preferences-open-folder-failed = no se pudo abrir la carpeta en el gestor de archivos
log-warning-diagnostics-observation-failed = falló la observación
log-warning-effects-transient-tiling-failed = falló el efecto transitorio de organización
log-warning-events-shortcut-names-no-command = el atajo no indica ningún comando
log-warning-events-shortcut-reregister-failed = falló el nuevo registro de atajos
log-warning-events-shortcut-needs-accessibility = atajo ignorado: falta el permiso de Accesibilidad (Ajustes del Sistema > Privacidad y seguridad > Accesibilidad)
log-warning-events-shortcut-needs-accessibility-override = atajo ignorado: falta el permiso de Accesibilidad (Ajustes del Sistema > Privacidad y seguridad > Anulación de las protecciones del sistema y las apps)
log-warning-events-mouse-swap-failed = falló el intercambio con el ratón
log-warning-events-mouse-resize-failed = falló el cambio de tamaño con el ratón
log-debug-events-ignored-stale-shortcut-event = evento de atajo obsoleto ignorado
log-debug-events-ignored-stale-geometry-outcome = resultado de geometría obsoleto ignorado
log-debug-events-ignored-focus-for-vanished-window = foco ignorado porque la ventana desapareció
log-debug-events-pointer-resize-received = cambio de tamaño con el puntero recibido
log-debug-events-pointer-resize-ignored = cambio de tamaño con el puntero ignorado: hay uno posterior de la ventana en el lote
log-debug-events-pointer-resize-applied = cambio de tamaño con el puntero aplicado a las divisiones
log-debug-events-pointer-resize-ratio = el cambio de tamaño con el puntero recomienda una proporción del panel principal
log-debug-events-pointer-resize-kept = ninguna proporción reproduce el marco redimensionado, disposición conservada
log-debug-hud-pointer-unreadable = no se pudo leer la posición del puntero, así que el aviso en pantalla elige su pantalla sin ella
log-debug-overflow-learned-window-minimum-size = tamaño mínimo de la ventana determinado
log-debug-overflow-learned-window-size-ceiling = se determinó un límite máximo para el tamaño de la ventana
log-debug-overflow-dropped-window-size-ceiling = se descartó el límite máximo detectado para el tamaño de la ventana
log-warning-overflow-ignored-move = movimiento por desbordamiento ignorado
log-warning-pick-cancel-failed = no se pudo cancelar la selección con un clic
log-warning-kwin-origin-uid-unreadable = la comprobación de origen de KWin no puede leer el uid de este proceso, por lo que la integración con KWin sigue sin estar disponible
log-warning-shortcuts-action-unsupported = acción de atajo desconocida
log-warning-startup-no-wake-channel = sin canal de activación; la bandeja y las señales esperan al siguiente ciclo
log-warning-hud-placement-unsupported = el aviso en pantalla no se puede colocar en esta sesión; aparece donde lo ponga el compositor
log-warning-hud-above-unsupported = esta sesión no puede mantener el aviso en pantalla sobre las demás ventanas; se apila como cualquier otra ventana
log-warning-startup-first-layout-pass-failed = falló la primera pasada de disposición; la disponibilidad espera a un intento posterior
log-warning-kwin-hello-unverified = se rechazó un Hello del script de KWin procedente de { $peer }: no se ha comprobado que el llamante sea KWin: { $detail }
log-warning-kwin-hello-incompatible = se rechazó un Hello del script de KWin procedente de { $peer }: par incompatible: { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = línea de comandos analizada
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = corrección omitida para una ventana que ya no existe
log-debug-effects-divergence = divergencia de conciliación observada
log-debug-effects-correction-sent = corrección enviada al gestor de ventanas
log-debug-effects-give-up = la conciliación desistió de la orden de la ventana
log-debug-effects-pending-confirmation = orden de marco entregada, pendiente de confirmación
log-debug-effects-clamp-explained = marco limitado por el gestor de ventanas explicado
log-debug-effects-settle-outcome = solicitud de geometría resuelta por el gestor de ventanas
log-debug-effects-relayout = reorganización pendiente, se reorganizan todas las pantallas
log-debug-effects-output-plan = plan de marcos asignado a la pantalla
log-debug-feedback-relayout-rate = causas de reorganización en el último segundo
log-debug-feedback-output-change = la ventana cambió de pantalla con su orden de marco sin cumplir
log-debug-feedback-short-lived = ventana organizada desaparecida poco después de admitirse
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = la solicitud de geometría no devolvió ninguna observación utilizable
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = espacio de identidades de pantalla del núcleo agotado
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = la configuración de atajos menciona un grupo de modificadores no definido { $modifier }
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = la configuración de atajos usa un modificador de atajo desconocido { $modifier }
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = el atajo { $operation } está pendiente de confirmación ({ $id })
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = el atajo { $operation } fue denegado ({ $reason })
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = el atajo { $operation } no es compatible ({ $reason })
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = el atajo { $operation } se aplicó solo parcialmente ({ $detail })
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = atajo no válido o no compatible
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = ningún grupo de modificadores libre puede representar este atajo sin cambiar otras asignaciones
error-config-shortcut-update-failed = falló la actualización del atajo: { $registration }; reversión de la configuración: { $config }; reversión del atajo activo: { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = Este gestor de ventanas no puede registrar atajos, así que el atajo no se guardó.
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = reversión correcta
# An observation record naming the output whose geometry failed.
error-observation-output-failed = pantalla { $id }: { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = ventana { $id }: { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = el backend no informa metadatos de ventana, por lo que las reglas de ventana y las asignaciones de espacio de trabajo no pueden aplicarse
# A folder path does not name an existing directory.
error-ui-folder-not-directory = no es un directorio
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = la entrega informó de un fallo
error-app-ui-no-provider-available = ningún proveedor de interfaz de usuario puede atender esta sesión
error-ui-winui-run = no se pudo iniciar la interfaz de WinUI 3 ({ $reason })
error-ui-winui-callback-panicked = una devolución de llamada de WinUI 3 falló inesperadamente ({ $reason })
error-ui-win32-hud-open = no se pudo abrir la ventana del HUD ({ $reason })
error-ui-qt-preferences-open = no se pudo abrir la ventana de preferencias ({ $reason })
error-ui-qt-hud-open = no se pudo abrir la ventana del HUD ({ $reason })
error-ui-qt-qml-engine-not-running = el motor QML no está en ejecución

# About section
ui-tab-about-diagnostics = Acerca de y diagnóstico
ui-header-desc-about = Versión, lo que este sistema permite y qué hacer si algo no funciona.
ui-search-synonym-about = acerca versión licencia información
ui-search-synonym-environment = entorno escritorio wayland x11 compositor
ui-tab-spacing = Espaciado
ui-header-desc-spacing = Espaciado entre ventanas, bordes de la pantalla y barras de título.
ui-header-desc-spacing-no-title-bars = Espaciado entre ventanas y bordes de la pantalla.
ui-search-synonym-appearance = apariencia aspecto estilo tema interfaz
ui-label-ui-style = Estilo de las preferencias
ui-tooltip-ui-style = El conjunto de controles que usa esta ventana.
ui-style-next-start = Se aplica la próxima vez que se inicie Tessera.
ui-ui-style-auto = Automático (el mejor para este escritorio)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = Versión
ui-label-about-license = Licencia
ui-label-about-interface = Interfaz
ui-label-about-session = Entorno
ui-label-about-window-manager = Gestor de ventanas
ui-label-about-language = Idioma
ui-section-about-system = Este sistema
ui-button-about-view-license = Ver licencia
ui-button-about-third-party-licenses = Licencias de terceros
ui-button-about-copy = Copiar versión y entorno
ui-about-copy-confirmed = La versión y el entorno se copiaron al portapapeles.
ui-about-unknown = No informado
ui-about-gnome-shell-extension = GNOME Shell (extensión de Tessera)
ui-about-kwin-script = KWin (script de Tessera)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — informe
ui-report-interface = Interfaz: { $value }
ui-report-session = Sesión: { $value }
ui-report-tiling-on = Organización: activa
ui-report-tiling-off = Organización: desactivada
ui-report-monitors = Pantallas: { $count }
ui-report-windows = Ventanas: { $count }
ui-report-rules = Reglas: { $count }
ui-report-cycle = Ciclo: { $layouts }
ui-report-capability-available = { $capability }: disponible
ui-report-capability-unavailable = { $capability }: no disponible
ui-report-capability-workspaces = Espacios de trabajo (listar y mover)
ui-report-capability-click-picker = Elegir una ventana con un clic
ui-report-capability-tray = Icono en la bandeja
ui-report-capability-agents = Puente para agentes de IA
ui-report-privacy = Sin títulos de ventana ni rutas.
error-mcp-listen-failed = no se pudo iniciar el oyente MCP
ui-preferences-mcp-enabled = Permitir que se conecten agentes
ui-preferences-mcp-off-hint = Tessera no abre ninguna conexión para agentes.
ui-preferences-mcp-mode = Qué pueden hacer los agentes
ui-preferences-mcp-mode-read-only = Solo lectura
ui-preferences-mcp-mode-control = Control
ui-preferences-mcp-tools-title = Herramientas permitidas
ui-preferences-mcp-tools-read = Lectura
ui-preferences-mcp-tools-control = Control del escritorio
ui-preferences-mcp-tools-count = { $chosen } de { $total } herramientas permitidas
error-ui-preferences-mcp-tools-empty = Deja al menos una herramienta marcada. Para desactivar todo, usa el interruptor de arriba.
error-mcp-socket-unsafe = la carpeta del socket MCP está abierta a otros usuarios, por lo que el servidor MCP no se inició
ui-preferences-mcp-status-on = Aceptando conexiones
ui-preferences-mcp-status-off = Apagado
ui-preferences-mcp-status-read-only = Modo Solo lectura: el agente solo ve las ventanas.
ui-preferences-mcp-status-control = Modo Control: el agente puede mover, enfocar y dejar flotando ventanas.
ui-preferences-mcp-status-running = El servidor MCP está en ejecución
ui-preferences-mcp-status-failed = El servidor MCP no pudo iniciarse
ui-preferences-mcp-status-unsupported = El servidor MCP solo está disponible en Linux, macOS y Windows
ui-preferences-mcp-status-not-in-build = El servidor MCP no está incluido en esta compilación; viene con Tessera Pro
error-config-invalid-output-layout = las disposiciones por pantalla están mal formadas y no se aplicaron
error-app-layout-malformed = la disposición no se guardó porque la configuración contiene un valor mal formado
error-config-rule-selector-unsupported = el selector de regla { $field } nunca lo rellena el backend { $backend }, así que la regla no coincide con ninguna ventana

# Página de reglas
ui-tab-rules = Reglas
ui-header-desc-rules = Qué hacer con las ventanas que se abran. Nada se mueve ahora sin que lo pidas.
ui-search-synonym-rules = regla reglas asignación
ui-label-rules-list = Reglas de ventanas
ui-rules-mode-tile-unlisted = Organizar
ui-rules-mode-tile-unlisted-hint = Entran en la disposición, salvo las excepciones.
ui-rules-mode-float-unlisted = Dejar flotantes
ui-rules-mode-float-unlisted-hint = Quedan libres, salvo las excepciones.
ui-rules-condition-app = todas las ventanas
ui-rules-condition-title-contains = el título contiene «{ $title }»
ui-rules-condition-title-exact = el título es «{ $title }»
ui-rules-condition-regex = el título coincide con { $pattern }
ui-rules-effect-float = Dejar flotante
ui-rules-effect-workspace = Abrir en { $workspace }
ui-rules-effect-both = Flota en { $workspace }
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = Deshacer
ui-rules-removed = Regla eliminada.
ui-rules-picked-by-click = Ventana elegida con un clic: { $app }.
ui-rules-restored = Regla restaurada, con todos los campos y en la misma posición.
ui-rule-disabled-kept = Regla desactivada. Sigue guardada.
ui-rules-empty-action = Elegir ventana…
ui-rules-card-all = Todas las ventanas de { $app }
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = Espacio: { $area }
ui-rules-badge-float = Flotar
ui-rules-dialog-new = Nueva regla
ui-rules-dialog-pick = Elegir una ventana abierta…
ui-rules-edit = Editar regla
ui-rules-verdict-edit = Edición
ui-rules-edit-title = Texto del título
ui-rules-edit-for = Editar la regla de { $app }
ui-rules-remove-for = Eliminar la regla de { $app }
ui-rules-remove = Eliminar regla
ui-rules-card-disabled = Desactivada
ui-rules-row-disabled = { $sentence } (desactivada: { $disabled })
ui-rules-enabled-for = Regla de { $app } activa
ui-rules-disabled-for = Regla de { $app } desactivada
ui-rule-enabled = Regla activa para las próximas ventanas.
ui-rules-new = Nueva regla
ui-rule-editor-match-app = Todas de esta aplicación
ui-rule-editor-match-contains = El título contiene
ui-rule-editor-match-exact = El título es exactamente
ui-rule-editor-preview-count = { $count ->
        [0] Ninguna ventana abierta coincide
        [one] { $count } ventana abierta coincide
       *[other] { $count } ventanas abiertas coinciden
    }
ui-rule-editor-preview-pick-app = Elige una aplicación para ver qué ventanas alcanza la regla.
ui-rule-editor-preview-future = La regla se aplica a las próximas ventanas de esta aplicación.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = Qué ventanas
ui-rule-editor-title-hint = Texto literal: los puntos y paréntesis no se convierten en expresiones.
ui-rule-editor-area-label = Enviar al espacio de trabajo
ui-rule-editor-area-keep = Mantener el espacio de trabajo actual
ui-rule-editor-mode-label = Organización
ui-rule-editor-apply-existing = Aplicar también a estas ventanas ahora
ui-rule-editor-apply-hint = Sin marcar, la regla solo vale para las ventanas que se abran.
ui-rule-editor-needs-effect = Elige qué hace la regla antes de guardarla.
ui-rule-editor-save = Guardar la regla
ui-rule-editor-cancel = Cancelar

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = ¿Instalar la extensión de Tessera para GNOME Shell en { $path }? Permite que Tessera liste, enfoque, mueva y redimensione tus ventanas en GNOME Wayland. Tessera la activa en la lista de extensiones de GNOME (enabled-extensions). Con la organización activa, tus ventanas se organizan en cuanto funcione. No se cambia nada más. ¿Continuar? [y/N]
cli-gnome-ext-consent-remove = ¿Desactivar la extensión de Tessera y borrar { $path }? Tessera dejará de gestionar ventanas en GNOME Wayland. ¿Continuar? [y/N]
cli-gnome-ext-declined = No se cambió nada.
cli-gnome-ext-installed = Extensión de Tessera instalada en { $path }.
cli-gnome-ext-enabled = Instalada y activa.
cli-gnome-ext-enable-pending = GNOME no la activó ({ $detail }). Actívala en los ajustes de extensiones de GNOME o ejecuta: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Extensión de Tessera eliminada de { $path }. Cierra sesión y vuelve a entrar para descargarla del GNOME Shell en ejecución.
cli-gnome-ext-not-installed = La extensión de Tessera no está instalada ({ $path }).
cli-gnome-ext-status-current = La extensión de Tessera está instalada y coincide con esta versión de Tessera ({ $path }).
cli-gnome-ext-status-drifted = La extensión de Tessera instalada difiere de la copia de esta versión ({ $path }); ejecuta `tessera gnome-extension install` para actualizarla.
cli-gnome-ext-status-unreadable = No se pudo leer la extensión de Tessera instalada ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = No se pudo completar un paso de limpieza ({ $detail }); revisa los ajustes de extensiones de GNOME.
error-app-gnome-extension-needs-consent = cambiar la extensión de GNOME Shell requiere tu consentimiento y no hay terminal donde preguntar; ejecuta el comando de nuevo con --yes para aceptar
error-app-gnome-extension-failed = no se pudo cambiar la extensión de GNOME Shell

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = ¿Instalar el script de Tessera para KWin en { $path }? Permite que Tessera liste, enfoque, mueva y redimensione tus ventanas en KDE Plasma Wayland. Tessera lo activa en los ajustes de KWin (kwinrc). Con la organización activa, tus ventanas se organizan justo después. No se cambia nada más. ¿Continuar? [y/N]
cli-kwin-script-consent-remove = ¿Quitar el script KWin de Tessera y eliminar { $path }? Tessera dejará de gestionar tus ventanas en KDE Plasma Wayland. ¿Continuar? [y/N]
cli-kwin-script-declined = No se cambió nada.
cli-kwin-script-installed = Script KWin de Tessera instalado en { $path }.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] ancho medido
       *[estimated] ancho estimado
    } { $mm } mm): { $outcome ->
        [suggest] sugiere { $layout }
        [off] sin sugerencia, las sugerencias de disposición están desactivadas
        [remembered] sin sugerencia, la configuración recuerda una disposición para este monitor
        [chosen] sin sugerencia, se eligió una disposición para este monitor
        [dismissed] sin sugerencia, se descartó para esta forma
        [fits] sin sugerencia, la disposición actual sirve para esta forma
       *[seen] sin sugerencia, solo se ofrece cuando el monitor se conecta o cambia de forma
    }
cli-layout-suggest-applied = { $layout } aplicada a { $output }
cli-kwin-script-enabled = Instalada y activa.
cli-kwin-script-removed = Script KWin de Tessera eliminado de { $path }.
cli-kwin-script-not-installed = El script KWin de Tessera no está instalado ({ $path }).
cli-kwin-script-status-current = El script KWin de Tessera está instalado y coincide con esta compilación de Tessera ({ $path }).
cli-kwin-script-status-drifted = El script KWin de Tessera instalado difiere de la copia de esta compilación ({ $path }). Ejecuta `tessera kwin-script install` para actualizarlo.
cli-kwin-script-status-unreadable = No se pudo leer el script KWin de Tessera instalado ({ $path }): { $detail }
error-app-kwin-script-needs-consent = Cambiar el script KWin de Tessera requiere tu consentimiento y no hay ningún terminal disponible. Ejecuta el comando de nuevo con --yes para aceptar
error-app-kwin-script-failed = No se pudo cambiar el script KWin de Tessera

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = Integración con GNOME
ui-section-integration-script = Integración con KDE Plasma
ui-integration-gnome-title = Extensión de GNOME Shell
ui-integration-gnome-description = Permite que Tessera liste, enfoque, mueva y redimensione ventanas en GNOME Wayland. Solo se instala cuando lo pides.
ui-integration-state-absent = No instalada.
ui-integration-state-installed = Integración desactivada.
ui-integration-state-outdated = Instalada, pero de otra versión de Tessera. Actualízala para tener todas las funciones, como las ventanas que vuelven a su monitor en otro puerto.
ui-integration-state-unreadable = No se pudo leer la integración instalada ({ $detail }).
ui-integration-state-connected = Instalada y activa.
ui-integration-action-install = Instalar…
ui-integration-action-update = Actualizar…
ui-integration-action-remove = Eliminar…
ui-integration-consent-install = ¿Instalar la extensión de Tessera para GNOME Shell en { $path }? Permite que Tessera liste, enfoque, mueva y redimensione tus ventanas en GNOME Wayland. Tessera la activa en la lista de extensiones de GNOME (enabled-extensions). Con la organización activa, tus ventanas se organizan en cuanto funcione. No se cambia nada más.
ui-integration-consent-remove = ¿Desactivar la extensión de Tessera y eliminar { $path }? Tessera dejará de organizar ventanas en GNOME Wayland.
ui-integration-confirm-install = Instalar
ui-integration-confirm-remove = Quitar
ui-integration-cancel = Cancelar
ui-integration-working = Aplicando el cambio…
ui-control-unavailable-mouse-resize = Este sistema no permite ajustar la división al arrastrar un borde.
ui-control-unavailable-unreachable = Tessera no alcanza el gestor de ventanas en esta sesión.
ui-mouse-native-tiling-title = Organización nativa de macOS
ui-mouse-native-tiling-warning = Desactiva la organización de ventanas de macOS (Ajustes del Sistema → Escritorio y Dock → Ventanas: organización en los bordes, organización al arrastrar con Opción y Stage Manager). Si no, el sistema redimensiona la ventana que sueltas y Tessera la devuelve a su hueco.
ui-integration-result-installed = Instalada. Cierra la sesión y vuelve a entrar para activarla.
ui-integration-result-installed-unenabled = Instalada, pero GNOME no la activó ({ $detail }). Actívala en los ajustes de extensiones de GNOME.
ui-integration-result-all-off = Instalada, pero todas las extensiones están desactivadas en GNOME. Actívalas en los ajustes de extensiones de GNOME.
ui-integration-script-result-unenabled = Instalada, pero KWin no la activó ({ $detail }). Actívala en Preferencias del sistema, en la página «Guiones de KWin».
ui-integration-result-removed = Eliminada. Cierra la sesión y vuelve a entrar para descargarla del GNOME Shell en ejecución.
ui-integration-script-result-removed = Eliminada. KWin ya no ejecuta el script.
ui-integration-result-removed-warning = Eliminada, pero un paso de limpieza no terminó ({ $detail }). Revisa los ajustes de extensiones de GNOME.
ui-integration-script-result-removed-warning = Eliminada, pero un paso de limpieza no terminó ({ $detail }). Revisa la página «Guiones de KWin» en Preferencias del sistema.
ui-integration-error-data-directory = No se pudo cambiar la integración: no se encontró el directorio de datos ({ $detail }).
ui-integration-error-files = No se pudieron cambiar los archivos de la integración ({ $detail }).
ui-integration-error-interrupted = El cambio se interrumpió antes de terminar. Revisa el estado que se muestra aquí.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = Organización activa
ui-header-tiling-off = Organización desactivada
ui-header-tiling-paused = Organización en pausa
ui-header-window-lists-unreadable = Ventanas no legibles
ui-header-window-lists-unreadable-hint = Tessera tiene acceso a Accesibilidad pero no pudo leer las ventanas de ninguna otra app, así que no se organiza nada. Quita Tessera en Ajustes del Sistema > Privacidad y seguridad > Accesibilidad, vuelve a abrir Tessera y concede el acceso de nuevo.
ui-header-window-lists-unreadable-hint-override = Tessera tiene acceso a Accesibilidad pero no pudo leer las ventanas de ninguna otra app, así que no se organiza nada. Quita Tessera en Ajustes del Sistema > Privacidad y seguridad > Anulación de las protecciones del sistema y las apps, vuelve a abrir Tessera y concede el acceso de nuevo.
ui-header-tiling-switch = Organizar ventanas
ui-header-tiling-switch-permission = Organizar ventanas: falta el permiso de Accesibilidad

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = Espacio de trabajo
ui-areas-layout-in-use = Disposición en uso
ui-areas-layout-in-use-for = Disposición en uso en { $area }
ui-areas-layout-in-use-for-on = Disposición en uso en { $area } de la pantalla { $monitor }
ui-areas-no-area = No se informó ningún espacio de trabajo
ui-areas-unsupported = Este sistema de ventanas no puede listar las ventanas abiertas, así que no se puede mover ninguna desde aquí.
ui-areas-search = Buscar aplicación o título
ui-areas-search-placeholder = Filtrar por aplicación o título
ui-areas-filter-for = Filtrar las ventanas en { $name }
ui-areas-select-hint = Selecciona una o más ventanas
ui-areas-selected = { $count ->
        [one] { $count } ventana seleccionada
       *[other] { $count } ventanas seleccionadas
    }
ui-areas-selected-hidden = { $count ->
        [one] { $count } ventana seleccionada
       *[other] { $count } ventanas seleccionadas
    } · { $hidden } fuera del filtro
ui-areas-move = Mover
ui-areas-create-rule = Crear regla…
ui-areas-group = { $name } · { $count ->
        [one] { $count } ventana
       *[other] { $count } ventanas
    }
ui-areas-empty-area = No hay ventanas aquí
ui-areas-empty-search = Ninguna ventana coincide con el filtro
ui-areas-empty-search-hint = Borra el filtro para ver todas.
ui-areas-heading = Ventanas en { $name }
ui-areas-window-label = { $app }, { $title }, espacio de trabajo { $area }
ui-areas-window-label-untitled = { $app }, espacio de trabajo { $area }
ui-areas-organized = Organizada
ui-areas-floating = Flotante
ui-areas-full-screen = Pantalla completa
ui-areas-moved = { $moved ->
       *[1] { $app } movido a { $area }.
        [other] { $moved } ventanas movidas a { $area }.
    }
ui-areas-moved-partial = { $moved ->
        [one] { $moved } ventana movida a { $area }.
       *[other] { $moved } ventanas movidas a { $area }.
    } { $failed ->
        [one] { $failed } no se pudo mover y sigue seleccionada.
       *[other] { $failed } no se pudieron mover y siguen seleccionadas.
    }
ui-areas-move-failed = { $failed ->
        [one] La ventana no se pudo mover a { $area } y sigue seleccionada.
       *[other] { $failed } ventanas no se pudieron mover a { $area } y siguen seleccionadas.
    }
ui-areas-move-reason = { $result } Motivo: { $reason }
ui-areas-undo = Deshacer
ui-areas-move-undone = Movimiento deshecho.
ui-areas-count = { $count ->
        [one] { $count } ventana
       *[other] { $count } ventanas
    }
ui-areas-card-label = { $name }, { $tiled } organizadas, { $floating } flotantes, disposición { $layout }
ui-areas-card-tiled = { $count ->
        [one] { $count } ventana organizada en { $layout }
       *[other] { $count } ventanas organizadas en { $layout }
    }
ui-areas-card-floating = { $count ->
        [one] { $count } flotante
       *[other] { $count } flotantes
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = Estás aquí
ui-areas-move-to = Mover a…
ui-areas-move-to-for = Mover { $app } a
ui-areas-clear-selection = Borrar selección
ui-areas-empty-hint = Las ventanas que se abran aquí aparecen en esta lista.
ui-section-areas-on-move = Al mover
ui-session-main-ratio-label = Tamaño del panel principal
log-warning-operation-trace-start-failed = no se pudo iniciar el rastro de la operación
log-warning-operation-trace-ndjson-write-failed = el rastro de la operación no pudo escribir el archivo NDJSON
log-warning-operation-trace-csv-write-failed = el rastro de la operación no pudo escribir el archivo CSV
log-warning-open-windows-snapshot-failed = no se pudo ubicar las ventanas abiertas: no se pudo leer la instantánea del backend
ui-macos-menu-edit = Edición
ui-macos-menu-undo = Deshacer
ui-macos-menu-redo = Rehacer
ui-macos-menu-cut = Cortar
ui-macos-menu-copy = Copiar
ui-macos-menu-paste = Pegar
ui-macos-menu-select-all = Seleccionar todo
ui-macos-menu-window = Ventana
ui-macos-menu-close-window = Cerrar ventana
ui-macos-menu-minimize = Minimizar
ui-macos-menu-hide = Ocultar Tessera
ui-macos-menu-hide-others = Ocultar otros
ui-macos-menu-show-all = Mostrar todo
ui-macos-fatal-title = Tessera no pudo iniciarse
ui-windows-fatal-title = Tessera no pudo iniciarse
log-error-app-panic = error interno: Tessera encontró un fallo inesperado; infórmalo junto con esta línea

# Notification permission, macOS
error-notification-permission-denied = Las notificaciones de Tessera están desactivadas en Ajustes del Sistema.
error-notification-permission-pending = El permiso de notificaciones aún no se ha respondido.
error-notification-no-app-bundle = Las notificaciones requieren Tessera instalado como aplicación.
ui-label-open-notification-settings = Ajustes de notificaciones
ui-button-open-notification-settings = Abrir Ajustes del Sistema
ui-label-open-autostart-settings = Ítems de inicio
ui-button-open-autostart-settings = Permitir en Ítems de inicio…
ui-notification-access-title = Acceso a notificaciones
ui-notification-access-not-determined = Aún sin preguntar
ui-notification-access-denied = Denegadas en Ajustes del Sistema
ui-notification-access-alerts-off = Permitidas, pero los avisos están desactivados
hud-permission-revoked = Organización en pausa: se retiró el permiso de Accesibilidad
hud-shortcut-needs-accessibility = Tessera necesita Accesibilidad: { $path }
hud-permission-granted = Organización reanudada: permiso de Accesibilidad concedido
hud-focus-follows-mouse-on = Foco con el puntero: activado
hud-focus-follows-mouse-off = Foco con el puntero: desactivado
hud-tiling-off = Organización en pausa
hud-tiling-on = Organización reanudada
hud-new-windows-to-main-on = Ventanas nuevas en el panel principal: activado
hud-new-windows-to-main-off = Ventanas nuevas en el panel principal: desactivado
hud-presentation-mode-on = Modo de presentación: activado
hud-presentation-mode-off = Modo de presentación: desactivado
hud-rule-saved = Regla guardada para { $app }
hud-rule-not-saved = No se guardó ninguna regla: esta ventana no tiene nombre de aplicación
hud-monitor-outside-scope = Sin cambios: la pantalla está fuera del ámbito de la organización
hud-scratchpad-empty = No hay ninguna ventana en el bloc rápido
hud-window-maximum = { $count ->
    [0] Número máximo de ventanas: sin límite
   *[other] Número máximo de ventanas: { $count }
}
hud-scratchpad-assigned = Ventana del bloc rápido: { $app }
error-ui-freedesktop-tray-stopped = el servicio StatusNotifierItem se detuvo
ui-macos-translocated-title = Mueve Tessera a la carpeta Aplicaciones
ui-macos-translocated-message = Tessera se está ejecutando desde una imagen de disco o una ubicación en cuarentena, de solo lectura y temporal. Ciérralo, arrastra Tessera.app a la carpeta Aplicaciones, ábrelo desde allí y permítelo en Privacidad y seguridad > Accesibilidad.
ui-macos-translocated-message-override = Tessera se está ejecutando desde una imagen de disco o una ubicación en cuarentena, de solo lectura y temporal. Ciérralo, arrastra Tessera.app a la carpeta Aplicaciones, ábrelo desde allí y permítelo en Privacidad y seguridad > Anulación de las protecciones del sistema y las apps.
ui-layouts-folder-label = Carpeta de disposiciones
ui-layouts-folder-hint = Los scripts de disposición están en esta carpeta y aparecen en «Añadir disposición».
ui-label-about-license-named = Licencia { $license }
ui-about-hidden-title = Lo que este sistema no ofrece
ui-about-hidden-hint = Lo que este sistema no permite no aparece en las demás páginas. El motivo está aquí y en { $command }.
ui-about-hidden-none = Todo lo que ofrece Tessera funciona en este sistema.
ui-about-hidden-reason-generic = Este sistema no tiene forma de hacerlo.
ui-about-hidden-area-rules = { $count ->
    [one] { $count } regla de área inactiva
   *[other] { $count } reglas de área inactivas
}. Siguen guardadas en el archivo de configuración, pero este sistema no permite abrir ventanas en un área elegida.
ui-about-area-rules-title = { $count ->
    [one] { $count } regla de área inactiva
   *[other] { $count } reglas de área inactivas
}
ui-about-area-rules-body = Siguen guardadas en el archivo de configuración, pero este sistema no permite abrir ventanas en un área elegida.
ui-about-warning-save-failed-title = Error al guardar
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = Áreas de trabajo (listar y mover)
ui-about-cap-click-pick = Elegir una ventana con un clic
ui-about-cap-mcp-bridge = Puente para agentes de IA
ui-about-window-manager-macos = WindowServer (Accesibilidad)
ui-about-fold-report-note = sin títulos de ventana ni rutas
ui-about-fold-recovery-note = restaurar disposiciones, reiniciar o salir
ui-about-fold-log-note = para investigar problemas
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = expandido
ui-about-fold-collapsed = contraído
ui-about-license-summary = Software libre bajo la Licencia Pública General de GNU, versión 3 o posterior. Los componentes de terceros conservan sus propias licencias, listadas tras el texto de la licencia. El software se ofrece «tal cual», sin garantía de ningún tipo.
ui-section-about-help = Ayuda
ui-debug-no-warnings = Sin avisos
ui-debug-recovery-hint = Restaurar disposiciones devuelve el ciclo y las disposiciones de las áreas de trabajo a lo que define el archivo de configuración. Las reglas y las demás preferencias quedan como están.
ui-button-reset-layouts = Restaurar disposiciones…
ui-unavailable-workspaces = Este sistema no deja que una aplicación enumere sus áreas de trabajo.
ui-unavailable-workspaces-windows = Windows no deja que una aplicación enumere los escritorios virtuales ni mueva a ellos ventanas de otras aplicaciones.
ui-unavailable-workspaces-macos = macOS no tiene una API pública para listar ni controlar los Spaces.
ui-unavailable-follow-space-thrown-windows-macos = Esta ventana de ajustes de macOS no ofrece el seguimiento automático hasta el área de destino.
ui-unavailable-usable-area = El sistema mantiene las ventanas debajo de la barra de menús.
ui-unavailable-builtin-display = Este equipo no tiene pantalla integrada.
ui-unavailable-workspace-switches = Esta sesión no informa de los cambios de área de trabajo.
ui-unavailable-window-pick = Este gestor de ventanas no puede elegir una ventana con un clic.
ui-unavailable-autostart-flatpak = El inicio al iniciar sesión no se puede configurar desde dentro del sandbox de Flatpak.

ui-rules-test-label = Probar con una ventana abierta
ui-rules-test-none = Ninguna ventana abierta
ui-rules-verdict-float = Sigue flotante
ui-rules-verdict-tile = Entra en la disposición
ui-rules-verdict-area-open = Se abre en { $area }
ui-rules-verdict-area-current = Se abre en el área en que estés
ui-rules-cause-rule = — excepción «{ $rule }»
ui-rules-cause-small = — las ventanas menores de { $size } { $unit } flotan
ui-rules-cause-default = — valor por defecto para las demás ventanas
ui-rules-cause-area-rule = — regla de espacio de trabajo n.º { $position }: «{ $rule }»
ui-rules-cause-monitor-rule = — regla de monitor { $position }.ª: «{ $rule }»
ui-rules-cause-area-none = — sin regla de área
ui-rules-effect-tile = Organizar
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = Aplicación { $app}; condición: { $condition}; acción: { $effect}
ui-rules-regex-tag = expresión regular
ui-rules-row-condition = · { $condition }
ui-rules-area-title = Abrir en un área
ui-rules-area-hint = La primera regla que coincide decide el área.
ui-rules-monitor-title = Abrir en un monitor
ui-rules-monitor-hint = La primera regla que coincide decide el monitor.
ui-rules-order-moved = { $rule } es ahora la regla de área { $position }.
ui-rules-order-moved-monitor = { $rule } es ahora la regla de monitor { $position }.
ui-rules-move-earlier = Mover la regla { $rule } antes
ui-rules-move-later = Mover la regla { $rule } después
ui-rules-already-first = Ya es la primera regla.
ui-rules-already-last = Ya es la última regla.
ui-rules-only-rule = Esta es la única regla.
ui-rules-order-keys = Para cambiar el orden, arrastra, usa los botones o, con el foco en la regla, pulsa { $modifier } y la flecha hacia arriba o hacia abajo.
ui-rules-order-hint = Para cambiar el orden, arrastra, usa los botones o, con el foco en la regla, pulsa { $alt }+{ $up } o { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = Excepciones al valor por defecto
ui-rules-exceptions-hint = Ventanas que hacen lo contrario del valor por defecto de abajo.
ui-rules-exceptions-today = Hoy la excepción dice «{ $effect }».
ui-rules-exceptions-description = Ventanas que hacen lo contrario del valor por defecto de abajo. Hoy la excepción dice «{ $effect }».
ui-rules-others-title = Para todas las demás ventanas
ui-rules-default-flips = { $count ->
        [one] Con esta opción, { $count } excepción pasa a decir «{ $effect }».
       *[other] Con esta opción, { $count } excepciones pasan a decir «{ $effect }».
    }
ui-rule-editor-when = Cuando
ui-rule-editor-then = Entonces
ui-rule-editor-effect-area = Abrir en espacio de trabajo
ui-rule-editor-effect-monitor = Abrir en monitor
ui-rule-editor-monitor-any = Cualquier monitor
ui-rule-editor-monitor-missing = Monitor guardado desconectado: { $monitor }
ui-rule-editor-monitor-ambiguous = Varios monitores conectados coinciden con { $monitor }
ui-rule-editor-current-workspace = Espacio actual
ui-rules-badge-monitor = En el monitor { $monitor }
ui-rules-effect-on-monitor = { $effect } en { $monitor }
ui-rules-verdict-monitor-open = Se abre en { $monitor }
ui-rule-editor-effect-float-help = La ventana queda fuera de la disposición.
ui-rule-editor-effect-tile-help = La ventana entra en la disposición, al contrario que las demás.
ui-rule-editor-needs-app = Indica para qué aplicación es la regla.
ui-rule-editor-app-help = La clase de la ventana. Elegir una ventana abierta la rellena por ti.
ui-rule-editor-app-placeholder = P. ej. Firefox
ui-rule-editor-needs-title = Escribe el título de ventana que busca la regla.
ui-rule-editor-regex-note = Escrita a mano en el archivo. Tessera muestra y conserva la expresión; aquí solo cambias lo que hace la regla.
ui-rules-saved = Regla guardada. Las ventanas abiertas quedaron como estaban.
ui-rules-saved-applied = { $count ->
    [one] Regla guardada y aplicada a { $count } ventana abierta.
   *[other] Regla guardada y aplicada a { $count } ventanas abiertas.
}
ui-rule-editor-save-failed = No se pudo guardar la regla. Lo que rellenaste sigue aquí. Inténtalo de nuevo.
ui-rule-editor-save-failed-reason = No se pudo guardar la regla. Lo que rellenaste sigue aquí. Inténtalo de nuevo. { $reason }
ui-rule-editor-condition = Condición

ui-layouts-used-in = En uso en { $places }
ui-layouts-where-title = Dónde usarlo
ui-layouts-all-areas = Todos los espacios
ui-layouts-all-areas-inline = todos los espacios
ui-layouts-all-monitors = Todas las pantallas
ui-layouts-use-in = Usar en { $place }
ui-layouts-used-notice = { $layout } en uso en { $place }. El orden del ciclo no cambió.
ui-layouts-sample-windows = Ventanas de ejemplo
ui-layouts-no-main-pane = Esta disposición no tiene área principal: su cantidad y tamaño no cambian nada aquí.
ui-layouts-main-pane-not-in-use = Usa esta disposición para cambiar su área principal.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } pasó a la posición { $position } de { $count }.
ui-layouts-change-refused = No se aplicó el cambio. { $reason }
ui-layouts-count-no-room-on = { $count } no caben: las ventanas de { $output } necesitan más espacio.
ui-layouts-count-no-room = { $count } no caben: las ventanas necesitan más espacio.
ui-layouts-add-title = Añadir al ciclo
ui-layouts-gallery-count = { $available } de { $total } disposiciones disponibles para añadir.
ui-layouts-gallery-count-custom = { $available } de { $total } disposiciones disponibles para añadir, además de las personalizadas.
ui-layouts-add-layout = Añadir disposición…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = Arrastra una disposición para cambiar su posición, o pulsa { $alt } + ↑ o ↓ con el foco en ella.
ui-layouts-reorder-hint-before-alt = Arrastra una disposición para cambiar su posición, o pulsa{ " " }
ui-layouts-reorder-hint-before-down = { " " }o{ " " }
ui-layouts-reorder-hint-after-down = { " " }con el foco en ella.
ui-layouts-main-area = Panel principal
ui-layouts-row-label = Posición { $position }: { $name }
ui-layouts-all-in-cycle = Todas las disposiciones ya están en el ciclo
ui-macos-menu-about = Acerca de Tessera
ui-shortcuts-filter-clear = Borrar búsqueda
ui-shortcuts-recording-prompt = Pulsa la combinación…
ui-shortcuts-recording-started = Grabando. Pulsa la combinación; Esc cancela.
ui-shortcut-cancel = Cancelar
ui-shortcut-cancel-for = Cancelar la grabación del atajo de { $action }
ui-nav-result-opened = “{ $label }” está en { $section }.
ui-test-notification-shown = Aviso de ejemplo mostrado en pantalla.
ui-test-notification-sent = Aviso de ejemplo enviado a las notificaciones del sistema.

# N-01b
ui-nav-section = Sección
ui-rules-area-empty-title = Ninguna regla de área
ui-rules-area-empty-hint = Crea una regla y marca «Abrir en el área».
ui-rules-exceptions-empty-title = Ninguna excepción
ui-rules-exceptions-empty-hint = Empieza por una ventana abierta: elige la aplicación y di qué hacer con ella.
ui-areas-create-rule-for = Crear regla para { $app }
ui-areas-move-selected-to = Mover las ventanas seleccionadas a
ui-shortcuts-conflict-system-uses = El sistema ya usa esta combinación.
ui-shortcuts-group-label = Mostrar
ui-shortcut-more-for = Más opciones para { $action }
ui-shortcut-needs-modifier = Incluye { $ctrl }, { $alt } o { $super } en la combinación.
ui-shortcuts-bases-saved = Guardado. { $count ->
       [one] Cambió 1 atajo.
       *[other] Cambiaron { $count } atajos.
    }
ui-about-warning-shortcut = Conflicto de atajo: { $action }. { $owner } ya usa esta combinación.
ui-about-warning-save-failed = El último guardado falló. { $detail }
ui-form-label = { $label }:

error-app-rule-floating-whitelist = Esta regla no puede dejar ventanas flotantes mientras ese sea el comportamiento predeterminado. Cambia el valor predeterminado para organizar ventanas y guarda la regla.
error-app-rule-unsupported = Esta regla está incompleta o su efecto no está disponible en esta sesión. No se ha cambiado nada.
log-debug-hud-background-requested-before-map = fondo del HUD solicitado antes de mapear la ventana

ui-shortcut-row-spoken = { $action }, atajo { $combination }
ui-shortcuts-base-key-for = { $base }, tecla { $key }
ui-shortcuts-count = { $count ->
    [one] 1 atajo
   *[other] { $count } atajos
}
ui-layouts-removed = Disposición eliminada: { $layout }.
ui-shortcuts-empty-announcement = No se encontró ningún atajo. Prueba con otro nombre u otra tecla.

ui-rules-shadowed-warning = Una regla anterior ya coincide con esta aplicación.
ui-layouts-family-main-stack = Principal y pila
ui-layouts-family-grid-columns = Cuadrícula y columnas
ui-layouts-family-focus-full = Enfoque y pantalla completa
ui-layouts-family-spiral-flow = Espiral y flujo
ui-shortcut-swap = Intercambiar atajo
ui-preferences-mcp-undo-last-action = Deshacer última acción del agente
hud-zoom-on = Zoom de enfoque activado
hud-zoom-off = Zoom de enfoque desactivado
hud-profile-switched = Perfil: { $profile }
hud-profile-default = Perfil: predeterminado
ui-rule-editor-effect-open-in-main = Abrir en el panel principal
ui-rule-editor-effect-sticky = Fijar en todos los espacios de trabajo
ui-rule-editor-effect-open-fullscreen = Abrir en pantalla completa

ui-command-toggle-zoom-focused = Alternar zoom de la ventana con el foco
ui-command-assign-scratchpad = Asignar ventana con el foco al bloc rápido
ui-command-toggle-scratchpad = Mostrar u ocultar ventana del bloc rápido
ui-command-focus-left = Enfocar ventana a la izquierda
ui-command-focus-right = Enfocar ventana a la derecha
ui-command-focus-up = Enfocar ventana arriba
ui-command-focus-down = Enfocar ventana abajo
ui-command-swap-left = Intercambiar ventana con el foco a la izquierda
ui-command-swap-right = Intercambiar ventana con el foco a la derecha
ui-command-swap-up = Intercambiar ventana con el foco hacia arriba
ui-command-swap-down = Intercambiar ventana con el foco hacia abajo
ui-command-focus-previous-window = Enfocar ventana anterior
ui-command-select-previous-workspace = Cambiar al área de trabajo anterior
ui-command-toggle-presentation-mode = Alternar modo de presentación
ui-command-equalize-splits = Igualar divisiones
ui-command-flip-bsp-split = Invertir división BSP
ui-command-focus-mru-back = Enfocar ventana reciente anterior
ui-command-focus-next-same-app = Enfocar siguiente ventana de la misma app
ui-command-focus-prev-same-app = Enfocar ventana anterior de la misma app
ui-command-save-focused-window-rule = Guardar regla para la ventana enfocada
ui-label-smart-gaps = Márgenes externos inteligentes
ui-tooltip-smart-gaps = Contraer el margen externo cuando solo haya una ventana organizada visible o una ventana ampliada.
ui-smart-gaps-off = Desactivado
ui-smart-gaps-single-tiled = Una sola ventana organizada
ui-smart-gaps-single-or-zoomed = Una ventana o ampliada



ui-areas-monitor-topology = Topología de monitores
ui-areas-monitor-scope = Espacios de trabajo en { $monitor }
ui-areas-main-pane = Panel principal
ui-areas-sticky = Fija
ui-areas-scratchpad = Bloc rápido
ui-areas-zoomed = Ampliada
ui-mouse-drag-modifier = Modificador de arrastre
ui-mouse-shortcuts-link = Editar en Atajos
ui-about-health-title = Estado de la sesión
ui-about-health-compositor = Compositor de ventanas
ui-about-health-shortcuts = Atajos globales
ui-about-health-reconciliation = Reconciliación
ui-about-health-autostart = Inicio automático
ui-about-health-ok = Correcto
ui-about-health-compositor-attention = Requiere integración
ui-about-health-compositor-unavailable = No disponible
ui-about-health-shortcuts-collision = Conflicto de atajos
ui-about-health-shortcuts-unregistered = Sin registrar
ui-about-health-shortcuts-disconnected = Integración desconectada
ui-about-health-reconciliation-warn = Divergencias detectadas
ui-about-health-reconciliation-unknown = Sin comprobar
ui-about-health-autostart-on = Activado
ui-about-health-autostart-off = Desactivado
ui-about-health-autostart-unavailable = No disponible


ui-shell-tiling-paused = La organización de ventanas está en pausa.
ui-shell-tiling-resume = Reanudar
ui-nav-search-showing-of = Mostrando { $shown } de { $total }
ui-permission-polling = Comprobando automáticamente cada segundo…
ui-permission-step-1 = 1. Haz clic en “Abrir Ajustes del Sistema” o “Solicitar acceso” abajo.
ui-permission-step-2 = 2. Activa Tessera en Privacidad y seguridad → Accesibilidad.
ui-permission-step-2-override = 2. Activa Tessera en Privacidad y seguridad → Anulación de las protecciones del sistema y las apps.
ui-permission-step-3 = 3. Vuelve aquí: Tessera detecta el permiso automáticamente.
ui-layouts-custom-fold-summary = Scripts personalizados: { $count }
ui-layouts-custom-status-valid = Válido
ui-layouts-custom-status-error = Con error
ui-layouts-cli-new = Nuevo
ui-layouts-cli-check = Comprobar
ui-layouts-cli-watch = Vigilar
ui-layouts-cli-copy = Copiar comando
ui-layouts-cli-title = Estudio JS
ui-layouts-cli-description = Crea, valida y observa scripts de diseño desde la terminal.
ui-layouts-cli-copied = Comando copiado al portapapeles.
ui-shortcuts-cheat-sheet = Chuleta de atajos
ui-shortcuts-cheat-sheet-copy = Copiar Markdown
ui-shortcuts-cheat-sheet-copied = Atajos copiados al portapapeles.



ui-label-workspace-auto-back-and-forth = Alternancia automática entre áreas de trabajo
ui-workspace-auto-back-and-forth-description = Volver a seleccionar el área de trabajo actual cambia al área de trabajo anterior.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = Esta función requiere Tessera Pro. Activa una clave de licencia para usarla.
error-access-platform-unavailable = Tessera Pro no está disponible en esta plataforma.
ui-pro-ended = Tessera Pro ya no está activo.
ui-custom-layout-not-restored = Disposición personalizada no restaurada, el script no existe o no se puede leer: { $names }
ui-custom-layout-not-restored-without-pro = Disposición personalizada no restaurada, requiere Tessera Pro: { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = Prueba { $layout } en { $output }
ui-layouts-suggestion-apply = Usar
ui-layouts-reason-portrait = El monitor está en vertical.
ui-layouts-reason-ultrawide = El monitor es ultrapanorámico.
ui-layouts-reason-super-ultrawide = El monitor es superultrapanorámico.
ui-layouts-reason-large = El monitor es grande ({ $width } mm).
ui-layouts-reason-estimated = El monitor es grande (unos { $width } mm).
ui-layouts-suggestion-dismiss = Descartar
ui-layouts-suggestions-switch = Sugerir un diseño para cada monitor
ui-layouts-suggestions-switch-help = Cuando un monitor se conecta o cambia de forma, ofrece un diseño adecuado. Nada cambia hasta que lo apliques.
ui-layouts-suggestion-class-portrait = Vertical
ui-layouts-suggestion-class-ultrawide = Ultrapanorámico
ui-layouts-suggestion-class-super-ultrawide = Superultrapanorámico
ui-layouts-suggestion-class-large = Grande
ui-layouts-width-measured = { $mm } mm de ancho
ui-layouts-width-estimated = Unos { $mm } mm de ancho (estimado)
ui-layouts-centered-max-width = Ancho del diseño Centrado
ui-layouts-centered-max-width-help = Cuánto del ancho del monitor usa el diseño Centrado.
ui-layouts-adaptive-min-column = Ancho mínimo de columna
ui-layouts-adaptive-min-column-help = La columna más estrecha que crea el diseño Columnas adaptables.
ui-unit-millimeters = mm
hud-layout-suggestion = Hay una sugerencia de diseño para { $output } en Preferencias
error-layout-suggestion-none = No hay ninguna sugerencia de diseño pendiente para este monitor.

ui-preferences-license-key-label = ¿Ya tienes una clave Pro?
ui-preferences-license-remove = Quitar licencia
error-profile-not-found = no hay ningún perfil llamado { $name } en la configuración
error-profile-invalid = un perfil no es válido y no se usó
error-profile-overlay-key = El perfil { $name } define { $key }, que un perfil no puede cambiar, así que el perfil no se usó.
error-profile-name-empty = El perfil no tiene nombre.
error-profile-name-long = name puede tener como máximo { $max } caracteres.
error-profile-name-character = name solo puede tener de la a a la z, de 0 a 9 y «-», no «{ $got }».
error-profile-name-taken = Otro perfil anterior tiene el mismo nombre.
error-profile-range = { $key } debe estar entre { $min } y { $max }, no { $got }.
error-profile-number = { $key } debe ser un número entero a partir de 0, no { $got }.
error-profile-time = { $key } debe ser una hora entre 00:00 y 23:59, no { $got }.
error-profile-day = days solo puede tener mon, tue, wed, thu, fri, sat y sun, no { $got }.
error-profile-same-times = from y to deben ser horas distintas.
error-profile-no-condition = El perfil no tiene ninguna condición en «when».
error-profile-empty = { $key } está vacío. Necesita al menos un elemento.
error-profile-rule-twice = La regla { $rule } está en rules-enabled y en rules-disabled.
error-profile-malformed = Tessera no puede leer el valor de { $key }.
error-profile-unknown-field = Tessera no conoce el campo { $key }.

ui-preferences-open-config-folder = Editar en el archivo de configuración


error-sync-off = la sincronización está desactivada: elige primero una carpeta de sincronización
error-sync-folder-invalid = la carpeta de sincronización debe ser una carpeta existente indicada con su ruta completa
error-sync-folder-inside-tessera = la carpeta de sincronización no puede estar dentro de la carpeta de configuración o de estado de Tessera
error-sync-folder-unwritable = no se puede leer ni escribir en la carpeta de sincronización
error-sync-symlink = la carpeta de sincronización contiene un enlace simbólico donde va un archivo de la instantánea; nunca se sigue
error-sync-file-too-large = un archivo de la carpeta de sincronización es demasiado grande para leerlo, así que ese equipo no se sincroniza
error-sync-session-invalid = un archivo de sesión de la carpeta de sincronización no es una sesión guardada válida, así que no se usó
error-sync-snapshot-invalid = un equipo de la carpeta de sincronización tiene ajustes que no se pueden leer, así que no se sincroniza
error-sync-file-unread = este archivo o esta carpeta no se puede leer, es demasiado grande o no es texto, así que no se sincroniza y los otros equipos conservan su versión
error-sync-file-name-taken = otro archivo de aquí tiene este nombre con mayúsculas o minúsculas distintas, así que este solo está en los otros equipos
error-sync-file-name-refused = Windows no permite este nombre de archivo, así que el archivo solo está en los otros equipos hasta que reciba allí otro nombre
error-sync-conflict-not-found = no hay ningún conflicto registrado para esa clave

ui-folder-chooser-title = Elegir carpeta…
ui-folder-chooser-failed = No se pudo elegir una carpeta de sincronización.


ui-window-sessions-save = Guardar
ui-window-sessions-restore = Restaurar
ui-window-sessions-launch-missing = Abrir las aplicaciones que falten
ui-window-sessions-rename = Cambiar nombre
ui-window-sessions-delete = Eliminar
ui-window-sessions-restored = Sesión restaurada: { $name }
error-session-not-found = no hay ninguna sesión guardada llamada { $name }
error-session-exists = ya existe una sesión guardada llamada { $name }
error-session-corrupt = no se puede leer el archivo de sesión { $path }, así que no se modificó
error-session-version = el archivo de sesión { $path } lo guardó una versión más reciente de Tessera
error-session-too-large = el archivo de sesión { $path } es demasiado grande para leerlo
error-session-busy = se está restaurando otra sesión; espera a que termine
error-session-selection = Elige al menos una ventana.
error-session-name = el nombre de una sesión usa minúsculas, dígitos y guiones, hasta 64 caracteres
error-session-write = no se pudo guardar el archivo de sesión { $path }; se conservó el archivo anterior
error-session-partial = la sesión { $name } solo se restauró en parte

error-access-store-unavailable = La credencial del puesto no se puede leer ni guardar en este equipo.
ui-preferences-license-deactivate = Desactivar este equipo

ui-setting-on = activado
ui-setting-off = desactivado
ui-setting-changed = Cambio · { $label }: { $old } → { $value }
ui-setting-undone = Deshecho{ $page }: { $label } → { $value }.
ui-setting-empty = No hay nada que deshacer.
ui-restore-page = Restaurar esta página…
ui-restore-confirm = Restaurar ({ $count })
ui-restore-standard = Todos los ajustes tienen sus valores predeterminados.
ui-restore-count = Ajustes modificados: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = Solo cambian estos ajustes:
ui-restore-rules = Tus reglas no se restauran.
ui-restore-done = { $page } — Valores predeterminados restaurados ({ $count }).
ui-setting-undo-in-area = Vuelve a «{ $area }» para deshacer este cambio.
ui-setting-stale = Se mantuvo un cambio posterior.
ui-restore-unreadable = Revisa los atajos ilegibles en el archivo.
ui-setting-unbound = Sin atajo
ui-setting-cycle = Tu ciclo
ui-restore-safe = No se elimina ninguna regla, diseño, sesión ni perfil.
ui-setting-cycle-removed = Se quitó «{ $name }» del ciclo.
ui-setting-cycle-added = Se añadió «{ $name }» al ciclo.
ui-setting-cycle-moved = «{ $name }» pasó a la posición { $position } del ciclo.


ui-command-restore-window-positions = Dejar de organizar y devolver las ventanas a su sitio
hud-windows-restored =
    Las ventanas han vuelto a su sitio
    Tessera ha dejado de organizar las ventanas.
hud-windows-already =
    Las ventanas ya están en su sitio
    Tessera ha dejado de organizar las ventanas.
hud-windows-empty =
    No hay ventanas que devolver
    Tessera ha dejado de organizar las ventanas.
hud-windows-unavailable =
    Las ventanas aún no han vuelto a su sitio
    Tessera ha dejado de organizar las ventanas, pero no puede leerlas ahora. Vuelve a intentarlo en un momento.
ui-arrange-again = Organizar de nuevo
hud-arrange-tray = En la bandeja, elige «{ $entry }».

ui-working-progress = { $name } — { $placed } de { $total } en su sitio
ui-working-moving = Moviendo { $app }
ui-working-opening = Abriendo { $app }
ui-working-checking = Comprobando qué falta
ui-working-cancel = Cancelar
ui-working-done = Todo está en su sitio.
ui-working-stopped = Cancelado. Las ventanas movidas quedan donde están.
ui-working-monitor = Monitor desconectado. Se usa el principal.
ui-working-closed = Cerrada y el inicio automático está desactivado.
ui-working-missing = La aplicación no está instalada.
ui-working-timeout = No apareció ninguna ventana a tiempo.
ui-working-workspace = Espacio no disponible.
ui-working-failed = No se pudo abrir o mover la ventana.
ui-working-canceled = Cancelado antes de esta ventana.
ui-working-moved-by-user = Has movido esta ventana, así que se queda donde la pusiste.
ui-working-retry = Reintentar
ui-working-license = Abrir una sesión requiere Tessera Pro. Nada cambió. La sesión sigue guardada.
ui-working-close = Cerrar



ui-section-application-updates = Actualizaciones
ui-label-notify-new-version = Avisarme de nuevas versiones
ui-help-notify-new-version = Tessera lee la lista pública de versiones una vez al día. No envía identificadores. El servidor ve tu dirección de internet como en cualquier sitio web.
ui-label-running-version = Versión { $version }
ui-button-check-new-version = Comprobar ahora
ui-new-version-never = Aún no se ha comprobado.
ui-new-version-reading = Comprobando…
ui-new-version-none = Ya tienes la última versión.
ui-new-version-failed = No se pudo leer la lista de versiones. Comprueba tu conexión a internet e inténtalo de nuevo.
ui-new-version-available = Tessera { $version } está disponible
ui-new-version-card = Usas la versión { $version }. La página de novedades se abre en el navegador.
ui-button-new-version-notes = Ver novedades
hud-new-version = Usas la versión { $version }. Tessera no descarga ni instala nada. Consulta Acerca de y diagnóstico.
ui-unavailable-new-version-flatpak = El Flatpak de Tessera no tiene acceso a la red y no busca nuevas versiones.

error-config-paused = Corrige el archivo para cambiar los ajustes
error-window-stopped = Tessera dejó de organizar: perdió el contacto con el sistema de ventanas
ui-config-back = Configuración leída: se reanuda la organización. Tessera leyó el archivo corregido, sin reiniciarse.
ui-config-off = Configuración leída. La organización sigue desactivada: el archivo contiene «tiling-enabled: false».
ui-config-paused = Organización en pausa
ui-config-line = Error de configuración en la línea { $line }
ui-config-setting = El archivo de configuración tiene un valor no válido en { $setting }
ui-config-read = Tessera no puede leer la configuración
ui-config-paused-detail = La organización está en pausa.
ui-config-unchanged = Tessera no modificó el archivo.
ui-config-open = Abrir el archivo
ui-config-preferences = Abrir Preferencias
ui-config-unmoved = No se movió ninguna ventana ni se modificó el archivo.
ui-config-tray = Organización en pausa: error en la línea { $line }
ui-config-resumed = Tessera vuelve a organizar
ui-config-restarted = Tessera se reinició
ui-config-still = Las ventanas permanecen en su sitio.
ui-config-retry = El archivo se leyó de nuevo y aún contiene un error.
ui-config-retry-line = El archivo se leyó de nuevo. El error de la línea { $line } sigue ahí.
ui-config-detail = Tessera no entiende esta línea: { $detail }
ui-config-lost = Sin contacto con el sistema de ventanas: la organización está detenida. Reinicia Tessera.
ui-config-no-contact = Sin contacto
ui-config-state-paused = En pausa
ui-config-stopped = Organización detenida
ui-config-tray-stopped = Organización detenida: sin contacto con el sistema de ventanas
ui-config-login-read = Organización en pausa: Tessera no puede leer la configuración
ui-config-login-setting = Organización en pausa: valor no válido en { $setting }
ui-config-login-line = Organización en pausa: error en la línea { $line } de la configuración


hud-problem-sizes = No se pudieron guardar los tamaños de las ventanas.
hud-problem-disk = El disco está lleno o la carpeta no permite escribir.
hud-problem-keys = { $count ->
    [one] El sistema rechazó un atajo.
   *[other] El sistema rechazó { $count } atajos.
    }
hud-problem-held = Otro programa podría usar las mismas teclas.
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera, aviso: { $text }
hud-spoken-error = Tessera, error: { $text }
hud-notified-error = Error: { $text }
hud-problem-settings = { $count ->
    [one] No se usó un ajuste del archivo
   *[other] No se usaron { $count } ajustes del archivo
    }
hud-problem-first = Falló la primera organización de las ventanas.
hud-problem-start = { $count } avisos al iniciar
hud-problem-held-count = { $count } avisos durante la presentación
hud-problem-count = { $count } avisos
hud-problem-see = Consulta Acerca de y diagnóstico.
ui-problem-view = Ver problemas
ui-problem-unknown = Tessera no conoce «{ $setting }».
ui-problem-unknown-title = Ajuste desconocido en el archivo de configuración
ui-problem-value = Tessera no puede usar el valor de «{ $setting }».
ui-problem-value-title = Valor no válido en el archivo de configuración
ui-problem-rest = { $text } Los demás ajustes se usan.
ui-problem-retry = Reintentar
ui-problem-file = Ver en el archivo
ui-problem-arrange = Volver a organizar
ui-problem-log = Registro de Tessera
ui-problem-open = Abrir la carpeta del registro
ui-problem-register = Volver a registrar
ui-problem-reread = Ya lo corregí, volver a leer
ui-problem-saved = Tamaños y diseños guardados.
ui-problem-failed = Aún no se pudo guardar.
ui-problem-registered = Atajos registrados.
ui-problem-read = Archivo leído sin errores.
ui-problem-arranged = Ventanas organizadas.
ui-problem-no-answer = Una ventana no respondió a tiempo. Las ventanas se quedaron donde estaban.

ui-integration-action-enable = Activar…
ui-integration-retry = Reintentar…
ui-integration-result-on = Instalada y activa.
ui-integration-script-title = Guion de KWin (KDE Plasma)
ui-integration-script-description = Permite que Tessera liste, enfoque, mueva y redimensione ventanas en KDE Plasma Wayland. Solo se instala cuando lo pides.
ui-integration-script-missing = Falta la integración con KDE Plasma
ui-integration-script-question-enable = ¿Activar la integración con KDE Plasma?
ui-integration-script-question-install = ¿Instalar la integración con KDE Plasma?
ui-integration-script-question-remove = ¿Quitar la integración con KDE Plasma?
ui-integration-script-question-update = ¿Actualizar la integración con KDE Plasma?
ui-integration-script-old = La integración con KDE Plasma no corresponde a esta versión de Tessera
ui-integration-script-off = La integración con KDE Plasma está desactivada
ui-integration-script-waiting = Esperando la respuesta de KWin.
ui-integration-script-consent-install = ¿Instalar el script de Tessera para KWin en { $path }? Permite que Tessera liste, enfoque, mueva y redimensione tus ventanas en KDE Plasma Wayland. Tessera lo activa en los ajustes de KWin (kwinrc). Con la organización activa, tus ventanas se organizan justo después. No se cambia nada más.
ui-integration-shell-missing = Falta la integración con GNOME
ui-integration-shell-question-enable = ¿Activar la integración con GNOME?
ui-integration-shell-question-install = ¿Instalar la integración con GNOME?
ui-integration-shell-question-remove = ¿Quitar la integración con GNOME?
ui-integration-shell-question-update = ¿Actualizar la integración con GNOME?
ui-integration-shell-old = La integración con GNOME no corresponde a esta versión de Tessera
ui-integration-shell-off = La integración con GNOME está desactivada
ui-integration-shell-waiting = Esperando la respuesta de GNOME Shell.
ui-integration-script-consent-remove = ¿Desactivar el script de Tessera para KWin y eliminar { $path }? Tessera dejará de organizar ventanas en KDE Plasma Wayland.
cli-kwin-script-enable-failed = KWin no lo activó ({ $detail }). Actívalo en Preferencias del sistema, en la página «Guiones de KWin».
cli-kwin-script-cleanup-warning = No se pudo completar un paso de limpieza ({ $detail }). Revisa la página «Guiones de KWin» en Preferencias del sistema.
cli-gnome-ext-next-login = Cierra la sesión y vuelve a entrar para activarla.
ui-control-unavailable-integration = Tessera aún no alcanza el gestor de ventanas. Mira qué falta en la página «Espacios de trabajo y ventanas».
ui-integration-paused = La organización de ventanas está en pausa.
cli-kwin-script-next-login = Cierra la sesión y vuelve a entrar para activarlo.
ui-integration-missing-detail = Sin la integración, Tessera no puede mover ventanas.
ui-integration-old-detail = Con la versión instalada, Tessera no puede mover ventanas.
ui-integration-off-detail = Mientras esté desactivada, Tessera no puede mover ventanas.
ui-integration-installing = Instalando la integración…
ui-integration-updating = Actualizando la integración…
ui-integration-enabling = Activando la integración…
ui-integration-install-failed = No se pudo instalar la integración
ui-integration-update-failed = No se pudo actualizar la integración
ui-integration-enable-failed = No se pudo activar la integración
ui-integration-tray-install = Instalar la integración…
ui-integration-tray-update = Actualizar la integración…
ui-integration-tray-enable = Activar la integración…
ui-integration-confirm-update = Actualizar
ui-integration-confirm-enable = Activar

ui-command-show-shortcuts = Mostrar los atajos en pantalla
ui-tray-shortcuts = Atajos en pantalla
ui-panel-hold = Mantén y pulsa
ui-panel-toggle = abre y cierra
ui-panel-close = cierra
ui-panel-change = Cambiar atajos…
ui-panel-active = en uso
ui-panel-title = Atajos
ui-panel-layouts = Diseños
ui-panel-windows = Ventanas
ui-panel-monitors = Monitores
ui-panel-areas = Monitores y espacios
ui-panel-line-size = Panel principal: menor · mayor
ui-panel-line-count = Ventanas principales: más · menos
ui-panel-line-focus = Enfocar: anterior · siguiente
ui-panel-line-swap = Intercambiar: anterior · siguiente
ui-panel-line-focus-main = Enfocar la principal
ui-panel-line-swap-main = Intercambiar con la principal
ui-panel-line-float = Flotar u organizar
ui-panel-line-tiling = Activar o pausar Tessera
ui-panel-line-focus-side = Enfocar: anterior · siguiente
ui-panel-line-focus-number = { $count ->
        [2] Enfocar el monitor { $first } o { $last }
       *[other] Enfocar el monitor { $first } a { $last }
    }
ui-panel-line-move-side = Mover: anterior · siguiente
ui-panel-line-move-number = { $count ->
        [2] Mover al monitor { $first } o { $last }
       *[other] Mover al monitor { $first } a { $last }
    }
ui-panel-line-area-side = Mover al espacio contiguo
ui-panel-line-area-number = { $count ->
        [2] Mover al espacio { $first } o { $last }
       *[other] Mover al espacio { $first } a { $last }
    }



ui-welcome-title = Te damos la bienvenida a Tessera
ui-welcome-intro = Tessera organiza las ventanas abiertas para que ninguna tape a otra.
ui-welcome-before = Antes
ui-welcome-after = Después: { $layout }
ui-welcome-five = Cinco atajos para empezar
ui-welcome-all = Todos los atajos
ui-welcome-login = Abrir Tessera al iniciar sesión
ui-welcome-arrange = Organizar mis ventanas
ui-welcome-later = Ahora no
ui-welcome-permission = Dar permiso…
ui-welcome-missing = Falta el permiso de accesibilidad
ui-welcome-missing-detail = Sin él, Tessera no puede mover ventanas.
ui-welcome-missing-asked = En Ajustes del Sistema, activa Tessera en Privacidad y seguridad → Accesibilidad.
ui-welcome-missing-asked-override = En Ajustes del Sistema, activa Tessera en Privacidad y seguridad → Anulación de las protecciones del sistema y las apps.
ui-welcome-connecting = Esperando la respuesta del gestor de ventanas.
ui-welcome-wait = Esperando tu respuesta
ui-welcome-granted = Ninguna ventana se ha movido. Tessera espera tu respuesta.
hud-tiling-left-off = Tessera está abierto con la organización desactivada
hud-first-arrangement = Tus ventanas están organizadas
ui-welcome-tray = Menú de Tessera en la bandeja
ui-welcome-menu = Menú de Tessera en la barra de menús
ui-welcome-tooltip = Tessera espera tu respuesta para organizar las ventanas
ui-welcome-unavailable = El inicio automático no está disponible.
ui-welcome-installed = Integración instalada
ui-welcome-relogin = Cierra la sesión y vuelve a entrar para activarlo. Luego abre Tessera para organizar las ventanas.
ui-welcome-open = Abrir la bienvenida
ui-swap-offer-title = Este intercambio no cabe aquí
ui-swap-conflict-column = { $first } y { $second } no caben en la misma columna.
ui-swap-conflict-row = { $first } y { $second } no caben en la misma fila.
ui-swap-conflict-one-column = Las ventanas de { $app } no caben en la misma columna.
ui-swap-conflict-one-row = Las ventanas de { $app } no caben en la misma fila.
ui-swap-conflict-anonymous = Una aplicación
ui-swap-conflict-single = { $app } no cabe en el espacio asignado.
ui-swap-conflict-unknown = Estas ventanas no caben juntas aquí.
ui-swap-offer-fits = En esta otra disposición sí caben.
ui-swap-offer-outside = Esta disposición no está en tu ciclo.
ui-swap-offer-incomplete = Tessera no pudo terminar de comprobar las demás disposiciones.
ui-swap-offer-no-fit = { $count ->
    [one] Ninguna otra disposición tiene espacio para la ventana.
   *[other] Ninguna otra disposición tiene espacio para las { $count } ventanas.
    }
ui-swap-offer-apply = Usar esta disposición e intercambiar
ui-swap-offer-dismiss = Descartar
ui-swap-offer-undo = Deshacer
ui-swap-offer-receipt = { $first } y { $second } intercambiaron sus posiciones.
ui-swap-offer-receipt-one = Las ventanas de { $app } intercambiaron sus posiciones.
ui-swap-offer-now = Ahora
ui-swap-offer-suggested = Sugerida
ui-swap-offer-description-now = Disposición actual: { $layout }.
ui-swap-offer-description-suggested = Disposición sugerida: { $layout }.
ui-swap-offer-open-layouts = Abre Disposiciones para responder.

error-profile-time-missing = El horario no tiene { $key }.
