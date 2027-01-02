# Machine-assisted translation; pending native-speaker review.
#
# Italian messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = Italiano
language-direction = ltr

ui-tray-state-on = Organizzazione attiva
ui-tray-state-off = Organizzazione disattivata
ui-tray-organize = Organizza finestre
ui-tray-give-permission = Concedi l’autorizzazione…
ui-tray-layout = Layout: { $layout }
ui-tray-layout-in = Layout su { $where }
ui-tray-profile = Profilo
ui-tray-profile-automatic = Automatico
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = Organizzazione in pausa: manca l’autorizzazione Accessibilità
ui-feedback-open-permissions = Concedi l’autorizzazione…
ui-tray-preferences = Preferenze…
ui-tray-quit = Esci da Tessera
ui-verbatim = { $value }
ui-tray-help = Aiuto
ui-tray-about = Informazioni e diagnostica
ui-tray-copy-report = Copia resoconto
ui-tray-reset-layouts = Ripristina i layout dalla configurazione…
ui-tray-relaunch = Riavvia Tessera
error-ui-clipboard-failed = impossibile copiare il resoconto negli appunti ({ $reason })
error-ui-license-open-failed = impossibile aprire la pagina della licenza ({ $reason })
error-ui-clipboard-no-display = impossibile copiare il resoconto negli appunti: nessuno schermo disponibile
error-ui-clipboard-not-kept = impossibile copiare il resoconto negli appunti: il compositor non ha conservato il testo copiato
ui-tray-tooltip = Tessera: { $state }, layout { $layout }
ui-tray-tooltip-permission = Tessera: organizzazione in pausa, manca l’autorizzazione Accessibilità
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = l'area di notifica non è supportata sulla piattaforma: { $platform }
error-tray-service-unavailable = servizio dell'area di notifica non disponibile: { $reason }
error-tray-spawn-failed = avvio del servizio dell'area di notifica non riuscito: { $reason }

error-layout-empty-area = l'area è vuota dopo l'applicazione dei margini
error-layout-invalid-main-pane-count = il numero di finestre nel riquadro principale deve essere almeno 1
error-layout-invalid-main-pane-ratio = la proporzione del riquadro principale deve essere un valore finito tra 0 e 1
error-layout-degenerate-geometry = l'area è troppo piccola per il layout richiesto
error-layout-floors-exceed-area = le finestre non rientrano nell'area alla loro dimensione minima
error-control-stored-no-room = il valore è salvato, ma nessuna finestra si è spostata: le finestre dello schermo non ci stanno


ui-workspace-name = Spazio di lavoro { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = il file di configurazione non è YAML valido
error-config-unknown-layout = la configurazione elenca un layout che questa versione non fornisce
error-config-unsupported-key = Tessera non conosce questa impostazione
error-config-missing-file = nessun file di configurazione trovato nella posizione prevista
error-config-read-failed = impossibile leggere il file di configurazione
error-config-save-failed = impossibile salvare il file di configurazione
error-config-serialize-failed = non è stato possibile riconvertire la configurazione in un file
error-config-save-not-editable = il file di configurazione non può essere modificato sul posto. È rimasto invariato
error-config-saved-unsynced = il file di configurazione è stato scritto, ma la sua persistenza non è confermata. Vale la configurazione scritta
error-config-changed-during-save = il file di configurazione è cambiato durante il salvataggio. Non è stato scritto nulla
error-config-invalid-regex = il pattern dell'espressione regolare del titolo della finestra non è valido
error-config-invalid-workspace-assignment = un'assegnazione delle finestre agli spazi di lavoro è malformata e non è stata applicata
error-config-invalid-workspace-layout = un'opzione di layout dello spazio di lavoro è fuori intervallo o malformata e non è stata applicata
error-config-layout-workspace-index = un layout di spazio di lavoro memorizzato ha come chiave qualcosa che non è un numero di spazio di lavoro
error-config-layout-unknown = un layout di spazio di lavoro memorizzato indica il layout { $layout }, che questa versione non include
error-config-layout-missing = una voce di layout di spazio di lavoro memorizzata non ha un layout valido
error-config-layout-ratio = un layout di spazio di lavoro memorizzato ha un rapporto del riquadro principale fuori intervallo: { $got }
error-config-layout-count = un layout di spazio di lavoro memorizzato ha un numero di finestre del riquadro principale inferiore a 1: { $got }
error-config-layout-shape = una voce di layout di spazio di lavoro memorizzata deve essere un nome di layout o una mappa, trovato { $got }
error-config-layout-outputs-shape = i layout per schermo di uno spazio di lavoro devono associare nomi di schermo a layout, trovato { $got }
error-config-layout-splits-shape = le posizioni di divisione di uno spazio di lavoro devono associare nomi di schermo a elenchi, trovato { $got }
error-config-layout-splits-range = le posizioni di divisione devono essere numeri interi da { $low } a { $high }, trovato { $got }
error-config-layout-flips-shape = le divisioni invertite di uno spazio di lavoro devono associare nomi di schermo a elenchi di true e false, trovato { $got }
error-config-legacy-glob-window-title = i pattern del titolo della finestra richiedono espressioni regolari. Aggiorna manualmente i pattern glob legacy
error-config-unknown-language = la configurazione indica una lingua che questa versione non include. Viene seguita la lingua del sistema
error-config-unknown-preference-value = la configurazione assegna a un'impostazione un valore che questa versione non conosce. Viene usato il valore predefinito
error-config-unknown-layout-shortcut = La scorciatoia { $field } richiede un layout integrato.
error-config-invalid-shortcut = la configurazione delle scorciatoie non è valida
error-config-invalid-chord-empty = la scorciatoia di { $field } ha un modificatore, un tasto o un gruppo di modificatori vuoto
error-config-invalid-chord-unknown-group = la scorciatoia di { $field } usa il gruppo di modificatori non definito { $group }
error-config-invalid-chord-duplicate-group = la scorciatoia di { $field } usa due volte il gruppo di modificatori { $group }
error-config-invalid-chord-unknown-key = la scorciatoia di { $field } usa il tasto non definito { $key }
error-config-invalid-expected-mod-and-key = la scorciatoia di { $field } richiede un gruppo di modificatori e un tasto, entrambi come testo
error-config-invalid-expected-binding-value = la scorciatoia di { $field } deve essere false o una mappa con gruppo di modificatori e tasto
error-config-invalid-extension-shadows-chord = i campi aggiuntivi di { $field } non devono usare i nomi mod o key
error-config-invalid-expected-modifier-list = il gruppo di modificatori { $field } deve essere un elenco
error-config-invalid-expected-modifier-strings = il gruppo di modificatori { $field } deve contenere solo valori di testo
error-config-invalid-default-binding-removed = la scorciatoia { $field } è stata rimossa. Disattivala invece
error-config-invalid-unknown-command = { $field } non è un comando di questa versione
error-config-invalid-duplicate-chord = la scorciatoia di { $field } è già usata da un altro comando
error-config-invalid-expected-sequence = { $field } deve essere un elenco
error-config-invalid-expected-identity-or-mapping = ogni voce di { $field } deve essere un identificatore o una mappa
error-config-invalid-expected-window-title-strings = i titoli di finestra in { $field } devono essere testo
error-config-invalid-expected-window-title-sequence = i titoli di finestra in { $field } devono essere un elenco
error-config-invalid-expected-identity = ogni voce di { $field } richiede un id o un'identità non vuota
error-config-invalid-unrecognized-identity-keys = una voce di { $field } usa chiavi di identità sconosciute ({ $found }). Chiavi accettate: { $accepted }
error-config-invalid-unmatched-extension-template = una regola in { $field } ha campi aggiuntivi e andrebbe persa. Rimuovila prima in modo esplicito
error-config-invalid-preference-type = l'impostazione { $field } ha un valore del tipo sbagliato
error-config-invalid-preferences-unreadable = le impostazioni di { $field } non possono essere lette: { $detail }
error-config-invalid-percentage-out-of-range = l'impostazione { $field } deve essere una percentuale da { $min } a { $max }
error-config-invalid-null-value = l'impostazione { $field } non può essere nulla
error-config-invalid-resize-step-refused = l'impostazione { $field } non accetta passi di ridimensionamento
error-config-invalid-layouts-refused = l'impostazione { $field } non accetta layout
# --- Application startup and runtime diagnostics ---

error-app-config-path = impossibile determinare il percorso del file di configurazione
error-app-config-migration = Impossibile spostare la configurazione nella nuova cartella
error-app-config-load = impossibile caricare il file di configurazione
error-app-config-save = impossibile salvare il file di configurazione
error-app-config-save-open = Impossibile salvare. La modifica vale ora e Tessera riprova. Se ricarichi la configurazione prima, la modifica va persa.
log-info-app-config-defaults = nessun file di configurazione trovato. Vengono usati i valori predefiniti integrati
log-info-app-config-migrated = configurazione spostata da { $from } a { $to }
log-info-app-config-linked = configurazione collegata da { $from } a { $to }
log-warning-app-config-duplicate = configurazione trovata in { $former } e in { $current }: si usa quella in { $current }
log-warning-app-language-override = la lingua richiesta non è supportata. Viene usato l'inglese
error-app-backend = impossibile inizializzare il backend di gestione delle finestre
error-app-backend-runtime = il backend di gestione delle finestre non è riuscito a completare l'operazione
error-app-backend-unsupported = il backend di gestione delle finestre non supporta questa operazione
error-app-output-without-window = quello schermo non ha finestre da attivare
error-app-backend-unsupported-picker = selettore di finestre
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = la funzionalità per questa operazione non è disponibile in questa sessione
error-app-backend-missing-operation = il backend di gestione delle finestre non offre un'operazione necessaria all'organizzazione
error-app-tiling-needs-permission = L’organizzazione richiede il permesso di Accessibilità, che non è ancora stato concesso.
error-app-kwin-service-name-taken = un altro processo possiede già app.tesseratiling.Tessera.KWin sul bus di sessione, quindi lo script di KWin parlerebbe con esso invece che con Tessera. Arresta quel processo e riavvia Tessera
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = impossibile connettersi al display X11
error-app-unavailable-x11-screen = la configurazione X11 non elenca alcuno schermo
error-app-unavailable-ewmh-atoms = impossibile leggere gli atomi EWMH
error-app-unavailable-wm-check-absent = nessun gestore di finestre EWMH in esecuzione
error-app-unavailable-wrong-wm = il gestore di finestre è { $found }, non { $expected }
error-app-unavailable-wm-query-failed = impossibile leggere il nome del gestore di finestre: { $detail }
error-app-unavailable-gnome-extension = Manca l’integrazione con GNOME. Installala con `tessera gnome-extension install`, poi esci dalla sessione e rientra
error-app-unavailable-gnome-extension-incompatible = l'estensione di integrazione Wayland di GNOME Shell è incompatibile: { $detail }
error-app-unavailable-gnome-extension-unverified = l'estensione di integrazione Wayland di GNOME Shell non è verificata: { $detail }
error-app-gnome-extension-drifted = l'estensione GNOME Shell installata è diversa dalla copia fornita con Tessera: { $detail }
error-app-gnome-extension-missing = l'estensione GNOME Shell installata non è stata trovata, quindi non può essere confrontata con la copia fornita: { $detail }
error-app-gnome-extension-unreadable = impossibile leggere l'estensione GNOME Shell installata: { $detail }
error-app-unavailable-gnome-extension-refused-peer = l'estensione di integrazione Wayland di GNOME Shell ha rifiutato questo processo come controller: { $detail }
error-app-unavailable-kwin-script = Manca l’integrazione con KDE Plasma. Installala con `tessera kwin-script install`
error-app-unavailable-kwin-script-incompatible = lo script di integrazione Wayland di KWin è incompatibile: { $detail }
error-app-unavailable-kwin-peer-unverified = il chiamante dell'integrazione KWin non è verificato come KWin: { $detail }
error-app-unavailable-missing-operation = alla sessione manca l'operazione { $operation } necessaria all'organizzazione
error-app-unavailable-inspection-failed = impossibile aprire la sessione di ispezione: { $detail }
error-app-unavailable-win32-client = impossibile avviare il client Win32: { $detail }
error-app-degraded-physical-outputs = Sono disponibili solo gli schermi fisici. Il raggruppamento degli schermi logici non è disponibile.
error-app-degraded-shortcut-inventory = xfconf-query è assente: impossibile leggere le scorciatoie XFCE già occupate
error-app-degraded-accessibility-permission = permesso di Accessibilità di macOS non concesso: impossibile spostare o ridimensionare le finestre
error-app-degraded-drag-drop-polled = il rilevamento del trascinamento delle finestre è meno efficiente su questo display
error-app-degraded-kwin-script-drifted = lo script KWin installato è di un'altra versione di Tessera: la disposizione delle finestre funziona, e aggiornare lo script aggiunge le funzioni mancanti, come le finestre che tornano al loro schermo su un'altra porta
error-app-degraded-gnome-extension-drifted = l'estensione GNOME Shell installata è di un'altra versione di Tessera: la disposizione delle finestre funziona, e aggiornare l'estensione e accedere di nuovo aggiunge le funzioni mancanti, come le finestre che tornano al loro schermo su un'altra porta
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = { $operation } non è implementata da questo adattatore
error-app-unsupported-inspection-read-only = una sessione di ispezione in sola lettura non crea istantanee
error-app-unsupported-output-not-connected = lo schermo { $output } non è connesso
error-app-unsupported-undocumented-com = è raggiungibile solo tramite interfacce COM non documentate, che Tessera non usa
error-app-unsupported-permission-required = richiede un permesso che non è stato concesso
error-app-unsupported-no-public-workspace-api = la piattaforma non ha un'API pubblica per gli spazi di lavoro, e Tessera non usa quelle private
error-app-unsupported-no-public-maximize-api = la piattaforma non ha un'API pubblica per massimizzare le finestre
error-app-unsupported-attribute-not-settable = { $attribute } non è impostabile su questa finestra
error-app-unsupported-attribute-unsupported = { $attribute } non è supportato su questa finestra
error-app-unsupported-platform-call = { $call } non è supportata (codice { $code })
error-app-unsupported-not-applied = l'operazione non è stata applicata ({ $reason })
error-app-operation-permission-required = la richiesta è stata rifiutata: è necessario un permesso
ui-autostart-approval-title = Approvazione richiesta in Elementi login
error-app-autostart-requires-approval = Consenti Tessera in Impostazioni di Sistema › Elementi login.
error-app-operation-request-failed = impossibile consegnare la richiesta
error-app-autostart-failed = impossibile modificare l’avvio all’accesso
error-app-operation-confirmation-timeout = la richiesta non è stata confermata entro il termine
error-app-operation-incomplete-observation = la richiesta è stata applicata solo in parte
error-app-operation-superseded = la richiesta è stata sostituita da una più recente
error-app-operation-external-change = la richiesta è stata superata da un'altra modifica
error-app-operation-decorations-refused = impossibile modificare la barra del titolo e il bordo di questa finestra
error-app-operation-window-fullscreen = una finestra a schermo intero non può essere spostata né ridimensionata
error-app-operation-window-fixed = la finestra ha una dimensione fissa e non può essere spostata né ridimensionata
error-app-operation-extension-disabled = l'integrazione con il gestore delle finestre è stata disattivata mentre la richiesta era in sospeso
error-app-operation-stale-epoch = la richiesta apparteneva a una connessione precedente con l'integrazione del gestore delle finestre
error-app-operation-window-not-found = la finestra non esiste più
error-app-operation-workspace-not-found = lo spazio di lavoro non esiste
error-app-lifecycle = impossibile completare il ciclo di vita dell'applicazione
error-app-decorations-restore = impossibile ripristinare la barra del titolo e il bordo di una finestra
error-app-windows-not-back = non tutte le finestre sono ancora tornate al loro posto. La finestra di un’applicazione lenta può ancora arrivare
error-app-logging-init = impossibile avviare l'output del log
error-app-command = impossibile completare il comando di organizzazione richiesto
error-command-unavailable = questa build di Tessera non include questo comando
error-app-application-id = l'applicazione ha un ID dell'applicazione inatteso
error-app-already-running = Tessera è già in esecuzione in questa sessione
error-app-service-not-running = Tessera non è in esecuzione in questa sessione, quindi non c'è nulla da ricaricare
error-app-not-running = Tessera non è in esecuzione in questa sessione. Avvialo e riprova
error-app-starting = Tessera è ancora in fase di avvio e non ha potuto eseguire il comando. Riprova tra qualche secondo
error-app-awaiting-desktop = Tessera non è ancora connesso al desktop, quindi non può disporre le finestre. Si connette da solo; dopo un arresto anomalo può servire mezzo minuto. Se non succede, esegui `tessera --debug-info` per vedere il motivo
ui-app-reopen-forwarded = Tessera è già in esecuzione. Apertura delle Preferenze nell’istanza in esecuzione
error-app-usage = gli argomenti della riga di comando non sono validi
error-app-platform-unsupported = questa piattaforma non supporta la funzionalità richiesta
error-app-tray = impossibile mostrare l'icona nell'area di notifica
error-app-platform-unsupported-backend = questa sessione desktop non ha un backend di gestione delle finestre
error-app-platform-unsupported-ui = questa piattaforma non ha un provider di interfaccia utente
error-app-gui-exe-gui-only = questo eseguibile avvia soltanto Tessera. Usa il comando tessera per la guida e gli altri comandi
error-app-command-unknown-output = il comando di organizzazione richiesto indica uno schermo sconosciuto
error-app-command-no-window = non c'è alcuna finestra attiva su cui agire
error-app-command-no-tiled-window = non c'è alcuna finestra organizzata sullo schermo attivo
error-app-command-no-output = nessuno schermo connesso corrisponde alla richiesta
error-app-command-monitor-without-workspaces = questo schermo mostra le stesse finestre in tutti gli spazi di lavoro, quindi la finestra resta qui
error-app-command-unsupported = questo comando non è supportato su questa piattaforma
error-app-command-invalid-value = al comando è stato passato un valore che Tessera non può usare
error-app-command-geometry-refused = il layout non riesce a far stare le finestre nell'area disponibile
error-app-relaunch-current-exe = impossibile leggere il percorso dell'eseguibile in esecuzione
error-app-relaunch-exec = Tessera non è riuscito a riavviarsi
error-app-not-debug-mode = questo comando non è una modalità di diagnostica
error-service-unit-status = systemd ha segnalato uno stato del servizio inatteso
error-service-timeout = il gestore dei servizi non ha risposto in tempo
cli-debug-info-config-missing = assente
cli-debug-info-config-loaded = caricata, { $diagnostics ->
        [one] { $diagnostics } diagnostica
       *[other] { $diagnostics } diagnostiche
    }
cli-debug-info-config-invalid = non valida: { $error }
cli-debug-info-ui-provider-none = nessuno ({ $error })
cli-debug-info-ui-override-unused = { $forced } non usato
cli-debug-info-monitor-primary = (principale)
cli-debug-info-desktops = { $count } (attuale { $current })
cli-debug-info-desktops-unavailable = non disponibile (questo sistema non ha un’API per i desktop)
cli-debug-info-hidden-controls-none = nessuno
cli-debug-info-not-implemented = non implementata da questo adattatore
cli-debug-info-stage-manager = Stage Manager è attivo: le finestre nascoste in altre scene possono mancare tra quelle affiancate.
cli-debug-info-ui-provider = l'interfaccia utente usa il provider { $provider }
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] l'interfaccia utente è passata al provider { $provider }
       *[other] impossibile usare { $forced }. L'interfaccia utente è passata al provider { $provider }
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    Uso: tessera [OPZIONI] [COMANDO]

    Opzioni:
      -h, --help       Mostra questo messaggio di aiuto
      --version        Mostra la versione
      --preferences    Apre le preferenze
      --autostart     Esegue in background
      --debug-info    Mostra le informazioni di diagnostica
      --log, -v       Abilita il log dettagliato

    Comandi:
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = impossibile avviare correttamente l'applicazione
error-service-command = impossibile completare il comando del servizio
error-service-entry-exec = la voce di avvio automatico non ha una riga Exec utilizzabile
error-service-not-installed = il LaunchAgent di Tessera non è installato. Esegui prima "tessera service install"
cli-mcp-disabled = il server MCP è disattivato. Imposta mcp-enabled: true nella configurazione
cli-mcp-daemon-not-running = il demone di Tessera non è in esecuzione o il suo listener MCP non è partito, quindi non c'è nulla a cui connettersi
cli-mcp-daemon-closed = il demone di Tessera ha chiuso la connessione senza rispondere. Potrebbe già servire il numero massimo di agenti MCP
cli-mcp-daemon-untrusted = il socket MCP di Tessera non è attendibile: la sua cartella o il socket non è privato per il tuo utente (proprietario o permessi), oppure ha risposto il processo di un altro utente. Non è stato inoltrato nulla
error-service-exit-status = il comando del servizio è terminato con uno stato di errore
error-service-terminated = il comando del servizio è stato terminato prima della fine
cli-service-status = LaunchAgent di Tessera: { $plist ->
        [installed] installato
       *[missing] non installato
    }. { $state ->
        [running] caricato in launchd e in esecuzione (PID { $pid })
        [loaded] caricato in launchd, fermo
       *[unloaded] non caricato in launchd, fermo
    }
