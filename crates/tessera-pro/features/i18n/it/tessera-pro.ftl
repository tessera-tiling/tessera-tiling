error-custom-layout-invalid-request = la richiesta del layout personalizzato non è valida
error-custom-layout-protocol-version = il worker del layout personalizzato usa una versione del protocollo incompatibile
error-custom-layout-js-exception = lo script del layout personalizzato non è riuscito
error-custom-layout-invalid-geometry = il layout personalizzato ha restituito una geometria delle finestre non valida
error-custom-layout-timeout = il layout personalizzato ha superato il limite di tempo di esecuzione
error-custom-layout-unsupported-operation = l'operazione del layout personalizzato non è supportata
error-custom-layout-internal = il worker del layout personalizzato non è riuscito
error-custom-layout-sandbox-unavailable = la sandbox del sistema operativo per il layout personalizzato non è disponibile
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = impossibile caricare lo script di un layout personalizzato
log-warning-custom-layout-too-large = lo script del layout personalizzato supera il limite di dimensione
log-warning-mcp-allowed-tool-unknown = lo strumento MCP consentito configurato è sconosciuto per questa build
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = la cornice della finestra è vuota
# A script extends a native layout this build does not know.
error-layout-unknown-extension = estensione di layout nativo sconosciuta { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = ID finestra non valido { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = il layout { $layout } non espone { $command }
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = il thread di valutazione del layout è andato in panic
ui-tab-agents = Agenti IA
ui-header-desc-agents = Lascia che Claude, Codex o un altro agente lavori con le tue finestre. Decidi tu cosa vede e modifica.
ui-search-entry-agents = Agenti IA (MCP)
ui-preferences-mcp-enabled-help = Possono connettersi solo i programmi che apri su questo computer.
ui-search-synonym-mcp = agenti IA MCP assistente
ui-mcp-permission-title = Autorizzazione
ui-mcp-connect-title = Collega un agente
ui-mcp-command-copied = Testo copiato.
ui-button-mcp-copy = Copia
ui-mcp-activity-title = Azioni degli agenti
ui-mcp-activity-undo-title = Ultima modifica del layout
ui-mcp-connect-format-cli = Comando CLI
ui-mcp-connect-format-json = JSON mcpServers
ui-mcp-connect-format-label = Formato di connessione
# Pro page
ui-tab-activate = Attiva
ui-header-desc-pro = La tua chiave di licenza e le funzioni che sblocca.
error-license-malformed = Questa chiave di licenza non ha un formato valido.
error-license-unknown-key-id = Questa chiave di licenza è stata firmata con una chiave che questa versione non conosce. Aggiorna Tessera e riprova.
error-license-bad-signature = La firma di questa chiave di licenza non è valida.
error-license-unsupported-version = Questa chiave di licenza usa un formato che questa versione non supporta. Aggiorna Tessera e riprova.
error-license-id-not-allowed = Questa chiave di licenza non è più accettata.
error-license-no-pro-entitlement = Questa chiave di licenza non include Tessera Pro.
error-license-too-large = Questa chiave di licenza è troppo lunga.
error-license-file-unreadable = Il file di licenza { $path } non è leggibile o non contiene una chiave valida. Non è stato modificato.
error-license-file-write = Impossibile scrivere il file di licenza { $path }.
error-license-removed-meanwhile = La licenza è stata rimossa da questo computer durante l’attivazione, quindi la chiave non è stata salvata. Per usare Pro, attiva di nuovo la chiave.
error-license-backup-exists = Impossibile mettere da parte il file di licenza { $path } perché la sua copia di backup esiste già. Riprova tra un momento.
cli-license-status = Tessera Pro: { $status ->
        [licensed] attivo
       *[free] non attivo
    } (file di licenza { $path })
cli-license-mismatch = Avviso: questo comando legge { $path } e trova Tessera Pro { $status ->
        [licensed] attivo
       *[free] non attivo
    }, a differenza del Tessera in esecuzione. I due potrebbero usare cartelle di stato diverse.
# Pro page.
ui-pro-about-license-summary = Questo programma è soggetto al Contratto di licenza con l’utente finale di Tessera. Il suo nucleo è software libero ai sensi della GNU General Public License, versione 3 o successiva. I componenti di terze parti mantengono le proprie licenze. Il software è fornito «così com’è», senza garanzie di alcun tipo.
ui-pro-heading = Tessera Pro
ui-pro-description = Licenza individuale. Paghi una volta, senza abbonamento.
ui-pro-features-heading = Cosa sblocca Pro
ui-pro-feature-custom-layouts = Layout JavaScript personalizzati
ui-pro-feature-mcp = Server MCP per agenti IA
ui-pro-feature-presets = Preimpostazioni di layout con nome
ui-pro-feature-custom-layouts-detail = Scrivi le tue regole per posizionare le finestre.
ui-pro-feature-mcp-detail = Controlla Tessera con agenti e strumenti compatibili.
ui-pro-feature-presets-detail = Salva combinazioni di layout da riutilizzare.
ui-pro-feature-context-profiles-detail = Cambia le impostazioni in base al contesto di lavoro.
ui-pro-feature-sync-detail = Usa le stesse impostazioni su tutti i tuoi computer, tramite una tua cartella.
ui-pro-feature-window-sessions-detail = Salva ciò che è aperto e la posizione di ogni finestra, e riapri tutto più tardi.
ui-pro-license-heading = La tua licenza
ui-pro-status-free = Gratuito: le funzioni Pro sono bloccate.
ui-pro-status-licensed = Concesso in licenza a { $name }
ui-pro-status-licensed-generic = Con licenza
ui-pro-key-activate = Attiva
ui-pro-remove-confirm = Rimuovi la licenza da questo computer
ui-pro-remove-effect = Le pagine Pro scompaiono e le loro funzioni si fermano. Non viene eliminato nulla.
ui-pro-buy = Acquista Pro
ui-pro-recover = Recupera una chiave
cli-profile-list-empty = Nella configurazione non è definito alcun profilo.
cli-profile-status-active = Profilo attivo: { $name }
cli-profile-status-none = Nessun profilo è attivo: vale la configurazione di base.
cli-profile-status-manual = Scelto a mano. Esegui "tessera profile auto" perché tornino a scegliere le condizioni.
cli-profile-status-automatic = Scelto automaticamente dalle condizioni dei profili.
cli-profile-used = Il profilo { $name } resta in uso finché non esegui "tessera profile auto".
cli-profile-auto = Le condizioni dei profili tornano a scegliere il profilo attivo.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = Profili
ui-header-desc-profiles = Un profilo cambia alcune impostazioni finché le sue condizioni valgono. Quando non valgono più, torna la configurazione di base.
ui-profiles-heading = Profili di contesto
ui-profiles-order-hint = In automatico diventa attivo il primo in cui tutto vale. I pulsanti di spostamento cambiano l’ordine.
ui-profiles-use-now = Usa ora
ui-profiles-active = Profilo attivo: { $name }
ui-profiles-default = Nessun profilo attivo: vale la configurazione di base.
ui-profiles-invalid = Non valido: { $reason }
ui-profiles-in-use = In uso
ui-profiles-changes = Cambia { $changes }
ui-profiles-set = { $name }: { $value }
ui-profiles-reason = { $reason ->
        [manual] Scelto da te. Resta finché non torni all’automatico.
        [matched] È il primo dell’elenco in cui tutto vale ora.
        [settling] Un altro profilo si applicherà quando le condizioni saranno stabili.
        [held] Un altro profilo attende che l’applicazione in primo piano si stabilizzi.
       *[none] Nessun profilo soddisfa tutte le sue condizioni.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] I monitor collegati
        [time] L’ora locale
        [focused-app] L’applicazione in primo piano
       *[network] La rete
    } non si può leggere qui, quindi le condizioni che lo usano non valgono.
ui-pro-feature-context-profiles = Profili di contesto
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = Sincronizzazione: disattivata
cli-sync-folder = Sincronizzazione: attiva, tramite { $folder }
cli-sync-machine = Questo computer: { $label } ({ $machine })
cli-sync-last-export = Ultima esportazione: { $when }
cli-sync-last-import = Ultima importazione: { $when }
cli-sync-never = mai
cli-sync-ago = { $seconds } s fa
cli-sync-machines = Computer visti: { $machines }
cli-sync-waiting = In attesa del client di sincronizzazione: { $machines }
cli-sync-conflict = Conflitto su { $key }: questo computer ha { $local }, { $label } ha { $remote }
cli-sync-absent = (assente)
cli-sync-last-error = Ultimo errore: { $error }
ui-tab-sync = Sincronizzazione
ui-header-desc-sync = Mantieni le stesse impostazioni su ogni computer tramite una cartella condivisa.
ui-sync-heading = Sincronizza tra computer
ui-sync-description = Usa le stesse impostazioni su macOS, Windows e Linux tramite una tua cartella.
ui-sync-folder-unset = Nessuna cartella scelta
ui-sync-disable = Disattiva
ui-sync-status-idle = Aggiornato
ui-sync-status-waiting-client = In attesa del client di sincronizzazione: { $machines }
ui-sync-take-local = Mantieni questo valore
ui-sync-take-remote = Usa quello di { $label }
ui-sync-restored = Questi file o queste cartelle non c’erano più, quindi Tessera ha ripristinato ciò che aveva sincronizzato per ultimo.
ui-sync-conflict-notice = Non è andato perso nulla. Finché non scegli, ogni computer mantiene il proprio valore. Le altre modifiche di entrambi sono già state applicate.
ui-sync-privacy-note = La cartella contiene le impostazioni in file di testo non cifrati. Le sessioni salvate nominano le applicazioni che usi.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = Sessioni di finestre
ui-header-desc-window-sessions = Salva le applicazioni aperte e la posizione di ogni finestra, e ripristinale più tardi.
ui-window-sessions-heading = Salva la sessione attuale
ui-window-sessions-name = Nome
ui-window-sessions-name-help = Lettere minuscole, cifre e trattini.
ui-window-sessions-launch-missing-help = Durante il ripristino, avvia le applicazioni installate che non sono aperte.
ui-window-sessions-saved-heading = Sessioni salvate
ui-window-sessions-empty = Nessuna sessione salvata
ui-window-sessions-misnamed = File non elencati: { $files }. Il nome di una sessione può contenere solo lettere minuscole dalla a alla z, cifre e trattini, per un massimo di 64 caratteri.
ui-window-sessions-delete-confirm = La sessione «{ $name }» verrà eliminata. Le applicazioni e le finestre non cambiano.
ui-window-sessions-entries = { $count ->
    [one] { $count } finestra
   *[other] { $count } finestre
}
ui-window-sessions-saved-at = { $entries } · salvata il { $date }
ui-window-sessions-report = Ultimo ripristino: { $name }
ui-window-sessions-outcome-placed = Posizionata
ui-window-sessions-outcome-already-placed = Già al suo posto
ui-window-sessions-outcome-launched = Avviata e posizionata
ui-window-sessions-outcome-not-launchable = Non trovata per l’avvio
ui-window-sessions-outcome-not-running = Non è aperta
ui-window-sessions-outcome-unmanaged = Non è una finestra di applicazione; ignorata
ui-window-sessions-outcome-timed-out = Non è comparsa in tempo
ui-window-sessions-outcome-output-missing = Monitor assente; posizionata sul monitor principale
ui-window-sessions-outcome-workspace-unsupported = Spazio di lavoro non supportato su questo sistema o schermo
ui-window-sessions-outcome-failed = Impossibile posizionarla
ui-tray-restore-session = Ripristina sessione
cli-session-list-empty = Nessuna sessione di finestre salvata.
error-lease-pending = Questa chiave di licenza deve essere attivata online su questo computer.
error-lease-too-large = La concessione del posto è troppo lunga.
error-lease-malformed = La concessione del posto non è in un formato valido. Attiva di nuovo la chiave.
error-lease-unknown-key-id = La concessione del posto è stata firmata con una chiave che questa versione non conosce. Aggiorna Tessera.
error-lease-bad-signature = La concessione del posto ha una firma non valida. Attiva di nuovo la chiave.
error-lease-unsupported-version = La concessione del posto usa un formato che questa versione non supporta. Aggiorna Tessera.
error-lease-seat-mismatch = La concessione del posto appartiene a un altro computer o posto. Attiva di nuovo la chiave.
error-lease-lifetime-too-long = La concessione del posto dura più del consentito. Attiva di nuovo la chiave.
error-lease-future-issued = La concessione del posto è stata emessa nel futuro. Controlla l’orologio di sistema.
error-lease-expired = La concessione del posto è scaduta. Connettiti a internet perché Tessera possa rinnovarla.
error-lease-clock-rollback = L’orologio di sistema è indietro rispetto all’ultima ora attendibile. Correggi l’orologio. Se è già corretto, connettiti a Internet per usare Tessera Pro.
error-seat-damaged = Il record di installazione è danneggiato. Attiva di nuovo la chiave.
error-seat-confirm = Vuoi riattivare la chiave anche se questo può occupare un altro dei tuoi 3 posti?
ui-pro-install-yes = Sì
error-seat-store-locked = L’archivio delle credenziali di sistema è bloccato. Sbloccalo e riprova.
error-seat-store-waiting = In attesa dell’archivio delle credenziali di sistema. Rispondi alla richiesta di accesso, se appare.
error-seat-store-denied = Impossibile accedere all’archivio delle credenziali di sistema. Controlla le impostazioni di accesso e riprova.
error-seat-issuer-unreachable = Il servizio di attivazione non è raggiungibile. Controlla la connessione a internet e riprova.
error-seat-issuer-uncertain = Il servizio di attivazione non ha risposto in tempo. Riprova: verrà ripresa la stessa richiesta.
error-seat-issuer-unavailable = Il servizio di attivazione non è disponibile. Riprova più tardi.
error-seat-invalid-key = Il servizio di attivazione non riconosce questa chiave di licenza.
error-seat-update-required = Questa versione di Tessera non può più rinnovare il suo posto. Aggiorna Tessera.
error-seat-rate-limited = Troppe richieste di attivazione. Riprova tra qualche minuto.
error-seat-license-inactive = Questa licenza non è più attiva.
error-seat-exists = Questo computer occupa già un posto per questa chiave, ma la sua credenziale locale manca. Il posto si libera alla fine della concessione; riprova allora oppure usa la pagina di recupero.
error-seat-limit-reached = Tutti i 3 posti di questa licenza sono in uso. Disattiva Tessera su un altro computer e riprova alla fine della sua concessione, non prima di { $time }.
error-seat-cloned = Questo posto è stato copiato su un altro computer, quindi è stato sospeso. Attiva di nuovo la chiave su questo computer.
error-seat-inactive = Il posto di questo computer è stato liberato. Attiva di nuovo la chiave per usare Tessera Pro qui.
ui-pro-activation-note = L’attivazione avviene online e usa uno dei 3 posti della licenza. Tessera rinnova il posto ogni 7 giorni e funziona offline.
ui-pro-license-waiting = In attesa dell’archivio delle credenziali di sistema o del servizio di attivazione. Il sistema potrebbe chiederti di sbloccare l’archivio. Tessera continua a organizzare le finestre.
ui-pro-lease-until = Concessione del posto valida fino al { $time }
ui-pro-deactivate-confirm = Libera il posto di questo computer
ui-pro-data-retained = Hai già usato Pro su questo computer? Le sessioni, i profili, i layout personalizzati e le preimpostazioni restano salvati e tornano disponibili quando lo attivi.
ui-pro-remove-note = La rimozione della chiave funziona offline e non libera il posto; disattiva prima per lasciarlo a un altro computer.
cli-license-lease = Concessione del posto valida fino al { $time }

ui-mcp-tool-description-get-tiling-state = Layout attuale, rapporto e numero di finestre principali, stato affiancato.
ui-mcp-tool-description-list-windows = Finestre gestite e posizione; i titoli non vengono esposti.
ui-mcp-tool-description-list-workspaces = Spazi di lavoro noti al backend.
ui-mcp-tool-description-list-outputs = Schermi collegati con ID e geometria.
ui-mcp-tool-description-get-active-window = Finestra attiva, se presente.
ui-mcp-tool-description-get-capabilities = Cosa può osservare e modificare il backend in esecuzione.
ui-mcp-tool-description-get-reconciliation = Indica se i riquadri osservati corrispondono alle posizioni richieste.
ui-mcp-tool-description-select-layout = Seleziona un layout tramite chiave.
ui-mcp-tool-description-select-custom-layout = Seleziona un layout personalizzato tramite chiave.
ui-mcp-tool-description-cycle-layout = Passa al layout configurato successivo o precedente.
ui-mcp-tool-description-set-main-ratio = Imposta il rapporto del riquadro principale.
ui-mcp-tool-description-adjust-main-pane = Aumenta o riduce il riquadro principale secondo il passo configurato.
ui-mcp-tool-description-focus-direction = Attiva la finestra vicina in una direzione.
ui-mcp-tool-description-swap-direction = Scambia la finestra attiva con quella vicina in una direzione.
ui-mcp-tool-description-focus-main = Attiva il riquadro principale.
ui-mcp-tool-description-swap-main = Scambia la finestra attiva con il riquadro principale, o viceversa.
ui-mcp-tool-description-swap-windows = Scambia due finestre tramite ID. Due finestre affiancate su schermi diversi si scambiano anche lo schermo.
ui-mcp-tool-description-move-window-to-output = Sposta una finestra su un altro schermo.
ui-mcp-tool-description-throw-focused-to-workspace = Sposta la finestra attiva in uno spazio di lavoro.
ui-mcp-tool-description-set-tiling = Attiva o disattiva l’affiancamento.
ui-mcp-tool-description-focus-window = Attiva una finestra tramite ID.
ui-mcp-tool-description-set-window-floating = Imposta lo stato mobile di una finestra.
ui-mcp-tool-description-set-window-sticky = Mostra una finestra in tutti gli spazi di lavoro.
ui-mcp-tool-description-move-window-to-workspace = Sposta una finestra in uno spazio di lavoro.
ui-mcp-tool-description-restore-last-arrangement = Ripristina la disposizione precedente all’ultima modifica dell’agente.
ui-mcp-tool-description-assign-scratchpad = Assegna la finestra attiva al riquadro mobile temporaneo.
ui-mcp-tool-description-toggle-scratchpad = Mostra o nasconde il riquadro temporaneo assegnato.
ui-mcp-tool-description-toggle-zoom-focused = Espande o ripristina la finestra affiancata attiva.
ui-mcp-tool-description-focus-previous-window = Attiva la finestra precedentemente attiva.
ui-mcp-tool-description-select-previous-workspace = Torna allo spazio di lavoro attivo in precedenza.
ui-mcp-tool-description-toggle-presentation-mode = Attiva o disattiva la modalità presentazione: silenzia HUD, nasconde il riquadro temporaneo e applica spazi intelligenti.
ui-mcp-tool-description-list-presets = Elenca i preset di layout salvati.
ui-mcp-tool-description-save-preset = Salva la disposizione attuale come preset con nome.
ui-mcp-tool-description-apply-preset = Applica un preset salvato allo spazio di lavoro attivo.
ui-mcp-tool-description-equalize-splits = Ripristina i rapporti di riquadri e divisioni a valori uguali.
ui-mcp-tool-description-flip-bsp-split = Inverte l’orientamento della divisione BSP attiva.
ui-mcp-tool-description-set-main-pane-count = Imposta il numero di finestre nel riquadro principale.
ui-mcp-tool-description-focus-same-app = Attiva la finestra successiva o precedente della stessa app.
ui-mcp-tool-description-save-focused-window-rule = Salva una regola mobile o affiancata per la finestra attiva.
ui-mcp-tool-description-apply-batch = Applica atomicamente fino a 8 comandi di modifica.
ui-mcp-tool-description-session-rules = Regole per finestre mobili e spazi di lavoro; i modelli dei titoli delle finestre sono nascosti.
ui-mcp-tool-description-config-current = Le preferenze in vigore.
ui-profiles-automatic = Scegli il profilo automaticamente
ui-sync-folder = Cartella
ui-sync-now = Sincronizza ora
ui-sync-conflicts = Modificato su entrambi i computer
ui-pro-feature-window-sessions = Sessioni di finestre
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
ui-sync-change = Cambia cartella…
ui-sync-start = Per iniziare, scegli una cartella già copiata dal tuo servizio cloud.
ui-sync-saved = Ultimo salvataggio il { $date }
ui-sync-update-other = Aggiorna Tessera su quel computer. Fino ad allora non si scambia e non si perde nulla.
ui-sync-retire = Non usi più quel computer? Elimina la cartella che inizia con { $id } in { $path }.
ui-sync-newer = Usa una versione più recente di Tessera
ui-sync-received = Ultima modifica ricevuta { $minutes } min fa
ui-sync-unreachable = Tessera non trova la cartella
ui-sync-missing-detail = Le impostazioni restano attive e verranno sincronizzate quando tornerà disponibile.
ui-sync-retry = Cerca di nuovo
ui-sync-out-of-reach = Non raggiungibile
ui-sync-wait-folder = In attesa della cartella
ui-sync-update-here = Aggiorna Tessera su questo computer. Fino ad allora non si scambia e non si perde nulla.
ui-sync-wait-update = In attesa che gli altri computer vengano aggiornati
ui-sync-computers = Computer
ui-sync-alone = Scegli la stessa cartella sull’altro computer con Tessera Pro.
ui-sync-gap = Spazio tra le finestre
ui-sync-layouts = Disposizioni e ciclo
ui-sync-cycle = Il tuo ciclo di layout
ui-sync-this = Questo computer · { $status }
ui-sync-choice = Scegli i valori delle impostazioni modificate su entrambi i computer
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = La combinazione di base 1 usa il tasto giusto su ogni sistema:
ui-sync-monitors-note = Quali sono e il layout di ciascuno
ui-sync-edges-note = Quella di questo computer e di ciascuno schermo
ui-sync-style-note = Ogni sistema ha il suo
ui-sync-tiling-note = Attivare o disattivare questa opzione qui non cambia gli altri computer
ui-sync-unknown = Layout sconosciuto
ui-sync-unknown-id = Layout sconosciuto ({ $id })
ui-sync-empty-cycle = Nessun layout
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = Nessun altro computer
ui-sync-here = Qui: { $value }
ui-sync-there = { $label }: { $value }
ui-sync-removed = Qui sono stati omessi caratteri che non si possono mostrare. Il valore salvato li conserva.
ui-sync-shared = Su tutti i computer
ui-sync-rules = Regole delle finestre
ui-sync-shortcuts = Scorciatoie
ui-sync-sessions = Sessioni di finestre e profili di contesto
ui-sync-local = Solo su questo computer
ui-sync-monitors = Schermi
ui-sync-edges = Distanza dai bordi dello schermo
ui-sync-style = Stile delle preferenze
ui-sync-tiling = Organizza finestre
ui-sync-paths = Percorsi di cartelle e file
ui-sync-permissions = Chiave di licenza e permessi degli agenti
ui-mcp-action-apply-batch = Raggruppare modifiche
ui-mcp-action-list-windows = Vedere le finestre, senza i titoli
ui-mcp-action-get-active-window = Vedere la finestra attiva
ui-mcp-action-focus-window = Attivare una finestra
ui-mcp-action-focus-direction = Attivare la finestra vicina
ui-mcp-action-focus-main = Attivare il riquadro principale
ui-mcp-action-focus-previous-window = Tornare alla finestra precedente
ui-mcp-action-focus-same-app = Attivare un’altra finestra della stessa app
ui-mcp-action-swap-direction = Scambiare con la finestra vicina
ui-mcp-action-swap-main = Scambiare con il riquadro principale
ui-mcp-action-swap-windows = Scambiare due finestre
ui-mcp-action-set-window-floating = Rendere mobile o affiancare
ui-mcp-action-set-window-sticky = Fissare su tutte le aree
ui-mcp-action-toggle-zoom-focused = Ingrandire la finestra attiva
ui-mcp-action-assign-scratchpad = Riporre nel cassetto
ui-mcp-action-toggle-scratchpad = Mostrare o nascondere il cassetto
ui-mcp-action-get-tiling-state = Vedere il layout attuale
ui-mcp-action-list-presets = Vedere le preimpostazioni
ui-mcp-action-get-reconciliation = Verificare le posizioni
ui-mcp-action-select-layout = Scegliere un layout
ui-mcp-action-select-custom-layout = Scegliere un layout personalizzato
ui-mcp-action-cycle-layout = Cambiare layout
ui-mcp-action-apply-preset = Applicare una disposizione salvata
ui-mcp-action-set-main-ratio = Impostare le dimensioni del riquadro principale
ui-mcp-action-adjust-main-pane = Regolare il riquadro principale
ui-mcp-action-set-main-pane-count = Impostare il numero di finestre principali
ui-mcp-action-equalize-splits = Uniformare le dimensioni
ui-mcp-action-flip-bsp-split = Ruotare la divisione
ui-mcp-action-restore-last-arrangement = Annullare l’ultima modifica dell’agente
ui-mcp-action-list-workspaces = Vedere le aree di lavoro
ui-mcp-action-list-outputs = Vedere gli schermi
ui-mcp-action-move-window-to-output = Spostare su un altro schermo
ui-mcp-action-move-window-to-workspace = Spostare in un’area di lavoro
ui-mcp-action-throw-focused-to-workspace = Inviare la finestra attiva a un’area
ui-mcp-action-select-previous-workspace = Tornare all’area precedente
ui-mcp-action-session-rules = Vedere le regole
ui-mcp-action-config-current = Vedere le preferenze
ui-mcp-action-get-capabilities = Vedere le funzioni disponibili
ui-mcp-action-save-focused-window-rule = Creare una regola per la finestra
ui-mcp-action-save-preset = Salvare la disposizione
ui-mcp-action-set-tiling = Attivare o disattivare l’affiancamento
ui-mcp-action-toggle-presentation-mode = Modalità presentazione
ui-mcp-subject-windows = Finestre
ui-mcp-subject-layouts = Layout delle finestre
ui-mcp-subject-places = Aree di lavoro e schermi
ui-mcp-subject-settings = Impostazioni di Tessera
ui-mcp-subject-monitors = Schermi
ui-mcp-level-none = Nulla
ui-mcp-level-see = Vedere
ui-mcp-level-change = Modificare
ui-mcp-tools-title = Cosa può fare un agente
ui-mcp-enabled-off = Disattivato: nessun agente può accedere a Tessera.
ui-mcp-all-see = Un agente vede questi ambiti senza modificare nulla.
ui-mcp-all-see-off = Dopo l’attivazione, un agente vede questi ambiti senza modificare nulla.
ui-mcp-change-subject = Un agente vede e modifica: { $subject }.
ui-mcp-change-off = Dopo l’attivazione, un agente vede e modifica: { $subject }.
ui-mcp-see-subject = Un agente può solo vedere: { $subject }.
ui-mcp-see-off = Dopo l’attivazione, un agente può solo vedere: { $subject }.
ui-mcp-only-see = Può solo vedere: { $subject }.
ui-mcp-no-subject = Nessun accesso: { $subject }.
ui-mcp-exceptions = Con eccezioni: { $subject }.
ui-mcp-partial = Solo in parte: { $count } azioni su { $total }.
ui-mcp-word-windows = finestre
ui-mcp-windows-none = Non vede le finestre.
ui-mcp-windows-see = Vede quali sono aperte, senza i titoli.
ui-mcp-windows-change = Vede, attiva, scambia, ingrandisce e ripone le finestre.
ui-mcp-word-layouts = disposizioni
ui-mcp-layouts-none = Non vede la disposizione attuale.
ui-mcp-layouts-see = Vede la disposizione attuale e le preimpostazioni.
ui-mcp-layouts-change = Vede e cambia la disposizione e modifica le dimensioni.
ui-mcp-word-places = spazi di lavoro e monitor
ui-mcp-places-none = Non vede gli spazi di lavoro né i monitor.
ui-mcp-places-see = Vede quali sono disponibili.
ui-mcp-places-change = Li vede e sposta le finestre tra loro.
ui-mcp-word-settings = impostazioni
ui-mcp-settings-none = Non vede le impostazioni.
ui-mcp-settings-see = Vede le regole e le preferenze.
ui-mcp-settings-change = Le vede, crea regole e preimpostazioni permanenti e sospende l’affiancamento.
ui-mcp-word-monitors = monitor
ui-mcp-monitors-none = Non vede i monitor.
ui-mcp-monitors-change = Li vede e sposta le finestre da uno all’altro.
ui-mcp-keep-one = Mantieni un permesso. Usa l’interruttore in alto per bloccare ogni accesso.
ui-mcp-batch-help = Fino a 8 modifiche consentite, esclusi layout personalizzati e annullamento.
ui-mcp-unknown-title = Nomi sconosciuti
ui-mcp-no-access = Nessun accesso
ui-mcp-remove = Rimuovi
ui-mcp-undo = Annulla
ui-mcp-undone = Annullata
ui-mcp-retry = Riprova
ui-mcp-choose = Scegli il tuo agente e copia il testo.
ui-mcp-connect-button = Collega un agente…
ui-mcp-which = Quale agente usi?
ui-mcp-other = Altro agente
ui-mcp-terminal = Esegui nel terminale.
ui-mcp-open-claude = Apri una nuova sessione di Claude Code.
ui-mcp-open-codex = Apri una nuova sessione di Codex.
ui-mcp-file = In Claude apri Impostazioni, Sviluppatore, Modifica configurazione. Aggiungi questo al file.
ui-mcp-open-desktop = Chiudi del tutto Claude e riaprilo.
ui-mcp-server = Incolla nelle impostazioni del server MCP dell’agente.
ui-mcp-restart = Riavvia l’agente.
ui-mcp-keep-others = Se esiste già mcpServers, aggiungi solo “tessera” e conserva le altre voci.
ui-mcp-path-refused = Tessera si trova in una cartella il cui percorso contiene uno di questi segni: $ ` % “ ” „. I terminali di Windows li modificano, quindi non c’è un comando da copiare. Sposta Tessera in una cartella senza questi segni.
ui-mcp-check = Per verificare la connessione, esegui
ui-mcp-active = Attivo

ui-mcp-none-connected = Nessun agente connesso
ui-mcp-connected = Connessi: { $names }
ui-mcp-away = { $name } non è connesso. Ultimo contatto { $time }. Si riconnette al prossimo uso.
ui-mcp-reported = Ogni agente indica il proprio nome.
ui-mcp-another = Collega un altro…
ui-mcp-unnamed = Agente senza nome
ui-mcp-now = adesso
ui-mcp-minutes = { $count ->
    [one] { $count } minuto fa
   *[other] { $count } minuti fa
    }
ui-mcp-wait = In attesa della connessione. Apparirà qui.
ui-mcp-arrived = { $name } si è connesso. Puoi chiudere la finestra.

ui-mcp-recent = { $count ->
    [one] { $count } azione recente
   *[other] { $count } azioni recenti
    }
ui-mcp-see-all = Vedi tutte…
ui-mcp-done = Fatto
ui-mcp-no-change = Era già così
ui-mcp-refused = Rifiutato
ui-mcp-unconfirmed = Non confermato
ui-mcp-history = Attività degli agenti
ui-mcp-history-note = Le ultime 50 azioni dall’avvio di Tessera. I titoli delle finestre non vengono conservati.
ui-mcp-kept = Le modifiche successive restano invariate.
ui-mcp-refused-count = { $count ->
    [one] { $count } rifiutata
   *[other] { $count } rifiutate
}

ui-working-open = Apri
ui-working-set = Imposta scorciatoia
ui-working-change = Modifica
ui-working-remove = Rimuovi
ui-working-choose = Salva finestre aperte…
ui-working-windows = Finestre aperte
ui-working-windows-help = Scegli le finestre da includere nella sessione.
ui-working-none = Non ci sono finestre aperte da salvare.
ui-working-set-for = Imposta scorciatoia per { $name }
ui-working-change-for = Modifica la scorciatoia per { $name }
ui-working-remove-for = Rimuovi la scorciatoia per { $name }
ui-working-pick = Scegli una finestra
ui-working-one = Salva 1 finestra
ui-working-save = Salva { $count } finestre
ui-working-replace = Il salvataggio sostituisce le finestre e mantiene la scorciatoia.
ui-working-space = Le sessioni usano lo spazio corrente.
ui-working-refused = Il sistema ha rifiutato questa scorciatoia.



ui-pe-new = Nuovo profilo…
ui-pe-edit = Modifica profilo
ui-pe-fix = Correggi…
ui-pe-up = Sposta su
ui-pe-down = Sposta giù
ui-pe-file = Mostra nel file di configurazione
ui-pe-empty = Nessun profilo. Inizia con schermi, disposizioni e spazi attuali.
ui-pe-name = Nome
ui-pe-slug = Nel file · { $value }
ui-pe-when = Quando tutte le condizioni sono vere
ui-pe-connected = Schermo { $value } collegato
ui-pe-missing = Schermo { $value } scollegato
ui-pe-monitors = Schermi collegati
ui-pe-net = Rete
ui-pe-network = Rete · { $value }
ui-pe-mac = macOS nasconde il nome Wi-Fi. Vale ogni rete di questa interfaccia.
ui-pe-windows = Tessera non legge la rete su Windows.
ui-pe-offline = Nessuna rete disponibile
ui-pe-app = App in primo piano
ui-pe-time = Orario
ui-pe-from = Inizio (hh:mm)
ui-pe-to = Fine (hh:mm)
ui-pe-mon = Lun
ui-pe-tue = Mar
ui-pe-wed = Mer
ui-pe-thu = Gio
ui-pe-fri = Ven
ui-pe-sat = Sab
ui-pe-sun = Dom
ui-pe-changes = Cosa cambia
ui-pe-layout = Disposizione su { $value }
ui-pe-gap = Spazio tra finestre (px)
ui-pe-pad = Margine schermo (px)
ui-pe-kept = Inserito a mano nel file
ui-pe-unknown = Tessera non conosce questi campi. Al salvataggio diventano commenti nel file:
ui-pe-preview = Contenuto del file
ui-pe-save = Salva profilo
ui-pe-delete = Elimina profilo
ui-pe-confirm = Eliminare «{ $value }»?
ui-pe-warning = Verranno rimosse anche le impostazioni manuali.
ui-pe-failed = Nessuna modifica. { $value }
ui-pe-now = Attivo ora
ui-pe-true = Condizioni soddisfatte
ui-pe-false = Condizioni non soddisfatte
ui-pe-manual = Scelto a mano anche se le condizioni non sono soddisfatte
ui-pe-first = «{ $value }» ha la precedenza
ui-pe-because = { $verdict }: { $reasons }.
ui-pe-and = { $first } e { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } è collegato
       *[other] { $names } sono collegati
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } non è collegato
       *[other] { $names } non sono collegati
    }
ui-pe-none-connected = nessuno di questi è collegato: { $names }
ui-pe-at-least = schermi collegati: { $count }, almeno { $limit }
ui-pe-at-most = schermi collegati: { $count }, al massimo { $limit }
ui-pe-in-time = { $now } è in { $range }
ui-pe-out-of-time = { $now } è fuori da { $range }
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = ogni giorno
ui-pe-weekdays = da lun a ven
ui-pe-in-focus = { $name } in primo piano
ui-pe-not-in-focus = { $name } non è in primo piano
ui-pe-on-network = rete { $name }
ui-pe-other-network = la rete non è { $name }
ui-pe-on-interface = rete tramite { $name }
ui-pe-other-interface = la rete non passa da { $name }
ui-pe-no-network = nessuna rete
ui-pe-name-hidden = macOS non comunica il nome della rete Wi-Fi ({ $name })
ui-pe-name-unread = Tessera non può leggere il nome Wi-Fi su questo sistema ({ $name })
ui-pe-unread = { $fact } ({ $reason })
ui-pe-known = Noto
ui-pe-pending = Non ancora osservato
ui-pe-permission = Autorizzazione mancante
ui-pe-service = Servizio non disponibile
ui-pe-unsupported = Non disponibile su questo sistema
ui-pe-need-name = Dai un nome al profilo.
ui-pe-long = Massimo 64 caratteri.
ui-pe-duplicate = Nome già in uso.
ui-pe-bad-time = Scegli orari diversi.
ui-pe-need-day = Scegli un giorno.
ui-pe-need-when = Scegli una condizione.
ui-pe-need-set = Scegli una modifica.
ui-pe-bad-px = Usa da 0 a 100 px.
ui-pe-invalid = Controlla i campi manuali.

ui-pe-range-overnight = dalle { $from } alle { $to } del giorno successivo, con inizio { $days }

ui-pe-in-range = l’ora è in { $range }

ui-pe-out-of-range = l’ora è fuori da { $range }
