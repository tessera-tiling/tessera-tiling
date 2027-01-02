error-custom-layout-invalid-request = die Anforderung der benutzerdefinierten Anordnung ist ungültig
error-custom-layout-protocol-version = der Worker der benutzerdefinierten Anordnung verwendet eine inkompatible Protokollversion
error-custom-layout-js-exception = das Skript der benutzerdefinierten Anordnung ist fehlgeschlagen
error-custom-layout-invalid-geometry = die benutzerdefinierte Anordnung hat eine ungültige Fenstergeometrie zurückgegeben
error-custom-layout-timeout = die benutzerdefinierte Anordnung hat ihr Ausführungszeitlimit überschritten
error-custom-layout-unsupported-operation = die Operation der benutzerdefinierten Anordnung wird nicht unterstützt
error-custom-layout-internal = der Worker der benutzerdefinierten Anordnung ist fehlgeschlagen
error-custom-layout-sandbox-unavailable = die Sandbox des Betriebssystems für die benutzerdefinierte Anordnung ist nicht verfügbar
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = Skript einer benutzerdefinierten Anordnung konnte nicht geladen werden
log-warning-custom-layout-too-large = Skript einer benutzerdefinierten Anordnung überschreitet die Größenbeschränkung
log-warning-mcp-allowed-tool-unknown = das konfigurierte erlaubte MCP-Werkzeug ist in diesem Build unbekannt
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = Fenstergeometrie ist leer
# A script extends a native layout this build does not know.
error-layout-unknown-extension = unbekannte native Anordnungserweiterung { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = ungültige Fensterkennung { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = Anordnung { $layout } stellt { $command } nicht bereit
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = der Worker-Thread zur Auswertung der Anordnung ist abgestürzt
ui-tab-agents = KI-Agenten
ui-header-desc-agents = Lassen Sie Claude, Codex oder einen anderen Agenten mit Ihren Fenstern arbeiten. Sie entscheiden, was er sieht und ändert.
ui-search-entry-agents = KI-Agenten (MCP)
ui-preferences-mcp-enabled-help = Nur Programme, die Sie auf diesem Computer öffnen, können sich verbinden.
ui-search-synonym-mcp = KI Agenten MCP Assistent
ui-mcp-permission-title = Berechtigung
ui-mcp-connect-title = Agent verbinden
ui-mcp-command-copied = Text kopiert.
ui-button-mcp-copy = Kopieren
ui-mcp-activity-title = Aktionen der Agenten
ui-mcp-activity-undo-title = Letzte Layoutänderung
ui-mcp-connect-format-cli = CLI-Befehl
ui-mcp-connect-format-json = mcpServers-JSON
ui-mcp-connect-format-label = Verbindungsformat
# Pro page
ui-tab-activate = Aktivieren
ui-header-desc-pro = Ihr Lizenzschlüssel und die Funktionen, die er freischaltet.
error-license-malformed = Dieser Lizenzschlüssel hat kein gültiges Format.
error-license-unknown-key-id = Dieser Lizenzschlüssel wurde mit einem Schlüssel signiert, den diese Version nicht kennt. Aktualisieren Sie Tessera und versuchen Sie es erneut.
error-license-bad-signature = Die Signatur dieses Lizenzschlüssels ist ungültig.
error-license-unsupported-version = Dieser Lizenzschlüssel verwendet ein Format, das diese Version nicht unterstützt. Aktualisieren Sie Tessera und versuchen Sie es erneut.
error-license-id-not-allowed = Dieser Lizenzschlüssel wird nicht mehr akzeptiert.
error-license-no-pro-entitlement = Dieser Lizenzschlüssel enthält Tessera Pro nicht.
error-license-too-large = Dieser Lizenzschlüssel ist zu lang.
error-license-file-unreadable = Die Lizenzdatei { $path } ist nicht lesbar oder enthält keinen gültigen Schlüssel. Sie wurde nicht verändert.
error-license-file-write = Die Lizenzdatei { $path } konnte nicht geschrieben werden.
error-license-removed-meanwhile = Die Lizenz wurde während der Aktivierung von diesem Computer entfernt, daher wurde der Schlüssel nicht gespeichert. Aktivieren Sie den Schlüssel erneut, um Pro zu nutzen.
error-license-backup-exists = Die Lizenzdatei { $path } konnte nicht beiseitegelegt werden, weil ihre Sicherungskopie bereits existiert. Versuchen Sie es gleich erneut.
cli-license-status = Tessera Pro: { $status ->
        [licensed] aktiv
       *[free] nicht aktiv
    } (Lizenzdatei { $path })
cli-license-mismatch = Warnung: Dieser Befehl liest { $path } und findet Tessera Pro { $status ->
        [licensed] aktiv
       *[free] nicht aktiv
    }, anders als das laufende Tessera. Beide verwenden möglicherweise verschiedene Statusordner.
# Pro page.
ui-pro-about-license-summary = Für dieses Programm gilt die Endbenutzer-Lizenzvereinbarung von Tessera. Sein Kern ist freie Software unter der GNU General Public License, Version 3 oder höher. Für Komponenten Dritter gelten deren eigene Lizenzen. Die Software wird „wie besehen“ und ohne jegliche Gewährleistung bereitgestellt.
ui-pro-heading = Tessera Pro
ui-pro-description = Einzellizenz. Einmal zahlen, kein Abo.
ui-pro-features-heading = Was Pro freischaltet
ui-pro-feature-custom-layouts = Eigene JavaScript-Layouts
ui-pro-feature-mcp = MCP-Server für KI-Agenten
ui-pro-feature-presets = Benannte Layout-Vorlagen
ui-pro-feature-custom-layouts-detail = Schreiben Sie eigene Regeln, um Fenster zu platzieren.
ui-pro-feature-mcp-detail = Steuern Sie Tessera mit kompatiblen Agenten und Werkzeugen.
ui-pro-feature-presets-detail = Speichern Sie Layout-Kombinationen zur Wiederverwendung.
ui-pro-feature-context-profiles-detail = Wechseln Sie die Einstellungen mit dem Arbeitskontext.
ui-pro-feature-sync-detail = Nutzen Sie über einen eigenen Ordner auf allen Ihren Computern dieselben Einstellungen.
ui-pro-feature-window-sessions-detail = Speichern Sie, was geöffnet ist und wo jedes Fenster steht, und öffnen Sie später alles wieder.
ui-pro-license-heading = Ihre Lizenz
ui-pro-status-free = Kostenlos: Pro-Funktionen sind gesperrt.
ui-pro-status-licensed = Lizenziert für { $name }
ui-pro-status-licensed-generic = Lizenziert
ui-pro-key-activate = Aktivieren
ui-pro-remove-confirm = Lizenz von diesem Computer entfernen
ui-pro-remove-effect = Die Pro-Seiten verschwinden und ihre Funktionen werden beendet. Es wird nichts gelöscht.
ui-pro-buy = Pro kaufen
ui-pro-recover = Schlüssel wiederherstellen
cli-profile-list-empty = In der Konfiguration sind keine Profile definiert.
cli-profile-status-active = Aktives Profil: { $name }
cli-profile-status-none = Kein Profil ist aktiv: Es gilt die Grundkonfiguration.
cli-profile-status-manual = Von Hand gewählt. Führen Sie „tessera profile auto“ aus, damit wieder die Bedingungen wählen.
cli-profile-status-automatic = Automatisch nach den Profilbedingungen gewählt.
cli-profile-used = Das Profil { $name } bleibt in Gebrauch, bis Sie „tessera profile auto“ ausführen.
cli-profile-auto = Die Profilbedingungen wählen das aktive Profil wieder.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = Profile
ui-header-desc-profiles = Ein Profil ändert einige Einstellungen, solange seine Bedingungen erfüllt sind. Danach gilt wieder die Grundkonfiguration.
ui-profiles-heading = Kontextprofile
ui-profiles-order-hint = In der Automatik wird das erste Profil aktiv, bei dem alles erfüllt ist. Die Verschiebetasten ändern die Reihenfolge.
ui-profiles-use-now = Jetzt verwenden
ui-profiles-active = Aktives Profil: { $name }
ui-profiles-default = Kein Profil aktiv: Die Grundkonfiguration gilt.
ui-profiles-invalid = Ungültig: { $reason }
ui-profiles-in-use = In Benutzung
ui-profiles-changes = Ändert { $changes }
ui-profiles-set = { $name }: { $value }
ui-profiles-reason = { $reason ->
        [manual] Von Ihnen gewählt. Es bleibt, bis Sie zur Automatik zurückkehren.
        [matched] Es ist das erste der Liste, bei dem jetzt alles erfüllt ist.
        [settling] Ein anderes Profil gilt, sobald die Bedingungen stabil bleiben.
        [held] Ein anderes Profil wartet, bis die fokussierte Anwendung feststeht.
       *[none] Kein Profil erfüllt alle seine Bedingungen.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] Die angeschlossenen Bildschirme
        [time] Die Ortszeit
        [focused-app] Die fokussierte Anwendung
       *[network] Das Netzwerk
    } kann hier nicht gelesen werden, daher sind Bedingungen darauf nicht erfüllt.
ui-pro-feature-context-profiles = Kontextprofile
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = Synchronisierung: aus
cli-sync-folder = Synchronisierung: an, über { $folder }
cli-sync-machine = Dieser Rechner: { $label } ({ $machine })
cli-sync-last-export = Letzter Export: { $when }
cli-sync-last-import = Letzter Import: { $when }
cli-sync-never = nie
cli-sync-ago = vor { $seconds } s
cli-sync-machines = Gesehene Rechner: { $machines }
cli-sync-waiting = Warten auf den Sync-Client: { $machines }
cli-sync-conflict = Konflikt bei { $key }: dieser Rechner hat { $local }, { $label } hat { $remote }
cli-sync-absent = (fehlt)
cli-sync-last-error = Letzter Fehler: { $error }
ui-tab-sync = Synchronisierung
ui-header-desc-sync = Halten Sie Ihre Einstellungen über einen geteilten Ordner auf jedem Rechner gleich.
ui-sync-heading = Computer synchronisieren
ui-sync-description = Nutzen Sie unter macOS, Windows und Linux über einen eigenen Ordner dieselben Einstellungen.
ui-sync-folder-unset = Kein Ordner ausgewählt
ui-sync-disable = Ausschalten
ui-sync-status-idle = Aktuell
ui-sync-status-waiting-client = Wartet auf den Sync-Client: { $machines }
ui-sync-take-local = Diesen Wert behalten
ui-sync-take-remote = Wert von { $label } verwenden
ui-sync-restored = Diese Dateien oder Ordner fehlten, daher hat Tessera den zuletzt synchronisierten Stand zurückgeholt.
ui-sync-conflict-notice = Nichts ging verloren. Bis Sie sich entscheiden, behält jeder Computer seinen Wert. Die anderen Änderungen beider Computer wurden bereits übernommen.
ui-sync-privacy-note = Der Ordner enthält Ihre Einstellungen als unverschlüsselte Textdateien. Gespeicherte Sitzungen nennen die Anwendungen, die Sie verwenden.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = Fenstersitzungen
ui-header-desc-window-sessions = Speichern Sie Ihre geöffneten Anwendungen und die Lage jedes Fensters und stellen Sie sie später wieder her.
ui-window-sessions-heading = Aktuelle Sitzung speichern
ui-window-sessions-name = Sitzungsname
ui-window-sessions-name-help = Kleinbuchstaben, Ziffern und Bindestriche.
ui-window-sessions-launch-missing-help = Startet beim Wiederherstellen installierte Anwendungen, die nicht laufen.
ui-window-sessions-saved-heading = Gespeicherte Sitzungen
ui-window-sessions-empty = Keine gespeicherten Sitzungen
ui-window-sessions-misnamed = Nicht aufgeführte Dateien: { $files }. Der Name einer Sitzung darf nur Kleinbuchstaben von a bis z, Ziffern und Bindestriche enthalten und höchstens 64 Zeichen lang sein.
ui-window-sessions-delete-confirm = Die Sitzung „{ $name }“ wird gelöscht. Anwendungen und Fenster bleiben unverändert.
ui-window-sessions-entries = { $count ->
    [one] { $count } Fenster
   *[other] { $count } Fenster
}
ui-window-sessions-saved-at = { $entries } · gespeichert am { $date }
ui-window-sessions-report = Letzte Wiederherstellung: { $name }
ui-window-sessions-outcome-placed = Platziert
ui-window-sessions-outcome-already-placed = Bereits an seinem Platz
ui-window-sessions-outcome-launched = Gestartet und platziert
ui-window-sessions-outcome-not-launchable = Zum Starten nicht gefunden
ui-window-sessions-outcome-not-running = Läuft nicht
ui-window-sessions-outcome-unmanaged = Kein Anwendungsfenster; übersprungen
ui-window-sessions-outcome-timed-out = Nicht rechtzeitig erschienen
ui-window-sessions-outcome-output-missing = Bildschirm fehlt; auf dem Hauptbildschirm platziert
ui-window-sessions-outcome-workspace-unsupported = Arbeitsfläche auf diesem System oder Bildschirm nicht unterstützt
ui-window-sessions-outcome-failed = Konnte nicht platziert werden
ui-tray-restore-session = Sitzung wiederherstellen
cli-session-list-empty = Es sind keine Fenstersitzungen gespeichert.
error-lease-pending = Dieser Lizenzschlüssel muss auf diesem Computer online aktiviert werden.
error-lease-too-large = Die Platz-Lease ist zu lang.
error-lease-malformed = Die Platz-Lease hat kein gültiges Format. Aktivieren Sie den Schlüssel erneut.
error-lease-unknown-key-id = Die Platz-Lease wurde mit einem Schlüssel signiert, den diese Version nicht kennt. Aktualisieren Sie Tessera.
error-lease-bad-signature = Die Platz-Lease hat eine ungültige Signatur. Aktivieren Sie den Schlüssel erneut.
error-lease-unsupported-version = Die Platz-Lease nutzt ein Format, das diese Version nicht unterstützt. Aktualisieren Sie Tessera.
error-lease-seat-mismatch = Die Platz-Lease gehört zu einem anderen Computer oder Platz. Aktivieren Sie den Schlüssel erneut.
error-lease-lifetime-too-long = Die Platz-Lease gilt länger als erlaubt. Aktivieren Sie den Schlüssel erneut.
error-lease-future-issued = Die Platz-Lease wurde in der Zukunft ausgestellt. Prüfen Sie die Systemuhr.
error-lease-expired = Die Platz-Lease ist abgelaufen. Verbinden Sie sich mit dem Internet, damit Tessera sie erneuern kann.
error-lease-clock-rollback = Die Systemuhr liegt hinter der letzten vertrauenswürdigen Zeit. Stellen Sie die Uhr richtig. Geht sie bereits richtig, stellen Sie eine Internetverbindung her, um Tessera Pro zu nutzen.
error-seat-damaged = Der Installationseintrag ist beschädigt. Aktivieren Sie den Schlüssel erneut.
error-seat-confirm = Erneut aktivieren, auch wenn dies einen weiteren Ihrer 3 Plätze belegen kann?
ui-pro-install-yes = Ja
error-seat-store-locked = Der Anmeldedatenspeicher des Systems ist gesperrt. Entsperren Sie ihn und versuchen Sie es erneut.
error-seat-store-waiting = Warten auf den Anmeldedatenspeicher des Systems. Beantworten Sie gegebenenfalls die Zugriffsanfrage.
error-seat-store-denied = Auf den Anmeldedatenspeicher des Systems konnte nicht zugegriffen werden. Prüfen Sie die Zugriffseinstellungen und versuchen Sie es erneut.
error-seat-issuer-unreachable = Der Aktivierungsdienst ist nicht erreichbar. Prüfen Sie die Internetverbindung und versuchen Sie es erneut.
error-seat-issuer-uncertain = Der Aktivierungsdienst hat nicht rechtzeitig geantwortet. Versuchen Sie es erneut: Dieselbe Anfrage wird fortgesetzt.
error-seat-issuer-unavailable = Der Aktivierungsdienst ist nicht verfügbar. Versuchen Sie es später erneut.
error-seat-invalid-key = Der Aktivierungsdienst kennt diesen Lizenzschlüssel nicht.
error-seat-update-required = Diese Version von Tessera kann ihren Platz nicht mehr erneuern. Aktualisieren Sie Tessera.
error-seat-rate-limited = Zu viele Aktivierungsanfragen. Versuchen Sie es in ein paar Minuten erneut.
error-seat-license-inactive = Diese Lizenz ist nicht mehr aktiv.
error-seat-exists = Dieser Computer belegt bereits einen Platz für diesen Schlüssel, aber die lokalen Anmeldedaten fehlen. Der Platz wird frei, wenn seine Lease endet; versuchen Sie es dann erneut oder nutzen Sie die Wiederherstellungsseite.
error-seat-limit-reached = Alle 3 Plätze dieser Lizenz sind belegt. Deaktivieren Sie Tessera auf einem anderen Computer und versuchen Sie es erneut, wenn dessen Lease geendet hat, frühestens { $time }.
error-seat-cloned = Dieser Platz wurde auf einen anderen Computer kopiert und deshalb gesperrt. Aktivieren Sie den Schlüssel auf diesem Computer erneut.
error-seat-inactive = Der Platz dieses Computers wurde freigegeben. Aktivieren Sie den Schlüssel erneut, um Tessera Pro hier zu nutzen.
ui-pro-activation-note = Die Aktivierung erfolgt online und belegt einen der 3 Plätze der Lizenz. Tessera erneuert den Platz alle 7 Tage und funktioniert offline.
ui-pro-license-waiting = Warten auf den Anmeldedatenspeicher des Systems oder den Aktivierungsdienst. Das System fordert Sie möglicherweise auf, den Speicher zu entsperren. Tessera ordnet Ihre Fenster weiterhin an.
ui-pro-lease-until = Platz-Lease gültig bis { $time }
ui-pro-deactivate-confirm = Platz dieses Computers freigeben
ui-pro-data-retained = Haben Sie Pro auf diesem Computer schon einmal verwendet? Ihre Sitzungen, Profile, eigenen Layouts und Layout-Vorlagen bleiben gespeichert und stehen nach der Aktivierung wieder zur Verfügung.
ui-pro-remove-note = Das Entfernen des Schlüssels funktioniert offline und gibt den Platz nicht frei; deaktivieren Sie Tessera zuerst, um ihn für einen anderen Computer freizumachen.
cli-license-lease = Platz-Lease gültig bis { $time }

ui-mcp-tool-description-get-tiling-state = Aktuelles Layout, Verhältnis und Anzahl der Hauptfenster sowie Kachelstatus.
ui-mcp-tool-description-list-windows = Verwaltete Fenster und ihre Position; Fenstertitel werden nicht offengelegt.
ui-mcp-tool-description-list-workspaces = Dem Backend bekannte Arbeitsflächen.
ui-mcp-tool-description-list-outputs = Verbundene Bildschirme mit IDs und Geometrie.
ui-mcp-tool-description-get-active-window = Das fokussierte Fenster, falls vorhanden.
ui-mcp-tool-description-get-capabilities = Was das laufende Backend beobachten und ändern kann.
ui-mcp-tool-description-get-reconciliation = Ob beobachtete Fensterrahmen den angeforderten Positionen entsprechen.
ui-mcp-tool-description-select-layout = Layout anhand des Schlüssels auswählen.
ui-mcp-tool-description-select-custom-layout = Eigenes Layout anhand des Schlüssels auswählen.
ui-mcp-tool-description-cycle-layout = Zum nächsten oder vorherigen konfigurierten Layout wechseln.
ui-mcp-tool-description-set-main-ratio = Verhältnis des Hauptbereichs festlegen.
ui-mcp-tool-description-adjust-main-pane = Hauptbereich um den konfigurierten Schritt vergrößern oder verkleinern.
ui-mcp-tool-description-focus-direction = Benachbartes Fenster in einer Richtung fokussieren.
ui-mcp-tool-description-swap-direction = Fokussiertes Fenster mit dem Nachbarfenster in einer Richtung tauschen.
ui-mcp-tool-description-focus-main = Hauptbereich fokussieren.
ui-mcp-tool-description-swap-main = Fokussiertes Fenster mit dem Hauptbereich tauschen oder zurücktauschen.
ui-mcp-tool-description-swap-windows = Zwei Fenster anhand ihrer IDs tauschen. Zwei gekachelte Fenster auf verschiedenen Bildschirmen tauschen auch den Bildschirm.
ui-mcp-tool-description-move-window-to-output = Fenster auf einen anderen Bildschirm verschieben.
ui-mcp-tool-description-throw-focused-to-workspace = Fokussiertes Fenster auf eine Arbeitsfläche verschieben.
ui-mcp-tool-description-set-tiling = Kacheln ein- oder ausschalten.
ui-mcp-tool-description-focus-window = Fenster anhand seiner ID fokussieren.
ui-mcp-tool-description-set-window-floating = Schwebestatus eines Fensters festlegen.
ui-mcp-tool-description-set-window-sticky = Fenster auf allen Arbeitsflächen anzeigen.
ui-mcp-tool-description-move-window-to-workspace = Fenster auf eine Arbeitsfläche verschieben.
ui-mcp-tool-description-restore-last-arrangement = Anordnung vor der letzten Agentenänderung wiederherstellen.
ui-mcp-tool-description-assign-scratchpad = Fokussiertes Fenster als schwebendes Ablagefenster festlegen.
ui-mcp-tool-description-toggle-scratchpad = Zugewiesenes Ablagefenster ein- oder ausblenden.
ui-mcp-tool-description-toggle-zoom-focused = Fokussiertes gekacheltes Fenster vergrößern oder wiederherstellen.
ui-mcp-tool-description-focus-previous-window = Zuvor fokussiertes Fenster aktivieren.
ui-mcp-tool-description-select-previous-workspace = Zur zuvor aktiven Arbeitsfläche zurückkehren.
ui-mcp-tool-description-toggle-presentation-mode = Präsentationsmodus umschalten: HUD stummschalten, Ablagefenster ausblenden, intelligente Abstände anwenden.
ui-mcp-tool-description-list-presets = Gespeicherte Layout-Voreinstellungen auflisten.
ui-mcp-tool-description-save-preset = Aktuelle Arbeitsflächenanordnung als benannte Voreinstellung speichern.
ui-mcp-tool-description-apply-preset = Gespeicherte Voreinstellung auf aktive Arbeitsfläche anwenden.
ui-mcp-tool-description-equalize-splits = Verhältnisse von Bereichen und Teilungen auf gleiche Werte zurücksetzen.
ui-mcp-tool-description-flip-bsp-split = Ausrichtung der fokussierten BSP-Teilung umkehren.
ui-mcp-tool-description-set-main-pane-count = Anzahl der Fenster im Hauptbereich festlegen.
ui-mcp-tool-description-focus-same-app = Nächstes oder vorheriges Fenster derselben Anwendung fokussieren.
ui-mcp-tool-description-save-focused-window-rule = Schwebende oder gekachelte Regel für fokussiertes Fenster speichern.
ui-mcp-tool-description-apply-batch = Bis zu 8 ändernde Befehle atomar ausführen.
ui-mcp-tool-description-session-rules = Regeln für schwebende Fenster und Arbeitsflächen; Muster von Fenstertiteln werden verborgen.
ui-mcp-tool-description-config-current = Die geltenden Einstellungen.
ui-profiles-automatic = Profil automatisch wählen
ui-sync-folder = Ordner
ui-sync-now = Jetzt synchronisieren
ui-sync-conflicts = Auf beiden Computern geändert
ui-pro-feature-window-sessions = Fenstersitzungen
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
ui-sync-change = Ordner wechseln…
ui-sync-start = Wählen Sie zum Start einen Ordner, den Ihr Cloud-Dienst bereits kopiert.
ui-sync-saved = Zuletzt gespeichert am { $date }
ui-sync-update-other = Aktualisieren Sie Tessera auf dem anderen Computer. Bis dahin wird nichts ausgetauscht und nichts geht verloren.
ui-sync-retire = Nutzen Sie den anderen Computer nicht mehr? Löschen Sie unter { $path } den Ordner, der mit { $id } beginnt.
ui-sync-newer = Verwendet eine neuere Version von Tessera
ui-sync-received = Letzte Änderung vor { $minutes } Min. empfangen
ui-sync-unreachable = Tessera findet den Ordner nicht
ui-sync-missing-detail = Die Einstellungen bleiben aktiv und werden synchronisiert, sobald er wieder verfügbar ist.
ui-sync-retry = Erneut suchen
ui-sync-out-of-reach = Nicht erreichbar
ui-sync-wait-folder = Warten auf den Ordner
ui-sync-update-here = Aktualisieren Sie Tessera auf diesem Computer. Bis dahin wird nichts ausgetauscht und nichts geht verloren.
ui-sync-wait-update = Warten auf die Aktualisierung der anderen Computer
ui-sync-computers = Computer
ui-sync-alone = Wählen Sie auf dem anderen Computer mit Tessera Pro denselben Ordner.
ui-sync-gap = Fensterabstand
ui-sync-layouts = Layouts und Reihenfolge
ui-sync-cycle = Ihre Layoutfolge
ui-sync-this = Dieser Computer · { $status }
ui-sync-choice = Wählen Sie die Werte für die auf beiden Computern geänderten Einstellungen
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = Die erste Grundkombination verwendet auf jedem System die passende Taste:
ui-sync-monitors-note = Welche Monitore Sie verwenden und welches Layout jeder hat
ui-sync-edges-note = Der Abstand für diesen Computer und für jeden Monitor
ui-sync-style-note = Jedes System hat seinen eigenen Stil
ui-sync-tiling-note = Das Ein- oder Ausschalten hier wirkt sich nicht auf die anderen Computer aus
ui-sync-unknown = Unbekanntes Layout
ui-sync-unknown-id = Unbekanntes Layout ({ $id })
ui-sync-empty-cycle = Keine Layouts
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = Noch kein weiterer Computer
ui-sync-here = Hier: { $value }
ui-sync-there = { $label }: { $value }
ui-sync-removed = Zeichen, die nicht angezeigt werden können, wurden hier weggelassen. Der gespeicherte Wert behält sie.
ui-sync-shared = Auf allen Computern
ui-sync-rules = Fensterregeln
ui-sync-shortcuts = Tastenkürzel
ui-sync-sessions = Fenstersitzungen und Kontextprofile
ui-sync-local = Nur auf diesem Computer
ui-sync-monitors = Monitore
ui-sync-edges = Abstand zum Bildschirmrand
ui-sync-style = Stil der Einstellungen
ui-sync-tiling = Fenster anordnen
ui-sync-paths = Ordner- und Dateipfade
ui-sync-permissions = Lizenzschlüssel und Agentenberechtigungen
ui-mcp-action-apply-batch = Änderungen bündeln
ui-mcp-action-list-windows = Fenster anzeigen, ohne Titel
ui-mcp-action-get-active-window = Aktives Fenster anzeigen
ui-mcp-action-focus-window = Fenster fokussieren
ui-mcp-action-focus-direction = Nachbarfenster fokussieren
ui-mcp-action-focus-main = Hauptbereich fokussieren
ui-mcp-action-focus-previous-window = Zum letzten Fenster
ui-mcp-action-focus-same-app = Anderes Fenster derselben App fokussieren
ui-mcp-action-swap-direction = Mit Nachbarfenster tauschen
ui-mcp-action-swap-main = Mit Hauptbereich tauschen
ui-mcp-action-swap-windows = Zwei Fenster tauschen
ui-mcp-action-set-window-floating = Fenster lösen oder anordnen
ui-mcp-action-set-window-sticky = Auf allen Arbeitsflächen anheften
ui-mcp-action-toggle-zoom-focused = Aktives Fenster vergrößern
ui-mcp-action-assign-scratchpad = Fenster ablegen
ui-mcp-action-toggle-scratchpad = Ablage ein- oder ausblenden
ui-mcp-action-get-tiling-state = Aktuelles Layout anzeigen
ui-mcp-action-list-presets = Vorlagen anzeigen
ui-mcp-action-get-reconciliation = Fensterpositionen prüfen
ui-mcp-action-select-layout = Layout wählen
ui-mcp-action-select-custom-layout = Eigenes Layout wählen
ui-mcp-action-cycle-layout = Layout wechseln
ui-mcp-action-apply-preset = Vorlage anwenden
ui-mcp-action-set-main-ratio = Hauptbereich skalieren
ui-mcp-action-adjust-main-pane = Hauptbereich anpassen
ui-mcp-action-set-main-pane-count = Anzahl der Fenster im Hauptbereich festlegen
ui-mcp-action-equalize-splits = Größen angleichen
ui-mcp-action-flip-bsp-split = Teilung drehen
ui-mcp-action-restore-last-arrangement = Die letzte Änderung des Agenten rückgängig machen
ui-mcp-action-list-workspaces = Arbeitsflächen anzeigen
ui-mcp-action-list-outputs = Monitore anzeigen
ui-mcp-action-move-window-to-output = Auf anderen Monitor verschieben
ui-mcp-action-move-window-to-workspace = Auf Arbeitsfläche verschieben
ui-mcp-action-throw-focused-to-workspace = Aktives Fenster auf Arbeitsfläche senden
ui-mcp-action-select-previous-workspace = Zur letzten Arbeitsfläche
ui-mcp-action-session-rules = Regeln anzeigen
ui-mcp-action-config-current = Einstellungen anzeigen
ui-mcp-action-get-capabilities = Systemfunktionen anzeigen
ui-mcp-action-save-focused-window-rule = Fensterregel erstellen
ui-mcp-action-save-preset = Anordnung speichern
ui-mcp-action-set-tiling = Anordnung ein- oder ausschalten
ui-mcp-action-toggle-presentation-mode = Präsentationsmodus
ui-mcp-subject-windows = Fenster
ui-mcp-subject-layouts = Fensterlayouts
ui-mcp-subject-places = Arbeitsflächen und Monitore
ui-mcp-subject-settings = Tessera-Einstellungen
ui-mcp-subject-monitors = Monitore
ui-mcp-level-none = Nichts
ui-mcp-level-see = Sehen
ui-mcp-level-change = Ändern
ui-mcp-tools-title = Was ein Agent tun darf
ui-mcp-enabled-off = Aus: Kein Agent kann Tessera erreichen.
ui-mcp-all-see = Ein Agent sieht diese Bereiche und ändert nichts.
ui-mcp-all-see-off = Nach dem Einschalten sieht ein Agent diese Bereiche und ändert nichts.
ui-mcp-change-subject = Ein Agent sieht und ändert: { $subject }.
ui-mcp-change-off = Nach dem Einschalten sieht und ändert ein Agent: { $subject }.
ui-mcp-see-subject = Ein Agent sieht nur: { $subject }.
ui-mcp-see-off = Nach dem Einschalten sieht ein Agent nur: { $subject }.
ui-mcp-only-see = Nur lesen: { $subject }.
ui-mcp-no-subject = Kein Zugriff: { $subject }.
ui-mcp-exceptions = Mit Ausnahmen: { $subject }.
ui-mcp-partial = Nur ein Teil: { $count } von { $total } Aktionen.
ui-mcp-word-windows = Fenster
ui-mcp-windows-none = Sieht Ihre Fenster nicht.
ui-mcp-windows-see = Sieht offene Fenster ohne Titel.
ui-mcp-windows-change = Sieht, fokussiert, tauscht, vergrößert und verstaut Fenster.
ui-mcp-word-layouts = Fensterlayouts
ui-mcp-layouts-none = Sieht das aktuelle Layout nicht.
ui-mcp-layouts-see = Sieht das aktuelle Layout und die Vorgaben.
ui-mcp-layouts-change = Sieht und wechselt das Layout und ändert Größen.
ui-mcp-word-places = Arbeitsflächen und Monitore
ui-mcp-places-none = Sieht weder Arbeitsflächen noch Monitore.
ui-mcp-places-see = Sieht, welche vorhanden sind.
ui-mcp-places-change = Sieht sie und verschiebt Fenster zwischen ihnen.
ui-mcp-word-settings = Einstellungen
ui-mcp-settings-none = Sieht Ihre Einstellungen nicht.
ui-mcp-settings-see = Sieht Ihre Regeln und Einstellungen.
ui-mcp-settings-change = Sieht sie, erstellt dauerhafte Regeln und Vorgaben und pausiert die Kachelung.
ui-mcp-word-monitors = Monitore
ui-mcp-monitors-none = Sieht Ihre Monitore nicht.
ui-mcp-monitors-change = Sieht sie und verschiebt Fenster zwischen Monitoren.
ui-mcp-keep-one = Eine Berechtigung muss bleiben. Der Schalter oben sperrt jeden Zugriff.
ui-mcp-batch-help = Bis zu 8 erlaubte Änderungen ohne eigene Layouts und Rückgängig.
ui-mcp-unknown-title = Unbekannte Namen
ui-mcp-no-access = Kein Zugriff
ui-mcp-remove = Entfernen
ui-mcp-undo = Rückgängig
ui-mcp-undone = Rückgängig gemacht
ui-mcp-retry = Erneut versuchen
ui-mcp-choose = Wählen Sie Ihren Agenten und kopieren Sie den Text.
ui-mcp-connect-button = Agent verbinden…
ui-mcp-which = Welchen Agenten nutzen Sie?
ui-mcp-other = Anderer Agent
ui-mcp-terminal = Im Terminal ausführen.
ui-mcp-open-claude = Neue Sitzung in Claude Code öffnen.
ui-mcp-open-codex = Neue Sitzung in Codex öffnen.
ui-mcp-file = In Claude unter Einstellungen, Entwickler die Konfiguration bearbeiten. Text in die Datei einfügen.
ui-mcp-open-desktop = Claude vollständig beenden und erneut öffnen.
ui-mcp-server = In die MCP-Servereinstellungen des Agenten einfügen.
ui-mcp-restart = Agenten neu starten.
ui-mcp-keep-others = Bei vorhandenem mcpServers nur „tessera“ ergänzen und alle anderen Einträge behalten.
ui-mcp-path-refused = Tessera liegt in einem Ordner, dessen Pfad eines dieser Zeichen enthält: $ ` % “ ” „. Die Windows-Terminals verändern sie, deshalb gibt es keinen Befehl zum Kopieren. Verschieben Sie Tessera in einen Ordner ohne diese Zeichen.
ui-mcp-check = Verbindung prüfen mit
ui-mcp-active = Aktiv

ui-mcp-none-connected = Kein Agent verbunden
ui-mcp-connected = Verbunden: { $names }
ui-mcp-away = { $name } ist getrennt. Zuletzt gesehen { $time }. Verbindet sich bei Nutzung wieder.
ui-mcp-reported = Jeder Agent gibt seinen Namen selbst an.
ui-mcp-another = Weiteren verbinden…
ui-mcp-unnamed = Unbenannter Agent
ui-mcp-now = gerade eben
ui-mcp-minutes = { $count ->
    [one] vor { $count } Minute
   *[other] vor { $count } Minuten
    }
ui-mcp-wait = Warte auf Verbindung. Sie erscheint hier.
ui-mcp-arrived = { $name } ist verbunden. Sie können dieses Fenster schließen.

ui-mcp-recent = { $count ->
    [one] { $count } letzte Aktion
   *[other] { $count } letzte Aktionen
    }
ui-mcp-see-all = Alle anzeigen…
ui-mcp-done = Erledigt
ui-mcp-no-change = War bereits so
ui-mcp-refused = Abgelehnt
ui-mcp-unconfirmed = Unbestätigt
ui-mcp-history = Aktivität der Agenten
ui-mcp-history-note = Die letzten 50 Aktionen seit dem Start von Tessera. Fenstertitel werden nie gespeichert.
ui-mcp-kept = Ihre späteren Änderungen bleiben erhalten.
ui-mcp-refused-count = { $count ->
    [one] { $count } abgelehnt
   *[other] { $count } abgelehnt
}

ui-working-open = Öffnen
ui-working-set = Tastenkürzel festlegen
ui-working-change = Ändern
ui-working-remove = Entfernen
ui-working-choose = Offene Fenster speichern…
ui-working-windows = Offene Fenster
ui-working-windows-help = Wählen Sie die Fenster für die Sitzung aus.
ui-working-none = Es ist kein Fenster zum Speichern geöffnet.
ui-working-set-for = Tastenkürzel für { $name } festlegen
ui-working-change-for = Tastenkürzel für { $name } ändern
ui-working-remove-for = Tastenkürzel für { $name } entfernen
ui-working-pick = Fenster wählen
ui-working-one = 1 Fenster speichern
ui-working-save = { $count } Fenster speichern
ui-working-replace = Speichern ersetzt die Fenster und behält das Kürzel.
ui-working-space = Sitzungen verwenden die aktuelle Arbeitsfläche.
ui-working-refused = Das System hat das Kürzel abgelehnt.



ui-pe-new = Neues Profil…
ui-pe-edit = Profil bearbeiten
ui-pe-fix = Korrigieren…
ui-pe-up = Nach oben
ui-pe-down = Nach unten
ui-pe-file = In der Konfigurationsdatei ansehen
ui-pe-empty = Noch keine Profile. Beginne mit den aktuellen Monitoren, Layouts und Abständen.
ui-pe-name = Profilname
ui-pe-slug = In der Datei · { $value }
ui-pe-when = Wenn alles zutrifft
ui-pe-connected = Monitor { $value } verbunden
ui-pe-missing = Monitor { $value } getrennt
ui-pe-monitors = Verbundene Monitore
ui-pe-net = Netzwerk
ui-pe-network = Netzwerk · { $value }
ui-pe-mac = macOS verbirgt den WLAN-Namen. Jedes Netz dieser Schnittstelle passt.
ui-pe-windows = Tessera kann unter Windows das Netzwerk nicht lesen.
ui-pe-offline = Kein Netzwerk verfügbar
ui-pe-app = Aktive Anwendung
ui-pe-time = Uhrzeit
ui-pe-from = Beginn (hh:mm)
ui-pe-to = Ende (hh:mm)
ui-pe-mon = Mo
ui-pe-tue = Di
ui-pe-wed = Mi
ui-pe-thu = Do
ui-pe-fri = Fr
ui-pe-sat = Sa
ui-pe-sun = So
ui-pe-changes = Änderungen
ui-pe-layout = Layout auf { $value }
ui-pe-gap = Fensterabstand (px)
ui-pe-pad = Bildschirmrand (px)
ui-pe-kept = Manuell in der Datei eingetragen
ui-pe-unknown = Tessera kennt diese Felder nicht. Beim Speichern werden sie in der Datei zu Kommentaren:
ui-pe-preview = Dateiinhalt
ui-pe-save = Profil speichern
ui-pe-delete = Profil löschen
ui-pe-confirm = „{ $value }“ löschen?
ui-pe-warning = Manuelle Einstellungen werden ebenfalls gelöscht.
ui-pe-failed = Nichts geändert. { $value }
ui-pe-now = Jetzt aktiv
ui-pe-true = Bedingungen erfüllt
ui-pe-false = Bedingungen nicht erfüllt
ui-pe-manual = Manuell gewählt trotz unerfüllter Bedingungen
ui-pe-first = „{ $value }“ hat Vorrang
ui-pe-because = { $verdict }: { $reasons }.
ui-pe-and = { $first } und { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } verbunden
       *[other] { $names } verbunden
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } nicht verbunden
       *[other] { $names } nicht verbunden
    }
ui-pe-none-connected = keiner davon ist verbunden: { $names }
ui-pe-at-least = verbundene Monitore: { $count }, mindestens { $limit } nötig
ui-pe-at-most = verbundene Monitore: { $count }, höchstens { $limit } erlaubt
ui-pe-in-time = { $now } liegt in { $range }
ui-pe-out-of-time = { $now } liegt außerhalb von { $range }
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = jeden Tag
ui-pe-weekdays = Mo bis Fr
ui-pe-in-focus = { $name } im Fokus
ui-pe-not-in-focus = { $name } ist nicht im Fokus
ui-pe-on-network = Netzwerk { $name }
ui-pe-other-network = das Netzwerk ist nicht { $name }
ui-pe-on-interface = Netzwerk über { $name }
ui-pe-other-interface = das Netzwerk läuft nicht über { $name }
ui-pe-no-network = kein Netzwerk
ui-pe-name-hidden = macOS nennt den WLAN-Namen nicht ({ $name })
ui-pe-name-unread = Tessera kann den WLAN-Namen auf diesem System nicht lesen ({ $name })
ui-pe-unread = { $fact } ({ $reason })
ui-pe-known = Bekannt
ui-pe-pending = Noch nicht erfasst
ui-pe-permission = Berechtigung fehlt
ui-pe-service = Dienst nicht verfügbar
ui-pe-unsupported = Auf diesem System nicht verfügbar
ui-pe-need-name = Profil benennen.
ui-pe-long = Höchstens 64 Zeichen.
ui-pe-duplicate = Name bereits vergeben.
ui-pe-bad-time = Unterschiedliche Zeiten wählen.
ui-pe-need-day = Mindestens einen Tag wählen.
ui-pe-need-when = Mindestens eine Bedingung wählen.
ui-pe-need-set = Mindestens eine Änderung wählen.
ui-pe-bad-px = 0 bis 100 px.
ui-pe-invalid = Manuelle Felder prüfen.

ui-pe-range-overnight = von { $from } bis { $to } am nächsten Tag, beginnend { $days }

ui-pe-in-range = die Uhrzeit liegt in { $range }

ui-pe-out-of-range = die Uhrzeit liegt außerhalb von { $range }