cli-service-status-systemd = Servizio utente di Tessera: { $unit ->
        [installed] installato
       *[missing] non installato
    }. { $enabled ->
        [enabled] abilitato
       *[disabled] non abilitato
    }. { $state ->
        [running] in esecuzione
        [failed] in errore
        [starting] in avvio
        [stopping] in arresto
       *[stopped] fermo
    }
error-app-preferences-change = impossibile applicare la modifica delle preferenze
error-app-preferences-partial = le preferenze sono state applicate parzialmente. La configurazione in esecuzione o salvata potrebbe essere cambiata
error-app-preferences-config = impossibile applicare le preferenze alla configurazione

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Preferenze di Tessera
ui-section-layout = Layout
ui-section-scope = Ambito dell'organizzazione
ui-section-arrangement = Disposizione
ui-section-shortcuts = Scorciatoie da tastiera
ui-section-actions = Azioni
ui-label-layout = Layout predefinito
ui-label-scope = Ambito
ui-label-output = Schermo
ui-label-independent-per-output = Un layout per ogni schermo
ui-label-padding = Distanza dai bordi dello schermo
ui-label-padding-slider = Distanza dai bordi dello schermo (cursore)
ui-tooltip-padding = Lo stesso valore sui quattro lati.
ui-disabled-padding-uneven = I quattro lati hanno valori diversi. Modificali uno per uno con «{ ui-label-padding-sides }».
ui-label-padding-sides = Regola ogni lato
ui-tooltip-padding-sides = Per lasciare spazio a una barra o a un pannello su un solo lato.
ui-label-padding-each-side = Distanza su ogni lato
ui-label-padding-top = Sopra
ui-label-padding-right = Destra
ui-label-padding-bottom = Sotto
ui-label-padding-left = Sinistra
ui-label-hud-duration = Tempo sullo schermo
ui-label-hud-duration-slider = Tempo sullo schermo (cursore)
ui-tooltip-hud-duration = Da 600 a 5000 millisecondi.
ui-label-main-pane-count = Finestre nel riquadro principale
ui-label-main-pane-ratio = Dimensione del riquadro principale
ui-section-main-pane = Riquadro principale
ui-label-small-window-threshold = Larghezza e altezza inferiori a
ui-tooltip-small-window-threshold = Larghezza e altezza devono essere entrambe inferiori al valore.
ui-disabled-small-window-threshold = Attiva «{ ui-label-float-small-windows }» per impostare questo limite.
ui-limit-minimum = Il minimo è { $value }.
ui-limit-maximum = Il massimo è { $value }.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = finestre
ui-unit-milliseconds = ms
ui-unit-percent = %
ui-caption-with-unit = { $label } ({ $unit })
ui-help-number-commit = Si applica premendo Invio o uscendo dal campo.
ui-button-close = Chiudi
ui-window-minimize = Minimizza
ui-window-maximize = Massimizza
ui-label-rule-app = Applicazione
ui-action-scope-all-outputs = Tutti gli schermi
ui-action-scope-output = Uno schermo
ui-action-scope-output-named = Schermo { $name }
ui-monitor-fallback-name = Schermo { $number }
ui-action-arrangement-shared = Layout condiviso tra gli schermi
ui-action-arrangement-independent = Layout indipendente per schermo
error-ui-margin-invalid = I margini accettano numeri interi da 0 a 4294967295.
error-ui-padding-invalid = La distanza dai bordi dello schermo accetta numeri interi da 0 a 4294967295.
error-ui-main-pane-count-invalid = Il riquadro principale accetta da 1 a 32 finestre.
error-ui-main-pane-ratio-invalid = La dimensione del riquadro principale accetta numeri interi da { $min } a { $max }.
error-ui-small-window-threshold-invalid = La soglia per le finestre piccole accetta numeri interi da { $min } a { $max }.
error-ui-shortcut-accelerator-invalid = Le scorciatoie richiedono un modificatore e un tasto, come <Alt>space.
error-ui-window-rule-invalid = Le regole per le finestre sono pattern non vuoti separati da virgole.
error-ui-accent-color-invalid = I colori sono un # e sei cifre esadecimali, come #336699.

ui-layout-tall = Principale a sinistra
ui-layout-tall-right = Principale a destra
ui-layout-wide = Principale in alto
ui-layout-two-pane = Due riquadri
ui-layout-two-pane-right = Due riquadri a destra
ui-layout-three-column-left = Tre colonne a sinistra
ui-layout-middle-wide = Principale al centro
ui-layout-three-column-right = Tre colonne a destra
ui-layout-four-column-left = Quattro colonne a sinistra
ui-layout-four-column-right = Quattro colonne a destra
ui-layout-maximized = Massimizzato
ui-layout-column = Colonne
ui-layout-row = Righe
ui-layout-floating = Flottante
ui-layout-widescreen-tall = Principale a sinistra per schermo largo
ui-layout-widescreen-tall-right = Principale a destra per schermo largo
ui-layout-bsp = Divisione binaria
ui-layout-grid = Griglia
ui-layout-centered = Centrato
ui-layout-adaptive-columns = Colonne adattive

