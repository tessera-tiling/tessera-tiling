error-custom-layout-invalid-request = la solicitud de la disposición personalizada no es válida
error-custom-layout-protocol-version = el worker de la disposición personalizada usa una versión de protocolo incompatible
error-custom-layout-js-exception = el script de la disposición personalizada ha fallado
error-custom-layout-invalid-geometry = la disposición personalizada devolvió una geometría de ventana no válida
error-custom-layout-timeout = la disposición personalizada superó su límite de tiempo de ejecución
error-custom-layout-unsupported-operation = la operación de la disposición personalizada no es compatible
error-custom-layout-internal = el worker de la disposición personalizada ha fallado
error-custom-layout-sandbox-unavailable = el entorno aislado del sistema operativo para la disposición personalizada no está disponible
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = no se pudo cargar el script de una disposición personalizada
log-warning-custom-layout-too-large = el script de la disposición personalizada supera el límite de tamaño
log-warning-mcp-allowed-tool-unknown = la herramienta MCP permitida configurada es desconocida para esta compilación
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = el marco de la ventana está vacío
# A script extends a native layout this build does not know.
error-layout-unknown-extension = extensión de disposición nativa desconocida { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = ID de ventana no válido { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = la disposición { $layout } no expone { $command }
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = el hilo de evaluación de disposiciones falló
ui-tab-agents = Agentes de IA
ui-header-desc-agents = Deja que Claude, Codex u otro agente trabaje con tus ventanas. Tú decides qué ve y qué cambia.
ui-search-entry-agents = Agentes de IA (MCP)
ui-preferences-mcp-enabled-help = Solo pueden conectarse los programas que abras en este equipo.
ui-search-synonym-mcp = agentes IA MCP asistente
ui-mcp-permission-title = Permiso
ui-mcp-connect-title = Conectar un agente
ui-mcp-command-copied = Texto copiado.
ui-button-mcp-copy = Copiar
ui-mcp-activity-title = Qué hicieron los agentes
ui-mcp-activity-undo-title = Último cambio de diseño
ui-mcp-connect-format-cli = Comando CLI
ui-mcp-connect-format-json = JSON mcpServers
ui-mcp-connect-format-label = Formato de conexión
# Pro page
ui-tab-activate = Activar
ui-header-desc-pro = Tu clave de licencia y las funciones que desbloquea.
error-license-malformed = Esta clave de licencia no tiene un formato válido.
error-license-unknown-key-id = Esta clave de licencia fue firmada con una clave que esta versión no conoce. Actualiza Tessera e inténtalo de nuevo.
error-license-bad-signature = Esta clave de licencia tiene una firma no válida.
error-license-unsupported-version = Esta clave de licencia usa un formato que esta versión no admite. Actualiza Tessera e inténtalo de nuevo.
error-license-id-not-allowed = Esta clave de licencia ya no se acepta.
error-license-no-pro-entitlement = Esta clave de licencia no incluye Tessera Pro.
error-license-too-large = Esta clave de licencia es demasiado larga.
error-license-file-unreadable = El archivo de licencia { $path } no se puede leer o no contiene una clave válida. No se ha modificado.
error-license-file-write = No se pudo escribir el archivo de licencia { $path }.
error-license-removed-meanwhile = La licencia se quitó de este equipo durante la activación, por eso la clave no se guardó. Para usar Pro, activa la clave de nuevo.
error-license-backup-exists = No se pudo apartar el archivo de licencia { $path } porque su copia de seguridad ya existe. Inténtalo de nuevo en un momento.
cli-license-status = Tessera Pro: { $status ->
        [licensed] activo
       *[free] no activo
    } (archivo de licencia { $path })
cli-license-mismatch = Aviso: este comando lee { $path } y encuentra Tessera Pro { $status ->
        [licensed] activo
       *[free] no activo
    }, a diferencia del Tessera en ejecución. Puede que usen carpetas de estado distintas.
# Pro page.
ui-pro-about-license-summary = Este programa se rige por el Acuerdo de licencia de usuario final de Tessera. Su núcleo es software libre bajo la Licencia Pública General de GNU, versión 3 o posterior. Los componentes de terceros conservan sus propias licencias. El software se proporciona «tal cual», sin garantía de ningún tipo.
ui-pro-heading = Tessera Pro
ui-pro-description = Licencia individual. Paga una vez, sin suscripción.
ui-pro-features-heading = Lo que Pro desbloquea
ui-pro-feature-custom-layouts = Diseños personalizados en JavaScript
ui-pro-feature-mcp = Servidor MCP para agentes de IA
ui-pro-feature-presets = Preajustes de diseño con nombre
ui-pro-feature-custom-layouts-detail = Escribe tus propias reglas para colocar ventanas.
ui-pro-feature-mcp-detail = Controla Tessera con agentes y herramientas compatibles.
ui-pro-feature-presets-detail = Guarda combinaciones de diseños para volver a usarlas.
ui-pro-feature-context-profiles-detail = Cambia los ajustes según el contexto de trabajo.
ui-pro-feature-sync-detail = Usa los mismos ajustes en todos tus equipos, mediante una carpeta tuya.
ui-pro-feature-window-sessions-detail = Guarda lo que está abierto y el lugar de cada ventana, y vuelve a abrirlo todo después.
ui-pro-license-heading = Tu licencia
ui-pro-status-free = Gratis: las funciones Pro están bloqueadas.
ui-pro-status-licensed = Con licencia para { $name }
ui-pro-status-licensed-generic = Con licencia
ui-pro-key-activate = Activar
ui-pro-remove-confirm = Quitar la licencia de este equipo
ui-pro-remove-effect = Las páginas de Pro desaparecen y sus funciones se detienen. No se borra nada.
ui-pro-buy = Comprar Pro
ui-pro-recover = Recuperar una clave
cli-profile-list-empty = No hay perfiles definidos en la configuración.
cli-profile-status-active = Perfil activo: { $name }
cli-profile-status-none = Ningún perfil está activo: se aplica la configuración base.
cli-profile-status-manual = Elegido a mano. Ejecuta "tessera profile auto" para que las condiciones vuelvan a elegir.
cli-profile-status-automatic = Elegido automáticamente por las condiciones de los perfiles.
cli-profile-used = El perfil { $name } está en uso hasta que ejecutes "tessera profile auto".
cli-profile-auto = Las condiciones de los perfiles vuelven a elegir el perfil activo.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = Perfiles
ui-header-desc-profiles = Un perfil cambia algunos ajustes mientras se cumplen sus condiciones. Cuando dejan de cumplirse, vuelve la configuración base.
ui-profiles-heading = Perfiles de contexto
ui-profiles-order-hint = En automático, se activa el primero en el que todo se cumple. Los botones de mover cambian el orden.
ui-profiles-use-now = Usar ahora
ui-profiles-active = Perfil activo: { $name }
ui-profiles-default = Ningún perfil está activo: se aplica la configuración base.
ui-profiles-invalid = No válido: { $reason }
ui-profiles-in-use = En uso
ui-profiles-changes = Cambia { $changes }
ui-profiles-set = { $name }: { $value }
ui-profiles-reason = { $reason ->
        [manual] Elegido por ti. Se mantiene hasta que vuelvas al modo automático.
        [matched] Es el primero de la lista en el que todo se cumple ahora.
        [settling] Otro perfil se aplicará cuando las condiciones se estabilicen.
        [held] Otro perfil espera a que la aplicación enfocada se estabilice.
       *[none] Ningún perfil cumple todas sus condiciones.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] Los monitores conectados
        [time] La hora local
        [focused-app] La aplicación enfocada
       *[network] La red
    } no se puede leer aquí, así que las condiciones sobre ello no se cumplen.
ui-pro-feature-context-profiles = Perfiles de contexto
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = Sincronización: desactivada
cli-sync-folder = Sincronización: activada, mediante { $folder }
cli-sync-machine = Este equipo: { $label } ({ $machine })
cli-sync-last-export = Última exportación: { $when }
cli-sync-last-import = Última importación: { $when }
cli-sync-never = nunca
cli-sync-ago = hace { $seconds } s
cli-sync-machines = Equipos vistos: { $machines }
cli-sync-waiting = Esperando al cliente de sincronización: { $machines }
cli-sync-conflict = Conflicto en { $key }: este equipo tiene { $local }, { $label } tiene { $remote }
cli-sync-absent = (ausente)
cli-sync-last-error = Último error: { $error }
ui-tab-sync = Sincronización
ui-header-desc-sync = Mantén tus ajustes iguales en todos los equipos mediante una carpeta compartida.
ui-sync-heading = Sincronizar entre equipos
ui-sync-description = Usa los mismos ajustes en macOS, Windows y Linux mediante una carpeta propia.
ui-sync-folder-unset = Ninguna carpeta elegida
ui-sync-disable = Desactivar
ui-sync-status-idle = Al día
ui-sync-status-waiting-client = Esperando a que el cliente de sincronización entregue: { $machines }
ui-sync-take-local = Conservar este valor
ui-sync-take-remote = Usar el de { $label }
ui-sync-restored = Estos archivos o carpetas ya no existían, así que Tessera recuperó lo último que sincronizó.
ui-sync-conflict-notice = No se ha perdido nada. Hasta que elijas, cada equipo conserva su valor. Los demás cambios de ambos equipos ya se han aplicado.
ui-sync-privacy-note = La carpeta guarda tus ajustes en archivos de texto sin cifrar. Las sesiones guardadas nombran las aplicaciones que usas.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = Sesiones de ventanas
ui-header-desc-window-sessions = Guarda las aplicaciones abiertas y dónde está cada ventana, y restáuralas después.
ui-window-sessions-heading = Guardar sesión actual
ui-window-sessions-name = Nombre
ui-window-sessions-name-help = Letras minúsculas, números y guiones.
ui-window-sessions-launch-missing-help = Al restaurar, abre las aplicaciones instaladas que no están abiertas.
ui-window-sessions-saved-heading = Sesiones guardadas
ui-window-sessions-empty = No hay sesiones guardadas
ui-window-sessions-misnamed = Archivos que no aparecen en la lista: { $files }. El nombre de una sesión solo puede tener letras minúsculas de la a a la z, números y guiones, con un máximo de 64 caracteres.
ui-window-sessions-delete-confirm = Se eliminará la sesión «{ $name }». Las aplicaciones y las ventanas no cambian.
ui-window-sessions-entries = { $count ->
    [one] { $count } ventana
   *[other] { $count } ventanas
}
ui-window-sessions-saved-at = { $entries } · guardada el { $date }
ui-window-sessions-report = Última restauración: { $name }
ui-window-sessions-outcome-placed = Colocada
ui-window-sessions-outcome-already-placed = Ya estaba en su sitio
ui-window-sessions-outcome-launched = Abierta y colocada
ui-window-sessions-outcome-not-launchable = No se encontró para abrir
ui-window-sessions-outcome-not-running = No está abierta
ui-window-sessions-outcome-unmanaged = No es una ventana de aplicación; omitida
ui-window-sessions-outcome-timed-out = No apareció a tiempo
ui-window-sessions-outcome-output-missing = Falta el monitor; colocada en el monitor principal
ui-window-sessions-outcome-workspace-unsupported = Espacio de trabajo no admitido en este sistema o esta pantalla
ui-window-sessions-outcome-failed = No se pudo colocar
ui-tray-restore-session = Restaurar sesión
cli-session-list-empty = No hay sesiones de ventanas guardadas.
error-lease-pending = Esta clave de licencia necesita activación en línea en este equipo.
error-lease-too-large = La concesión del puesto es demasiado larga.
error-lease-malformed = La concesión del puesto no tiene un formato válido. Activa la clave de nuevo.
error-lease-unknown-key-id = La concesión del puesto se firmó con una clave que esta versión no conoce. Actualiza Tessera.
error-lease-bad-signature = La concesión del puesto tiene una firma no válida. Activa la clave de nuevo.
error-lease-unsupported-version = La concesión del puesto usa un formato que esta versión no admite. Actualiza Tessera.
error-lease-seat-mismatch = La concesión del puesto pertenece a otro equipo o puesto. Activa la clave de nuevo.
error-lease-lifetime-too-long = La concesión del puesto dura más de lo permitido. Activa la clave de nuevo.
error-lease-future-issued = La concesión del puesto se emitió en el futuro. Comprueba el reloj del sistema.
error-lease-expired = La concesión del puesto ha caducado. Conéctate a internet para que Tessera pueda renovarla.
error-lease-clock-rollback = El reloj del sistema va por detrás de la última hora de confianza. Corrige el reloj. Si ya es correcto, conéctate a internet para usar Tessera Pro.
error-seat-damaged = El registro de instalación está dañado. Vuelve a activar la clave.
error-seat-confirm = ¿Quieres volver a activar la clave aunque esto pueda usar otro de tus 3 puestos?
ui-pro-install-yes = Sí
error-seat-store-locked = El almacén de credenciales del sistema está bloqueado. Desbloquéalo e inténtalo de nuevo.
error-seat-store-waiting = Esperando al almacén de credenciales del sistema. Responde a la solicitud de acceso si aparece.
error-seat-store-denied = No se pudo acceder al almacén de credenciales del sistema. Comprueba los ajustes de acceso e inténtalo de nuevo.
error-seat-issuer-unreachable = No se puede contactar con el servicio de activación. Comprueba la conexión a internet e inténtalo de nuevo.
error-seat-issuer-uncertain = El servicio de activación no respondió a tiempo. Inténtalo de nuevo: se reanudará la misma solicitud.
error-seat-issuer-unavailable = El servicio de activación no está disponible. Inténtalo más tarde.
error-seat-invalid-key = El servicio de activación no reconoce esta clave de licencia.
error-seat-update-required = Esta versión de Tessera ya no puede renovar su puesto. Actualiza Tessera.
error-seat-rate-limited = Demasiadas solicitudes de activación. Inténtalo de nuevo en unos minutos.
error-seat-license-inactive = Esta licencia ya no está activa.
error-seat-exists = Este equipo ya ocupa un puesto para esta clave, pero falta su credencial local. El puesto se libera cuando termina su concesión; inténtalo entonces o usa la página de recuperación.
error-seat-limit-reached = Los 3 puestos de esta licencia están en uso. Desactiva Tessera en otro equipo e inténtalo de nuevo cuando termine su concesión, no antes de { $time }.
error-seat-cloned = Este puesto se copió a otro equipo, así que se ha suspendido. Activa la clave de nuevo en este equipo.
error-seat-inactive = El puesto de este equipo se ha liberado. Activa la clave de nuevo para usar Tessera Pro aquí.
ui-pro-activation-note = La activación se hace en línea y usa uno de los 3 puestos de la licencia. Tessera renueva el puesto cada 7 días y funciona sin conexión.
ui-pro-license-waiting = Esperando al almacén de credenciales del sistema o al servicio de activación. Es posible que el sistema te pida desbloquear el almacén. Tessera sigue organizando tus ventanas.
ui-pro-lease-until = Concesión del puesto válida hasta { $time }
ui-pro-deactivate-confirm = Liberar el puesto de este equipo
ui-pro-data-retained = ¿Ya has usado Pro en este equipo? Tus sesiones, perfiles, diseños personalizados y preajustes siguen guardados y vuelven a estar disponibles cuando lo activas.
ui-pro-remove-note = Quitar la clave funciona sin conexión y no libera el puesto; desactiva primero para dejarlo libre para otro equipo.
cli-license-lease = Concesión del puesto válida hasta { $time }

ui-mcp-tool-description-get-tiling-state = Diseño actual, proporción y cantidad de ventanas principales y estado de mosaico.
ui-mcp-tool-description-list-windows = Ventanas administradas y ubicación; no se exponen sus títulos.
ui-mcp-tool-description-list-workspaces = Áreas de trabajo conocidas por el backend.
ui-mcp-tool-description-list-outputs = Pantallas conectadas con identificadores y geometría.
ui-mcp-tool-description-get-active-window = Ventana enfocada, si existe.
ui-mcp-tool-description-get-capabilities = Qué puede observar y cambiar el backend en ejecución.
ui-mcp-tool-description-get-reconciliation = Si los marcos observados coinciden con las posiciones solicitadas.
ui-mcp-tool-description-select-layout = Selecciona un diseño por clave.
ui-mcp-tool-description-select-custom-layout = Selecciona un diseño personalizado por clave.
ui-mcp-tool-description-cycle-layout = Cambia al siguiente o anterior diseño configurado.
ui-mcp-tool-description-set-main-ratio = Define la proporción del panel principal.
ui-mcp-tool-description-adjust-main-pane = Amplía o reduce el panel principal según el paso configurado.
ui-mcp-tool-description-focus-direction = Enfoca la ventana vecina en una dirección.
ui-mcp-tool-description-swap-direction = Intercambia la ventana enfocada con su vecina en una dirección.
ui-mcp-tool-description-focus-main = Enfoca el panel principal.
ui-mcp-tool-description-swap-main = Intercambia la ventana enfocada con el panel principal, o viceversa.
ui-mcp-tool-description-swap-windows = Intercambia dos ventanas por identificador. Dos ventanas en mosaico en pantallas distintas también intercambian de pantalla.
ui-mcp-tool-description-move-window-to-output = Mueve una ventana a otra pantalla.
ui-mcp-tool-description-throw-focused-to-workspace = Mueve la ventana enfocada a un área de trabajo.
ui-mcp-tool-description-set-tiling = Activa o desactiva el mosaico.
ui-mcp-tool-description-focus-window = Enfoca una ventana por identificador.
ui-mcp-tool-description-set-window-floating = Define el estado flotante de una ventana.
ui-mcp-tool-description-set-window-sticky = Muestra una ventana en todas las áreas de trabajo.
ui-mcp-tool-description-move-window-to-workspace = Mueve una ventana a un área de trabajo.
ui-mcp-tool-description-restore-last-arrangement = Restaura la disposición anterior al cambio previo del agente.
ui-mcp-tool-description-assign-scratchpad = Asigna la ventana enfocada al cajón flotante.
ui-mcp-tool-description-toggle-scratchpad = Muestra u oculta el cajón asignado.
ui-mcp-tool-description-toggle-zoom-focused = Amplía o restaura la ventana enfocada en mosaico.
ui-mcp-tool-description-focus-previous-window = Enfoca la ventana enfocada anteriormente.
ui-mcp-tool-description-select-previous-workspace = Vuelve al área de trabajo activa anterior.
ui-mcp-tool-description-toggle-presentation-mode = Alterna modo presentación: silencia HUD, oculta cajón y aplica espacios inteligentes.
ui-mcp-tool-description-list-presets = Enumera los ajustes preestablecidos de diseño guardados.
ui-mcp-tool-description-save-preset = Guarda la disposición actual como ajuste con nombre.
ui-mcp-tool-description-apply-preset = Aplica un ajuste guardado al área de trabajo activa.
ui-mcp-tool-description-equalize-splits = Restablece las proporciones de paneles y divisiones por igual.
ui-mcp-tool-description-flip-bsp-split = Invierte la orientación de la división BSP enfocada.
ui-mcp-tool-description-set-main-pane-count = Define la cantidad de ventanas del panel principal.
ui-mcp-tool-description-focus-same-app = Enfoca la ventana siguiente o anterior de la misma aplicación.
ui-mcp-tool-description-save-focused-window-rule = Guarda una regla flotante o en mosaico para la ventana enfocada.
ui-mcp-tool-description-apply-batch = Aplica atómicamente hasta 8 comandos que modifican el estado.
ui-mcp-tool-description-session-rules = Reglas de ventanas flotantes y de espacios de trabajo; los patrones de título de ventana se ocultan.
ui-mcp-tool-description-config-current = Las preferencias en vigor.
ui-profiles-automatic = Elegir el perfil automáticamente
ui-sync-folder = Carpeta
ui-sync-now = Sincronizar ahora
ui-sync-conflicts = Cambió en ambos equipos
ui-pro-feature-window-sessions = Sesiones de ventanas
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
ui-sync-change = Cambiar carpeta…
ui-sync-start = Elige una carpeta que ya copie tu servicio en la nube para empezar a sincronizar.
ui-sync-saved = Último guardado el { $date }
ui-sync-update-other = Actualiza Tessera en ese equipo. Hasta entonces no se intercambia ni se pierde nada.
ui-sync-retire = ¿Ya no usas ese equipo? Elimina la carpeta que empieza por { $id } en { $path }.
ui-sync-newer = Usa una versión más reciente de Tessera
ui-sync-received = Último cambio recibido hace { $minutes } min
ui-sync-unreachable = Tessera no encuentra la carpeta
ui-sync-missing-detail = Tus ajustes siguen vigentes y se sincronizarán cuando vuelva.
ui-sync-retry = Volver a buscar
ui-sync-out-of-reach = No disponible
ui-sync-wait-folder = Esperando la carpeta
ui-sync-update-here = Actualiza Tessera en este equipo. Hasta entonces no se intercambia ni se pierde nada.
ui-sync-wait-update = Esperando la actualización de los otros equipos
ui-sync-computers = Equipos
ui-sync-alone = Elige la misma carpeta en el otro equipo con Tessera Pro.
ui-sync-gap = Espacio entre ventanas
ui-sync-layouts = Diseños y ciclo
ui-sync-cycle = Tu ciclo de diseños
ui-sync-this = Este equipo · { $status }
ui-sync-choice = Elige el valor de los ajustes que cambiaron en ambos equipos
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = La combinación base 1 usa la tecla adecuada en cada sistema:
ui-sync-monitors-note = Cuáles son y el diseño de cada uno
ui-sync-edges-note = La de este equipo y la de cada monitor
ui-sync-style-note = Cada sistema tiene el suyo
ui-sync-tiling-note = Activarlo o desactivarlo aquí no afecta a los demás equipos
ui-sync-unknown = Diseño desconocido
ui-sync-unknown-id = Diseño desconocido ({ $id })
ui-sync-empty-cycle = Sin diseños
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = Aún no hay otro equipo
ui-sync-here = Aquí: { $value }
ui-sync-there = { $label }: { $value }
ui-sync-removed = Aquí se omitieron caracteres que no se pueden mostrar. El valor guardado los conserva.
ui-sync-shared = Se envía a todos los equipos
ui-sync-rules = Reglas de ventanas
ui-sync-shortcuts = Atajos
ui-sync-sessions = Sesiones de ventanas y perfiles de contexto
ui-sync-local = Se queda en este equipo
ui-sync-monitors = Monitores
ui-sync-edges = Distancia a los bordes de la pantalla
ui-sync-style = Estilo de Preferencias
ui-sync-tiling = Organizar ventanas
ui-sync-paths = Rutas de carpetas y archivos
ui-sync-permissions = Clave de licencia y permisos de agentes
ui-mcp-action-apply-batch = Agrupar cambios
ui-mcp-action-list-windows = Ver las ventanas, sin sus títulos
ui-mcp-action-get-active-window = Ver la ventana activa
ui-mcp-action-focus-window = Enfocar una ventana
ui-mcp-action-focus-direction = Enfocar la ventana contigua
ui-mcp-action-focus-main = Enfocar el panel principal
ui-mcp-action-focus-previous-window = Volver a la ventana anterior
ui-mcp-action-focus-same-app = Enfocar otra ventana de la misma aplicación
ui-mcp-action-swap-direction = Intercambiar con la ventana contigua
ui-mcp-action-swap-main = Intercambiar con el panel principal
ui-mcp-action-swap-windows = Intercambiar dos ventanas
ui-mcp-action-set-window-floating = Dejar flotante u organizar
ui-mcp-action-set-window-sticky = Fijar en todos los espacios
ui-mcp-action-toggle-zoom-focused = Ampliar la ventana activa
ui-mcp-action-assign-scratchpad = Guardar en el cajón
ui-mcp-action-toggle-scratchpad = Mostrar u ocultar el cajón
ui-mcp-action-get-tiling-state = Ver el diseño actual
ui-mcp-action-list-presets = Ver ajustes guardados
ui-mcp-action-get-reconciliation = Comprobar posiciones
ui-mcp-action-select-layout = Elegir diseño
ui-mcp-action-select-custom-layout = Elegir diseño personalizado
ui-mcp-action-cycle-layout = Cambiar de diseño
ui-mcp-action-apply-preset = Aplicar una disposición guardada
ui-mcp-action-set-main-ratio = Fijar tamaño del panel principal
ui-mcp-action-adjust-main-pane = Ajustar el panel principal
ui-mcp-action-set-main-pane-count = Fijar número de ventanas principales
ui-mcp-action-equalize-splits = Igualar tamaños
ui-mcp-action-flip-bsp-split = Girar división
ui-mcp-action-restore-last-arrangement = Deshacer el último cambio del agente
ui-mcp-action-list-workspaces = Ver espacios de trabajo
ui-mcp-action-list-outputs = Ver monitores
ui-mcp-action-move-window-to-output = Mover a otro monitor
ui-mcp-action-move-window-to-workspace = Mover a otro espacio
ui-mcp-action-throw-focused-to-workspace = Enviar la ventana activa a un espacio
ui-mcp-action-select-previous-workspace = Volver al espacio anterior
ui-mcp-action-session-rules = Ver reglas
ui-mcp-action-config-current = Ver preferencias
ui-mcp-action-get-capabilities = Ver qué permite el sistema
ui-mcp-action-save-focused-window-rule = Crear regla para la ventana
ui-mcp-action-save-preset = Guardar disposición
ui-mcp-action-set-tiling = Activar o desactivar la organización
ui-mcp-action-toggle-presentation-mode = Modo de presentación
ui-mcp-subject-windows = Ventanas
ui-mcp-subject-layouts = Diseños
ui-mcp-subject-places = Espacios y monitores
ui-mcp-subject-settings = Ajustes de Tessera
ui-mcp-subject-monitors = Monitores
ui-mcp-level-none = Nada
ui-mcp-level-see = Ver
ui-mcp-level-change = Cambiar
ui-mcp-tools-title = Qué puede hacer un agente
ui-mcp-enabled-off = Desactivado: ningún agente puede acceder a Tessera.
ui-mcp-all-see = Un agente ve estos temas y no cambia nada.
ui-mcp-all-see-off = Al activarlo, un agente ve estos temas y no cambia nada.
ui-mcp-change-subject = Un agente ve y cambia: { $subject }.
ui-mcp-change-off = Al activarlo, un agente ve y cambia: { $subject }.
ui-mcp-see-subject = Un agente solo ve: { $subject }.
ui-mcp-see-off = Al activarlo, un agente solo ve: { $subject }.
ui-mcp-only-see = Solo ve: { $subject }.
ui-mcp-no-subject = Sin acceso: { $subject }.
ui-mcp-exceptions = Con excepciones: { $subject }.
ui-mcp-partial = Solo una parte: { $count } de { $total } acciones.
ui-mcp-word-windows = ventanas
ui-mcp-windows-none = No ve tus ventanas.
ui-mcp-windows-see = Ve cuáles están abiertas, sin los títulos.
ui-mcp-windows-change = Ve, enfoca, intercambia, amplía y guarda ventanas.
ui-mcp-word-layouts = distribuciones
ui-mcp-layouts-none = No ve la distribución actual.
ui-mcp-layouts-see = Ve la distribución actual y los ajustes predefinidos.
ui-mcp-layouts-change = Ve y cambia la distribución y ajusta los tamaños.
ui-mcp-word-places = espacios de trabajo y monitores
ui-mcp-places-none = No ve tus espacios de trabajo ni tus monitores.
ui-mcp-places-see = Ve cuáles hay.
ui-mcp-places-change = Los ve y mueve ventanas entre ellos.
ui-mcp-word-settings = ajustes
ui-mcp-settings-none = No ve tus ajustes.
ui-mcp-settings-see = Ve tus reglas y preferencias.
ui-mcp-settings-change = Las ve, crea reglas y ajustes predefinidos permanentes y pausa el mosaico.
ui-mcp-word-monitors = monitores
ui-mcp-monitors-none = No ve tus monitores.
ui-mcp-monitors-change = Los ve y mueve ventanas entre ellos.
ui-mcp-keep-one = Conserva un permiso. Usa el interruptor de arriba para bloquear todo acceso.
ui-mcp-batch-help = Hasta 8 cambios permitidos, excepto diseños personalizados y deshacer.
ui-mcp-unknown-title = Nombres desconocidos
ui-mcp-no-access = No da acceso
ui-mcp-remove = Quitar
ui-mcp-undo = Deshacer
ui-mcp-undone = Deshecho
ui-mcp-retry = Reintentar
ui-mcp-choose = Elige el tuyo y copia el texto.
ui-mcp-connect-button = Conectar un agente…
ui-mcp-which = ¿Qué agente usas?
ui-mcp-other = Otro agente
ui-mcp-terminal = Ejecuta esto en el terminal.
ui-mcp-open-claude = Abre otra sesión de Claude Code.
ui-mcp-open-codex = Abre otra sesión de Codex.
ui-mcp-file = En Claude, abre Ajustes, Desarrollador, Editar configuración. Añade esto al archivo.
ui-mcp-open-desktop = Cierra Claude por completo y vuelve a abrirlo.
ui-mcp-server = Pega esto en los ajustes del servidor MCP del agente.
ui-mcp-restart = Reinicia el agente.
ui-mcp-keep-others = Si ya hay una sección mcpServers, añade solo «tessera» y conserva las demás entradas.
ui-mcp-path-refused = Tessera está en una carpeta cuya ruta tiene uno de estos signos: $ ` % “ ” „. Los terminales de Windows los cambian, por eso no hay ningún comando para copiar. Mueve Tessera a una carpeta sin estos signos.
ui-mcp-check = Para comprobar la conexión, ejecuta
ui-mcp-active = Activo

ui-mcp-none-connected = Ningún agente conectado
ui-mcp-connected = Conexión: { $names }
ui-mcp-away = { $name } sin conexión. Último contacto { $time }. Vuelve al usarlo.
ui-mcp-reported = Cada agente indica su nombre.
ui-mcp-another = Conectar otro…
ui-mcp-unnamed = Agente sin nombre
ui-mcp-now = ahora
ui-mcp-minutes = { $count ->
    [one] hace { $count } minuto
   *[other] hace { $count } minutos
    }
ui-mcp-wait = Esperando la conexión. Aparecerá aquí.
ui-mcp-arrived = { $name } se conectó. Puedes cerrar esta ventana.

ui-mcp-recent = { $count ->
    [one] { $count } acción reciente
   *[other] { $count } acciones recientes
    }
ui-mcp-see-all = Ver todas…
ui-mcp-done = Hecho
ui-mcp-no-change = Ya estaba así
ui-mcp-refused = Rechazado
ui-mcp-unconfirmed = Sin confirmar
ui-mcp-history = Actividad de los agentes
ui-mcp-history-note = Las últimas 50 acciones desde que se inició Tessera. No se guardan los títulos de las ventanas.
ui-mcp-kept = Se conservan tus cambios posteriores.
ui-mcp-refused-count = { $count ->
    [one] { $count } rechazada
   *[other] { $count } rechazadas
}

ui-working-open = Abrir
ui-working-set = Definir atajo
ui-working-change = Cambiar
ui-working-remove = Quitar
ui-working-choose = Guardar lo que está abierto ahora…
ui-working-windows = Ventanas abiertas
ui-working-windows-help = Elige qué ventanas incluir en la sesión.
ui-working-none = No hay ventanas abiertas para guardar.
ui-working-set-for = Definir atajo para { $name }
ui-working-change-for = Cambiar el atajo de { $name }
ui-working-remove-for = Eliminar el atajo de { $name }
ui-working-pick = Elige una ventana
ui-working-one = Guardar 1 ventana
ui-working-save = Guardar { $count } ventanas
ui-working-replace = Se reemplazan las ventanas y se conserva el atajo.
ui-working-space = Las sesiones usan el espacio actual.
ui-working-refused = El sistema rechazó el atajo.



ui-pe-new = Nuevo perfil…
ui-pe-edit = Editar perfil
ui-pe-fix = Corregir…
ui-pe-up = Subir
ui-pe-down = Bajar
ui-pe-file = Ver en el archivo de configuración
ui-pe-empty = Sin perfiles. Usa los monitores, diseños y espacios actuales.
ui-pe-name = Nombre
ui-pe-slug = En el archivo · { $value }
ui-pe-when = Cuando se cumpla todo
ui-pe-connected = Monitor { $value } conectado
ui-pe-missing = Monitor { $value } desconectado
ui-pe-monitors = Monitores conectados
ui-pe-net = Red
ui-pe-network = Red · { $value }
ui-pe-mac = macOS oculta el nombre Wi-Fi. Vale cualquier red de esta interfaz.
ui-pe-windows = Tessera no lee la red en Windows.
ui-pe-offline = Sin red disponible
ui-pe-app = Aplicación activa
ui-pe-time = Horario
ui-pe-from = Inicio (hh:mm)
ui-pe-to = Fin (hh:mm)
ui-pe-mon = Lun
ui-pe-tue = Mar
ui-pe-wed = Mié
ui-pe-thu = Jue
ui-pe-fri = Vie
ui-pe-sat = Sáb
ui-pe-sun = Dom
ui-pe-changes = Qué cambia
ui-pe-layout = Diseño en { $value }
ui-pe-gap = Espacio entre ventanas (px)
ui-pe-pad = Margen de pantalla (px)
ui-pe-kept = Escrito a mano en el archivo
ui-pe-unknown = Tessera no conoce estos campos. Al guardar, se convierten en comentarios en el archivo:
ui-pe-preview = Contenido del archivo
ui-pe-save = Guardar perfil
ui-pe-delete = Eliminar perfil
ui-pe-confirm = ¿Eliminar «{ $value }»?
ui-pe-warning = También se eliminan los ajustes manuales.
ui-pe-failed = Nada cambió. { $value }
ui-pe-now = Se aplica ahora
ui-pe-true = Se cumplen las condiciones
ui-pe-false = Condiciones sin cumplir
ui-pe-manual = Elegido manualmente aunque no se cumplan las condiciones
ui-pe-first = «{ $value }» tiene prioridad
ui-pe-because = { $verdict }: { $reasons }.
ui-pe-and = { $first } y { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } está conectado
       *[other] { $names } están conectados
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } no está conectado
       *[other] { $names } no están conectados
    }
ui-pe-none-connected = ninguno de estos está conectado: { $names }
ui-pe-at-least = monitores conectados: { $count }, como mínimo { $limit }
ui-pe-at-most = monitores conectados: { $count }, como máximo { $limit }
ui-pe-in-time = { $now } está dentro de { $range }
ui-pe-out-of-time = { $now } está fuera de { $range }
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = todos los días
ui-pe-weekdays = de lunes a viernes
ui-pe-in-focus = { $name } en foco
ui-pe-not-in-focus = { $name } no está en foco
ui-pe-on-network = red { $name }
ui-pe-other-network = la red no es { $name }
ui-pe-on-interface = red por { $name }
ui-pe-other-interface = la red no pasa por { $name }
ui-pe-no-network = sin red
ui-pe-name-hidden = macOS no indica el nombre de la red Wi-Fi ({ $name })
ui-pe-name-unread = Tessera no puede leer el nombre Wi-Fi en este sistema ({ $name })
ui-pe-unread = { $fact } ({ $reason })
ui-pe-known = Conocido
ui-pe-pending = Sin observar
ui-pe-permission = Falta permiso
ui-pe-service = Servicio no disponible
ui-pe-unsupported = No disponible en este sistema
ui-pe-need-name = Asigna un nombre.
ui-pe-long = Usa hasta 64 caracteres.
ui-pe-duplicate = Nombre en uso.
ui-pe-bad-time = Elige horas distintas.
ui-pe-need-day = Selecciona un día.
ui-pe-need-when = Selecciona una condición.
ui-pe-need-set = Selecciona un cambio.
ui-pe-bad-px = Usa de 0 a 100 px.
ui-pe-invalid = Revisa los campos manuales.

ui-pe-range-overnight = de { $from } a { $to } del día siguiente, con inicio en { $days }

ui-pe-in-range = la hora está dentro de { $range }

ui-pe-out-of-range = la hora está fuera de { $range }