hud-layout-changed = Layout: { $name }
hud-layout-changed-in = Layout: { $name } ({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = Layout
hud-scope-changed = Ambito: { $name }
hud-arrangement-changed = Disposizione: { $name }
hud-geometry-adjusted = Il gestore delle finestre ha modificato { $requested } in { $effective }
hud-geometry-rejected = Il gestore delle finestre ha rifiutato la geometria per { $layout }
hud-window-count = { $count ->
    [one] { $count } finestra
   *[other] { $count } finestre
}
hud-window-not-placed = Impossibile posizionare { $app }
hud-mcp-agent-changed = Agenti IA connessi: { $count }

hud-window-title = HUD di Tessera
ui-no-output = Nessuno schermo rilevato

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = Applicazione
ui-header-desc-application = Come si presenta Tessera: lingua, avvio, icona e avvisi.
ui-tab-session = Spazi di lavoro e finestre
ui-header-desc-session = Cosa sta organizzando Tessera adesso. Cambia il layout di uno spazio di lavoro o sposta finestre direttamente da qui.
ui-header-desc-session-monitors = Cosa sta organizzando Tessera su ogni schermo. Cambia il layout o sposta finestre direttamente da qui.
ui-tab-layouts = Layout
ui-tab-shortcuts = Scorciatoie
ui-tab-mouse = Mouse

# General preferences pane
ui-label-window-margins = Usa margini tra le finestre
ui-tooltip-window-margins = Disattivare non cancella la dimensione scelta.
ui-label-window-margin-size = Dimensione del margine
ui-label-window-margin-size-slider = Dimensione del margine (cursore)
ui-tooltip-window-margin-size = Dimensione dei margini tra le finestre.
ui-label-smart-window-margins = Rimuovi i margini con una sola finestra
ui-tooltip-smart-window-margins = Usa tutto lo spazio quando c’è una sola finestra.
ui-disabled-smart-window-margins = Attiva «{ ui-label-window-margins }» per usare questa opzione.
ui-label-window-minimum-width = Larghezza minima
ui-tooltip-window-minimum-width = Limite per una finestra organizzata. Per far fluttuare le finestre piccole, vedi { ui-tab-rules } → { ui-label-float-small-windows }.
ui-label-window-minimum-height = Altezza minima
ui-tooltip-window-minimum-height = Limite per una finestra organizzata.
ui-label-window-max-count = Numero massimo di finestre
ui-tooltip-window-max-count = Numero massimo di finestre organizzate contemporaneamente.
ui-label-new-windows-to-main = Apri le nuove finestre nel riquadro principale
ui-tooltip-new-windows-to-main = La nuova finestra entra nel riquadro principale del layout.
ui-section-return-monitors = Monitor
ui-label-return-monitor = Riporta le finestre al loro posto quando ricolleghi un monitor
ui-return-monitor-workspace = Ogni finestra aperta torna al monitor, allo spazio di lavoro e alla posizione originali.
ui-return-monitor-place = Ogni finestra aperta torna al monitor e alla posizione originali.
ui-label-follow-space-thrown-windows = Segui la finestra nello spazio di lavoro di destinazione
ui-tooltip-follow-space-thrown-windows = Disattivato: resti dove sei e la finestra si sposta da sola.
ui-tooltip-independent-per-output = Disattivato: tutti gli schermi usano lo stesso layout.
ui-tooltip-independent-per-output-on = Attivato: ogni schermo ha il proprio layout.
ui-label-disable-padding-on-builtin-display = Rimuovi i bordi sullo schermo integrato
ui-tooltip-disable-padding-on-builtin-display = Mantiene la spaziatura sugli schermi esterni.
ui-label-restore-layouts-on-launch = Ripristina i layout all'avvio
ui-tooltip-restore-layouts-on-launch = Ripristina l’organizzazione dell’ultima sessione.
ui-label-show-tray-icon = Mostra l'icona nell'area di notifica
ui-label-autostart = Avvia all'accesso alla sessione
ui-tooltip-show-tray-icon = Senza l'icona, apri Tessera dal menu delle applicazioni.
ui-label-show-menubar-icon = Mostra l'icona nella barra dei menu
ui-tooltip-show-menubar-icon = Senza l'icona, apri Tessera dal Finder o da Spotlight.
ui-tooltip-autostart = Apre Tessera automaticamente quando accedi al desktop.
ui-label-ignore-menu-bar = Usa l’area riservata dai pannelli
ui-label-ignore-menu-bar-gnome = Usa l’area riservata dai pannelli di GNOME
ui-label-ignore-menu-bar-plasma = Usa l’area riservata dai pannelli di Plasma
ui-label-ignore-menu-bar-xfce = Usa l’area riservata dai pannelli di XFCE
ui-label-ignore-menu-bar-windows = Usa l’area riservata dai pannelli di Windows
ui-tooltip-ignore-menu-bar = Le finestre possono stare sotto i pannelli e le barre di sistema.
ui-tooltip-ignore-menu-bar-macos = Può posizionare le finestre sotto la barra dei menu e il Dock.
ui-label-enables-layout-hud = Al cambio di layout
ui-tooltip-enables-layout-hud = Mostra il nome e il disegno del layout scelto.
ui-label-enables-layout-hud-on-space-change = Al cambio di spazio di lavoro
ui-tooltip-enables-layout-hud-on-space-change = Mostra il nome dello spazio attivo.
ui-label-enables-window-count-hud = Includi il numero di finestre
ui-tooltip-enables-window-count-hud = Aggiunge il conteggio all'avviso.
ui-label-notification-style = Mostra gli avvisi in
ui-notification-style-system-help = Restano nel centro notifiche.
ui-notification-style-system = Notifiche di sistema
ui-notification-style-system-macos = Notifiche di macOS
ui-notification-style-system-windows = Notifiche di Windows
ui-notification-style-system-gnome = Notifiche di GNOME
ui-notification-style-system-plasma = Notifiche di Plasma
ui-notification-style-system-xfce = Notifiche di XFCE
ui-notification-style-overlay-help = Una scheda breve al centro dello schermo, con il disegno del layout.
ui-notification-style-hud = Messaggio a schermo (HUD)
ui-label-language = Lingua
ui-tooltip-language = Automatica segue la lingua del sistema.
ui-language-auto = Automatica (segui il sistema)
ui-label-theme = Tema
ui-description-theme = Segui il sistema corrisponde all’aspetto del sistema.
ui-choice-theme-auto = Segui il sistema
ui-choice-theme-light = Chiaro
ui-choice-theme-dark = Scuro
ui-label-accent-follow = Segui il colore del sistema
ui-description-accent-follow = Usa il colore di evidenza del sistema operativo. Disattiva per scegliere un colore.
ui-label-accent-color = Colore di evidenza
ui-description-accent-color-locked = Disattiva «Segui il colore del sistema» per scegliere un colore.
ui-description-accent-color = Il colore usato da evidenziazioni e anteprime.
ui-label-window-decorations = Barre del titolo e bordi
ui-window-decorations-keep = Mantieni su tutte le finestre
ui-window-decorations-hide-tiled = Nascondi sulle finestre organizzate
ui-window-decorations-hide-tiled-help = La finestra organizzata usa tutto lo spazio. Le finestre flottanti mantengono le proprie.
ui-unavailable-workspace-move = Questo sistema non consente di spostare una finestra su un altro spazio di lavoro, quindi questa opzione non è disponibile.
ui-workspace-assignments-unsupported = Il sistema di finestre non permette a Tessera di inviare una finestra a uno spazio di lavoro, quindi le assegnazioni di spazio non sono disponibili.
ui-decorations-refused-client-side = { $count ->
    [one] Una finestra organizzata mantiene la barra del titolo: disegna una propria barra del titolo.
   *[other] { $count } finestre organizzate mantengono la barra del titolo: disegnano una propria barra del titolo.
}
ui-decorations-refused-fullscreen = { $count ->
    [one] Una finestra organizzata mantiene le decorazioni finché è a schermo intero. Vengono nascoste in seguito.
   *[other] { $count } finestre organizzate mantengono le decorazioni finché sono a schermo intero. Vengono nascoste in seguito.
}
ui-decorations-refused-shaped = { $count ->
    [one] Una finestra organizzata mantiene le decorazioni: ha una forma personalizzata e il gestore di finestre non modifica mai le decorazioni di una finestra di questo tipo.
   *[other] { $count } finestre organizzate mantengono le decorazioni: hanno una forma personalizzata e il gestore di finestre non modifica mai le decorazioni di finestre di questo tipo.
}
ui-decorations-refused-window-type = { $count ->
    [one] Una finestra organizzata è di un tipo che il gestore di finestre non decora mai (desktop, dock o schermata iniziale).
   *[other] { $count } finestre organizzate sono di un tipo che il gestore di finestre non decora mai (desktop, dock o schermata iniziale).
}

# Layouts preferences pane
ui-label-add-layout = Aggiungi layout
ui-button-add-layout = Aggiungi layout…
ui-layouts-added = { $name } aggiunto alla fine del ciclo.
ui-label-remove-layout = Rimuovi { $name } dal ciclo
ui-label-move-layout = Sposta { $name }
ui-layouts-move = Sposta…
ui-layouts-move-start = Sposta all'inizio
ui-layouts-move-earlier = Sposta prima
ui-layouts-move-later = Sposta dopo
ui-layouts-move-end = Sposta alla fine
ui-label-open-custom-layouts-folder = Cartella dei layout
ui-layouts-custom-error-title = Errore in un layout personalizzato
ui-button-open-custom-layouts-folder = Apri cartella
ui-button-relaunch-now = Riavvia ora
ui-label-test-notification = Prova avviso
ui-help-test-notification = Mostra subito un avviso di esempio nella posizione scelta.
ui-button-test-notification = Prova avviso
ui-test-notification-message = Gli avvisi di Tessera appaiono così.
ui-label-window-resize-interval = Passo di ridimensionamento
ui-tooltip-window-resize-interval = Di quanto ogni scorciatoia ingrandisce o riduce il riquadro principale.
error-ui-window-resize-interval = Inserisci una percentuale compresa tra 1 e 100.

# Floating preferences pane
ui-label-floating-is-blacklist = Finestre senza regola
ui-label-float-small-windows = Rendi flottanti le finestre piccole
ui-tooltip-float-small-windows = Vale per qualsiasi applicazione. Larghezza e altezza devono essere inferiori al valore. Il minimo per organizzare si trova in { ui-tab-layouts } → { ui-label-window-minimum-width }.

# Mouse preferences pane
ui-label-mouse-follows-focus = Sposta il puntatore sulla finestra attivata
ui-tooltip-mouse-follows-focus = Quando cambi finestra con la tastiera, il puntatore va al suo centro.
ui-label-focus-follows-mouse = Attiva la finestra sotto il puntatore
ui-tooltip-focus-follows-mouse = Passare il puntatore su una finestra attiva l'immissione da tastiera in quella finestra.
ui-label-mouse-swaps-windows = Scambia le posizioni trascinando una finestra
ui-tooltip-mouse-swaps-windows = Rilasciando su un’altra finestra le due si scambiano di posto.
ui-label-mouse-resizes-windows = Regola la divisione trascinando un bordo
ui-button-open-shortcuts = Apri Scorciatoie
ui-tooltip-mouse-resizes-windows = La divisione tra le finestre segue il trascinamento.
ui-diagram-mouse-follows-focus = Il puntatore salta al centro della finestra attivata.
ui-diagram-focus-follows-mouse = La finestra sotto il puntatore diventa quella attiva, senza clic.
ui-diagram-mouse-swaps-windows = Due finestre si scambiano di posto.
ui-diagram-mouse-resizes-windows = La divisione tra due finestre si sposta.

# Debug preferences pane
ui-label-show-debug-info = Mostra le informazioni di debug
ui-tooltip-show-debug-info = Dettagli tecnici aggiuntivi nel registro.
ui-button-copy-debug-info = Copia il resoconto
ui-tooltip-copy-debug-info = Copia negli appunti i dati diagnostici di sistema, schermo e layout
ui-preferences-unconnected = Queste impostazioni non sono ancora collegate a questa sessione. Le modifiche non possono essere salvate.
error-ui-preference-number = Inserisci un numero intero compreso tra 0 e 4294967295.
error-ui-adwaita-init-failed = inizializzazione di libadwaita non riuscita: { $reason }
error-notification-unsupported-platform = le notifiche di sistema non sono supportate su questa piattaforma
error-notification-hud-unavailable = la sovrapposizione delle notifiche dell'HUD non è disponibile
error-notification-delivery-failed = recapito della notifica non riuscito ({ $reason })
error-notification-server-silent = il server delle notifiche non ha risposto all’ultimo recapito
ui-hint-screen-padding-asymmetric = La spaziatura dello schermo è diversa per ciascun lato, quindi viene mostrata come configurata e non può essere modificata qui. Per cambiarla, modifica il file di configurazione.
ui-label-floating-applications = Pattern di classe delle applicazioni
error-ui-rule-empty = Inserisci un pattern non vuoto e seleziona un'applicazione prima di aggiungere un titolo.
ui-debug-no-snapshot = Questa sessione non ha fornito alcuna istantanea diagnostica.
ui-feedback-retry = Riprova
ui-feedback-retry-saved = Salvato.
ui-change-no-answer = La sessione non ha risposto in tempo; la modifica non è stata applicata.
ui-toast-tiling-on = Organizzazione attivata.
ui-toast-tiling-off = Organizzazione disattivata.
ui-feedback-retry-failed = Ancora non salvato.
ui-feedback-not-saved = Impossibile salvare
ui-feedback-not-saved-detail-hint = La modifica resta sullo schermo, ma non è ancora stata salvata. Il motivo è in Informazioni e diagnostica.
ui-feedback-not-saved-toast = Impossibile salvare. La modifica vale ora, ma non è ancora stata scritta.
ui-feedback-rule-not-saved-toast = Impossibile salvare. Le regole restano come prima.
ui-preference-draft-not-saved = Non salvato né confermato. Il valore mostrato in questo controllo è una bozza non applicata.
ui-preference-pending = { $control }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = Usa combinazioni di tasti GTK come <Control><Alt>Return. Svuota un campo per disabilitare il comando.
ui-shortcut-disabled = Disabilitata
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = Maiusc
ui-key-super = Super
ui-key-win = Win
ui-key-space = Spazio
ui-key-return = Invio
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = Backspace
ui-key-delete = Canc
ui-key-insert = Ins
ui-key-home = Home
ui-key-end = Fine
ui-key-page-up = Pag su
ui-key-page-down = Pag giù
ui-shortcut-change = Cambia
ui-shortcut-disable = Disattiva
ui-shortcut-dialog-restore = Ripristina predefinito
ui-shortcuts-filter = Cerca scorciatoia
ui-shortcuts-filter-placeholder = Es.: layout o spazio
ui-shortcuts-group-layouts = Layout
ui-shortcuts-group-windows = Finestre
ui-shortcuts-group-monitors = Schermi
ui-shortcuts-group-areas = Spazi di lavoro
ui-shortcuts-group-session = Sessione
ui-shortcuts-group-conflicts = Conflitti
ui-shortcuts-not-registered-title = Scorciatoie non registrate
ui-shortcuts-not-registered = Le scorciatoie non sono registrate sul desktop: non è stato possibile verificare i conflitti e le combinazioni potrebbero non funzionare.
ui-shortcuts-integration-disconnected = L’integrazione con il gestore delle finestre è disconnessa. Le modifiche sono salvate e le scorciatoie verranno registrate di nuovo quando si riconnette.
ui-shortcuts-filter-all = Tutti
ui-shortcuts-filter-primary = Principali
ui-shortcuts-filter-conflicts = Conflitti ({ $count })
ui-shortcuts-more = Altro…
ui-shortcuts-bases-title = Combinazioni di base
ui-shortcuts-bases-summary = i modificatori che le scorciatoie condividono
ui-shortcuts-bases-hint = Ogni scorciatoia è una combinazione di base più un tasto. Cambiare una combinazione di base cambia tutte le scorciatoie che la usano.
ui-shortcuts-base = Combinazione di base { $number }
ui-shortcuts-base-uses = { $count ->
        [one] Usata da { $count } scorciatoia.
       *[other] Usata da { $count } scorciatoie.
    }
ui-shortcuts-base-unset = Non impostata. Seleziona i tasti per crearla.
error-ui-modifier-group-empty = La combinazione di base { $number } richiede almeno un tasto.
error-ui-modifier-group-in-use = La combinazione di base { $number } è ancora usata da scorciatoie: { $count }.
error-ui-modifier-group-shift-only = Una combinazione di base richiede Ctrl, Alt o Super.
ui-shortcuts-empty-title = Nessuna scorciatoia trovata
ui-shortcuts-empty-hint = Prova un altro nome o un altro tasto.
ui-shortcuts-bases-note = i modificatori condivisi dalle scorciatoie
ui-shortcut-change-for = Cambia la scorciatoia di { $action }
ui-shortcut-disable-for = Disattiva la scorciatoia di { $action }
ui-shortcut-restore-default-for = Ripristina la scorciatoia predefinita di { $action }
ui-shortcut-default-again = Di nuovo la scorciatoia predefinita, perché un'altra azione usa i tasti: { $names }
ui-shortcut-announce-set = Scorciatoia di { $action }: { $combination }
ui-shortcut-announce-disabled = Scorciatoia di { $action } disattivata
ui-shortcut-collision-occupied = Già usata da { $owner }.
ui-shortcut-collision-occupied-unknown = Già usata da un'altra applicazione.
ui-shortcut-collision-duplicate = Un'altra azione di Tessera usa la stessa combinazione.
ui-shortcut-holder-other-app = Un'altra applicazione
ui-shortcut-holder-tessera = Un'altra azione di Tessera
ui-shortcut-collision-grabbed = Un'altra applicazione ha già questa combinazione, quindi non funziona.
ui-shortcut-collision-system = macOS riserva questa combinazione a una scorciatoia di sistema, quindi non funziona.
ui-shortcut-collision-unmapped = Il sistema non riconosce questo tasto, quindi la scorciatoia non funziona.
ui-shortcut-collision-absent = Questo tasto non esiste nella disposizione di tastiera attuale, quindi la scorciatoia non funziona.
ui-shortcut-collision-unmodified = Questo tasto scrive testo, quindi GNOME non lo consente come scorciatoia globale senza Ctrl, Alt o Super. La voce resta nella configurazione.
error-ui-shortcut-in-use = Questa combinazione è già usata da { $owner }.
error-ui-page-control-untitled = Impossibile ricostruire la pagina: il controllo { $control } non ha un titolo.
ui-command-cycle-layout = Scorri i layout in avanti
ui-command-cycle-layout-backward = Scorri i layout all'indietro
ui-command-shrink-main = Riduci il riquadro principale
ui-command-expand-main = Espandi il riquadro principale
ui-command-increase-main = Più finestre nel riquadro principale
ui-command-decrease-main = Meno finestre nel riquadro principale
ui-command-increase-window-max-count = Aumenta il numero massimo di finestre
ui-command-decrease-window-max-count = Diminuisci il numero massimo di finestre
ui-command-custom = Comando del layout personalizzato { $number }
ui-command-focus-ccw = Attiva la finestra precedente
ui-command-focus-cw = Attiva la finestra successiva
ui-command-focus-main = Attiva la finestra principale
ui-command-focus-screen-ccw = Attiva lo schermo precedente
ui-command-focus-screen-cw = Attiva lo schermo successivo
ui-command-swap-screen-ccw = Sposta la finestra sullo schermo precedente
ui-command-swap-screen-cw = Sposta la finestra sullo schermo successivo
ui-command-swap-ccw = Scambia con la finestra precedente
ui-command-swap-cw = Scambia con la finestra successiva
ui-command-swap-main = Scambia con la finestra principale
ui-command-reevaluate-windows = Riorganizza le finestre ora
ui-command-throw-space-left = Sposta la finestra nello spazio di lavoro a sinistra
ui-command-throw-space-right = Sposta la finestra nello spazio di lavoro a destra
ui-command-throw-space = Sposta la finestra nello spazio di lavoro { $number }
ui-command-focus-screen = Attiva lo schermo { $number }
ui-command-throw-screen = Sposta la finestra sullo schermo { $number }
ui-command-toggle-float = Rendi flottante o organizza la finestra
ui-command-toggle-sticky = Attiva/disattiva lo stato fisso della finestra con il focus
ui-command-display-current-layout = Mostra il layout attuale
ui-command-toggle-focus-follows-mouse = Attiva/disattiva «attiva la finestra sotto il puntatore»
ui-command-toggle-tiling = Attiva/disattiva l'organizzazione
ui-command-enable-tiling = Abilita l'organizzazione
ui-command-disable-tiling = Disabilita l'organizzazione
ui-command-select-layout = Seleziona il layout { $layout }
ui-command-select-tall-layout = Usa Principale a sinistra
ui-command-select-wide-layout = Usa Principale in alto
ui-command-select-maximized-layout = Usa Massimizzato
ui-command-select-column-layout = Usa Colonne
ui-command-relaunch = Riavvia Tessera

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = Generale
ui-nav-label-organization = Organizzazione
ui-nav-label-input = Immissione
ui-nav-search-placeholder = Cerca
ui-nav-search-label = Cerca nelle preferenze
ui-nav-sections-label = Sezioni
ui-nav-section-label = Sezione
ui-nav-back = Indietro
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = Annulla
ui-nav-search-no-results = Nessun risultato.
ui-nav-search-no-results-hint = Prova un'altra parola, oppure controlla in Informazioni e diagnostica che cosa permette questo sistema.
ui-nav-search-nothing-found = Nessun risultato. Prova un'altra parola, oppure controlla in Informazioni e diagnostica che cosa permette questo sistema.
ui-nav-search-clear = Cancella ricerca
ui-nav-result-in-section = In { $section }
ui-nav-search-result-count = { $count ->
    [one] 1 risultato
   *[other] { $count } risultati
}
ui-footer-autosave-notice = Le modifiche valide vengono salvate automaticamente
# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = Il tuo ciclo di layout e dove viene usato ciascuno.
ui-header-desc-shortcuts = Ogni comando di Tessera può avere una scorciatoia. Cerca per azione o per tasto. La registrazione avviene nella riga stessa.
ui-header-desc-mouse = Ogni opzione indica cosa succede. Ogni gesto ha un equivalente da tastiera.

# Where an adjustment ends up
ui-destination-saved = Salvato
ui-destination-session = Questa sessione
ui-destination-unavailable = Non disponibile
ui-destination-saved-hint = Questa modifica viene scritta nel file di configurazione e rimane dopo un riavvio.
ui-destination-session-hint = Questa modifica vale solo per la sessione in esecuzione e viene dimenticata al prossimo avvio.
ui-destination-unavailable-hint = Questa opzione non può ancora essere modificata, quindi resta invariata.

# Permesso di Accessibilità di macOS
ui-permissions-title = Permessi
ui-permission-accessibility-title = Accessibilità
ui-permission-accessibility-purpose = Tessera ha bisogno dell’accesso Accessibilità per spostare e ridimensionare le finestre di altre app. Senza, nessuna finestra viene toccata.
ui-permission-status = Stato: { $state }
ui-permission-state-granted = Concesso
ui-permission-state-denied = Non concesso
ui-permission-state-revoked = Revocato
ui-permission-state-unknown = Sconosciuto
ui-permission-granted = Autorizzazione concessa
ui-permission-granted-tiling-on = Tessera sta organizzando le tue finestre.
ui-permission-granted-tiling-off = L’organizzazione delle finestre è disattivata. Per attivarla, usa l’interruttore nella barra del titolo.
ui-permission-revoked-hint = L’accesso è stato ritirato in Impostazioni di Sistema. La gestione delle finestre resta in pausa finché non viene concesso di nuovo.
ui-permission-denied-hint = Se hai già consentito Tessera e l’accesso risulta ancora non concesso, in Privacy e sicurezza > Accessibilità rimuovi Tessera e aggiungilo di nuovo.
ui-permission-denied-hint-override = Se hai già consentito Tessera e l’accesso risulta ancora non concesso, in Privacy e sicurezza > Ignora protezioni di sistema e app rimuovi Tessera e aggiungilo di nuovo.
ui-permission-request = Richiedi l’accesso
ui-permission-open-settings = Apri Impostazioni di Sistema
ui-permission-benefit-arrange = Sposta e ridimensiona le finestre secondo i tuoi layout
ui-permission-benefit-no-recording = Non registra mai lo schermo
ui-permission-benefit-local = Le informazioni sulle finestre restano sul tuo Mac

# Section groups and states
ui-section-mouse-focus = Focus e puntatore
ui-section-mouse-movement = Trascinamento
ui-section-destination-group = { $title } ({ $destination })
ui-section-general-monitors = Schermi
ui-section-application-notifications = Avvisi
ui-section-application-language-look = Lingua e aspetto
ui-section-application-startup-tray = Avvio e area di notifica
ui-section-spacing-between-windows = Tra finestre
ui-section-spacing-screen-edges = Bordi dello schermo
ui-section-spacing-usable-area = Area utilizzabile
ui-section-spacing-title-bars = Barre del titolo
ui-fold-more-options = Altre opzioni
ui-fold-spacing-more-summary = Spaziatura intelligente, schermo integrato
ui-spacing-preview-description = Anteprima illustrativa della spaziatura
ui-spacing-preview-alt = Anteprima: { $layout } con un margine di { $gap } { $unit } e un bordo di { $edge } { $unit }
ui-hint-window-margin-stored = Salvato a { $px } { $unit }. Torna valido quando i margini vengono attivati.
ui-debug-report-settings = Impostazioni
ui-section-debug-summary = Sessione
ui-section-debug-details = Resoconto
ui-section-layouts-cycle = Il tuo ciclo
ui-section-layouts-initial = All’avvio
ui-section-layouts-new-windows = Nuove finestre e regolazioni
ui-section-layouts-capacity = Quando le finestre non entrano
ui-section-layouts-monitors = Schermi
ui-section-layouts-custom = Layout personalizzati
ui-layouts-fold-new-windows = dove si aprono e passo delle scorciatoie
ui-layouts-fold-capacity = limiti e cosa fare
ui-layouts-fold-custom = cartella degli script
ui-label-initial-layout = Layout iniziale
ui-tooltip-initial-layout = Usato quando non c’è un layout memorizzato.
ui-layouts-in-use = In uso
ui-layouts-cycle-order = ordine di { $keys }
ui-layouts-add-row = + Aggiungi layout…
ui-section-layouts-available = Layout disponibili
ui-layout-in-cycle = Già nel ciclo di layout
ui-layout-mark-default = Predefinito
ui-layout-preview-description = Uno schema del layout. Non è la geometria effettivamente applicata alle finestre.
ui-section-layouts-preview = Anteprima
ui-layouts-in-use-in = In uso in { $areas }
ui-layout-tall-description = Finestra principale a sinistra, le altre impilate a destra.
ui-layout-tall-right-description = Finestra principale a destra, le altre impilate a sinistra.
ui-layout-wide-description = Finestra principale in alto, le altre in una fila sotto.
ui-layout-two-pane-description = Due finestre affiancate. Le altre restano dietro la seconda.
ui-layout-two-pane-right-description = Finestra principale a destra, tutte le altre sul lato sinistro.
ui-layout-three-column-left-description = Finestra principale nella colonna di sinistra, le altre divise su due colonne.
ui-layout-middle-wide-description = Finestra principale al centro, le altre in colonne sui due lati.
ui-layout-three-column-right-description = Finestra principale nella colonna di destra, le altre divise su due colonne.
ui-layout-four-column-left-description = Quattro colonne, con la finestra principale nella seconda.
ui-layout-four-column-right-description = Quattro colonne, con la finestra principale nella terza.
ui-layout-maximized-description = Una finestra alla volta occupa tutto lo schermo.
ui-layout-column-description = Finestre affiancate; il riquadro principale imposta la larghezza delle prime.
ui-layout-row-description = Finestre impilate; il riquadro principale imposta l’altezza delle prime.
ui-layout-floating-description = Tessera non posiziona le finestre in questo layout.
ui-layout-widescreen-tall-description = Finestre principali come colonne a tutta altezza a sinistra, le altre impilate a destra.
ui-layout-widescreen-tall-right-description = Finestre principali come colonne a tutta altezza a destra, le altre impilate a sinistra.
ui-layout-bsp-description = Ogni nuova finestra divide a metà lo spazio della precedente.
ui-layout-grid-description = Ogni finestra riceve una parte uguale dello schermo.
ui-layout-centered-description = Una finestra da sola resta al centro; con più finestre, la principale va al centro.
ui-layout-adaptive-columns-description = Il numero di colonne segue la larghezza fisica del monitor.
ui-section-empty-shortcuts = Nessuna scorciatoia è definita per questo comando.

# Diagnostics
ui-debug-refresh = Aggiorna la diagnostica
ui-debug-refreshed = L'istantanea è stata aggiornata.
ui-debug-copy-confirmed = Il resoconto è stato copiato negli appunti.
ui-debug-privacy-warning = Questo resoconto descrive la sessione in esecuzione: versioni, ambiente, stato della sessione, classi delle finestre e geometria. Non include mai titoli di finestre né percorsi assoluti.
ui-debug-snapshot-missing = Questa sessione non ha ancora fornito un'istantanea.
ui-debug-snapshot-collected = L'istantanea è stata raccolta dalla sessione in esecuzione.
ui-debug-snapshot-failed = Non è stato possibile raccogliere l'istantanea. I dettagli sotto descrivono invece l'interfaccia.
ui-section-debug-problems = Problemi
ui-section-debug-recovery = Ripristino
ui-section-debug-advanced = Registro avanzato
ui-debug-recovery-relaunch-keeps = Mantiene le tue impostazioni e i layout salvati. Le finestre tornano al loro posto e Tessera le organizza di nuovo.
ui-debug-recovery-reset-layouts-keeps = Riporta i layout a quanto definito dal file di configurazione e riorganizza le finestre. Le impostazioni e il file restano invariati.
ui-reset-layouts-confirm-title = Ripristinare i layout?
ui-reset-layouts-confirm-body = Il ciclo e i layout degli spazi di lavoro tornano a quanto definito dal file di configurazione. Le regole e le altre preferenze restano come sono.
ui-reset-layouts-confirm = Ripristina
ui-reset-layouts-cancel = Annulla
ui-reset-layouts-done = Layout ripristinati. Le regole e le altre preferenze sono state mantenute.
ui-debug-session-windows = Finestre in questa sessione: { $count }
ui-debug-session-row-layout = Layout
ui-debug-session-row-windows = Finestre organizzate
ui-button-debug-open-shortcuts = Vedi in Scorciatoie
ui-debug-conflicts-count = { $count ->
    [one] { $count } conflitto di scorciatoia
   *[other] { $count } conflitti di scorciatoia
}
ui-debug-divergence-frame-mismatch = La finestra { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } si trova in { $observed } invece che in { $requested }. { $exhausted ->
        [true] Tessera ha rinunciato dopo { $attempts ->
            [one] { $attempts } tentativo
           *[other] { $attempts } tentativi
        }.
       *[other] Tentativo { $attempts }.
    }
ui-debug-divergence-still-mapped = La finestra { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } è ancora visibile sullo schermo benché Tessera l'abbia minimizzata. { $exhausted ->
        [true] Tessera ha rinunciato dopo { $attempts ->
            [one] { $attempts } tentativo
           *[other] { $attempts } tentativi
        }.
       *[other] Tentativo { $attempts }.
    }
ui-debug-divergence-wrong-workspace = La finestra { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } si trova in { $observed } invece che in { $expected }. { $exhausted ->
        [true] Tessera ha rinunciato dopo { $attempts ->
            [one] { $attempts } tentativo
           *[other] { $attempts } tentativi
        }.
       *[other] Tentativo { $attempts }.
    }
ui-debug-divergence-missing = La finestra { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } ha un ordine in sospeso ma non è più nell'elenco delle finestre.
ui-debug-observation-stage-snapshot = Lettura dell'elenco delle finestre non riuscita: { $detail }
ui-debug-observation-stage-event-drain = Lettura degli eventi del gestore di finestre non riuscita: { $detail }
ui-debug-observation-stage-workspace-data = Lettura degli spazi di lavoro non riuscita: { $detail }
ui-debug-observation-stage-active-window = Lettura della finestra attiva non riuscita: { $detail }
ui-debug-observation-stage-lock-modifier-masks = Lettura dei modificatori di blocco (Bloc Maiusc, Bloc Num) non riuscita: { $detail }
ui-debug-observation-stage-window-metadata = Lettura della classe e del tipo di una finestra non riuscita: { $detail }
ui-debug-observation-stage-work-area = Lettura dell'area di lavoro utile di uno schermo non riuscita: { $detail }
ui-debug-observation-stage-settle = Lettura della risposta a una richiesta di geometria non riuscita: { $detail }
ui-debug-observation-stage-integration = L’integrazione con il gestore di finestre non è raggiungibile e l’organizzazione è sospesa finché non risponde di nuovo: { $detail }
ui-debug-observation-stage-window-list = Tessera ha l’accesso a Accessibilità ma non ha potuto leggere le finestre di nessun’altra app. Rimuovi Tessera in Impostazioni di Sistema > Privacy e sicurezza > Accessibilità, riapri Tessera e concedi di nuovo l’accesso.
ui-debug-observation-stage-window-list-override = Tessera ha l’accesso a Accessibilità ma non ha potuto leggere le finestre di nessun’altra app. Rimuovi Tessera in Impostazioni di Sistema > Privacy e sicurezza > Ignora protezioni di sistema e app, riapri Tessera e concedi di nuovo l’accesso.
ui-debug-observation-stage-window-read = Tessera non riesce a leggere una finestra che continua a fallire ({ $detail }). Ha smesso di aspettarla e ora usa l’ultima posizione e dimensione note della finestra. Di solito basta chiudere e riaprire la finestra.
ui-debug-operation-absent = L'organizzazione delle finestre è disattivata. La funzione «{ $operation }» non è disponibile in questa sessione.
ui-operation-window-enumerate = elencare le finestre
ui-operation-window-observe = osservare le finestre
ui-operation-window-geometry-read = leggere la geometria delle finestre
ui-operation-window-move = spostare le finestre
ui-operation-window-resize = ridimensionare le finestre
ui-operation-window-focus-read = leggere la finestra attiva
ui-operation-output-enumerate = elencare gli schermi
ui-operation-output-geometry-read = leggere la geometria degli schermi
ui-operation-output-observe = osservare gli schermi
ui-debug-config-preferences-undecodable = Le preferenze salvate non sono leggibili, quindi vengono mostrati i valori predefiniti. I valori salvati vengono conservati.
ui-debug-config-bindings-undecodable = Le scorciatoie salvate non sono leggibili, quindi non ne viene mostrata nessuna. I valori salvati vengono conservati.
ui-debug-workspace-index-out-of-range = Un layout salvato indica lo spazio di lavoro con indice { $index }, che questo desktop non ha. Viene ignorato.
ui-debug-workspace-assignment-out-of-range = La finestra { $window } è assegnata allo spazio di lavoro con indice { $index }, che questo desktop non ha.
ui-debug-workspace-assignment-without-workspaces = La finestra { $window } è assegnata a uno spazio di lavoro, ma il suo schermo mostra le stesse finestre in tutti.
ui-debug-rule-monitor-unavailable = La regola non ha potuto spostare la finestra { $window } sul suo monitor.
ui-debug-rule-workspace-unavailable = La regola non ha potuto spostare la finestra { $window } nel suo spazio di lavoro.
ui-debug-rule-monitor-ambiguous = Più monitor collegati corrispondono alla regola per la finestra { $window }.

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = spaziatura
ui-search-synonym-panels = barra pannello dock sovrappone copre
ui-search-synonym-margins = margini margine
ui-search-synonym-monitors = monitor schermo schermi uscita uscite
ui-search-synonym-layouts = layout
ui-search-synonym-shortcuts = scorciatoie scorciatoia
ui-search-synonym-floating = flottante flottanti
ui-search-synonym-mouse = mouse
ui-search-synonym-debug = debug
ui-search-synonym-padding = spaziatura spaziature
ui-search-synonym-padding-sides = alto destra basso sinistra schermo spaziatura superiore inferiore dello
ui-search-synonym-cycle = ciclo
ui-search-synonym-language = lingua locale traduzione
ui-search-synonym-notifications = notifiche notifica hud
ui-search-synonym-overflow = eccedenza criterio eccesso
ui-search-synonym-overflow-warning = eccedenza avviso allarme annuncio
ui-search-synonym-tiling = tiling affiancamento mosaico
ui-search-synonym-main-area = area principale pannello principale master
ui-search-synonym-workspaces = spazio di lavoro spazi di lavoro desktop

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = Sposta le finestre tra le aree
ui-search-entry-move-between-monitors = Sposta le finestre tra gli schermi
ui-search-entry-follow-to-area = Segui nell’area di destinazione
ui-search-entry-layouts-cycle = Ciclo dei layout
ui-search-entry-test-rule = Prova una regola con una finestra aperta
ui-search-entry-area-rules-order = Ordine delle regole di area
ui-search-entry-window-margins = Margini tra le finestre
ui-search-entry-reserved-area = Area riservata dai pannelli
ui-search-entry-swap-on-drag = Scambia le posizioni trascinando
ui-search-entry-tray-icon = Icona nell’area di notifica
ui-search-entry-notices = Avvisi e messaggio a schermo
ui-search-entry-notice-duration = Tempo dell’avviso a schermo
ui-search-entry-version-environment = Versione e ambiente
ui-search-entry-restore-layouts = Ripristina i layout

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = Sposta su un altro schermo
ui-overflow-policy-float = Lascia flottanti
ui-overflow-policy-shrink-neighbors = Riduci le adiacenti
ui-overflow-policy-minimize = Minimizza
ui-overflow-policy-label = Oltre il limite
ui-overflow-hud-warning-label = Avvisa al raggiungimento del limite
ui-overflow-policy-help = Cosa fare con le finestre in eccesso.
ui-overflow-hud-warning-help = Mostra un avviso quando viene applicato.
hud-overflow-applied = Limite di finestre raggiunto: { $policy } applicato a { $window }
hud-size-limit-floated = La finestra { $window } non rientra nei suoi limiti di dimensione e ora è mobile
hud-windows-do-not-fit = Le finestre dello schermo { $output } non ci stanno
hud-minimum-size-does-not-fit = La dimensione minima delle finestre nelle preferenze non sta nello schermo { $output }
hud-resize-clamped = La finestra { $window } ha raggiunto il suo limite di dimensione
hud-reorganized = { $count ->
    [one] { $count } finestra al suo posto
   *[other] { $count } finestre al loro posto
}
hud-reorganized-nothing = Le finestre sono già al loro posto
hud-reorganized-returned = Di nuovo nel layout: { $windows }
hud-reorganized-waiting = Nessuno spazio nel layout: { $windows }
hud-reorganized-blocked = Schermo { $output } non organizzato: { $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = Nessuna finestra aperta trovata.
ui-window-picker-unsupported = Questo sistema di finestre non può elencare le finestre aperte. Digita a mano l'applicazione (classe, ID del bundle o nome).
ui-window-picker-failed = Non è stato possibile leggere le finestre aperte. { $detail }
ui-window-list-error-window-gone = Una finestra è stata chiusa durante la lettura. Riprova.
ui-window-list-error-protocol = Il sistema di finestre non ha risposto alla richiesta { $operation }: { $detail }
ui-window-list-error-malformed = Una finestra ha pubblicato una proprietà { $property } non valida: { $detail }
ui-window-list-error-other = Il sistema di finestre ha segnalato un errore: { $detail }
ui-window-picker-no-title = (nessun titolo mostrato)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = Fai clic su una finestra
ui-tooltip-pick-by-click = Fai clic su una finestra qualsiasi per inserirne la classe dell'applicazione. Esc annulla. Dopo { $seconds ->
        [one] { $seconds } secondo
       *[other] { $seconds } secondi
    } la scelta viene abbandonata.
ui-click-pick-waiting = Fai clic sulla finestra da scegliere… Esc annulla.
ui-click-pick-cancelled = Nessuna finestra scelta.
ui-click-pick-failed = Non è stato possibile scegliere la finestra. { $detail }
ui-click-pick-unnamed = La finestra non indica la propria applicazione.
ui-click-pick-picked = Finestra scelta con un clic: { $app }. Esc avrebbe annullato la scelta.

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = conflitto di scorciatoie: { $chord } è già assegnata a { $command }
log-warning-events-session-invalidated = la sessione è stata invalidata. L'organizzazione è sospesa finché non arriva un'istantanea convalidata
log-warning-effects-dropped-session-resync = Le finestre non vengono organizzate in questo momento: Tessera attende di rileggerle dopo una modifica della sessione. Riprende da solo.
log-warning-events-permission-revoked = l’autorizzazione di Accessibilità è stata ritirata. La gestione delle finestre resta in pausa finché non viene concessa di nuovo
log-info-events-permission-granted = l’autorizzazione di Accessibilità è stata concessa. La gestione delle finestre riprende
log-warning-events-backend-reopen-failed = non è stato possibile riaprire il backend di gestione delle finestre dopo la modifica dell’autorizzazione
log-info-backend-experimental = questo backend di gestione delle finestre è sperimentale e non ancora supportato
log-warning-shortcut-collision-duplicate = conflitto di scorciatoie: { $chord } è assegnata a più di un'azione di Tessera
log-warning-shortcut-collision-grabbed = conflitto di scorciatoie: { $chord } è già usata da un'altra applicazione
log-warning-shortcut-collision-system = conflitto di scorciatoie: { $chord } è riservata a una scorciatoia di sistema
log-warning-shortcut-collision-unresolved = conflitto di scorciatoie: { $chord } non può essere registrata: { $reason }
log-warning-shortcut-unresolved-unmapped = il tasto non ha un keysym noto
log-warning-shortcut-unresolved-absent = il tasto è assente dalla mappa della tastiera corrente
log-warning-shortcut-unresolved-unmodified = il tasto scrive testo e non ha Ctrl, Alt né Super (non supportato su GNOME)

ui-label-per-workspace-layouts = Ricorda un layout per ogni spazio di lavoro
ui-label-workspace-assignments = Assegnazione delle finestre agli spazi di lavoro
ui-label-assignment-id = Applicazione

ui-help-workspace-layouts = Ogni spazio di lavoro mantiene la propria scelta.
ui-disabled-per-workspace-layouts = Attiva «{ ui-label-per-workspace-layouts }» per scegliere un layout per questo spazio di lavoro.
error-ui-provider-no-display = nessun display: DISPLAY e WAYLAND_DISPLAY non sono impostate
error-ui-provider-winui-runtime-files-missing = mancano i file del runtime WinUI 3 accanto all'eseguibile
error-ui-provider-winui-framework-not-installed = il runtime WinUI 3 non è installato
error-ui-provider-not-compiled = il provider di questa piattaforma non è compilato in questa build
error-ui-provider-iced-renderers-failed = né il renderer GPU né quello software è riuscito ad avviarsi
error-ui-provider-adwaita-cannot-load = impossibile caricare { $path }: { $error }
error-ui-provider-adwaita-no-version = { $path } non ha una versione: { $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } è più vecchia del minimo { $minimum }
error-ui-provider-adwaita-lacks = libadwaita { $version } non ha { $name }
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } non è nelle directory di sistema delle librerie, le sole in cui cerca un processo con privilegi elevati
error-ui-provider-adwaita-unsafe = la posizione di libadwaita { $path } non è stata aperta perché { $fault ->
    [writable] è scrivibile dal gruppo o da tutti
    [owner] appartiene a un altro utente
   *[kind] non è del tipo di oggetto del file system richiesto
}
error-ui-provider-plugin-missing = il plugin di interfaccia { $path } non è installato
error-ui-provider-plugin-cannot-load = impossibile caricare il plugin di interfaccia { $path }: { $error }
error-ui-provider-plugin-entry-no-header = la funzione d’ingresso del plugin dell’interfaccia ha restituito un’intestazione vuota
error-ui-provider-plugin-entry-unaligned-header = la funzione d’ingresso del plugin dell’interfaccia ha restituito un’intestazione non allineata
error-ui-provider-plugin-entry-invalid-factories = la funzione d’ingresso del plugin dell’interfaccia ha restituito factory non valide
error-ui-provider-plugin-mismatch = il plugin di interfaccia { $path } è { $found }, ma questa build richiede { $expected }
error-ui-provider-plugin-unsafe = la posizione del plugin di interfaccia { $path } non è stata aperta perché { $fault ->
        [writable] è scrivibile dal gruppo o da tutti
        [owner] appartiene a un altro utente
       *[kind] non è del tipo di oggetto del file system richiesto
    }
error-ui-provider-not-desktop-toolkit = non è il toolkit del desktop { $desktop }
error-ui-provider-not-desktop-toolkit-unnamed = non è il toolkit di questa sessione, che non indica alcun desktop
error-ui-macos-preferences-open = impossibile aprire la finestra delle preferenze: { $reason }
log-ui-windows-tray-menu-build-failed = impossibile creare il menu dell'area di notifica: { $detail }
error-ui-macos-preferences-main-thread = la finestra delle preferenze richiede il thread principale
error-ui-macos-preview-main-thread = l'anteprima richiede il thread principale
error-ui-macos-preview-bitmap = non è stato possibile allocare la bitmap dell'anteprima
error-ui-macos-preview-png = non è stato possibile codificare il PNG dell'anteprima
error-ui-macos-preview-write = non è stato possibile scrivere il PNG dell'anteprima ({ $reason })
error-ui-adwaita-no-color-scheme = AdwStyleManager non ha la proprietà color-scheme
error-ui-adwaita-no-color-scheme-value = AdwColorScheme non ha il valore {$nick}
error-ui-adwaita-missing-symbol = libadwaita non ha il simbolo {$symbol}
error-ui-win32-runtime-window-create = impossibile creare la finestra di runtime
error-ui-win32-no-runtime-window = non c'è alcuna finestra di runtime da cui risvegliare l'interfaccia
error-ui-macos-pasteboard-refused = gli appunti hanno rifiutato il testo
error-ui-macos-pasteboard-unavailable = gli appunti sono disponibili solo su macOS
error-ui-macos-preferences-unavailable = la finestra delle preferenze AppKit esiste solo su macOS
error-ui-macos-run-loop-descriptor = il run loop non ha potuto osservare il descrittore (CFFileDescriptorCreate non riuscita)
error-ui-macos-run-loop-source = il run loop non ha potuto osservare il descrittore (CFFileDescriptorCreateRunLoopSource non riuscita)
error-ui-macos-no-run-loop = non c'è un run loop corrente
error-ui-macos-status-item-main-thread = l'elemento della barra di stato richiede il thread principale
error-ui-macos-status-symbol-missing = non è stato possibile leggere l'immagine dell'icona della barra dei menu `{ $name }`
error-ui-macos-status-item-no-button = l'elemento della barra di stato non ha un pulsante
error-ui-win32-clipboard-lock = impossibile bloccare la memoria degli appunti
error-ui-qt-watch-refused = Qt non ha potuto osservare il descrittore
error-ui-adwaita-gtk-not-initialized = GTK non è inizializzato su questo thread
error-ui-adwaita-style-manager-null = adw_style_manager_get_default ha restituito null
log-ui-provider-adwaita-left-out = l'aspetto libadwaita viene escluso: { $reason }
log-ui-provider-portal-unavailable = il portale dell'aspetto del desktop non è disponibile. Uso il tema GTK
log-warning-app-descriptor-duplicate = il descrittore del backend non può essere duplicato. Uso il polling
log-warning-app-descriptor-watch = il descrittore del backend non può essere monitorato. Uso il polling
log-warning-app-wake-channel-duplicate = il canale di riattivazione non può essere duplicato. L'input tra thread attende l'heartbeat
log-warning-app-wake-channel-watch = il canale di riattivazione non può essere monitorato. L'input tra thread attende l'heartbeat
log-warning-app-backend-retry = riconciliazione del backend non riuscita. Riprovo
log-warning-app-tray-unavailable = l'area di notifica non è disponibile. Proseguo senza
log-warning-app-autostart-state-unreadable = impossibile leggere lo stato dell'avvio automatico
log-warning-decorations-change-failed = modifica delle decorazioni non riuscita
log-warning-decorations-restore-forgotten-failed = ripristino delle decorazioni di una finestra dimenticata non riuscito
log-warning-decorations-release-failed = rilascio delle decorazioni non riuscito
log-warning-decorations-hold-frames-snapshot-failed = cornici non mantenute dopo il ripristino delle decorazioni
log-warning-decorations-hold-frames-reconcile-failed = cornici non mantenute dopo il ripristino delle decorazioni
log-warning-decorations-fullscreen-unfinished-at-exit = decorazioni di una finestra a schermo intero non completate all'uscita
log-warning-decorations-restore-failed = impossibile ripristinare le decorazioni di una finestra
log-warning-decorations-restore-no-frame = nessun frame è comparso su una finestra in tempo. I suggerimenti salvati restano per un ripristino successivo
log-warning-preferences-create-dir-failed = impossibile creare la cartella dei layout
log-warning-preferences-open-folder-failed = impossibile aprire la cartella nel gestore di file
log-warning-diagnostics-observation-failed = osservazione non riuscita
log-warning-effects-transient-tiling-failed = effetto transitorio dell'organizzazione non riuscito
log-warning-events-shortcut-names-no-command = la scorciatoia non indica alcun comando
log-warning-events-shortcut-reregister-failed = nuova registrazione delle scorciatoie non riuscita
log-warning-events-shortcut-needs-accessibility = scorciatoia ignorata: manca il permesso di Accessibilità (Impostazioni di Sistema > Privacy e sicurezza > Accessibilità)
log-warning-events-shortcut-needs-accessibility-override = scorciatoia ignorata: manca il permesso di Accessibilità (Impostazioni di Sistema > Privacy e sicurezza > Ignora protezioni di sistema e app)
log-warning-events-mouse-swap-failed = scambio con il mouse non riuscito
log-warning-events-mouse-resize-failed = ridimensionamento con il mouse non riuscito
log-debug-events-ignored-stale-shortcut-event = evento di scorciatoia obsoleto ignorato
log-debug-events-ignored-stale-geometry-outcome = esito di geometria obsoleto ignorato
log-debug-events-ignored-focus-for-vanished-window = focus ignorato per una finestra scomparsa
log-debug-events-pointer-resize-received = ridimensionamento col puntatore ricevuto
log-debug-events-pointer-resize-ignored = ridimensionamento col puntatore ignorato: un ridimensionamento successivo della finestra è nel lotto
log-debug-events-pointer-resize-applied = ridimensionamento col puntatore applicato alle divisioni
log-debug-events-pointer-resize-ratio = il ridimensionamento col puntatore consiglia un rapporto del riquadro principale
log-debug-events-pointer-resize-kept = nessun rapporto riproduce il riquadro ridimensionato, layout mantenuto
log-debug-hud-pointer-unreadable = la posizione del puntatore non è stata letta, quindi l'avviso a schermo sceglie lo schermo senza di essa
log-debug-overflow-learned-window-minimum-size = appresa la dimensione minima della finestra
log-debug-overflow-learned-window-size-ceiling = rilevato un limite massimo per le dimensioni della finestra
log-debug-overflow-dropped-window-size-ceiling = rimosso il limite massimo rilevato per le dimensioni della finestra
log-warning-overflow-ignored-move = spostamento per eccedenza ignorato
log-warning-pick-cancel-failed = impossibile annullare la scelta facendo clic
log-warning-kwin-origin-uid-unreadable = il controllo di origine di KWin non può leggere l’uid di questo processo, quindi l’integrazione con KWin resta non disponibile
log-warning-shortcuts-action-unsupported = azione della scorciatoia sconosciuta
log-warning-startup-no-wake-channel = nessun canale di riattivazione. L'area di notifica e i segnali attendono il tick successivo
log-warning-hud-placement-unsupported = l'avviso a schermo non può essere posizionato in questa sessione. Compare dove lo colloca il compositor
log-warning-hud-above-unsupported = questa sessione non può mantenere l'avviso a schermo sopra le altre finestre. Si sovrappone come qualsiasi altra finestra
log-warning-startup-first-layout-pass-failed = il primo passaggio del layout non è riuscito. La disponibilità attende un tentativo successivo
log-warning-kwin-hello-unverified = un Hello dello script KWin proveniente da { $peer } è stato rifiutato: il chiamante non è dimostrato essere KWin: { $detail }
log-warning-kwin-hello-incompatible = un Hello dello script KWin proveniente da { $peer } è stato rifiutato: peer incompatibile: { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = riga di comando analizzata
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = correzione saltata per una finestra scomparsa
log-debug-effects-divergence = divergenza di conciliazione osservata
log-debug-effects-correction-sent = correzione inviata al gestore di finestre
log-debug-effects-give-up = conciliazione abbandonata per l'ordine della finestra
log-debug-effects-pending-confirmation = ordine di frame consegnato, in attesa di conferma
log-debug-effects-clamp-explained = dimensione vincolata dal gestore di finestre spiegata
log-debug-effects-settle-outcome = richiesta di geometria risolta dal gestore di finestre
log-debug-effects-relayout = riorganizzazione richiesta, tutti gli schermi vengono ridisposti
log-debug-effects-output-plan = piano di riquadri assegnato allo schermo
log-debug-feedback-relayout-rate = cause di riorganizzazione nell’ultimo secondo
log-debug-feedback-output-change = la finestra ha cambiato schermo con l’ordine di riquadro non soddisfatto
log-debug-feedback-short-lived = finestra organizzata scomparsa poco dopo l’ammissione
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = la richiesta di geometria non ha restituito alcuna osservazione utilizzabile
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = spazio delle identità degli schermi del core esaurito
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = la configurazione delle scorciatoie indica un gruppo di modificatori non definito { $modifier }
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = la configurazione delle scorciatoie usa un modificatore di scorciatoia sconosciuto { $modifier }
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = la scorciatoia { $operation } è in attesa di conferma ({ $id })
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = la scorciatoia { $operation } è stata negata ({ $reason })
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = la scorciatoia { $operation } non è supportata ({ $reason })
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = la scorciatoia { $operation } è parziale ({ $detail })
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = acceleratore di scorciatoia non valido o non supportato
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = nessun gruppo di modificatori inutilizzato può rappresentare questa scorciatoia senza modificare altre assegnazioni
error-config-shortcut-update-failed = aggiornamento della scorciatoia non riuscito: { $registration }. Ripristino della configurazione: { $config }. Ripristino della scorciatoia attiva: { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = Questo window manager non può registrare scorciatoie, quindi la scorciatoia non è stata salvata.
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = ripristino riuscito
# An observation record naming the output whose geometry failed.
error-observation-output-failed = schermo { $id }: { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = finestra { $id }: { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = il backend non fornisce metadati delle finestre, quindi le regole delle finestre e le assegnazioni agli spazi di lavoro non possono essere applicate
# A folder path does not name an existing directory.
error-ui-folder-not-directory = non è una directory
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = consegna segnalata come non riuscita
error-app-ui-no-provider-available = nessun provider di interfaccia utente può servire questa sessione
error-ui-winui-run = impossibile avviare l'interfaccia WinUI 3 ({ $reason })
error-ui-winui-callback-panicked = un callback WinUI 3 è fallito in modo imprevisto ({ $reason })
error-ui-win32-hud-open = impossibile aprire la finestra dell'HUD ({ $reason })
error-ui-qt-preferences-open = impossibile aprire la finestra delle preferenze ({ $reason })
error-ui-qt-hud-open = impossibile aprire la finestra dell'HUD ({ $reason })
error-ui-qt-qml-engine-not-running = il motore QML non è in esecuzione

# About section
ui-tab-about-diagnostics = Informazioni e diagnostica
ui-header-desc-about = Versione, cosa consente questo sistema e cosa fare se qualcosa non funziona.
ui-search-synonym-about = informazioni versione licenza info
ui-search-synonym-environment = ambiente desktop wayland x11 compositor
ui-tab-spacing = Spaziatura
ui-header-desc-spacing = Spaziatura tra le finestre, bordi dello schermo e barre del titolo.
ui-header-desc-spacing-no-title-bars = Spaziatura tra le finestre e bordi dello schermo.
ui-search-synonym-appearance = aspetto stile tema interfaccia
ui-label-ui-style = Stile delle preferenze
ui-tooltip-ui-style = L’insieme di controlli usato in questa finestra.
ui-style-next-start = Ha effetto al prossimo avvio di Tessera.
ui-ui-style-auto = Automatico (il migliore per questo desktop)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = Versione
ui-label-about-license = Licenza
ui-label-about-interface = Interfaccia
ui-label-about-session = Ambiente
ui-label-about-window-manager = Gestore di finestre
ui-label-about-language = Lingua
ui-section-about-system = Questo sistema
ui-button-about-view-license = Mostra la licenza
ui-button-about-third-party-licenses = Licenze di terze parti
ui-button-about-copy = Copia versione e ambiente
ui-about-copy-confirmed = Versione e ambiente copiati negli appunti.
ui-about-unknown = Non indicato
ui-about-gnome-shell-extension = GNOME Shell (estensione di Tessera)
ui-about-kwin-script = KWin (script di Tessera)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — resoconto
ui-report-interface = Interfaccia: { $value }
ui-report-session = Sessione: { $value }
ui-report-tiling-on = Organizzazione: attiva
ui-report-tiling-off = Organizzazione: disattivata
ui-report-monitors = Schermi: { $count }
ui-report-windows = Finestre: { $count }
ui-report-rules = Regole: { $count }
ui-report-cycle = Ciclo: { $layouts }
ui-report-capability-available = { $capability }: disponibile
ui-report-capability-unavailable = { $capability }: non disponibile
ui-report-capability-workspaces = Spazi di lavoro (elencare e spostare)
ui-report-capability-click-picker = Scegliere una finestra con un clic
ui-report-capability-tray = Icona nell'area di notifica
ui-report-capability-agents = Ponte per agenti IA
ui-report-privacy = Nessun titolo di finestra né percorso.
error-mcp-listen-failed = impossibile avviare il listener MCP
ui-preferences-mcp-enabled = Consenti agli agenti di connettersi
ui-preferences-mcp-off-hint = Tessera non apre alcuna connessione per gli agenti.
ui-preferences-mcp-mode = Cosa possono fare gli agenti
ui-preferences-mcp-mode-read-only = Sola lettura
ui-preferences-mcp-mode-control = Controllo
ui-preferences-mcp-tools-title = Strumenti consentiti
ui-preferences-mcp-tools-read = Lettura
ui-preferences-mcp-tools-control = Controllo
ui-preferences-mcp-tools-count = { $chosen } su { $total } strumenti consentiti
error-ui-preferences-mcp-tools-empty = Lascia almeno uno strumento selezionato. Per disattivare tutto, usa l'interruttore qui sopra.
error-mcp-socket-unsafe = la cartella del socket MCP è aperta ad altri utenti, quindi il server MCP non è stato avviato
ui-preferences-mcp-status-on = Connessioni accettate
ui-preferences-mcp-status-off = Spento
ui-preferences-mcp-status-read-only = Modalità Sola lettura: l'agente vede solo le finestre.
ui-preferences-mcp-status-control = Modalità Controllo: l'agente può spostare, mettere a fuoco e rendere flottanti le finestre.
ui-preferences-mcp-status-running = Il server MCP è in esecuzione
ui-preferences-mcp-status-failed = Il server MCP non è riuscito ad avviarsi
ui-preferences-mcp-status-unsupported = Il server MCP è disponibile solo su Linux, macOS e Windows
ui-preferences-mcp-status-not-in-build = Il server MCP non è incluso in questa build; è fornito con Tessera Pro
error-config-invalid-output-layout = i layout per schermo sono malformati e non sono stati applicati
error-app-layout-malformed = il layout non è stato salvato perché la configurazione contiene un valore malformato
error-config-rule-selector-unsupported = il selettore di regola { $field } non viene mai valorizzato dal backend { $backend }, quindi la regola non corrisponde a nessuna finestra

# Pagina delle regole
ui-tab-rules = Regole
ui-header-desc-rules = Cosa fare con le finestre che si aprono. Nulla si sposta finché non lo chiedi.
ui-search-synonym-rules = regola regole assegnazione
ui-label-rules-list = Regole delle finestre
ui-rules-mode-tile-unlisted = Organizza
ui-rules-mode-tile-unlisted-hint = Entrano nel layout, tranne le eccezioni.
ui-rules-mode-float-unlisted = Lascia flottanti
ui-rules-mode-float-unlisted-hint = Restano libere, tranne le eccezioni.
ui-rules-condition-app = tutte le finestre
ui-rules-condition-title-contains = il titolo contiene «{ $title }»
ui-rules-condition-title-exact = il titolo è «{ $title }»
ui-rules-condition-regex = il titolo corrisponde a { $pattern }
ui-rules-effect-float = Lascia flottante
ui-rules-effect-workspace = Apri su { $workspace }
ui-rules-effect-both = Flottante su { $workspace }
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = Annulla
ui-rules-removed = Regola rimossa.
ui-rules-picked-by-click = Finestra scelta con un clic: { $app }.
ui-rules-restored = Regola ripristinata, con tutti i campi e nella stessa posizione.
ui-rule-disabled-kept = Regola disattivata. Resta salvata.
ui-rules-empty-action = Scegli finestra…
ui-rules-card-all = Tutte le finestre di { $app }
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = Spazio di lavoro: { $area }
ui-rules-badge-float = Flottante
ui-rules-dialog-new = Nuova regola
ui-rules-dialog-pick = Scegli una finestra aperta…
ui-rules-edit = Modifica regola
ui-rules-verdict-edit = Modifica
ui-rules-edit-title = Testo del titolo
ui-rules-edit-for = Modifica la regola di { $app }
ui-rules-remove-for = Rimuovi la regola di { $app }
ui-rules-remove = Rimuovi regola
ui-rules-card-disabled = Disattivata
ui-rules-row-disabled = { $sentence } (disattivata: { $disabled })
ui-rules-enabled-for = Regola di { $app } attiva
ui-rules-disabled-for = Regola di { $app } disattivata
ui-rule-enabled = Regola attiva per le prossime finestre.
ui-rules-new = Nuova regola
ui-rule-editor-match-app = Tutte di questa applicazione
ui-rule-editor-match-contains = Il titolo contiene
ui-rule-editor-match-exact = Il titolo è esattamente
ui-rule-editor-preview-count = { $count ->
        [0] Nessuna finestra aperta corrisponde
        [one] { $count } finestra aperta corrisponde
       *[other] { $count } finestre aperte corrispondono
    }
ui-rule-editor-preview-pick-app = Scegli un’applicazione per vedere a quali finestre si applica la regola.
ui-rule-editor-preview-future = La regola vale per le prossime finestre di questa applicazione.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = Quali finestre
ui-rule-editor-title-hint = Testo letterale: punti e parentesi non diventano espressioni.
ui-rule-editor-area-label = Invia allo spazio di lavoro
ui-rule-editor-area-keep = Mantieni lo spazio di lavoro attuale
ui-rule-editor-mode-label = Organizzazione
ui-rule-editor-apply-existing = Applica anche a queste finestre adesso
ui-rule-editor-apply-hint = Se non selezionata, la regola vale solo per le nuove finestre che si aprono.
ui-rule-editor-needs-effect = Scegli che cosa fa la regola prima di salvarla.
ui-rule-editor-save = Salva la regola
ui-rule-editor-cancel = Annulla

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = Installare l’estensione di Tessera per GNOME Shell in { $path }? Permette a Tessera di elencare, mettere a fuoco, spostare e ridimensionare le tue finestre su GNOME Wayland. Tessera la attiva nell’elenco delle estensioni di GNOME (enabled-extensions). Con la disposizione attiva, le tue finestre vengono disposte appena è in funzione. Nient’altro viene modificato. Continuare? [y/N]
cli-gnome-ext-consent-remove = Disabilitare l'estensione di Tessera ed eliminare { $path }? Tessera smetterà di gestire le finestre su GNOME Wayland. Continuare? [y/N]
cli-gnome-ext-declined = Non è stato modificato nulla.
cli-gnome-ext-installed = Estensione di Tessera installata in { $path }.
cli-gnome-ext-enabled = Installata e attiva.
cli-gnome-ext-enable-pending = GNOME non l’ha attivata ({ $detail }). Attivala nelle impostazioni delle estensioni di GNOME oppure esegui: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Estensione di Tessera rimossa da { $path }. Esci dalla sessione e rientra per scaricarla dalla GNOME Shell in esecuzione.
cli-gnome-ext-not-installed = L'estensione di Tessera non è installata ({ $path }).
cli-gnome-ext-status-current = L'estensione di Tessera è installata e corrisponde a questa versione di Tessera ({ $path }).
cli-gnome-ext-status-drifted = L'estensione di Tessera installata differisce dalla copia di questa versione ({ $path }). Esegui `tessera gnome-extension install` per aggiornarla.
cli-gnome-ext-status-unreadable = Impossibile leggere l'estensione di Tessera installata ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = Non è stato possibile completare un passaggio di pulizia ({ $detail }). Controlla le impostazioni delle estensioni di GNOME.
error-app-gnome-extension-needs-consent = modificare l'estensione di GNOME Shell richiede il tuo consenso e non c'è un terminale in cui chiederlo. Esegui di nuovo il comando con --yes per acconsentire
error-app-gnome-extension-failed = non è stato possibile modificare l'estensione di GNOME Shell

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = Installare lo script di Tessera per KWin in { $path }? Permette a Tessera di elencare, mettere a fuoco, spostare e ridimensionare le tue finestre su KDE Plasma Wayland. Tessera lo attiva nelle impostazioni di KWin (kwinrc). Con la disposizione attiva, le tue finestre vengono disposte subito dopo. Nient’altro viene modificato. Continuare? [y/N]
cli-kwin-script-consent-remove = Rimuovere lo script KWin di Tessera ed eliminare { $path }? Tessera non gestirà più le finestre su KDE Plasma Wayland. Continuare? [y/N]
cli-kwin-script-declined = Nulla è stato modificato.
cli-kwin-script-installed = Script KWin di Tessera installato in { $path }.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] larghezza misurata
       *[estimated] larghezza stimata
    } { $mm } mm): { $outcome ->
        [suggest] suggerisce { $layout }
        [off] nessun suggerimento, i suggerimenti di layout sono disattivati
        [remembered] nessun suggerimento, la configurazione ricorda un layout per questo monitor
        [chosen] nessun suggerimento, è stato scelto un layout per questo monitor
        [dismissed] nessun suggerimento, è stato ignorato per questa forma
        [fits] nessun suggerimento, il layout attuale è adatto a questa forma
       *[seen] nessun suggerimento, viene proposto solo quando il monitor si collega o cambia forma
    }
cli-layout-suggest-applied = { $layout } applicato a { $output }
cli-kwin-script-enabled = Installata e attiva.
cli-kwin-script-removed = Script KWin di Tessera rimosso da { $path }.
cli-kwin-script-not-installed = Lo script KWin di Tessera non è installato ({ $path }).
cli-kwin-script-status-current = Lo script KWin di Tessera è installato e corrisponde a questa build di Tessera ({ $path }).
cli-kwin-script-status-drifted = Lo script KWin di Tessera installato è diverso dalla copia di questa build ({ $path }). Esegui `tessera kwin-script install` per aggiornarlo.
cli-kwin-script-status-unreadable = Impossibile leggere lo script KWin di Tessera installato ({ $path }): { $detail }
error-app-kwin-script-needs-consent = Modificare lo script KWin di Tessera richiede il tuo consenso e non è disponibile alcun terminale. Esegui di nuovo il comando con --yes per accettare
error-app-kwin-script-failed = Non è stato possibile modificare lo script KWin di Tessera

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = Integrazione con GNOME
ui-section-integration-script = Integrazione con KDE Plasma
ui-integration-gnome-title = Estensione di GNOME Shell
ui-integration-gnome-description = Permette a Tessera di elencare, mettere a fuoco, spostare e ridimensionare le finestre su GNOME Wayland. Viene installata solo quando lo chiedi.
ui-integration-state-absent = Non installata.
ui-integration-state-installed = Integrazione disattivata.
ui-integration-state-outdated = Installata, ma di un'altra versione di Tessera. Aggiornala per avere tutte le funzioni, come le finestre che tornano al loro schermo su un'altra porta.
ui-integration-state-unreadable = Impossibile leggere l’integrazione installata ({ $detail }).
ui-integration-state-connected = Installata e attiva.
ui-integration-action-install = Installa…
ui-integration-action-update = Aggiorna…
ui-integration-action-remove = Rimuovi…
ui-integration-consent-install = Installare l’estensione di Tessera per GNOME Shell in { $path }? Permette a Tessera di elencare, mettere a fuoco, spostare e ridimensionare le tue finestre su GNOME Wayland. Tessera la attiva nell’elenco delle estensioni di GNOME (enabled-extensions). Con la disposizione attiva, le tue finestre vengono disposte appena è in funzione. Nient’altro viene modificato.
ui-integration-consent-remove = Disattivare l’estensione di Tessera ed eliminare { $path }? Tessera smetterà di disporre le finestre su GNOME Wayland.
ui-integration-confirm-install = Installa
ui-integration-confirm-remove = Rimuovi
ui-integration-cancel = Annulla
ui-integration-working = Applicazione della modifica…
ui-control-unavailable-mouse-resize = Questo sistema non consente di regolare la divisione trascinando un bordo.
ui-control-unavailable-unreachable = Tessera non raggiunge il gestore di finestre in questa sessione.
ui-mouse-native-tiling-title = Disposizione nativa di macOS
ui-mouse-native-tiling-warning = Disattiva la disposizione delle finestre di macOS (Impostazioni di Sistema → Scrivania e Dock → Finestre: affiancamento ai bordi, affiancamento con Opzione e Stage Manager). Altrimenti il sistema ridimensiona la finestra rilasciata e Tessera la riporta al suo posto.
ui-integration-result-installed = Installata. Esci dalla sessione e rientra per attivarla.
ui-integration-result-installed-unenabled = Installata, ma GNOME non l’ha attivata ({ $detail }). Attivala nelle impostazioni delle estensioni di GNOME.
ui-integration-result-all-off = Installata, ma in GNOME tutte le estensioni sono disattivate. Attivale nelle impostazioni delle estensioni di GNOME.
ui-integration-script-result-unenabled = Installata, ma KWin non l’ha attivata ({ $detail }). Attiva lo script nelle Impostazioni di sistema, nella pagina «Script di KWin».
ui-integration-result-removed = Rimossa. Esci dalla sessione e rientra per scaricarla dal GNOME Shell in esecuzione.
ui-integration-script-result-removed = Rimossa. KWin non esegue più lo script.
ui-integration-result-removed-warning = Rimossa, ma un passaggio di pulizia non è terminato ({ $detail }). Controlla le impostazioni delle estensioni di GNOME.
ui-integration-script-result-removed-warning = Rimossa, ma un passaggio di pulizia non è terminato ({ $detail }). Controlla la pagina «Script di KWin» nelle Impostazioni di sistema.
ui-integration-error-data-directory = Impossibile modificare l’integrazione: la cartella dei dati non è stata trovata ({ $detail }).
ui-integration-error-files = Impossibile modificare i file dell’integrazione ({ $detail }).
ui-integration-error-interrupted = La modifica è stata interrotta prima di finire. Controlla lo stato mostrato qui.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = Finestre organizzate
ui-header-tiling-off = Finestre non organizzate
ui-header-tiling-paused = Organizzazione in pausa
ui-header-window-lists-unreadable = Finestre illeggibili
ui-header-window-lists-unreadable-hint = Tessera ha l’accesso a Accessibilità ma non ha potuto leggere le finestre di nessun’altra app, quindi nulla viene organizzato. Rimuovi Tessera in Impostazioni di Sistema > Privacy e sicurezza > Accessibilità, riapri Tessera e concedi di nuovo l’accesso.
ui-header-window-lists-unreadable-hint-override = Tessera ha l’accesso a Accessibilità ma non ha potuto leggere le finestre di nessun’altra app, quindi nulla viene organizzato. Rimuovi Tessera in Impostazioni di Sistema > Privacy e sicurezza > Ignora protezioni di sistema e app, riapri Tessera e concedi di nuovo l’accesso.
ui-header-tiling-switch = Organizza le finestre
ui-header-tiling-switch-permission = Organizza le finestre: manca l’autorizzazione Accessibilità

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = Spazio di lavoro
ui-areas-layout-in-use = Layout in uso
ui-areas-layout-in-use-for = Layout in uso per { $area }
ui-areas-layout-in-use-for-on = Layout in uso per { $area } su { $monitor }
ui-areas-no-area = Nessuno spazio di lavoro segnalato
ui-areas-unsupported = Questo sistema di finestre non può elencare le finestre aperte, quindi da qui non se ne può spostare nessuna.
ui-areas-search = Cerca applicazione o titolo
ui-areas-search-placeholder = Filtra per applicazione o titolo
ui-areas-filter-for = Filtra le finestre in { $name }
ui-areas-select-hint = Seleziona una o più finestre
ui-areas-selected = { $count ->
        [one] { $count } finestra selezionata
       *[other] { $count } finestre selezionate
    }
ui-areas-selected-hidden = { $count ->
        [one] { $count } finestra selezionata
       *[other] { $count } finestre selezionate
    } · { $hidden } fuori dal filtro
ui-areas-move = Sposta
ui-areas-create-rule = Crea regola…
ui-areas-group = { $name } · { $count ->
        [one] { $count } finestra
       *[other] { $count } finestre
    }
ui-areas-empty-area = Nessuna finestra qui
ui-areas-empty-search = Nessuna finestra corrisponde al filtro
ui-areas-empty-search-hint = Cancella il filtro per vederle tutte.
ui-areas-heading = Finestre in { $name }
ui-areas-window-label = { $app }, { $title }, spazio di lavoro { $area }
ui-areas-window-label-untitled = { $app }, spazio di lavoro { $area }
ui-areas-organized = Organizzata
ui-areas-floating = Flottante
ui-areas-full-screen = Schermo intero
ui-areas-moved = { $moved ->
       *[1] { $app } spostata in { $area }.
        [other] { $moved } finestre spostate in { $area }.
    }
ui-areas-moved-partial = { $moved ->
        [one] { $moved } finestra spostata in { $area }.
       *[other] { $moved } finestre spostate in { $area }.
    } { $failed ->
        [one] { $failed } non è stata spostata e resta selezionata.
       *[other] { $failed } non sono state spostate e restano selezionate.
    }
ui-areas-move-failed = { $failed ->
        [one] Non è stato possibile spostare la finestra in { $area }. Resta selezionata.
       *[other] Non è stato possibile spostare { $failed } finestre in { $area }. Restano selezionate.
    }
ui-areas-move-reason = { $result } Motivo: { $reason }
ui-areas-undo = Annulla
ui-areas-move-undone = Spostamento annullato.
ui-areas-count = { $count ->
        [one] { $count } finestra
       *[other] { $count } finestre
    }
ui-areas-card-label = { $name }, { $tiled } organizzate, { $floating } flottanti, layout { $layout }
ui-areas-card-tiled = { $count ->
        [one] { $count } finestra organizzata in { $layout }
       *[other] { $count } finestre organizzate in { $layout }
    }
ui-areas-card-floating = { $count ->
        [one] { $count } flottante
       *[other] { $count } flottanti
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = Sei qui
ui-areas-move-to = Sposta in…
ui-areas-move-to-for = Sposta { $app } in
ui-areas-clear-selection = Cancella selezione
ui-areas-empty-hint = Le finestre che si aprono qui compaiono in questo elenco.
ui-section-areas-on-move = Durante lo spostamento
ui-session-main-ratio-label = Dimensione del riquadro principale
log-warning-operation-trace-start-failed = non è stato possibile avviare la traccia dell'operazione
log-warning-operation-trace-ndjson-write-failed = la traccia dell'operazione non ha potuto scrivere il file NDJSON
log-warning-operation-trace-csv-write-failed = la traccia dell'operazione non ha potuto scrivere il file CSV
log-warning-open-windows-snapshot-failed = non è stato possibile collocare le finestre aperte: lo snapshot del backend non è stato letto
ui-macos-menu-edit = Modifica
ui-macos-menu-undo = Annulla
ui-macos-menu-redo = Ripeti
ui-macos-menu-cut = Taglia
ui-macos-menu-copy = Copia
ui-macos-menu-paste = Incolla
ui-macos-menu-select-all = Seleziona tutto
ui-macos-menu-window = Finestra
ui-macos-menu-close-window = Chiudi finestra
ui-macos-menu-minimize = Contrai
ui-macos-menu-hide = Nascondi Tessera
ui-macos-menu-hide-others = Nascondi altre
ui-macos-menu-show-all = Mostra tutte
ui-macos-fatal-title = Tessera non è riuscito ad avviarsi
ui-windows-fatal-title = Tessera non è riuscito ad avviarsi
log-error-app-panic = errore interno: Tessera ha incontrato un guasto imprevisto. Segnalalo insieme a questa riga

# Notification permission, macOS
error-notification-permission-denied = Le notifiche di Tessera sono disattivate in Impostazioni di Sistema.
error-notification-permission-pending = Il permesso per le notifiche non ha ancora ricevuto risposta.
error-notification-no-app-bundle = Le notifiche richiedono Tessera installato come app.
ui-label-open-notification-settings = Impostazioni notifiche
ui-button-open-notification-settings = Apri Impostazioni di Sistema
ui-label-open-autostart-settings = Elementi login
ui-button-open-autostart-settings = Consenti negli Elementi login…
ui-notification-access-title = Accesso alle notifiche
ui-notification-access-not-determined = Non ancora chiesto
ui-notification-access-denied = Negate in Impostazioni di Sistema
ui-notification-access-alerts-off = Consentite, ma gli avvisi sono disattivati
hud-permission-revoked = Organizzazione in pausa: il permesso di Accessibilità è stato revocato
hud-shortcut-needs-accessibility = Tessera ha bisogno di Accessibilità: { $path }
hud-permission-granted = Organizzazione ripresa: permesso di Accessibilità concesso
hud-focus-follows-mouse-on = Focus con il puntatore: attivo
hud-focus-follows-mouse-off = Focus con il puntatore: disattivo
hud-tiling-off = Organizzazione in pausa
hud-tiling-on = Organizzazione ripresa
hud-new-windows-to-main-on = Nuove finestre nel riquadro principale: attivo
hud-new-windows-to-main-off = Nuove finestre nel riquadro principale: disattivo
hud-presentation-mode-on = Modalità presentazione: attiva
hud-presentation-mode-off = Modalità presentazione: disattiva
hud-rule-saved = Regola salvata per { $app }
hud-rule-not-saved = Nessuna regola salvata: questa finestra non ha un nome di applicazione
hud-monitor-outside-scope = Nessuna modifica: lo schermo è fuori dall'ambito dell'organizzazione
hud-scratchpad-empty = Nessuna finestra nel blocco rapido
hud-window-maximum = { $count ->
    [0] Numero massimo di finestre: nessun limite
   *[other] Numero massimo di finestre: { $count }
}
hud-scratchpad-assigned = Finestra del blocco rapido: { $app }
error-ui-freedesktop-tray-stopped = il servizio StatusNotifierItem si è arrestato
ui-macos-translocated-title = Sposta Tessera nella cartella Applicazioni
ui-macos-translocated-message = Tessera è in esecuzione da un’immagine disco o da una posizione in quarantena, in sola lettura e temporanea. Chiudilo, trascina Tessera.app nella cartella Applicazioni, aprilo da lì e poi consentilo in Privacy e sicurezza > Accessibilità.
ui-macos-translocated-message-override = Tessera è in esecuzione da un’immagine disco o da una posizione in quarantena, in sola lettura e temporanea. Chiudilo, trascina Tessera.app nella cartella Applicazioni, aprilo da lì e poi consentilo in Privacy e sicurezza > Ignora protezioni di sistema e app.
ui-layouts-folder-label = Cartella dei layout
ui-layouts-folder-hint = Gli script di layout si trovano in questa cartella e compaiono in «Aggiungi layout».
ui-label-about-license-named = Licenza { $license }
ui-about-hidden-title = Ciò che questo sistema non offre
ui-about-hidden-hint = Ciò che questo sistema non permette non compare nelle altre pagine. Il motivo è qui e in { $command }.
ui-about-hidden-none = Tutto ciò che offre Tessera funziona su questo sistema.
ui-about-hidden-reason-generic = Questo sistema non ha modo di farlo.
ui-about-hidden-area-rules = { $count ->
    [one] { $count } regola di spazio di lavoro inattiva
   *[other] { $count } regole di spazio di lavoro inattive
}. Restano salvate nel file di configurazione, ma questo sistema non permette di aprire finestre in uno spazio di lavoro scelto.
ui-about-area-rules-title = { $count ->
    [one] { $count } regola di spazio di lavoro inattiva
   *[other] { $count } regole di spazio di lavoro inattive
}
ui-about-area-rules-body = Restano salvate nel file di configurazione, ma questo sistema non permette di aprire finestre in uno spazio di lavoro scelto.
ui-about-warning-save-failed-title = Salvataggio non riuscito
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = Spazi di lavoro (elencare e spostare)
ui-about-cap-click-pick = Scegliere una finestra con un clic
ui-about-cap-mcp-bridge = Ponte per agenti IA
ui-about-window-manager-macos = WindowServer (Accessibilità)
ui-about-fold-report-note = senza titoli di finestra né percorsi
ui-about-fold-recovery-note = ripristinare i layout, riavviare o uscire
ui-about-fold-log-note = per indagare sui problemi
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = espanso
ui-about-fold-collapsed = compresso
ui-about-license-summary = Software libero sotto la GNU General Public License, versione 3 o successiva. I componenti di terze parti mantengono le proprie licenze, elencate dopo il testo della licenza. Il software è fornito «così com’è», senza garanzie di alcun tipo.
ui-section-about-help = Aiuto
ui-debug-no-warnings = Nessun avviso
ui-debug-recovery-hint = Ripristina layout riporta il ciclo e i layout degli spazi di lavoro a quanto definito dal file di configurazione. Le regole e le altre preferenze restano come sono.
ui-button-reset-layouts = Ripristina layout…
ui-unavailable-workspaces = Questo sistema non permette a un'applicazione di elencare i propri spazi di lavoro.
ui-unavailable-workspaces-windows = Windows non permette a un'applicazione di elencare i desktop virtuali né di spostarvi le finestre di altre applicazioni.
ui-unavailable-workspaces-macos = macOS non ha un’API pubblica per elencare o controllare gli Spaces.
ui-unavailable-follow-space-thrown-windows-macos = Questa finestra delle impostazioni di macOS non offre il seguito automatico fino all’area di destinazione.
ui-unavailable-usable-area = Il sistema mantiene le finestre sotto la barra dei menu.
ui-unavailable-builtin-display = Questo computer non ha uno schermo integrato.
ui-unavailable-workspace-switches = Questa sessione non segnala i cambi di spazio di lavoro.
ui-unavailable-window-pick = Questo gestore di finestre non può scegliere una finestra con un clic.
ui-unavailable-autostart-flatpak = L’avvio al login non può essere impostato dall’interno della sandbox Flatpak.

ui-rules-test-label = Prova con una finestra aperta
ui-rules-test-none = Nessuna finestra aperta
ui-rules-verdict-float = Resta flottante
ui-rules-verdict-tile = Entra nel layout
ui-rules-verdict-area-open = Si apre su { $area }
ui-rules-verdict-area-current = Si apre nello spazio di lavoro in cui ti trovi
ui-rules-cause-rule = — eccezione «{ $rule }»
ui-rules-cause-small = — le finestre più piccole di { $size } { $unit } sono flottanti
ui-rules-cause-default = — predefinito per le altre finestre
ui-rules-cause-area-rule = — regola dello spazio di lavoro n. { $position }: «{ $rule }»
ui-rules-cause-monitor-rule = — { $position }ª regola di monitor: «{ $rule }»
ui-rules-cause-area-none = — nessuna regola di spazio di lavoro
ui-rules-effect-tile = Organizza
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = Applicazione { $app}; condizione: { $condition}; azione: { $effect}
ui-rules-regex-tag = espressione regolare
ui-rules-row-condition = · { $condition }
ui-rules-area-title = Apri su uno spazio di lavoro
ui-rules-area-hint = La prima regola che corrisponde decide lo spazio di lavoro.
ui-rules-monitor-title = Apri su un monitor
ui-rules-monitor-hint = La prima regola che corrisponde decide il monitor.
ui-rules-order-moved = { $rule } è ora la regola di spazio di lavoro { $position }.
ui-rules-order-moved-monitor = { $rule } è ora la regola di monitor { $position }.
ui-rules-move-earlier = Sposta la regola { $rule } prima
ui-rules-move-later = Sposta la regola { $rule } dopo
ui-rules-already-first = È già la prima regola.
ui-rules-already-last = È già l’ultima regola.
ui-rules-only-rule = È l’unica regola.
ui-rules-order-keys = Per cambiare l’ordine, trascina, usa i pulsanti o, con il focus sulla regola, premi { $modifier } e la freccia su o giù.
ui-rules-order-hint = Per cambiare l’ordine, trascina, usa i pulsanti o, con il focus sulla regola, premi { $alt }+{ $up } o { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = Eccezioni al predefinito
ui-rules-exceptions-hint = Finestre che fanno il contrario del predefinito qui sotto.
ui-rules-exceptions-today = Attualmente l’eccezione è «{ $effect }».
ui-rules-exceptions-description = Finestre che fanno il contrario del predefinito qui sotto. Attualmente l’eccezione è «{ $effect }».
ui-rules-others-title = Per tutte le altre finestre
ui-rules-default-flips = { $count ->
        [one] Con questa scelta, { $count } eccezione diventa «{ $effect }».
       *[other] Con questa scelta, { $count } eccezioni diventano «{ $effect }».
    }
ui-rule-editor-when = Quando
ui-rule-editor-then = Allora
ui-rule-editor-effect-area = Apri nello spazio di lavoro
ui-rule-editor-effect-monitor = Apri su un monitor
ui-rule-editor-monitor-any = Qualsiasi monitor
ui-rule-editor-monitor-missing = Monitor salvato non connesso: { $monitor }
ui-rule-editor-monitor-ambiguous = Più monitor collegati corrispondono a { $monitor }
ui-rule-editor-current-workspace = Spazio di lavoro corrente
ui-rules-badge-monitor = Sul monitor { $monitor }
ui-rules-effect-on-monitor = { $effect } su { $monitor }
ui-rules-verdict-monitor-open = Si apre su { $monitor }
ui-rule-editor-effect-float-help = La finestra resta fuori dal layout.
ui-rule-editor-effect-tile-help = La finestra entra nel layout, a differenza delle altre.
ui-rule-editor-needs-app = Indica per quale applicazione vale la regola.
ui-rule-editor-app-help = La classe della finestra. Scegliere una finestra aperta la compila per te.
ui-rule-editor-app-placeholder = Es. Firefox
ui-rule-editor-needs-title = Scrivi il titolo della finestra che la regola cerca.
ui-rule-editor-regex-note = Scritta a mano nel file. Tessera mostra e conserva l’espressione. Qui cambi solo ciò che fa la regola.
ui-rules-saved = Regola salvata. Le finestre aperte sono rimaste come erano.
ui-rules-saved-applied = { $count ->
    [one] Regola salvata e applicata a { $count } finestra aperta.
   *[other] Regola salvata e applicata a { $count } finestre aperte.
}
ui-rule-editor-save-failed = Impossibile salvare la regola. I dati inseriti sono ancora qui. Riprova.
ui-rule-editor-save-failed-reason = Impossibile salvare la regola. I dati inseriti sono ancora qui. Riprova. { $reason }
ui-rule-editor-condition = Condizione

ui-layouts-used-in = In uso su { $places }
ui-layouts-where-title = Dove usarlo
ui-layouts-all-areas = Tutti gli spazi di lavoro
ui-layouts-all-areas-inline = tutti gli spazi di lavoro
ui-layouts-all-monitors = Tutti gli schermi
ui-layouts-use-in = Usa su { $place }
ui-layouts-used-notice = { $layout } in uso su { $place }. L’ordine del ciclo non è cambiato.
ui-layouts-sample-windows = Finestre di esempio
ui-layouts-no-main-pane = Questo layout non ha un riquadro principale: numero e dimensione non cambiano nulla qui.
ui-layouts-main-pane-not-in-use = Usa questo layout per modificarne il riquadro principale.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } è ora in posizione { $position } di { $count }.
ui-layouts-change-refused = La modifica non è stata applicata. { $reason }
ui-layouts-count-no-room-on = { $count } non ci stanno: le finestre su { $output } hanno bisogno di più spazio.
ui-layouts-count-no-room = { $count } non ci stanno: le finestre hanno bisogno di più spazio.
ui-layouts-add-title = Aggiungi al ciclo
ui-layouts-gallery-count = { $available } layout su { $total } disponibili da aggiungere.
ui-layouts-gallery-count-custom = { $available } layout su { $total } disponibili da aggiungere, oltre a quelli personalizzati.
ui-layouts-add-layout = Aggiungi layout…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = Trascina un layout per cambiarne la posizione, oppure premi { $alt } + ↑ o ↓ quando ha il focus.
ui-layouts-reorder-hint-before-alt = Trascina un layout per cambiarne la posizione, oppure premi{ " " }
ui-layouts-reorder-hint-before-down = { " " }o{ " " }
ui-layouts-reorder-hint-after-down = { " " }quando ha il focus.
ui-layouts-main-area = Riquadro principale
ui-layouts-row-label = Posizione { $position }: { $name }
ui-layouts-all-in-cycle = Tutti i layout sono già nel ciclo
ui-macos-menu-about = Informazioni su Tessera
ui-shortcuts-filter-clear = Cancella ricerca
ui-shortcuts-recording-prompt = Premi la combinazione…
ui-shortcuts-recording-started = Registrazione. Premi la combinazione; Esc annulla.
ui-shortcut-cancel = Annulla
ui-shortcut-cancel-for = Annulla la registrazione della scorciatoia di { $action }
ui-nav-result-opened = «{ $label }» si trova in { $section }.
ui-test-notification-shown = Avviso di esempio mostrato sullo schermo.
ui-test-notification-sent = Avviso di esempio inviato alle notifiche di sistema.

# N-01b
ui-nav-section = Sezione
ui-rules-area-empty-title = Nessuna regola di spazio di lavoro
ui-rules-area-empty-hint = Crea una regola e seleziona «Apri nello spazio di lavoro».
ui-rules-exceptions-empty-title = Nessuna eccezione
ui-rules-exceptions-empty-hint = Parti da una finestra aperta: scegli l’app e indica cosa farne.
ui-areas-create-rule-for = Crea regola per { $app }
ui-areas-move-selected-to = Sposta le finestre selezionate in
ui-shortcuts-conflict-system-uses = Il sistema usa già questa combinazione.
ui-shortcuts-group-label = Mostra
ui-shortcut-more-for = Altre opzioni per { $action }
ui-shortcut-needs-modifier = Includi { $ctrl }, { $alt } o { $super } nella combinazione.
ui-shortcuts-bases-saved = Salvato. { $count ->
       [one] 1 scorciatoia è cambiata.
       *[other] { $count } scorciatoie sono cambiate.
    }
ui-about-warning-shortcut = Conflitto di scorciatoia: { $action }. { $owner } usa già la combinazione.
ui-about-warning-save-failed = Ultimo salvataggio non riuscito. { $detail }
ui-form-label = { $label }:

error-app-rule-floating-whitelist = Questa regola non può lasciare le finestre flottanti se questo è già il comportamento predefinito. Imposta come predefinita l’organizzazione delle finestre, poi salva la regola.
error-app-rule-unsupported = Questa regola è incompleta o il suo effetto non è disponibile in questa sessione. Nessuna modifica è stata apportata.
log-debug-hud-background-requested-before-map = sfondo dell’HUD richiesto prima della mappatura della finestra

ui-shortcut-row-spoken = { $action }, scorciatoia { $combination }
ui-shortcuts-base-key-for = { $base }, tasto { $key }
ui-shortcuts-count = { $count ->
    [one] 1 scorciatoia
   *[other] { $count } scorciatoie
}
ui-layouts-removed = Layout rimosso: { $layout }.
ui-shortcuts-empty-announcement = Nessuna scorciatoia trovata. Prova con un altro nome o un altro tasto.

ui-rules-shadowed-warning = Una regola precedente corrisponde già a questa applicazione.
ui-layouts-family-main-stack = Principale e pila
ui-layouts-family-grid-columns = Griglia e colonne
ui-layouts-family-focus-full = Focus e schermo intero
ui-layouts-family-spiral-flow = Spirale e flusso
ui-shortcut-swap = Scambia scorciatoia
ui-preferences-mcp-undo-last-action = Annulla l'ultima azione dell'agente
hud-zoom-on = Zoom sul focus attivato
hud-zoom-off = Zoom sul focus disattivato
hud-profile-switched = Profilo: { $profile }
hud-profile-default = Profilo: predefinito
ui-rule-editor-effect-open-in-main = Apri nel riquadro principale
ui-rule-editor-effect-sticky = Fissa su tutti gli spazi di lavoro
ui-rule-editor-effect-open-fullscreen = Apri a schermo intero

ui-command-toggle-zoom-focused = Attiva o disattiva lo zoom per la finestra con il focus
ui-command-assign-scratchpad = Assegna la finestra con il focus al blocco rapido
ui-command-toggle-scratchpad = Mostra o nascondi la finestra del blocco rapido
ui-command-focus-left = Sposta il focus alla finestra a sinistra
ui-command-focus-right = Sposta il focus alla finestra a destra
ui-command-focus-up = Sposta il focus alla finestra sopra
ui-command-focus-down = Sposta il focus alla finestra sotto
ui-command-swap-left = Scambia la finestra con il focus verso sinistra
ui-command-swap-right = Scambia la finestra con il focus verso destra
ui-command-swap-up = Scambia la finestra con il focus verso l’alto
ui-command-swap-down = Scambia la finestra con il focus verso il basso
ui-command-focus-previous-window = Sposta il focus alla finestra precedente
ui-command-select-previous-workspace = Passa allo spazio di lavoro precedente
ui-command-toggle-presentation-mode = Attiva o disattiva la modalità presentazione
ui-command-equalize-splits = Equalizza divisioni
ui-command-flip-bsp-split = Inverti divisione BSP
ui-command-focus-mru-back = Metti a fuoco finestra recente precedente
ui-command-focus-next-same-app = Metti a fuoco prossima finestra della stessa app
ui-command-focus-prev-same-app = Metti a fuoco finestra precedente della stessa app
ui-command-save-focused-window-rule = Salva regola per finestra attiva
ui-label-smart-gaps = Margini esterni intelligenti
ui-tooltip-smart-gaps = Riduci i margini esterni quando è visibile una sola finestra organizzata o una finestra è ingrandita.
ui-smart-gaps-off = Disattivato
ui-smart-gaps-single-tiled = Singola finestra organizzata
ui-smart-gaps-single-or-zoomed = Finestra singola o ingrandita



ui-areas-monitor-topology = Topologia dei monitor
ui-areas-monitor-scope = Spazi di lavoro su { $monitor }
ui-areas-main-pane = Riquadro principale
ui-areas-sticky = Fissa
ui-areas-scratchpad = Blocco appunti
ui-areas-zoomed = Ingrandita
ui-mouse-drag-modifier = Modificatore di trascinamento
ui-mouse-shortcuts-link = Modifica in Scorciatoie
ui-about-health-title = Stato della sessione
ui-about-health-compositor = Compositore delle finestre
ui-about-health-shortcuts = Scorciatoie globali
ui-about-health-reconciliation = Riconciliazione
ui-about-health-autostart = Avvio automatico
ui-about-health-ok = Sano
ui-about-health-compositor-attention = Richiede integrazione
ui-about-health-compositor-unavailable = Non disponibile
ui-about-health-shortcuts-collision = Conflitto di scorciatoie
ui-about-health-shortcuts-unregistered = Non registrata
ui-about-health-shortcuts-disconnected = Integrazione disconnessa
ui-about-health-reconciliation-warn = Divergenze rilevate
ui-about-health-reconciliation-unknown = Non verificato
ui-about-health-autostart-on = Attivo
ui-about-health-autostart-off = Disattivo
ui-about-health-autostart-unavailable = Non disponibile


ui-shell-tiling-paused = L’organizzazione delle finestre è in pausa.
ui-shell-tiling-resume = Riprendi
ui-nav-search-showing-of = Visualizzati { $shown } di { $total }
ui-permission-polling = Controllo automatico ogni secondo…
ui-permission-step-1 = 1. Fai clic su «Apri Impostazioni di Sistema» o «Richiedi accesso» qui sotto.
ui-permission-step-2 = 2. Abilita Tessera in Privacy e sicurezza → Accessibilità.
ui-permission-step-2-override = 2. Abilita Tessera in Privacy e sicurezza → Ignora protezioni di sistema e app.
ui-permission-step-3 = 3. Torna qui: Tessera rileva l’autorizzazione automaticamente.
ui-layouts-custom-fold-summary = Script personalizzati: { $count }
ui-layouts-custom-status-valid = Valido
ui-layouts-custom-status-error = Errore
ui-layouts-cli-new = Nuovo
ui-layouts-cli-check = Verifica
ui-layouts-cli-watch = Osserva
ui-layouts-cli-copy = Copia comando
ui-layouts-cli-title = Studio JS
ui-layouts-cli-description = Crea, verifica e osserva script di layout dal terminale.
ui-layouts-cli-copied = Comando copiato negli appunti.
ui-shortcuts-cheat-sheet = Guida rapida
ui-shortcuts-cheat-sheet-copy = Copia Markdown
ui-shortcuts-cheat-sheet-copied = Scorciatoie copiate negli appunti.



ui-label-workspace-auto-back-and-forth = Cambio automatico allo spazio di lavoro precedente
ui-workspace-auto-back-and-forth-description = Selezionare nuovamente lo spazio di lavoro attuale passa allo spazio di lavoro precedente.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = Questa funzione richiede Tessera Pro. Attiva una chiave di licenza per usarla.
error-access-platform-unavailable = Tessera Pro non è disponibile su questa piattaforma.
ui-pro-ended = Tessera Pro non è più attivo.
ui-custom-layout-not-restored = Layout personalizzato non ripristinato, lo script manca o non è leggibile: { $names }
ui-custom-layout-not-restored-without-pro = Layout personalizzato non ripristinato, richiede Tessera Pro: { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = Prova { $layout } su { $output }
ui-layouts-suggestion-apply = Usa
ui-layouts-reason-portrait = Il monitor è in verticale.
ui-layouts-reason-ultrawide = Il monitor è ultrawide.
ui-layouts-reason-super-ultrawide = Il monitor è super ultrawide.
ui-layouts-reason-large = Il monitor è grande ({ $width } mm).
ui-layouts-reason-estimated = Il monitor è grande (circa { $width } mm).
ui-layouts-suggestion-dismiss = Ignora
ui-layouts-suggestions-switch = Suggerisci un layout per ogni monitor
ui-layouts-suggestions-switch-help = Quando un monitor viene collegato o cambia forma, propone un layout adatto. Nulla cambia finché non lo applichi.
ui-layouts-suggestion-class-portrait = Verticale
ui-layouts-suggestion-class-ultrawide = Ultra panoramico
ui-layouts-suggestion-class-super-ultrawide = Super ultra panoramico
ui-layouts-suggestion-class-large = Grande
ui-layouts-width-measured = { $mm } mm di larghezza
ui-layouts-width-estimated = Circa { $mm } mm di larghezza (stimata)
ui-layouts-centered-max-width = Larghezza del layout Centrato
ui-layouts-centered-max-width-help = Quanta parte della larghezza del monitor usa il layout Centrato.
ui-layouts-adaptive-min-column = Larghezza minima della colonna
ui-layouts-adaptive-min-column-help = La colonna più stretta creata dal layout Colonne adattive.
ui-unit-millimeters = mm
hud-layout-suggestion = Un suggerimento di layout per { $output } attende nelle Preferenze
error-layout-suggestion-none = Nessun suggerimento di layout in attesa per questo monitor.

ui-preferences-license-key-label = Hai già una chiave Pro?
ui-preferences-license-remove = Rimuovi licenza
error-profile-not-found = nella configurazione non è definito alcun profilo chiamato { $name }
error-profile-invalid = un profilo non è valido e non è stato usato
error-profile-overlay-key = Il profilo { $name } imposta { $key }, che un profilo non può cambiare, quindi il profilo non è stato usato.
error-profile-name-empty = Il profilo non ha un nome.
error-profile-name-long = name può avere al massimo { $max } caratteri.
error-profile-name-character = name può avere solo a-z, 0-9 e «-», non «{ $got }».
error-profile-name-taken = Un altro profilo prima di questo ha lo stesso nome.
error-profile-range = { $key } deve essere tra { $min } e { $max }, non { $got }.
error-profile-number = { $key } deve essere un numero intero a partire da 0, non { $got }.
error-profile-time = { $key } deve essere un orario tra 00:00 e 23:59, non { $got }.
error-profile-day = days può avere solo mon, tue, wed, thu, fri, sat e sun, non { $got }.
error-profile-same-times = from e to devono essere orari diversi.
error-profile-no-condition = Il profilo non ha nessuna condizione in «when».
error-profile-empty = { $key } è vuoto. Serve almeno un elemento.
error-profile-rule-twice = La regola { $rule } è sia in rules-enabled sia in rules-disabled.
error-profile-malformed = Tessera non può leggere il valore di { $key }.
error-profile-unknown-field = Tessera non conosce il campo { $key }.

ui-preferences-open-config-folder = Modifica nel file di configurazione


error-sync-off = la sincronizzazione è disattivata: scegli prima una cartella di sincronizzazione
error-sync-folder-invalid = la cartella di sincronizzazione deve essere una cartella esistente indicata con il percorso completo
error-sync-folder-inside-tessera = la cartella di sincronizzazione non può trovarsi nella cartella di configurazione o di stato di Tessera
error-sync-folder-unwritable = la cartella di sincronizzazione non può essere letta o scritta
error-sync-symlink = la cartella di sincronizzazione contiene un collegamento simbolico al posto di un file dello snapshot; non viene mai seguito
error-sync-file-too-large = un file nella cartella di sincronizzazione è troppo grande per essere letto, quindi quel computer non viene sincronizzato
error-sync-session-invalid = un file di sessione nella cartella di sincronizzazione non è una sessione salvata valida, quindi non è stato usato
error-sync-snapshot-invalid = un computer nella cartella di sincronizzazione ha impostazioni che non si possono leggere, quindi non viene sincronizzato
error-sync-file-unread = questo file o questa cartella non si può leggere, è troppo grande o non è testo, quindi non viene sincronizzato e gli altri computer mantengono la loro versione
error-sync-file-name-taken = un altro file qui ha questo nome con maiuscole o minuscole diverse, quindi questo si trova solo sugli altri computer
error-sync-file-name-refused = Windows non consente questo nome di file, quindi il file si trova solo sugli altri computer finché lì non riceve un altro nome
error-sync-conflict-not-found = nessun conflitto registrato per questa chiave

ui-folder-chooser-title = Scegli cartella…
ui-folder-chooser-failed = Impossibile scegliere una cartella di sincronizzazione.


ui-window-sessions-save = Salva
ui-window-sessions-restore = Ripristina
ui-window-sessions-launch-missing = Avvia le applicazioni mancanti
ui-window-sessions-rename = Rinomina
ui-window-sessions-delete = Elimina
ui-window-sessions-restored = Sessione ripristinata: { $name }
error-session-not-found = non esiste una sessione salvata di nome { $name }
error-session-exists = esiste già una sessione salvata di nome { $name }
error-session-corrupt = il file di sessione { $path } non è leggibile, quindi non è stato modificato
error-session-version = il file di sessione { $path } è stato salvato da una versione più recente di Tessera
error-session-too-large = il file di sessione { $path } è troppo grande per essere letto
error-session-busy = è in corso il ripristino di un’altra sessione; attendi che finisca
error-session-selection = Seleziona almeno una finestra.
error-session-name = il nome di una sessione usa lettere minuscole, cifre e trattini, fino a 64 caratteri
error-session-write = impossibile salvare il file di sessione { $path }; il file precedente è stato mantenuto
error-session-partial = la sessione { $name } è stata ripristinata solo in parte

error-access-store-unavailable = La credenziale del posto non può essere letta né salvata su questo computer.
ui-preferences-license-deactivate = Disattiva questo computer

ui-setting-on = attivo
ui-setting-off = disattivo
ui-setting-changed = Modifica · { $label }: { $old } → { $value }
ui-setting-undone = Annullato{ $page }: { $label } → { $value }.
ui-setting-empty = Niente da annullare.
ui-restore-page = Ripristina questa pagina…
ui-restore-confirm = Ripristina ({ $count })
ui-restore-standard = Tutte le impostazioni sono predefinite.
ui-restore-count = Impostazioni modificate: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = Cambiano solo queste impostazioni:
ui-restore-rules = Le regole restano invariate.
ui-restore-done = { $page } — Valori predefiniti ripristinati ({ $count }).
ui-setting-undo-in-area = Torna a «{ $area }» per annullare questa modifica.
ui-setting-stale = Una modifica successiva è stata mantenuta.
ui-restore-unreadable = Verifica le scorciatoie illeggibili nel file.
ui-setting-unbound = Nessuna scorciatoia
ui-setting-cycle = Il tuo ciclo
ui-restore-safe = Nessuna regola, disposizione, sessione o profilo verrà eliminato.
ui-setting-cycle-removed = «{ $name }» è stato rimosso dal ciclo.
ui-setting-cycle-added = «{ $name }» è stato aggiunto al ciclo.
ui-setting-cycle-moved = «{ $name }» è passato alla posizione { $position } del ciclo.


ui-command-restore-window-positions = Smetti di organizzare e rimetti a posto le finestre
hud-windows-restored =
    Le finestre sono tornate al loro posto
    Tessera non organizza più le finestre.
hud-windows-already =
    Le finestre sono già al loro posto
    Tessera non organizza più le finestre.
hud-windows-empty =
    Nessuna finestra da riposizionare
    Tessera non organizza più le finestre.
hud-windows-unavailable =
    Le finestre non sono ancora tornate al loro posto
    Tessera non organizza più le finestre, ma ora non riesce a leggerle. Riprova tra poco.
ui-arrange-again = Disponi di nuovo
hud-arrange-tray = Nell’area di notifica scegli «{ $entry }».

ui-working-progress = { $name } — { $placed } di { $total } al loro posto
ui-working-moving = Spostamento di { $app }
ui-working-opening = Apertura di { $app }
ui-working-checking = Verifica delle finestre mancanti
ui-working-cancel = Annulla
ui-working-done = Tutto al suo posto.
ui-working-stopped = Annullato. Le finestre spostate restano dove sono.
ui-working-monitor = Monitor scollegato. Uso del principale.
ui-working-closed = Chiusa e avvio disattivato.
ui-working-missing = Applicazione non installata.
ui-working-timeout = Nessuna finestra in tempo.
ui-working-workspace = Spazio non disponibile.
ui-working-failed = Impossibile aprire o spostare la finestra.
ui-working-canceled = Annullato prima di questa finestra.
ui-working-moved-by-user = Hai spostato questa finestra, quindi resta dove l’hai messa.
ui-working-retry = Riprova
ui-working-license = Per aprire serve Tessera Pro. Nessuna finestra spostata. La sessione resta salvata.
ui-working-close = Chiudi



ui-section-application-updates = Aggiornamenti
ui-label-notify-new-version = Avvisami delle nuove versioni
ui-help-notify-new-version = Una volta al giorno Tessera legge l’elenco pubblico delle versioni. Non invia identificatori. Il server vede il tuo indirizzo internet come su qualsiasi sito.
ui-label-running-version = Versione { $version }
ui-button-check-new-version = Verifica ora
ui-new-version-never = Nessuna verifica effettuata.
ui-new-version-reading = Verifica in corso…
ui-new-version-none = Hai già la versione più recente.
ui-new-version-failed = Impossibile leggere l’elenco delle versioni. Controlla la connessione a internet e riprova.
ui-new-version-available = È disponibile Tessera { $version }
ui-new-version-card = Usi la versione { $version }. La pagina delle novità si apre nel browser.
ui-button-new-version-notes = Vedi novità
hud-new-version = Usi la versione { $version }. Tessera non scarica né installa nulla. Vedi Informazioni e diagnostica.
ui-unavailable-new-version-flatpak = Il Flatpak di Tessera non ha accesso alla rete e non cerca nuove versioni.

error-config-paused = Correggi il file per cambiare le impostazioni
error-window-stopped = Tessera ha smesso di disporre le finestre: ha perso il contatto con il sistema delle finestre
ui-config-back = Configurazione letta: disposizione ripresa. Tessera ha letto il file corretto, senza riavviarsi.
ui-config-off = Configurazione letta. Disposizione ancora disattivata: il file contiene “tiling-enabled: false”.
ui-config-paused = Disposizione in pausa
ui-config-line = Errore di configurazione alla riga { $line }
ui-config-setting = Il file di configurazione contiene un valore non valido per { $setting }
ui-config-read = Tessera non riesce a leggere la configurazione
ui-config-paused-detail = Disposizione in pausa.
ui-config-unchanged = Tessera non ha modificato il file.
ui-config-open = Apri il file
ui-config-preferences = Apri le preferenze
ui-config-unmoved = Nessuna finestra spostata. File invariato.
ui-config-tray = Disposizione in pausa: errore alla riga { $line }
ui-config-resumed = Tessera dispone di nuovo le finestre
ui-config-restarted = Tessera si è riavviato
ui-config-still = Le finestre restano al loro posto.
ui-config-retry = Il file è stato riletto e contiene ancora un errore.
ui-config-retry-line = Il file è stato riletto. L’errore alla riga { $line } è ancora presente.
ui-config-detail = Tessera non capisce questa riga: { $detail }
ui-config-lost = Nessun contatto con il sistema delle finestre: la disposizione è interrotta. Riavvia Tessera.
ui-config-no-contact = Nessun contatto
ui-config-state-paused = In pausa
ui-config-stopped = Disposizione interrotta
ui-config-tray-stopped = Disposizione interrotta: nessun contatto con il sistema delle finestre
ui-config-login-read = Disposizione in pausa: Tessera non riesce a leggere la configurazione
ui-config-login-setting = Disposizione in pausa: valore non valido per { $setting }
ui-config-login-line = Disposizione in pausa: errore alla riga { $line } della configurazione


hud-problem-sizes = Impossibile salvare le dimensioni delle finestre.
hud-problem-disk = Il disco è pieno o la cartella non consente la scrittura.
hud-problem-keys = { $count ->
    [one] Il sistema ha rifiutato una scorciatoia.
   *[other] Il sistema ha rifiutato { $count } scorciatoie.
    }
hud-problem-held = Un altro programma potrebbe usare gli stessi tasti.
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera, avviso: { $text }
hud-spoken-error = Tessera, errore: { $text }
hud-notified-error = Errore: { $text }
hud-problem-settings = { $count ->
    [one] Un’impostazione del file non è stata usata
   *[other] { $count } impostazioni del file non sono state usate
    }
hud-problem-first = La prima disposizione delle finestre non è riuscita.
hud-problem-start = { $count } avvisi all’avvio
hud-problem-held-count = { $count } avvisi durante la presentazione
hud-problem-count = { $count } avvisi
hud-problem-see = Vedi Informazioni e diagnostica.
ui-problem-view = Vedi problemi
ui-problem-unknown = Tessera non conosce «{ $setting }».
ui-problem-unknown-title = Impostazione sconosciuta nel file di configurazione
ui-problem-value = Tessera non può usare il valore di «{ $setting }».
ui-problem-value-title = Valore non valido nel file di configurazione
ui-problem-rest = { $text } Le altre impostazioni sono in uso.
ui-problem-retry = Riprova
ui-problem-file = Vedi nel file
ui-problem-arrange = Disponi di nuovo
ui-problem-log = Registro di Tessera
ui-problem-open = Apri cartella del registro
ui-problem-register = Registra di nuovo
ui-problem-reread = Ho corretto, rileggi
ui-problem-saved = Dimensioni e disposizioni salvate.
ui-problem-failed = Salvataggio ancora non riuscito.
ui-problem-registered = Scorciatoie registrate.
ui-problem-read = File riletto senza errori.
ui-problem-arranged = Finestre disposte.
ui-problem-no-answer = Una finestra non ha risposto in tempo. Le finestre sono rimaste dov’erano.

ui-integration-action-enable = Attiva…
ui-integration-retry = Riprova…
ui-integration-result-on = Installata e attiva.
ui-integration-script-title = Script di KWin (KDE Plasma)
ui-integration-script-description = Permette a Tessera di elencare, mettere a fuoco, spostare e ridimensionare le finestre su KDE Plasma Wayland. Viene installato solo quando lo chiedi.
ui-integration-script-missing = Manca l’integrazione con KDE Plasma
ui-integration-script-question-enable = Attivare l’integrazione con KDE Plasma?
ui-integration-script-question-install = Installare l’integrazione con KDE Plasma?
ui-integration-script-question-remove = Rimuovere l’integrazione con KDE Plasma?
ui-integration-script-question-update = Aggiornare l’integrazione con KDE Plasma?
ui-integration-script-old = L’integrazione con KDE Plasma non corrisponde a questa versione di Tessera
ui-integration-script-off = L’integrazione con KDE Plasma è disattivata
ui-integration-script-waiting = In attesa della risposta di KWin.
ui-integration-script-consent-install = Installare lo script di Tessera per KWin in { $path }? Permette a Tessera di elencare, mettere a fuoco, spostare e ridimensionare le tue finestre su KDE Plasma Wayland. Tessera lo attiva nelle impostazioni di KWin (kwinrc). Con la disposizione attiva, le tue finestre vengono disposte subito dopo. Nient’altro viene modificato.
ui-integration-shell-missing = Manca l’integrazione con GNOME
ui-integration-shell-question-enable = Attivare l’integrazione con GNOME?
ui-integration-shell-question-install = Installare l’integrazione con GNOME?
ui-integration-shell-question-remove = Rimuovere l’integrazione con GNOME?
ui-integration-shell-question-update = Aggiornare l’integrazione con GNOME?
ui-integration-shell-old = L’integrazione con GNOME non corrisponde a questa versione di Tessera
ui-integration-shell-off = L’integrazione con GNOME è disattivata
ui-integration-shell-waiting = In attesa della risposta di GNOME Shell.
ui-integration-script-consent-remove = Disattivare lo script di Tessera per KWin ed eliminare { $path }? Tessera smetterà di disporre le finestre su KDE Plasma Wayland.
cli-kwin-script-enable-failed = KWin non l’ha attivato ({ $detail }). Attivalo nelle Impostazioni di sistema, nella pagina «Script di KWin».
cli-kwin-script-cleanup-warning = Non è stato possibile completare un passaggio di pulizia ({ $detail }). Controlla la pagina «Script di KWin» nelle Impostazioni di sistema.
cli-gnome-ext-next-login = Esci dalla sessione e rientra per attivarla.
ui-control-unavailable-integration = Tessera non raggiunge ancora il gestore di finestre. Guarda che cosa manca nella pagina «Spazi di lavoro e finestre».
ui-integration-paused = L’organizzazione delle finestre è in pausa.
cli-kwin-script-next-login = Esci dalla sessione e rientra per attivarlo.
ui-integration-missing-detail = Senza l’integrazione Tessera non può spostare le finestre.
ui-integration-old-detail = Con la versione installata Tessera non può spostare le finestre.
ui-integration-off-detail = Con l’integrazione disattivata Tessera non può spostare le finestre.
ui-integration-installing = Installazione dell’integrazione…
ui-integration-updating = Aggiornamento dell’integrazione…
ui-integration-enabling = Attivazione dell’integrazione…
ui-integration-install-failed = Impossibile installare l’integrazione
ui-integration-update-failed = Impossibile aggiornare l’integrazione
ui-integration-enable-failed = Impossibile attivare l’integrazione
ui-integration-tray-install = Installa l’integrazione…
ui-integration-tray-update = Aggiorna l’integrazione…
ui-integration-tray-enable = Attiva l’integrazione…
ui-integration-confirm-update = Aggiorna
ui-integration-confirm-enable = Attiva

ui-command-show-shortcuts = Mostra le scorciatoie sullo schermo
ui-tray-shortcuts = Scorciatoie sullo schermo
ui-panel-hold = Tieni premuto e premi
ui-panel-toggle = apre e chiude
ui-panel-close = chiude
ui-panel-change = Modifica scorciatoie…
ui-panel-active = in uso
ui-panel-title = Scorciatoie
ui-panel-layouts = Disposizioni
ui-panel-windows = Finestre
ui-panel-monitors = Monitor
ui-panel-areas = Monitor e spazi
ui-panel-line-size = Riquadro principale: riduci · espandi
ui-panel-line-count = Finestre principali: più · meno
ui-panel-line-focus = Attiva: precedente · successiva
ui-panel-line-swap = Scambia: precedente · successiva
ui-panel-line-focus-main = Attiva la principale
ui-panel-line-swap-main = Scambia con la principale
ui-panel-line-float = Rendi flottante o disponi
ui-panel-line-tiling = Attiva o sospendi Tessera
ui-panel-line-focus-side = Attiva: precedente · successivo
ui-panel-line-focus-number = { $count ->
        [2] Attiva il monitor { $first } o { $last }
       *[other] Attiva il monitor da { $first } a { $last }
    }
ui-panel-line-move-side = Sposta: precedente · successivo
ui-panel-line-move-number = { $count ->
        [2] Sposta sul monitor { $first } o { $last }
       *[other] Sposta sul monitor da { $first } a { $last }
    }
ui-panel-line-area-side = Sposta nello spazio accanto
ui-panel-line-area-number = { $count ->
        [2] Sposta nello spazio { $first } o { $last }
       *[other] Sposta nello spazio da { $first } a { $last }
    }



ui-welcome-title = Benvenuto in Tessera
ui-welcome-intro = Tessera dispone le finestre aperte senza sovrapporle.
ui-welcome-before = Prima
ui-welcome-after = Dopo: { $layout }
ui-welcome-five = Cinque scorciatoie per iniziare
ui-welcome-all = Tutte le scorciatoie
ui-welcome-login = Apri Tessera all’accesso
ui-welcome-arrange = Disponi le mie finestre
ui-welcome-later = Non ora
ui-welcome-permission = Autorizza…
ui-welcome-missing = Manca il permesso di accessibilità
ui-welcome-missing-detail = Senza questo permesso Tessera non può spostare le finestre.
ui-welcome-missing-asked = In Impostazioni di Sistema, abilita Tessera in Privacy e sicurezza → Accessibilità.
ui-welcome-missing-asked-override = In Impostazioni di Sistema, abilita Tessera in Privacy e sicurezza → Ignora protezioni di sistema e app.
ui-welcome-connecting = In attesa della risposta del gestore delle finestre.
ui-welcome-wait = In attesa della tua risposta
ui-welcome-granted = Nessuna finestra si è spostata. Tessera attende la tua risposta.
hud-tiling-left-off = Tessera è aperto con la disposizione disattivata
hud-first-arrangement = Le finestre sono disposte
ui-welcome-tray = Menu di Tessera nell’area di notifica
ui-welcome-menu = Menu di Tessera nella barra dei menu
ui-welcome-tooltip = Tessera attende la tua risposta per disporre le finestre
ui-welcome-unavailable = L’avvio automatico non è disponibile.
ui-welcome-installed = Integrazione installata
ui-welcome-relogin = Esci e accedi di nuovo per attivare l’integrazione. Poi apri Tessera per disporre le finestre.
ui-welcome-open = Apri il benvenuto
ui-swap-offer-title = Questo scambio non entra qui
ui-swap-conflict-column = { $first } e { $second } non entrano nella stessa colonna.
ui-swap-conflict-row = { $first } e { $second } non entrano nella stessa riga.
ui-swap-conflict-one-column = Le finestre di { $app } non entrano nella stessa colonna.
ui-swap-conflict-one-row = Le finestre di { $app } non entrano nella stessa riga.
ui-swap-conflict-anonymous = Un’applicazione
ui-swap-conflict-single = { $app } non entra nello spazio assegnato.
ui-swap-conflict-unknown = Queste finestre non entrano insieme qui.
ui-swap-offer-fits = In questa altra disposizione entrano.
ui-swap-offer-outside = Questa disposizione non è nel tuo ciclo.
ui-swap-offer-incomplete = Tessera non ha potuto completare la verifica delle altre disposizioni.
ui-swap-offer-no-fit = { $count ->
    [one] Nessun’altra disposizione ha spazio per la finestra.
   *[other] Nessun’altra disposizione ha spazio per le { $count } finestre.
    }
ui-swap-offer-apply = Usa questa disposizione e scambia
ui-swap-offer-dismiss = Ignora
ui-swap-offer-undo = Annulla
ui-swap-offer-receipt = { $first } e { $second } si sono scambiati di posto.
ui-swap-offer-receipt-one = Le finestre di { $app } si sono scambiate di posto.
ui-swap-offer-now = Ora
ui-swap-offer-suggested = Suggerita
ui-swap-offer-description-now = Disposizione attuale: { $layout }.
ui-swap-offer-description-suggested = Disposizione suggerita: { $layout }.
ui-swap-offer-open-layouts = Apri Disposizioni per rispondere.

error-profile-time-missing = L’orario non ha { $key }.
