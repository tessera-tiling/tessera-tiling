# Machine-assisted translation; pending native-speaker review.
#
# German messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = Deutsch
language-direction = ltr

ui-tray-state-on = Fensterorganisation aktiv
ui-tray-state-off = Fensterorganisation deaktiviert
ui-tray-organize = Fenster anordnen
ui-tray-give-permission = Berechtigung erteilen…
ui-tray-layout = Anordnung: { $layout }
ui-tray-layout-in = Anordnung auf { $where }
ui-tray-profile = Profil
ui-tray-profile-automatic = Automatisch
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = Fensterorganisation pausiert: Bedienungshilfen-Berechtigung fehlt
ui-feedback-open-permissions = Berechtigung erteilen…
ui-tray-preferences = Einstellungen…
ui-tray-quit = Tessera beenden
ui-verbatim = { $value }
ui-tray-help = Hilfe
ui-tray-about = Info und Diagnose
ui-tray-copy-report = Bericht kopieren
ui-tray-reset-layouts = Anordnungen aus der Konfiguration wiederherstellen…
ui-tray-relaunch = Tessera neu starten
error-ui-clipboard-failed = Der Bericht konnte nicht in die Zwischenablage kopiert werden ({ $reason })
error-ui-license-open-failed = Die Lizenzseite konnte nicht geöffnet werden ({ $reason })
error-ui-clipboard-no-display = Der Bericht konnte nicht in die Zwischenablage kopiert werden: kein Bildschirm verfügbar
error-ui-clipboard-not-kept = Der Bericht konnte nicht in die Zwischenablage kopiert werden: Der Compositor hat den kopierten Text nicht behalten
ui-tray-tooltip = Tessera: { $state }, Anordnung { $layout }
ui-tray-tooltip-permission = Tessera: Fensterorganisation pausiert, Bedienungshilfen-Berechtigung fehlt
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = Systembereich wird auf dieser Plattform nicht unterstützt: { $platform }
error-tray-service-unavailable = Systembereich-Dienst nicht verfügbar: { $reason }
error-tray-spawn-failed = Systembereich-Dienst konnte nicht gestartet werden: { $reason }

error-layout-empty-area = Bereich ist nach Anwendung der Ränder leer
error-layout-invalid-main-pane-count = Anzahl der Fenster im Hauptbereich muss mindestens 1 betragen
error-layout-invalid-main-pane-ratio = Größenverhältnis des Hauptbereichs muss ein endlicher Wert zwischen 0 und 1 sein
error-layout-degenerate-geometry = Bereich ist zu klein für die angeforderte Anordnung
error-layout-floors-exceed-area = die Fenster passen in ihrer Mindestgröße nicht in den Bereich
error-control-stored-no-room = der Wert ist gespeichert, aber kein Fenster wurde bewegt: Die Fenster des Bildschirms passen nicht


ui-workspace-name = Arbeitsfläche { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = die Konfigurationsdatei ist kein gültiges YAML
error-config-unknown-layout = die Konfiguration nennt eine Anordnung, die diese Version nicht bereitstellt
error-config-unsupported-key = Tessera kennt diese Einstellung nicht
error-config-missing-file = am erwarteten Ort wurde keine Konfigurationsdatei gefunden
error-config-read-failed = die Konfigurationsdatei konnte nicht gelesen werden
error-config-save-failed = die Konfigurationsdatei konnte nicht gespeichert werden
error-config-serialize-failed = die Konfiguration konnte nicht wieder in eine Datei umgewandelt werden
error-config-save-not-editable = die Konfigurationsdatei lässt sich nicht an Ort und Stelle bearbeiten. Tessera hat sie unverändert gelassen
error-config-saved-unsynced = die Konfigurationsdatei wurde geschrieben, aber ihre dauerhafte Speicherung konnte nicht bestätigt werden. Die geschriebene Konfiguration ist aktiv
error-config-changed-during-save = die Konfigurationsdatei wurde während des Speicherns geändert. Es wurde nichts geschrieben
error-config-invalid-regex = der reguläre Ausdruck für den Fenstertitel ist ungültig
error-config-invalid-workspace-assignment = eine Zuweisung zu Arbeitsflächen ist fehlerhaft und wurde nicht angewendet
error-config-invalid-workspace-layout = eine Anordnungsoption für Arbeitsflächen liegt außerhalb des Bereichs oder ist fehlerhaft und wurde nicht angewendet
error-config-layout-workspace-index = ein gespeichertes Arbeitsflächen-Layout ist nicht mit einer Arbeitsflächennummer verknüpft
error-config-layout-unknown = ein gespeichertes Arbeitsflächen-Layout nennt das Layout { $layout }, das diese Version nicht mitliefert
error-config-layout-missing = ein gespeicherter Arbeitsflächen-Layout-Eintrag enthält kein gültiges Layout
error-config-layout-ratio = ein gespeichertes Arbeitsflächen-Layout hat ein Hauptbereichsverhältnis außerhalb des Bereichs: { $got }
error-config-layout-count = ein gespeichertes Arbeitsflächen-Layout hat eine Hauptbereichsanzahl unter 1: { $got }
error-config-layout-shape = ein gespeicherter Arbeitsflächen-Layout-Eintrag muss ein Layoutname oder eine Zuordnung sein, gefunden: { $got }
error-config-layout-outputs-shape = die Layouts pro Bildschirm einer Arbeitsfläche müssen Bildschirmnamen Layouts zuordnen, gefunden: { $got }
error-config-layout-splits-shape = die Teilungspositionen einer Arbeitsfläche müssen Bildschirmnamen Listen zuordnen, gefunden: { $got }
error-config-layout-splits-range = Teilungspositionen müssen ganze Zahlen von { $low } bis { $high } sein, gefunden: { $got }
error-config-layout-flips-shape = die umgedrehten Teilungen einer Arbeitsfläche müssen Bildschirmnamen Listen aus true und false zuordnen, gefunden: { $got }
error-config-legacy-glob-window-title = Fenstertitelmuster erfordern reguläre Ausdrücke. Aktualisieren Sie veraltete Glob-Muster manuell
error-config-unknown-language = die Konfiguration nennt eine Sprache, die diese Version nicht mitliefert. Die Systemsprache wird verwendet
error-config-unknown-preference-value = die Konfiguration gibt einer Einstellung einen Wert, den diese Version nicht kennt. Der Standardwert wird verwendet
error-config-unknown-layout-shortcut = Das Tastenkürzel { $field } erfordert ein integriertes Layout.
error-config-invalid-shortcut = die Konfiguration der Tastenkürzel ist ungültig
error-config-invalid-chord-empty = das Tastenkürzel für { $field } hat einen leeren Modifikator, eine leere Taste oder eine leere Modifikatorgruppe
error-config-invalid-chord-unknown-group = das Tastenkürzel für { $field } verwendet die undefinierte Modifikatorgruppe { $group }
error-config-invalid-chord-duplicate-group = das Tastenkürzel für { $field } verwendet die Modifikatorgruppe { $group } zweimal
error-config-invalid-chord-unknown-key = das Tastenkürzel für { $field } verwendet die undefinierte Taste { $key }
error-config-invalid-expected-mod-and-key = das Tastenkürzel für { $field } braucht eine Modifikatorgruppe und eine Taste, beide als Text
error-config-invalid-expected-binding-value = das Tastenkürzel für { $field } muss false oder eine Zuordnung mit Modifikatorgruppe und Taste sein
error-config-invalid-extension-shadows-chord = die zusätzlichen Felder von { $field } dürfen nicht die Namen mod oder key verwenden
error-config-invalid-expected-modifier-list = die Modifikatorgruppe { $field } muss eine Liste sein
error-config-invalid-expected-modifier-strings = die Modifikatorgruppe { $field } darf nur Textwerte enthalten
error-config-invalid-default-binding-removed = das Tastenkürzel { $field } wurde entfernt. Deaktivieren Sie es stattdessen
error-config-invalid-unknown-command = { $field } ist kein Befehl dieser Version
error-config-invalid-duplicate-chord = das Tastenkürzel für { $field } wird bereits von einem anderen Befehl verwendet
error-config-invalid-expected-sequence = { $field } muss eine Liste sein
error-config-invalid-expected-identity-or-mapping = jeder Eintrag von { $field } muss eine Kennung oder eine Zuordnung sein
error-config-invalid-expected-window-title-strings = die Fenstertitel in { $field } müssen Text sein
error-config-invalid-expected-window-title-sequence = die Fenstertitel in { $field } müssen eine Liste sein
error-config-invalid-expected-identity = jeder Eintrag von { $field } braucht eine Kennung oder eine nicht leere Identität
error-config-invalid-unrecognized-identity-keys = ein Eintrag von { $field } verwendet unbekannte Identitätsschlüssel ({ $found }). Akzeptierte Schlüssel: { $accepted }
error-config-invalid-unmatched-extension-template = eine Regel in { $field } hat zusätzliche Felder und ginge verloren. Entfernen Sie sie zuerst ausdrücklich
error-config-invalid-preference-type = die Einstellung { $field } hat einen Wert des falschen Typs
error-config-invalid-preferences-unreadable = die Einstellungen von { $field } können nicht gelesen werden: { $detail }
error-config-invalid-percentage-out-of-range = die Einstellung { $field } muss ein Prozentwert von { $min } bis { $max } sein
error-config-invalid-null-value = die Einstellung { $field } darf nicht null sein
error-config-invalid-resize-step-refused = die Einstellung { $field } akzeptiert keine Größenänderungsschritte
error-config-invalid-layouts-refused = die Einstellung { $field } akzeptiert keine Layouts
# --- Application startup and runtime diagnostics ---

error-app-config-path = der Pfad der Konfigurationsdatei konnte nicht ermittelt werden
error-app-config-migration = Die Konfiguration konnte nicht in ihren neuen Ordner verschoben werden
error-app-config-load = die Konfigurationsdatei konnte nicht geladen werden
error-app-config-save = die Konfigurationsdatei konnte nicht gespeichert werden
error-app-config-save-open = Speichern nicht möglich. Die Änderung gilt jetzt, und Tessera versucht es erneut. Wird die Konfiguration vorher neu geladen, geht die Änderung verloren.
log-info-app-config-defaults = keine Konfigurationsdatei gefunden. Eingebaute Standardwerte werden verwendet
log-info-app-config-migrated = Konfiguration von { $from } nach { $to } verschoben
log-info-app-config-linked = Konfiguration von { $from } nach { $to } verknüpft
log-warning-app-config-duplicate = Konfiguration in { $former } und in { $current } gefunden: die in { $current } bleibt erhalten
log-warning-app-language-override = die angeforderte Sprache wird nicht unterstützt. Englisch wird verwendet
error-app-backend = das Backend der Fensterverwaltung konnte nicht initialisiert werden
error-app-backend-runtime = das Backend der Fensterverwaltung konnte die Operation nicht abschließen
error-app-backend-unsupported = das Backend der Fensterverwaltung unterstützt diese Operation nicht
error-app-output-without-window = dieser Bildschirm hat kein Fenster, das den Fokus erhalten kann
error-app-backend-unsupported-picker = Fensterauswahl
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = die Fähigkeit für diese Operation ist in dieser Sitzung nicht verfügbar
error-app-backend-missing-operation = das Backend der Fensterverwaltung bietet eine für die Organisation benötigte Operation nicht an
error-app-tiling-needs-permission = Die Fensterorganisation benötigt die Bedienungshilfen-Berechtigung, die noch nicht erteilt wurde.
error-app-kwin-service-name-taken = ein anderer Prozess besitzt app.tesseratiling.Tessera.KWin bereits auf dem Sitzungsbus, daher würde das KWin-Skript mit ihm statt mit Tessera sprechen. Beenden Sie diesen Prozess und starten Sie Tessera neu
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = Verbindung zum X11-Display nicht möglich
error-app-unavailable-x11-screen = die X11-Konfiguration listet keinen Bildschirm auf
error-app-unavailable-ewmh-atoms = die EWMH-Atome konnten nicht gelesen werden
error-app-unavailable-wm-check-absent = es läuft keine EWMH-kompatible Fensterverwaltung
error-app-unavailable-wrong-wm = die Fensterverwaltung ist { $found }, nicht { $expected }
error-app-unavailable-wm-query-failed = der Name der Fensterverwaltung konnte nicht gelesen werden: { $detail }
error-app-unavailable-gnome-extension = Die Integration für GNOME fehlt. Installieren Sie sie mit `tessera gnome-extension install` und melden Sie sich dann ab und wieder an
error-app-unavailable-gnome-extension-incompatible = die Wayland-Integrationserweiterung von GNOME Shell ist inkompatibel: { $detail }
error-app-unavailable-gnome-extension-unverified = die Wayland-Integrationserweiterung von GNOME Shell ist nicht verifiziert: { $detail }
error-app-gnome-extension-drifted = die installierte GNOME-Shell-Erweiterung weicht von der mit Tessera gelieferten Kopie ab: { $detail }
error-app-gnome-extension-missing = die installierte GNOME-Shell-Erweiterung wurde nicht gefunden und kann nicht mit der gelieferten Kopie verglichen werden: { $detail }
error-app-gnome-extension-unreadable = die installierte GNOME-Shell-Erweiterung kann nicht gelesen werden: { $detail }
error-app-unavailable-gnome-extension-refused-peer = die Wayland-Integrationserweiterung von GNOME Shell hat diesen Prozess als Steuerung abgelehnt: { $detail }
error-app-unavailable-kwin-script = Die Integration für KDE Plasma fehlt. Installieren Sie sie mit `tessera kwin-script install`
error-app-unavailable-kwin-script-incompatible = das Wayland-Integrationsskript von KWin ist inkompatibel: { $detail }
error-app-unavailable-kwin-peer-unverified = der Aufrufer der KWin-Integration ist nicht nachweislich KWin: { $detail }
error-app-unavailable-missing-operation = der Sitzung fehlt die für die Organisation benötigte Operation { $operation }
error-app-unavailable-inspection-failed = die Inspektionssitzung konnte nicht geöffnet werden: { $detail }
error-app-unavailable-win32-client = der Win32-Client konnte nicht gestartet werden: { $detail }
error-app-degraded-physical-outputs = Nur physische Bildschirme sind verfügbar. Die Gruppierung logischer Bildschirme ist nicht verfügbar.
error-app-degraded-shortcut-inventory = xfconf-query fehlt: belegte XFCE-Tastenkürzel können nicht gelesen werden
error-app-degraded-accessibility-permission = macOS-Berechtigung für Bedienungshilfen nicht erteilt: Fenster können nicht verschoben oder in der Größe geändert werden
error-app-degraded-drag-drop-polled = die Verfolgung des Fensterziehens ist auf diesem Display weniger effizient
error-app-degraded-kwin-script-drifted = das installierte KWin-Skript stammt aus einer anderen Tessera-Version: Das Anordnen der Fenster funktioniert, und eine Aktualisierung des Skripts bringt die fehlenden Funktionen, etwa Fenster, die auf ihren Bildschirm an einem anderen Anschluss zurückkehren
error-app-degraded-gnome-extension-drifted = die installierte GNOME-Shell-Erweiterung stammt aus einer anderen Tessera-Version: Das Anordnen der Fenster funktioniert, und eine Aktualisierung der Erweiterung mit erneuter Anmeldung bringt die fehlenden Funktionen, etwa Fenster, die auf ihren Bildschirm an einem anderen Anschluss zurückkehren
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = { $operation } wird von diesem Adapter nicht implementiert
error-app-unsupported-inspection-read-only = eine schreibgeschützte Inspektionssitzung erstellt keine Momentaufnahmen
error-app-unsupported-output-not-connected = Bildschirm { $output } ist nicht verbunden
error-app-unsupported-undocumented-com = dies ist nur über undokumentierte COM-Schnittstellen erreichbar, die Tessera nicht verwendet
error-app-unsupported-permission-required = benötigt eine Berechtigung, die nicht erteilt wurde
error-app-unsupported-no-public-workspace-api = die Plattform hat keine öffentliche API für Arbeitsflächen, und Tessera verwendet keine privaten
error-app-unsupported-no-public-maximize-api = die Plattform hat keine öffentliche API zum Maximieren von Fenstern
error-app-unsupported-attribute-not-settable = { $attribute } kann für dieses Fenster nicht gesetzt werden
error-app-unsupported-attribute-unsupported = { $attribute } wird für dieses Fenster nicht unterstützt
error-app-unsupported-platform-call = { $call } wird nicht unterstützt (Code { $code })
error-app-unsupported-not-applied = die Operation wurde nicht angewendet ({ $reason })
error-app-operation-permission-required = die Anforderung wurde abgelehnt: eine Berechtigung ist erforderlich
ui-autostart-approval-title = Genehmigung unter „Anmeldeobjekte“ erforderlich
error-app-autostart-requires-approval = Erlauben Sie Tessera in den Systemeinstellungen unter „Anmeldeobjekte“.
error-app-operation-request-failed = die Anforderung konnte nicht zugestellt werden
error-app-autostart-failed = der Start bei der Anmeldung konnte nicht geändert werden
error-app-operation-confirmation-timeout = die Anforderung wurde nicht rechtzeitig bestätigt
error-app-operation-incomplete-observation = die Anforderung wurde nur teilweise angewendet
error-app-operation-superseded = die Anforderung wurde durch eine neuere ersetzt
error-app-operation-external-change = die Anforderung wurde durch eine andere Änderung überholt
error-app-operation-decorations-refused = Titelleiste und Rahmen dieses Fensters können nicht geändert werden
error-app-operation-window-fullscreen = ein Vollbildfenster kann nicht verschoben oder in der Größe geändert werden
error-app-operation-window-fixed = die Größe dieses Fensters ist festgelegt, es kann nicht verschoben oder in der Größe geändert werden
error-app-operation-extension-disabled = die Integration des Fenstermanagers wurde deaktiviert, während die Anforderung ausstand
error-app-operation-stale-epoch = die Anforderung gehörte zu einer früheren Verbindung mit der Fenstermanager-Integration
error-app-operation-window-not-found = das Fenster existiert nicht mehr
error-app-operation-workspace-not-found = die Arbeitsfläche existiert nicht
error-app-lifecycle = der Lebenszyklus der Anwendung konnte nicht abgeschlossen werden
error-app-decorations-restore = Titelleiste und Rahmen eines Fensters konnten nicht wiederhergestellt werden
error-app-windows-not-back = noch sind nicht alle Fenster wieder an ihrem Platz. Das Fenster einer langsamen Anwendung kann noch folgen
error-app-logging-init = die Protokollausgabe konnte nicht gestartet werden
error-app-command = der angeforderte Organisationsbefehl konnte nicht abgeschlossen werden
error-command-unavailable = dieser Build von Tessera enthält diesen Befehl nicht
error-app-application-id = die Anwendung hat eine unerwartete Anwendungskennung
error-app-already-running = Tessera läuft bereits in dieser Sitzung
error-app-service-not-running = Tessera läuft in dieser Sitzung nicht, daher gibt es nichts neu zu laden
error-app-not-running = Tessera läuft in dieser Sitzung nicht. Starten Sie es und versuchen Sie es erneut
error-app-starting = Tessera startet noch und konnte den Befehl nicht ausführen. Versuchen Sie es in einigen Sekunden erneut
error-app-awaiting-desktop = Tessera ist noch nicht mit dem Desktop verbunden und kann daher keine Fenster anordnen. Die Verbindung kommt von selbst zustande; nach einem Absturz kann das eine halbe Minute dauern. Falls nicht, zeigt `tessera --debug-info` den Grund
ui-app-reopen-forwarded = Tessera läuft bereits. Die Einstellungen werden in der laufenden Instanz geöffnet
error-app-usage = die Befehlszeilenargumente sind ungültig
error-app-platform-unsupported = diese Plattform unterstützt die angeforderte Funktion nicht
error-app-tray = das Statussymbol konnte nicht angezeigt werden
error-app-platform-unsupported-backend = diese Desktop-Sitzung hat kein Backend der Fensterverwaltung
error-app-platform-unsupported-ui = diese Plattform hat keinen Anbieter für die Benutzeroberfläche
error-app-gui-exe-gui-only = diese ausführbare Datei startet nur Tessera. Verwenden Sie den Befehl tessera für Hilfe und andere Befehle
error-app-command-unknown-output = der angeforderte Organisationsbefehl nennt einen unbekannten Bildschirm
error-app-command-no-window = es gibt kein aktives Fenster, auf das der Befehl angewendet werden kann
error-app-command-no-tiled-window = auf dem aktiven Bildschirm gibt es kein organisiertes Fenster
error-app-command-no-output = kein verbundener Bildschirm entspricht der Anforderung
error-app-command-monitor-without-workspaces = dieser Bildschirm zeigt auf jeder Arbeitsfläche dieselben Fenster, daher bleibt das Fenster hier
error-app-command-unsupported = dieser Befehl wird auf dieser Plattform nicht unterstützt
error-app-command-invalid-value = der Befehl hat einen Wert erhalten, den Tessera nicht verwenden kann
error-app-command-geometry-refused = die Anordnung kann die Fenster nicht im verfügbaren Bereich unterbringen
error-app-relaunch-current-exe = der Pfad der laufenden ausführbaren Datei konnte nicht gelesen werden
error-app-relaunch-exec = Tessera konnte sich nicht selbst neu starten
error-app-not-debug-mode = dieser Befehl ist kein Diagnosemodus
error-service-unit-status = systemd hat einen unerwarteten Dienststatus gemeldet
error-service-timeout = der Dienstmanager hat nicht rechtzeitig geantwortet
cli-debug-info-config-missing = fehlt
cli-debug-info-config-loaded = geladen, { $diagnostics ->
        [one] { $diagnostics } Diagnose
       *[other] { $diagnostics } Diagnosen
    }
cli-debug-info-config-invalid = ungültig: { $error }
cli-debug-info-ui-provider-none = keiner ({ $error })
cli-debug-info-ui-override-unused = { $forced } nicht verwendet
cli-debug-info-monitor-primary = (primär)
cli-debug-info-desktops = { $count } (aktuell { $current })
cli-debug-info-desktops-unavailable = nicht verfügbar (dieses System hat keine Desktop-Schnittstelle)
cli-debug-info-hidden-controls-none = keine
cli-debug-info-not-implemented = von diesem Adapter nicht implementiert
cli-debug-info-stage-manager = Stage Manager ist aktiv: Fenster in anderen Bereichen fehlen möglicherweise in der Fensterorganisation.
cli-debug-info-ui-provider = die Benutzeroberfläche verwendet den Anbieter { $provider }
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] die Benutzeroberfläche ist auf den Anbieter { $provider } zurückgefallen
       *[other] { $forced } konnte nicht verwendet werden. Die Benutzeroberfläche ist auf den Anbieter { $provider } zurückgefallen
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    Aufruf: tessera [OPTIONEN] [BEFEHL]

    Optionen:
      -h, --help       Diese Hilfe anzeigen
      --version        Version anzeigen
      --preferences    Einstellungen öffnen
      --autostart     Im Hintergrund ausführen
      --debug-info    Diagnoseinformationen anzeigen
      --log, -v       Ausführliche Protokollierung aktivieren

    Befehle:
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = die Anwendung konnte nicht erfolgreich gestartet werden
error-service-command = der Dienstbefehl konnte nicht abgeschlossen werden
error-service-entry-exec = der Autostart-Eintrag hat keine verwendbare Exec-Zeile
error-service-not-installed = der Tessera-LaunchAgent ist nicht installiert. Führen Sie zuerst "tessera service install" aus
cli-mcp-disabled = der MCP-Server ist ausgeschaltet. Setzen Sie mcp-enabled: true in der Konfiguration
cli-mcp-daemon-not-running = der Tessera-Daemon läuft nicht oder sein MCP-Listener wurde nicht gestartet, daher gibt es nichts, womit man sich verbinden könnte
cli-mcp-daemon-closed = der Tessera-Daemon hat die Verbindung beendet, ohne zu antworten. Möglicherweise bedient er bereits die maximale Anzahl an MCP-Agenten
cli-mcp-daemon-untrusted = dem MCP-Socket von Tessera wird nicht vertraut: sein Ordner oder der Socket ist nicht privat für Ihren Benutzer (Besitzer oder Berechtigungen), oder der Prozess eines anderen Benutzers hat geantwortet. Nichts wurde weitergeleitet
error-service-exit-status = der Dienstbefehl wurde mit einem Fehlerstatus beendet
error-service-terminated = der Dienstbefehl wurde vor seinem Abschluss beendet
cli-service-status = Tessera-LaunchAgent: { $plist ->
        [installed] installiert
       *[missing] nicht installiert
    }. { $state ->
        [running] in launchd geladen und läuft (PID { $pid })
        [loaded] in launchd geladen, gestoppt
       *[unloaded] nicht in launchd geladen, gestoppt
    }
cli-service-status-systemd = Tessera-Benutzerdienst: { $unit ->
        [installed] installiert
       *[missing] nicht installiert
    }. { $enabled ->
        [enabled] aktiviert
       *[disabled] nicht aktiviert
    }. { $state ->
        [running] läuft
        [failed] fehlgeschlagen
        [starting] startet
        [stopping] wird beendet
       *[stopped] gestoppt
    }
error-app-preferences-change = die Änderung der Einstellungen konnte nicht angewendet werden
error-app-preferences-partial = die Einstellungen wurden teilweise angewendet. Die laufende oder gespeicherte Konfiguration hat sich möglicherweise geändert
error-app-preferences-config = die Einstellungen konnten nicht auf die Konfiguration angewendet werden

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Tessera-Einstellungen
ui-section-layout = Anordnung
ui-section-scope = Geltungsbereich der Organisation
ui-section-arrangement = Aufteilung
ui-section-shortcuts = Tastenkürzel
ui-section-actions = Aktionen
ui-label-layout = Standardanordnung
ui-label-scope = Geltungsbereich
ui-label-output = Bildschirm
ui-label-independent-per-output = Eine Anordnung pro Bildschirm
ui-label-padding = Abstand zu den Bildschirmrändern
ui-label-padding-slider = Abstand zu den Bildschirmrändern (Schieberegler)
ui-tooltip-padding = Derselbe Wert auf allen vier Seiten.
ui-disabled-padding-uneven = Die vier Seiten haben unterschiedliche Werte. Sie lassen sich einzeln unter „{ ui-label-padding-sides }“ ändern.
ui-label-padding-sides = Jede Seite anpassen
ui-tooltip-padding-sides = Um nur auf einer Seite Platz für eine Leiste oder ein Panel zu lassen.
ui-label-padding-each-side = Abstand auf jeder Seite
ui-label-padding-top = Oben
ui-label-padding-right = Rechts
ui-label-padding-bottom = Unten
ui-label-padding-left = Links
ui-label-hud-duration = Anzeigedauer
ui-label-hud-duration-slider = Anzeigedauer (Schieberegler)
ui-tooltip-hud-duration = Von 600 bis 5000 Millisekunden.
ui-label-main-pane-count = Anzahl der Fenster im Hauptbereich
ui-label-main-pane-ratio = Größenverhältnis des Hauptbereichs
ui-section-main-pane = Hauptbereich
ui-label-small-window-threshold = Breite und Höhe kleiner als
ui-tooltip-small-window-threshold = Breite und Höhe müssen beide unter dem Wert liegen.
ui-disabled-small-window-threshold = Aktivieren Sie „{ ui-label-float-small-windows }“, um diese Grenze festzulegen.
ui-limit-minimum = Das Minimum ist { $value }.
ui-limit-maximum = Das Maximum ist { $value }.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = Fenster
ui-unit-milliseconds = ms
ui-unit-percent = %
ui-caption-with-unit = { $label } ({ $unit })
ui-help-number-commit = Gilt nach der Eingabetaste oder beim Verlassen des Feldes.
ui-button-close = Schließen
ui-window-minimize = Minimieren
ui-window-maximize = Maximieren
ui-label-rule-app = Anwendung
ui-action-scope-all-outputs = Alle Bildschirme
ui-action-scope-output = Ein Bildschirm
ui-action-scope-output-named = Bildschirm { $name }
ui-monitor-fallback-name = Bildschirm { $number }
ui-action-arrangement-shared = Gemeinsame Anordnung für alle Bildschirme
ui-action-arrangement-independent = Unabhängige Anordnung pro Bildschirm
error-ui-margin-invalid = Ränder akzeptieren ganze Zahlen von 0 bis 4294967295.
error-ui-padding-invalid = Der Abstand zu den Bildschirmrändern akzeptiert ganze Zahlen von 0 bis 4294967295.
error-ui-main-pane-count-invalid = Der Hauptbereich akzeptiert 1 bis 32 Fenster.
error-ui-main-pane-ratio-invalid = Das Größenverhältnis des Hauptbereichs akzeptiert ganze Zahlen von { $min } bis { $max }.
error-ui-small-window-threshold-invalid = Der Schwellenwert für kleine Fenster akzeptiert ganze Zahlen von { $min } bis { $max }.
error-ui-shortcut-accelerator-invalid = Tastenkürzel benötigen eine Modifikatortaste und eine Taste, z. B. <Alt>space.
error-ui-window-rule-invalid = Fensterregeln sind durch Kommas getrennte, nicht leere Muster.
error-ui-accent-color-invalid = Farben bestehen aus # und sechs hexadezimalen Ziffern, zum Beispiel #336699.

ui-layout-tall = Hauptbereich links
ui-layout-tall-right = Hauptbereich rechts
ui-layout-wide = Hauptbereich oben
ui-layout-two-pane = Zwei Bereiche
ui-layout-two-pane-right = Zwei Bereiche rechts
ui-layout-three-column-left = Drei Spalten links
ui-layout-middle-wide = Hauptbereich mittig
ui-layout-three-column-right = Drei Spalten rechts
ui-layout-four-column-left = Vier Spalten links
ui-layout-four-column-right = Vier Spalten rechts
ui-layout-maximized = Maximiert
ui-layout-column = Spalten
ui-layout-row = Zeilen
ui-layout-floating = Schwebend
ui-layout-widescreen-tall = Hauptbereich links auf Breitbild
ui-layout-widescreen-tall-right = Hauptbereich rechts auf Breitbild
ui-layout-bsp = Binäre Teilung
ui-layout-grid = Raster
ui-layout-centered = Zentriert
ui-layout-adaptive-columns = Adaptive Spalten

hud-layout-changed = Anordnung: { $name }
hud-layout-changed-in = Anordnung: { $name } ({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = Anordnung
hud-scope-changed = Geltungsbereich: { $name }
hud-arrangement-changed = Aufteilung: { $name }
hud-geometry-adjusted = Der Fenstermanager hat { $requested } auf { $effective } angepasst
hud-geometry-rejected = Der Fenstermanager hat die Geometrie für { $layout } abgelehnt
hud-window-count = { $count } Fenster
hud-window-not-placed = { $app } konnte nicht platziert werden
hud-mcp-agent-changed = KI-Agenten verbunden: { $count }

hud-window-title = Tessera-HUD
ui-no-output = Kein Bildschirm erkannt

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = Anwendung
ui-header-desc-application = Wie sich Tessera zeigt: Sprache, Start, Symbol und Hinweise.
ui-tab-session = Arbeitsflächen und Fenster
ui-header-desc-session = Was Tessera gerade organisiert. Ändern Sie die Anordnung einer Arbeitsfläche oder verschieben Sie Fenster direkt hier.
ui-header-desc-session-monitors = Was Tessera auf jedem Bildschirm anordnet. Ändern Sie die Anordnung oder verschieben Sie Fenster direkt hier.
ui-tab-layouts = Anordnungen
ui-tab-shortcuts = Tastenkürzel
ui-tab-mouse = Maus

# General preferences pane
ui-label-window-margins = Ränder zwischen Fenstern verwenden
ui-tooltip-window-margins = Ausschalten löscht die gewählte Größe nicht.
ui-label-window-margin-size = Randgröße
ui-label-window-margin-size-slider = Randgröße (Schieberegler)
ui-tooltip-window-margin-size = Größe der Ränder zwischen den Fenstern.
ui-label-smart-window-margins = Ränder bei nur einem Fenster entfernen
ui-tooltip-smart-window-margins = Nutzt den ganzen Platz, wenn nur ein Fenster da ist.
ui-disabled-smart-window-margins = Aktivieren Sie „{ ui-label-window-margins }“, um diese Option zu nutzen.
ui-label-window-minimum-width = Minimale Breite
ui-tooltip-window-minimum-width = Grenze für ein organisiertes Fenster. Um kleine Fenster schweben zu lassen, siehe { ui-tab-rules } → { ui-label-float-small-windows }.
ui-label-window-minimum-height = Minimale Höhe
ui-tooltip-window-minimum-height = Grenze für ein organisiertes Fenster.
ui-label-window-max-count = Maximale Fensteranzahl
ui-tooltip-window-max-count = Höchstzahl gleichzeitig organisierter Fenster.
ui-label-new-windows-to-main = Neue Fenster im Hauptbereich öffnen
ui-tooltip-new-windows-to-main = Das neue Fenster kommt in den Hauptbereich der Anordnung.
ui-section-return-monitors = Monitore
ui-label-return-monitor = Fenster beim erneuten Anschließen eines Monitors zurückholen
ui-return-monitor-workspace = Jedes offene Fenster kehrt zu seinem Monitor, seiner Arbeitsfläche und seiner Position zurück.
ui-return-monitor-place = Jedes offene Fenster kehrt zu seinem Monitor und seiner Position zurück.
ui-label-follow-space-thrown-windows = Dem Fenster zur Ziel-Arbeitsfläche folgen
ui-tooltip-follow-space-thrown-windows = Aus: Sie bleiben, wo Sie sind, und das Fenster wandert allein.
ui-tooltip-independent-per-output = Aus: Alle Bildschirme verwenden dieselbe Anordnung.
ui-tooltip-independent-per-output-on = Ein: Jeder Bildschirm hat seine eigene Anordnung.
ui-label-disable-padding-on-builtin-display = Ränder auf integriertem Bildschirm entfernen
ui-tooltip-disable-padding-on-builtin-display = Behält den Abstand auf externen Bildschirmen bei.
ui-label-restore-layouts-on-launch = Anordnungen beim Start wiederherstellen
ui-tooltip-restore-layouts-on-launch = Stellt die Organisation der letzten Sitzung wieder her.
ui-label-show-tray-icon = Symbol im Systembereich anzeigen
ui-label-autostart = Beim Anmelden starten
ui-tooltip-show-tray-icon = Ohne das Symbol öffnen Sie Tessera über das Anwendungsmenü.
ui-label-show-menubar-icon = Symbol in der Menüleiste anzeigen
ui-tooltip-show-menubar-icon = Ohne das Symbol öffnen Sie Tessera im Finder oder über Spotlight.
ui-tooltip-autostart = Öffnet Tessera automatisch, wenn Sie sich am Desktop anmelden.
ui-label-ignore-menu-bar = Von Panels reservierten Bereich nutzen
ui-label-ignore-menu-bar-gnome = Von den GNOME-Panels reservierten Bereich nutzen
ui-label-ignore-menu-bar-plasma = Von den Plasma-Panels reservierten Bereich nutzen
ui-label-ignore-menu-bar-xfce = Von den XFCE-Panels reservierten Bereich nutzen
ui-label-ignore-menu-bar-windows = Von den Windows-Leisten reservierten Bereich nutzen
ui-tooltip-ignore-menu-bar = Fenster können unter Systemleisten und -panels liegen.
ui-tooltip-ignore-menu-bar-macos = Kann Fenster unter der Menüleiste und dem Dock platzieren.
ui-label-enables-layout-hud = Beim Layoutwechsel
ui-tooltip-enables-layout-hud = Zeigt Name und Skizze der gewählten Anordnung.
ui-label-enables-layout-hud-on-space-change = Beim Wechsel der Arbeitsfläche
ui-tooltip-enables-layout-hud-on-space-change = Zeigt den Namen der aktiven Arbeitsfläche an.
ui-label-enables-window-count-hud = Fensteranzahl einbeziehen
ui-tooltip-enables-window-count-hud = Fügt dem Hinweis die Anzahl hinzu.
ui-label-notification-style = Hinweise anzeigen in
ui-notification-style-system-help = Sie bleiben im Benachrichtigungszentrum.
ui-notification-style-system = Systembenachrichtigungen
ui-notification-style-system-macos = macOS-Benachrichtigungen
ui-notification-style-system-windows = Windows-Benachrichtigungen
ui-notification-style-system-gnome = GNOME-Benachrichtigungen
ui-notification-style-system-plasma = Plasma-Benachrichtigungen
ui-notification-style-system-xfce = XFCE-Benachrichtigungen
ui-notification-style-overlay-help = Eine kurze Karte in der Mitte des Bildschirms, mit der Skizze der Anordnung.
ui-notification-style-hud = Bildschirmanzeige (HUD)
ui-label-language = Sprache
ui-tooltip-language = „Automatisch“ folgt der Sprache des Systems.
ui-language-auto = Automatisch (dem System folgen)
ui-label-theme = Design
ui-description-theme = Systemfolge passt sich dem Erscheinungsbild des Systems an.
ui-choice-theme-auto = Dem System folgen
ui-choice-theme-light = Hell
ui-choice-theme-dark = Dunkel
ui-label-accent-follow = Systemfarbe verwenden
ui-description-accent-follow = Nutzt die Akzentfarbe des Betriebssystems. Ausschalten, um eine Farbe zu wählen.
ui-label-accent-color = Akzentfarbe
ui-description-accent-color-locked = Schalten Sie „Systemfarbe verwenden“ aus, um eine Farbe zu wählen.
ui-description-accent-color = Die Farbe, die Hervorhebungen und Vorschauen verwenden.
ui-label-window-decorations = Titelleisten und Rahmen
ui-window-decorations-keep = Bei allen Fenstern beibehalten
ui-window-decorations-hide-tiled = Bei organisierten Fenstern ausblenden
ui-window-decorations-hide-tiled-help = Das organisierte Fenster erhält den gesamten Bereich. Schwebende Fenster behalten sie.
ui-unavailable-workspace-move = Dieses System bietet keine Möglichkeit, ein Fenster auf eine andere Arbeitsfläche zu verschieben. Diese Option ist daher nicht verfügbar.
ui-workspace-assignments-unsupported = Das Fenstersystem erlaubt Tessera nicht, ein Fenster auf eine Arbeitsfläche zu verschieben. Arbeitsflächen-Zuweisungen werden daher nicht angeboten.
ui-decorations-refused-client-side = { $count ->
    [one] Ein organisiertes Fenster behält seine Titelleiste: Es zeichnet seine eigene Titelleiste.
   *[other] { $count } organisierte Fenster behalten ihre Titelleiste: Sie zeichnen ihre eigene Titelleiste.
}
ui-decorations-refused-fullscreen = { $count ->
    [one] Ein organisiertes Fenster behält seine Fensterdekoration, solange es im Vollbild ist. Sie wird später ausgeblendet.
   *[other] { $count } organisierte Fenster behalten ihre Fensterdekoration, solange sie im Vollbild sind. Sie wird später ausgeblendet.
}
ui-decorations-refused-shaped = { $count ->
    [one] Ein organisiertes Fenster behält seine Fensterdekoration: Es hat eine eigene Form, und die Fensterverwaltung ändert die Dekoration eines solchen Fensters nie.
   *[other] { $count } organisierte Fenster behalten ihre Fensterdekoration: Sie haben eine eigene Form, und die Fensterverwaltung ändert die Dekoration solcher Fenster nie.
}
ui-decorations-refused-window-type = { $count ->
    [one] Ein organisiertes Fenster hat einen Typ, den die Fensterverwaltung nie dekoriert (Desktop, Leiste oder Startbildschirm).
   *[other] { $count } organisierte Fenster haben einen Typ, den die Fensterverwaltung nie dekoriert (Desktop, Leiste oder Startbildschirm).
}

# Layouts preferences pane
ui-label-add-layout = Anordnung hinzufügen
ui-button-add-layout = Anordnung hinzufügen…
ui-layouts-added = { $name } wurde am Ende des Zyklus hinzugefügt.
ui-label-remove-layout = { $name } aus dem Zyklus entfernen
ui-label-move-layout = { $name } verschieben
ui-layouts-move = Verschieben…
ui-layouts-move-start = An den Anfang
ui-layouts-move-earlier = Nach vorn
ui-layouts-move-later = Nach hinten
ui-layouts-move-end = Ans Ende
ui-label-open-custom-layouts-folder = Ordner für Anordnungen
ui-layouts-custom-error-title = Fehler in einer eigenen Anordnung
ui-button-open-custom-layouts-folder = Ordner öffnen
ui-button-relaunch-now = Jetzt neu starten
ui-label-test-notification = Hinweis testen
ui-help-test-notification = Zeigt jetzt einen Beispielhinweis an dem gewählten Ort.
ui-button-test-notification = Hinweis testen
ui-test-notification-message = So erscheinen Hinweise von Tessera.
ui-label-window-resize-interval = Schritt zum Ändern der Fenstergröße
ui-tooltip-window-resize-interval = Wie weit jedes Tastenkürzel den Hauptbereich vergrößert oder verkleinert.
error-ui-window-resize-interval = Geben Sie einen Prozentsatz zwischen 1 und 100 ein.

# Floating preferences pane
ui-label-floating-is-blacklist = Fenster ohne Regel
ui-label-float-small-windows = Kleine Fenster schweben lassen
ui-tooltip-float-small-windows = Gilt für jede Anwendung. Breite und Höhe müssen beide unter dem Wert liegen. Das Minimum zum Anordnen steht unter { ui-tab-layouts } → { ui-label-window-minimum-width }.

# Mouse preferences pane
ui-label-mouse-follows-focus = Zeiger zum aktivierten Fenster bewegen
ui-tooltip-mouse-follows-focus = Wenn Sie per Tastatur das Fenster wechseln, springt der Zeiger in dessen Mitte.
ui-label-focus-follows-mouse = Fenster unter dem Zeiger aktivieren
ui-tooltip-focus-follows-mouse = Wenn Sie mit dem Zeiger über ein Fenster fahren, wechselt das aktive Fenster für Tastatureingaben.
ui-label-mouse-swaps-windows = Positionen beim Ziehen eines Fensters tauschen
ui-tooltip-mouse-swaps-windows = Beim Ablegen auf einem anderen Fenster tauschen die beiden die Plätze.
ui-label-mouse-resizes-windows = Aufteilung beim Ziehen eines Rands anpassen
ui-button-open-shortcuts = Kürzel öffnen
ui-tooltip-mouse-resizes-windows = Die Teilung zwischen den Fenstern folgt dem Ziehen.
ui-diagram-mouse-follows-focus = Der Zeiger springt in die Mitte des aktivierten Fensters.
ui-diagram-focus-follows-mouse = Das Fenster unter dem Zeiger wird ohne Klick zum aktiven Fenster.
ui-diagram-mouse-swaps-windows = Zwei Fenster tauschen ihre Plätze.
ui-diagram-mouse-resizes-windows = Die Trennlinie zwischen zwei Fenstern verschiebt sich.

# Debug preferences pane
ui-label-show-debug-info = Fehlersuchinformationen anzeigen
ui-tooltip-show-debug-info = Zusätzliche technische Details im Protokoll.
ui-button-copy-debug-info = Bericht kopieren
ui-tooltip-copy-debug-info = Diagnosedaten zu System, Bildschirm und Anordnung in die Zwischenablage kopieren
ui-preferences-unconnected = Diese Einstellungen sind noch nicht mit dieser Sitzung verbunden. Änderungen können nicht gespeichert werden.
error-ui-preference-number = Geben Sie eine ganze Zahl zwischen 0 und 4294967295 ein.
error-ui-adwaita-init-failed = libadwaita konnte nicht initialisiert werden: { $reason }
error-notification-unsupported-platform = Systembenachrichtigungen werden auf dieser Plattform nicht unterstützt
error-notification-hud-unavailable = die HUD-Einblendung für Benachrichtigungen ist nicht verfügbar
error-notification-delivery-failed = Benachrichtigung konnte nicht zugestellt werden ({ $reason })
error-notification-server-silent = Der Benachrichtigungsserver hat die letzte Zustellung nicht beantwortet
ui-hint-screen-padding-asymmetric = Der Bildschirmrand-Abstand unterscheidet sich je Seite, daher wird er wie konfiguriert angezeigt und kann hier nicht bearbeitet werden. Bearbeiten Sie die Konfigurationsdatei, um ihn zu ändern.
ui-label-floating-applications = Anwendungsklassenmuster
error-ui-rule-empty = Geben Sie ein nicht leeres Muster ein und wählen Sie eine Anwendung aus, bevor Sie einen Titel hinzufügen.
ui-debug-no-snapshot = Diese Sitzung hat keine Diagnose-Momentaufnahme bereitgestellt.
ui-feedback-retry = Erneut versuchen
ui-feedback-retry-saved = Gespeichert.
ui-change-no-answer = Die Sitzung hat nicht rechtzeitig geantwortet; die Änderung wurde nicht übernommen.
ui-toast-tiling-on = Organisation aktiviert.
ui-toast-tiling-off = Organisation deaktiviert.
ui-feedback-retry-failed = Weiterhin nicht gespeichert.
ui-feedback-not-saved = Speichern nicht möglich
ui-feedback-not-saved-detail-hint = Ihre Änderung ist noch auf dem Bildschirm, wurde aber noch nicht gespeichert. Den Grund finden Sie unter Info und Diagnose.
ui-feedback-not-saved-toast = Speichern nicht möglich. Die Änderung gilt jetzt, wurde aber noch nicht geschrieben.
ui-feedback-rule-not-saved-toast = Speichern nicht möglich. Die Regeln bleiben, wie sie waren.
ui-preference-draft-not-saved = Nicht gespeichert oder bestätigt. Der angezeigte Wert dieses Steuerelements ist ein nicht übernommener Entwurf.
ui-preference-pending = { $control }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = Verwenden Sie GTK-Tastenkombinationen wie <Control><Alt>Return. Leeren Sie ein Feld, um den Befehl zu deaktivieren.
ui-shortcut-disabled = Deaktiviert
ui-key-ctrl = Strg
ui-key-alt = Alt
ui-key-shift = Umschalt
ui-key-super = Super
ui-key-win = Win
ui-key-space = Leertaste
ui-key-return = Eingabe
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = Rücktaste
ui-key-delete = Entf
ui-key-insert = Einfg
ui-key-home = Pos1
ui-key-end = Ende
ui-key-page-up = Bild auf
ui-key-page-down = Bild ab
ui-shortcut-change = Ändern
ui-shortcut-disable = Deaktivieren
ui-shortcut-dialog-restore = Standard wiederherstellen
ui-shortcuts-filter = Tastenkürzel suchen
ui-shortcuts-filter-placeholder = z. B. Layout oder Leertaste
ui-shortcuts-group-layouts = Anordnungen
ui-shortcuts-group-windows = Fenster
ui-shortcuts-group-monitors = Bildschirme
ui-shortcuts-group-areas = Arbeitsflächen
ui-shortcuts-group-session = Sitzung
ui-shortcuts-group-conflicts = Konflikte
ui-shortcuts-not-registered-title = Tastenkürzel nicht registriert
ui-shortcuts-not-registered = Die Tastenkürzel sind nicht beim Desktop registriert. Konflikte konnten daher nicht geprüft werden, und die Kombinationen funktionieren möglicherweise nicht.
ui-shortcuts-integration-disconnected = Die Fenstermanager-Integration ist getrennt. Ihre Änderungen sind gespeichert, und die Tastenkürzel werden erneut registriert, sobald sie wieder verbunden ist.
ui-shortcuts-filter-all = Alle
ui-shortcuts-filter-primary = Hauptbefehle
ui-shortcuts-filter-conflicts = Konflikte ({ $count })
ui-shortcuts-more = Mehr…
ui-shortcuts-bases-title = Basiskombinationen
ui-shortcuts-bases-summary = die Modifikatoren, die Tastenkürzel gemeinsam haben
ui-shortcuts-bases-hint = Jedes Kürzel besteht aus einer Basiskombination und einer Taste. Wenn Sie eine Basiskombination ändern, ändern sich alle Kürzel, die sie verwenden.
ui-shortcuts-base = Basiskombination { $number }
ui-shortcuts-base-uses = { $count ->
        [one] Von { $count } Kürzel verwendet.
       *[other] Von { $count } Kürzeln verwendet.
    }
ui-shortcuts-base-unset = Nicht festgelegt. Wählen Sie die Tasten zum Anlegen.
error-ui-modifier-group-empty = Basiskombination { $number } braucht mindestens eine Taste.
error-ui-modifier-group-in-use = Basiskombination { $number } wird noch von Kürzeln verwendet: { $count }.
error-ui-modifier-group-shift-only = Eine Basiskombination braucht Strg, Alt oder Super.
ui-shortcuts-empty-title = Kein Kürzel gefunden
ui-shortcuts-empty-hint = Versuchen Sie einen anderen Namen oder eine andere Taste.
ui-shortcuts-bases-note = die gemeinsamen Modifikatoren der Kürzel
ui-shortcut-change-for = Tastenkürzel für { $action } ändern
ui-shortcut-disable-for = Tastenkürzel für { $action } deaktivieren
ui-shortcut-restore-default-for = Standard-Tastenkürzel für { $action } wiederherstellen
ui-shortcut-default-again = Wieder das Standard-Tastenkürzel, weil eine andere Aktion die Tasten verwendet: { $names }
ui-shortcut-announce-set = Tastenkürzel für { $action }: { $combination }
ui-shortcut-announce-disabled = Tastenkürzel für { $action } deaktiviert
ui-shortcut-collision-occupied = Wird bereits von { $owner } verwendet.
ui-shortcut-collision-occupied-unknown = Wird bereits von einer anderen Anwendung verwendet.
ui-shortcut-collision-duplicate = Eine andere Tessera-Aktion verwendet dieselbe Kombination.
ui-shortcut-holder-other-app = Eine andere Anwendung
ui-shortcut-holder-tessera = Eine andere Tessera-Aktion
ui-shortcut-collision-grabbed = Eine andere Anwendung belegt diese Kombination bereits, sie funktioniert daher nicht.
ui-shortcut-collision-system = macOS reserviert diese Kombination für ein Systemkürzel, sie funktioniert daher nicht.
ui-shortcut-collision-unmapped = Das System erkennt diese Taste nicht, das Tastenkürzel funktioniert daher nicht.
ui-shortcut-collision-absent = Diese Taste fehlt in der aktuellen Tastaturbelegung, das Tastenkürzel funktioniert daher nicht.
ui-shortcut-collision-unmodified = Diese Taste gibt Text ein, daher erlaubt GNOME sie ohne Strg, Alt oder Super nicht als globales Tastenkürzel. Der Eintrag bleibt in der Konfiguration.
error-ui-shortcut-in-use = Diese Kombination wird bereits von { $owner } verwendet.
error-ui-page-control-untitled = Die Seite konnte nicht neu aufgebaut werden: Das Steuerelement { $control } hat keinen Titel.
ui-command-cycle-layout = Anordnung vorwärts durchschalten
ui-command-cycle-layout-backward = Anordnung rückwärts durchschalten
ui-command-shrink-main = Hauptbereich verkleinern
ui-command-expand-main = Hauptbereich vergrößern
ui-command-increase-main = Mehr Fenster im Hauptbereich
ui-command-decrease-main = Weniger Fenster im Hauptbereich
ui-command-increase-window-max-count = Maximale Fensteranzahl erhöhen
ui-command-decrease-window-max-count = Maximale Fensteranzahl verringern
ui-command-custom = Befehl für benutzerdefinierte Anordnung { $number }
ui-command-focus-ccw = Vorheriges Fenster fokussieren
ui-command-focus-cw = Nächstes Fenster fokussieren
ui-command-focus-main = Hauptfenster fokussieren
ui-command-focus-screen-ccw = Vorherigen Bildschirm fokussieren
ui-command-focus-screen-cw = Nächsten Bildschirm fokussieren
ui-command-swap-screen-ccw = Fenster auf vorherigen Bildschirm verschieben
ui-command-swap-screen-cw = Fenster auf nächsten Bildschirm verschieben
ui-command-swap-ccw = Mit vorherigem Fenster tauschen
ui-command-swap-cw = Mit nächstem Fenster tauschen
ui-command-swap-main = Mit Hauptfenster tauschen
ui-command-reevaluate-windows = Fenster jetzt neu anordnen
ui-command-throw-space-left = Fenster auf linke Arbeitsfläche verschieben
ui-command-throw-space-right = Fenster auf rechte Arbeitsfläche verschieben
ui-command-throw-space = Fenster auf Arbeitsfläche { $number } verschieben
ui-command-focus-screen = Bildschirm { $number } fokussieren
ui-command-throw-screen = Fenster auf Bildschirm { $number } verschieben
ui-command-toggle-float = Fenster schweben lassen oder organisieren
ui-command-toggle-sticky = Anheften für fokussiertes Fenster umschalten
ui-command-display-current-layout = Aktuelle Anordnung anzeigen
ui-command-toggle-focus-follows-mouse = „Fenster unter dem Zeiger aktivieren“ umschalten
ui-command-toggle-tiling = Organisation umschalten
ui-command-enable-tiling = Organisation aktivieren
ui-command-disable-tiling = Organisation deaktivieren
ui-command-select-layout = Anordnung { $layout } auswählen
ui-command-select-tall-layout = Hauptbereich links verwenden
ui-command-select-wide-layout = Hauptbereich oben verwenden
ui-command-select-maximized-layout = Maximiert verwenden
ui-command-select-column-layout = Spalten verwenden
ui-command-relaunch = Tessera neu starten

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = Allgemein
ui-nav-label-organization = Organisation
ui-nav-label-input = Eingabe
ui-nav-search-placeholder = Suchen
ui-nav-search-label = Einstellungen durchsuchen
ui-nav-sections-label = Abschnitte
ui-nav-section-label = Abschnitt
ui-nav-back = Zurück
ui-nav-search-shortcut = Strg K
ui-toast-undo = Rückgängig
ui-nav-search-no-results = Nichts gefunden.
ui-nav-search-no-results-hint = Versuchen Sie ein anderes Wort oder sehen Sie unter Info und Diagnose nach, was dieses System erlaubt.
ui-nav-search-nothing-found = Nichts gefunden. Versuchen Sie ein anderes Wort oder sehen Sie unter Info und Diagnose nach, was dieses System erlaubt.
ui-nav-search-clear = Suche löschen
ui-nav-result-in-section = In { $section }
ui-nav-search-result-count = { $count ->
    [one] 1 Ergebnis
   *[other] { $count } Ergebnisse
}
ui-footer-autosave-notice = Gültige Änderungen werden automatisch gespeichert
# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = Ihr Anordnungsdurchlauf und wo jede Anordnung verwendet wird.
ui-header-desc-shortcuts = Jeder Tessera-Befehl kann ein Tastenkürzel haben. Suchen Sie nach Aktion oder Taste. Die Aufnahme erfolgt direkt in der Zeile.
ui-header-desc-mouse = Jede Option sagt, was passiert. Für jede Geste gibt es eine Entsprechung auf der Tastatur.

# Where an adjustment ends up
ui-destination-saved = Gespeichert
ui-destination-session = Diese Sitzung
ui-destination-unavailable = Nicht verfügbar
ui-destination-saved-hint = Diese Änderung wird in die Konfigurationsdatei geschrieben und bleibt nach einem Neustart erhalten.
ui-destination-session-hint = Diese Änderung gilt nur für die laufende Sitzung und wird beim nächsten Start vergessen.
ui-destination-unavailable-hint = Diese Option kann noch nicht geändert werden und bleibt daher unverändert.

# macOS-Bedienungshilfen-Berechtigung
ui-permissions-title = Berechtigungen
ui-permission-accessibility-title = Bedienungshilfen
ui-permission-accessibility-purpose = Tessera benötigt Zugriff auf die Bedienungshilfen, um Fenster anderer Apps zu verschieben und in der Größe zu ändern. Ohne ihn wird kein Fenster angetastet.
ui-permission-status = Zustand: { $state }
ui-permission-state-granted = Erteilt
ui-permission-state-denied = Nicht erteilt
ui-permission-state-revoked = Widerrufen
ui-permission-state-unknown = Unbekannt
ui-permission-granted = Berechtigung erteilt
ui-permission-granted-tiling-on = Tessera ordnet Ihre Fenster an.
ui-permission-granted-tiling-off = Die Fensteranordnung ist ausgeschaltet. Zum Einschalten verwenden Sie den Schalter in der Titelleiste.
ui-permission-revoked-hint = Der Zugriff wurde in den Systemeinstellungen entzogen. Die Fensterverwaltung pausiert, bis er erneut erteilt wird.
ui-permission-denied-hint = Wenn Sie Tessera bereits erlaubt haben und der Zugriff weiterhin nicht erteilt ist, entfernen Sie Tessera unter Datenschutz & Sicherheit > Bedienungshilfen und fügen Sie es erneut hinzu.
ui-permission-denied-hint-override = Wenn Sie Tessera bereits erlaubt haben und der Zugriff weiterhin nicht erteilt ist, entfernen Sie Tessera unter Datenschutz & Sicherheit > Umgehen von Schutzfunktionen für System und Apps und fügen Sie es erneut hinzu.
ui-permission-request = Zugriff anfordern
ui-permission-open-settings = Systemeinstellungen öffnen
ui-permission-benefit-arrange = Verschiebt Fenster und ändert ihre Größe nach Ihren Anordnungen
ui-permission-benefit-no-recording = Zeichnet nie Ihren Bildschirm auf
ui-permission-benefit-local = Fensterinformationen bleiben auf Ihrem Mac

# Section groups and states
ui-section-mouse-focus = Fokus und Mauszeiger
ui-section-mouse-movement = Ziehen
ui-section-destination-group = { $title } – { $destination }
ui-section-general-monitors = Bildschirme
ui-section-application-notifications = Hinweise
ui-section-application-language-look = Sprache und Darstellung
ui-section-application-startup-tray = Start und Systembereich
ui-section-spacing-between-windows = Zwischen Fenstern
ui-section-spacing-screen-edges = Bildschirmränder
ui-section-spacing-usable-area = Nutzbarer Bereich
ui-section-spacing-title-bars = Titelleisten
ui-fold-more-options = Weitere Optionen
ui-fold-spacing-more-summary = Intelligenter Abstand, eingebauter Bildschirm
ui-spacing-preview-description = Illustrative Vorschau der Abstände
ui-spacing-preview-alt = Vorschau: { $layout } mit { $gap } { $unit } Abstand zwischen den Fenstern und { $edge } { $unit } Randabstand
ui-hint-window-margin-stored = Gespeichert mit { $px } { $unit }. Gilt wieder, sobald die Ränder eingeschaltet werden.
ui-debug-report-settings = Einstellungen
ui-section-debug-summary = Sitzung
ui-section-debug-details = Bericht
ui-section-layouts-cycle = Ihr Zyklus
ui-section-layouts-initial = Beim Start
ui-section-layouts-new-windows = Neue Fenster und Anpassungen
ui-section-layouts-capacity = Wenn Fenster nicht passen
ui-section-layouts-monitors = Bildschirme
ui-section-layouts-custom = Eigene Anordnungen
ui-layouts-fold-new-windows = wo sie sich öffnen und Schrittweite der Tastenkürzel
ui-layouts-fold-capacity = Grenzen und was zu tun ist
ui-layouts-fold-custom = Skriptordner
ui-label-initial-layout = Anfangsanordnung
ui-tooltip-initial-layout = Wird verwendet, wenn keine Anordnung gespeichert ist.
ui-layouts-in-use = In Benutzung
ui-layouts-cycle-order = Reihenfolge von { $keys }
ui-layouts-add-row = + Anordnung hinzufügen…
ui-section-layouts-available = Verfügbare Anordnungen
ui-layout-in-cycle = Bereits in der Anordnungsabfolge
ui-layout-mark-default = Standard
ui-layout-preview-description = Eine schematische Darstellung der Anordnung, nicht die angewandte Fenstergeometrie.
ui-section-layouts-preview = Vorschau
ui-layouts-in-use-in = In Benutzung auf { $areas }
ui-layout-tall-description = Hauptfenster links, die übrigen rechts übereinander gestapelt.
ui-layout-tall-right-description = Hauptfenster rechts, die übrigen links übereinander gestapelt.
ui-layout-wide-description = Hauptfenster oben, die übrigen in einer Reihe darunter.
ui-layout-two-pane-description = Zwei Fenster nebeneinander. Die übrigen bleiben hinter dem zweiten.
ui-layout-two-pane-right-description = Hauptfenster rechts, alle übrigen teilen sich die linke Seite.
ui-layout-three-column-left-description = Hauptfenster in der linken Spalte, die übrigen auf zwei Spalten verteilt.
ui-layout-middle-wide-description = Hauptfenster in der Mitte, die übrigen in Spalten auf beiden Seiten.
ui-layout-three-column-right-description = Hauptfenster in der rechten Spalte, die übrigen auf zwei Spalten verteilt.
ui-layout-four-column-left-description = Vier Spalten, das Hauptfenster in der zweiten.
ui-layout-four-column-right-description = Vier Spalten, das Hauptfenster in der dritten.
ui-layout-maximized-description = Jeweils ein Fenster füllt den ganzen Bildschirm.
ui-layout-column-description = Fenster nebeneinander; der Hauptbereich bestimmt die Breite der ersten.
ui-layout-row-description = Fenster übereinander; der Hauptbereich bestimmt die Höhe der ersten.
ui-layout-floating-description = Tessera positioniert die Fenster in dieser Anordnung nicht.
ui-layout-widescreen-tall-description = Hauptfenster als Spalten in voller Höhe links, die übrigen rechts gestapelt.
ui-layout-widescreen-tall-right-description = Hauptfenster als Spalten in voller Höhe rechts, die übrigen links gestapelt.
ui-layout-bsp-description = Jedes neue Fenster teilt den Platz des vorherigen Fensters in zwei Hälften.
ui-layout-grid-description = Jedes Fenster erhält einen gleich großen Anteil des Bildschirms.
ui-layout-centered-description = Ein einzelnes Fenster steht mittig; bei mehreren liegt das Hauptfenster in der Mitte.
ui-layout-adaptive-columns-description = Die Spaltenzahl folgt der physischen Breite des Bildschirms.
ui-section-empty-shortcuts = Für diesen Befehl ist kein Tastenkürzel definiert.

# Diagnostics
ui-debug-refresh = Diagnose aktualisieren
ui-debug-refreshed = Die Momentaufnahme wurde aktualisiert.
ui-debug-copy-confirmed = Der Bericht wurde in die Zwischenablage kopiert.
ui-debug-privacy-warning = Dieser Bericht beschreibt die laufende Sitzung: Versionen, Umgebung, Sitzungsstatus, Fensterklassen und Geometrie. Er enthält nie Fenstertitel oder absolute Pfade.
ui-debug-snapshot-missing = Diese Sitzung hat noch keine Momentaufnahme bereitgestellt.
ui-debug-snapshot-collected = Die Momentaufnahme wurde aus der laufenden Sitzung erfasst.
ui-debug-snapshot-failed = Die Momentaufnahme konnte nicht erfasst werden. Die folgenden Details beschreiben stattdessen die Oberfläche.
ui-section-debug-problems = Probleme
ui-section-debug-recovery = Wiederherstellung
ui-section-debug-advanced = Erweitertes Protokoll
ui-debug-recovery-relaunch-keeps = Behält Ihre Einstellungen und gespeicherten Anordnungen bei. Die Fenster kehren an ihre Plätze zurück und Tessera ordnet sie neu an.
ui-debug-recovery-reset-layouts-keeps = Setzt die Anordnungen auf die Werte der Konfigurationsdatei zurück und ordnet die Fenster neu an. Ihre Einstellungen und die Datei bleiben unverändert.
ui-reset-layouts-confirm-title = Anordnungen wiederherstellen?
ui-reset-layouts-confirm-body = Der Zyklus und die Anordnungen der Arbeitsflächen kehren zu dem zurück, was die Konfigurationsdatei festlegt. Regeln und andere Einstellungen bleiben unverändert.
ui-reset-layouts-confirm = Wiederherstellen
ui-reset-layouts-cancel = Abbrechen
ui-reset-layouts-done = Anordnungen wiederhergestellt. Regeln und andere Einstellungen wurden beibehalten.
ui-debug-session-windows = Fenster in dieser Sitzung: { $count }
ui-debug-session-row-layout = Anordnung
ui-debug-session-row-windows = Organisierte Fenster
ui-button-debug-open-shortcuts = In Tastenkürzeln ansehen
ui-debug-conflicts-count = { $count ->
    [one] { $count } Tastenkürzel-Konflikt
   *[other] { $count } Tastenkürzel-Konflikte
}
ui-debug-divergence-frame-mismatch = Fenster { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } befindet sich bei { $observed } statt bei { $requested }. { $exhausted ->
        [true] Tessera hat nach { $attempts ->
            [one] { $attempts } Versuch
           *[other] { $attempts } Versuchen
        } aufgegeben.
       *[other] Versuch { $attempts }.
    }
ui-debug-divergence-still-mapped = Fenster { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } ist noch auf dem Bildschirm, obwohl Tessera es minimiert hat. { $exhausted ->
        [true] Tessera hat nach { $attempts ->
            [one] { $attempts } Versuch
           *[other] { $attempts } Versuchen
        } aufgegeben.
       *[other] Versuch { $attempts }.
    }
ui-debug-divergence-wrong-workspace = Fenster { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } befindet sich auf { $observed } statt auf { $expected }. { $exhausted ->
        [true] Tessera hat nach { $attempts ->
            [one] { $attempts } Versuch
           *[other] { $attempts } Versuchen
        } aufgegeben.
       *[other] Versuch { $attempts }.
    }
ui-debug-divergence-missing = Fenster { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } hat einen ausstehenden Auftrag, ist aber nicht mehr in der Fensterliste.
ui-debug-observation-stage-snapshot = Lesen der Fensterliste fehlgeschlagen: { $detail }
ui-debug-observation-stage-event-drain = Lesen der Ereignisse der Fensterverwaltung fehlgeschlagen: { $detail }
ui-debug-observation-stage-workspace-data = Lesen der Arbeitsflächen fehlgeschlagen: { $detail }
ui-debug-observation-stage-active-window = Lesen des aktiven Fensters fehlgeschlagen: { $detail }
ui-debug-observation-stage-lock-modifier-masks = Lesen der Feststell-Modifikatoren (Feststelltaste, Num-Taste) fehlgeschlagen: { $detail }
ui-debug-observation-stage-window-metadata = Lesen von Klasse und Typ eines Fensters fehlgeschlagen: { $detail }
ui-debug-observation-stage-work-area = Lesen des Arbeitsbereichs eines Bildschirms fehlgeschlagen: { $detail }
ui-debug-observation-stage-settle = Lesen der Antwort auf eine Geometrieanforderung fehlgeschlagen: { $detail }
ui-debug-observation-stage-integration = Die Integration des Fenstermanagers ist nicht erreichbar, die Organisation ist ausgesetzt, bis sie wieder antwortet: { $detail }
ui-debug-observation-stage-window-list = Tessera hat Zugriff auf die Bedienungshilfen, konnte aber die Fenster keiner anderen App lesen. Entfernen Sie Tessera unter Systemeinstellungen > Datenschutz & Sicherheit > Bedienungshilfen, öffnen Sie Tessera erneut und erteilen Sie den Zugriff noch einmal.
ui-debug-observation-stage-window-list-override = Tessera hat Zugriff auf die Bedienungshilfen, konnte aber die Fenster keiner anderen App lesen. Entfernen Sie Tessera unter Systemeinstellungen > Datenschutz & Sicherheit > Umgehen von Schutzfunktionen für System und Apps, öffnen Sie Tessera erneut und erteilen Sie den Zugriff noch einmal.
ui-debug-observation-stage-window-read = Tessera kann ein Fenster nicht lesen, das weiter fehlschlägt ({ $detail }). Es wartet nicht mehr darauf und verwendet nun die zuletzt bekannte Position und Größe des Fensters. Das Fenster zu schließen und neu zu öffnen hilft meist.
ui-debug-operation-absent = Die Fensterorganisation ist deaktiviert. Die Fähigkeit „{ $operation }“ ist in dieser Sitzung nicht verfügbar.
ui-operation-window-enumerate = Fenster auflisten
ui-operation-window-observe = Fenster beobachten
ui-operation-window-geometry-read = Fenstergeometrie lesen
ui-operation-window-move = Fenster verschieben
ui-operation-window-resize = Fenstergröße ändern
ui-operation-window-focus-read = Fokusfenster lesen
ui-operation-output-enumerate = Bildschirme auflisten
ui-operation-output-geometry-read = Bildschirmgeometrie lesen
ui-operation-output-observe = Bildschirme beobachten
ui-debug-config-preferences-undecodable = Die gespeicherten Einstellungen ließen sich nicht lesen, daher werden die Standardwerte angezeigt. Die gespeicherten Werte bleiben erhalten.
ui-debug-config-bindings-undecodable = Die gespeicherten Tastenkürzel ließen sich nicht lesen, daher wird keines angezeigt. Die gespeicherten Werte bleiben erhalten.
ui-debug-workspace-index-out-of-range = Eine gespeicherte Anordnung nennt den Arbeitsflächenindex { $index }, den dieser Desktop nicht hat. Sie wird ignoriert.
ui-debug-workspace-assignment-out-of-range = Fenster { $window } ist dem Arbeitsflächenindex { $index } zugewiesen, den dieser Desktop nicht hat.
ui-debug-workspace-assignment-without-workspaces = Fenster { $window } ist einer Arbeitsfläche zugewiesen, aber sein Bildschirm zeigt auf jeder Arbeitsfläche dieselben Fenster.
ui-debug-rule-monitor-unavailable = Die Regel konnte Fenster { $window } nicht auf seinen Bildschirm verschieben.
ui-debug-rule-workspace-unavailable = Die Regel konnte Fenster { $window } nicht auf seine Arbeitsfläche verschieben.
ui-debug-rule-monitor-ambiguous = Mehrere verbundene Bildschirme passen zur Regel für Fenster { $window }.

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = abstand abstände fensterabstand
ui-search-synonym-panels = leiste panel dock überlappt verdeckt
ui-search-synonym-margins = ränder rand
ui-search-synonym-monitors = monitore monitor bildschirme bildschirm ausgang ausgänge
ui-search-synonym-layouts = anordnungen anordnung layouts layout
ui-search-synonym-shortcuts = tastenkürzel tastenkombination tastenkombinationen
ui-search-synonym-floating = schwebend
ui-search-synonym-mouse = maus
ui-search-synonym-debug = fehlersuche debug
ui-search-synonym-padding = abstand abstände
ui-search-synonym-padding-sides = oben rechts unten links bildschirm abstand Bildschirmrand-Abstand
ui-search-synonym-cycle = durchschalten durchlauf
ui-search-synonym-language = sprache gebietsschema übersetzung
ui-search-synonym-notifications = benachrichtigungen benachrichtigung hud bildschirmanzeige
ui-search-synonym-overflow = überlauf verhalten überschuss
ui-search-synonym-overflow-warning = überlauf warnung hinweis meldung
ui-search-synonym-tiling = Kacheln Kachelung Mosaik
ui-search-synonym-main-area = hauptbereich hauptbereiche hauptspalte master
ui-search-synonym-workspaces = arbeitsbereich arbeitsfläche arbeitsplätze workspace

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = Fenster zwischen Arbeitsflächen verschieben
ui-search-entry-move-between-monitors = Fenster zwischen Bildschirmen verschieben
ui-search-entry-follow-to-area = Zur Ziel-Arbeitsfläche mitgehen
ui-search-entry-layouts-cycle = Anordnungszyklus
ui-search-entry-test-rule = Regel mit einem offenen Fenster testen
ui-search-entry-area-rules-order = Reihenfolge der Arbeitsflächenregeln
ui-search-entry-window-margins = Ränder zwischen Fenstern
ui-search-entry-reserved-area = Von Panels reservierter Bereich
ui-search-entry-swap-on-drag = Positionen beim Ziehen tauschen
ui-search-entry-tray-icon = Symbol im Systembereich
ui-search-entry-notices = Hinweise und Bildschirmanzeige
ui-search-entry-notice-duration = Anzeigedauer des Bildschirmhinweises
ui-search-entry-version-environment = Version und Umgebung
ui-search-entry-restore-layouts = Anordnungen wiederherstellen

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = Auf anderen Bildschirm verschieben
ui-overflow-policy-float = Schweben lassen
ui-overflow-policy-shrink-neighbors = Nachbarn verkleinern
ui-overflow-policy-minimize = Minimieren
ui-overflow-policy-label = Beim Überschreiten des Limits
ui-overflow-hud-warning-label = Warnen, wenn das Limit erreicht ist
ui-overflow-policy-help = Was mit überzähligen Fenstern geschieht.
ui-overflow-hud-warning-help = Zeigt beim Anwenden einen Hinweis.
hud-overflow-applied = Fensterlimit erreicht: { $policy } auf { $window } angewendet
hud-size-limit-floated = Fenster { $window } passt nicht in seine Größenlimits und schwebt jetzt
hud-windows-do-not-fit = Die Fenster auf Bildschirm { $output } passen nicht
hud-minimum-size-does-not-fit = Die Mindestfenstergröße aus den Einstellungen passt nicht auf Bildschirm { $output }
hud-resize-clamped = Fenster { $window } hat sein Größenlimit erreicht
hud-reorganized = { $count } Fenster am Platz
hud-reorganized-nothing = Die Fenster sind bereits am Platz
hud-reorganized-returned = Zurück in der Anordnung: { $windows }
hud-reorganized-waiting = Kein Platz in der Anordnung: { $windows }
hud-reorganized-blocked = Bildschirm { $output } nicht angeordnet: { $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = Es wurden keine geöffneten Fenster gefunden.
ui-window-picker-unsupported = Dieses Fenstersystem kann die geöffneten Fenster nicht auflisten. Geben Sie die Anwendung (Klasse, Bundle-ID oder Name) von Hand ein.
ui-window-picker-failed = Die geöffneten Fenster konnten nicht gelesen werden. { $detail }
ui-window-list-error-window-gone = Ein Fenster wurde beim Lesen geschlossen. Versuchen Sie es erneut.
ui-window-list-error-protocol = Das Fenstersystem hat die Anforderung { $operation } nicht beantwortet: { $detail }
ui-window-list-error-malformed = Ein Fenster hat eine ungültige Eigenschaft { $property } veröffentlicht: { $detail }
ui-window-list-error-other = Das Fenstersystem hat einen Fehler gemeldet: { $detail }
ui-window-picker-no-title = (kein Titel angezeigt)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = Fenster anklicken
ui-tooltip-pick-by-click = Klicken Sie auf ein beliebiges Fenster, um dessen Anwendungsklasse einzutragen. Esc bricht ab. Nach { $seconds ->
        [one] { $seconds } Sekunde
       *[other] { $seconds } Sekunden
    } wird die Auswahl abgebrochen.
ui-click-pick-waiting = Klicken Sie auf das auszuwählende Fenster… Esc bricht ab.
ui-click-pick-cancelled = Es wurde kein Fenster ausgewählt.
ui-click-pick-failed = Das Fenster konnte nicht ausgewählt werden. { $detail }
ui-click-pick-unnamed = Das Fenster nennt seine Anwendung nicht.
ui-click-pick-picked = Fenster per Klick gewählt: { $app }. Mit Esc hätten Sie die Auswahl abgebrochen.

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = Tastenkürzel-Konflikt: { $chord } ist bereits { $command } zugewiesen
log-warning-events-session-invalidated = die Sitzung wurde ungültig. Die Organisation ist ausgesetzt, bis eine validierte Momentaufnahme eintrifft
log-warning-effects-dropped-session-resync = Die Fenster werden gerade nicht angeordnet: Tessera wartet darauf, sie nach einer Änderung der Sitzung erneut zu lesen. Die Organisation wird automatisch fortgesetzt.
log-warning-events-permission-revoked = die Bedienungshilfen-Berechtigung wurde entzogen. Die Fensterverwaltung pausiert, bis sie erneut erteilt wird
log-info-events-permission-granted = die Bedienungshilfen-Berechtigung wurde erteilt. Die Fensterverwaltung wird fortgesetzt
log-warning-events-backend-reopen-failed = das Fensterverwaltungs-Backend konnte nach der Berechtigungsänderung nicht neu geöffnet werden
log-info-backend-experimental = Dieses Fensterverwaltungs-Backend ist experimentell und noch nicht unterstützt
log-warning-shortcut-collision-duplicate = Tastenkürzel-Konflikt: { $chord } ist mehr als einer Tessera-Aktion zugewiesen
log-warning-shortcut-collision-grabbed = Tastenkürzel-Konflikt: { $chord } wird bereits von einer anderen Anwendung verwendet
log-warning-shortcut-collision-system = Tastenkürzel-Konflikt: { $chord } ist für ein Systemkürzel reserviert
log-warning-shortcut-collision-unresolved = Tastenkürzel-Konflikt: { $chord } kann nicht registriert werden: { $reason }
log-warning-shortcut-unresolved-unmapped = die Taste hat kein bekanntes Keysym
log-warning-shortcut-unresolved-absent = die Taste fehlt in der aktuellen Tastaturbelegung
log-warning-shortcut-unresolved-unmodified = die Taste gibt Text ein und hat weder Strg, Alt noch Super (unter GNOME nicht unterstützt)

ui-label-per-workspace-layouts = Pro Arbeitsfläche eine Anordnung merken
ui-label-workspace-assignments = Zuweisung von Fenstern zu Arbeitsflächen
ui-label-assignment-id = Anwendung

ui-help-workspace-layouts = Jede Arbeitsfläche behält ihre eigene Auswahl.
ui-disabled-per-workspace-layouts = Aktivieren Sie „{ ui-label-per-workspace-layouts }“, um eine Anordnung für diese Arbeitsfläche zu wählen.
error-ui-provider-no-display = keine Anzeige: DISPLAY und WAYLAND_DISPLAY sind nicht gesetzt
error-ui-provider-winui-runtime-files-missing = die WinUI-3-Laufzeitdateien fehlen neben der ausführbaren Datei
error-ui-provider-winui-framework-not-installed = die WinUI-3-Laufzeit ist nicht installiert
error-ui-provider-not-compiled = der Anbieter dieser Plattform ist in diesem Build nicht einkompiliert
error-ui-provider-iced-renderers-failed = weder der GPU- noch der Software-Renderer konnte gestartet werden
error-ui-provider-adwaita-cannot-load = { $path } kann nicht geladen werden: { $error }
error-ui-provider-adwaita-no-version = { $path } hat keine Version: { $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } ist älter als das Minimum { $minimum }
error-ui-provider-adwaita-lacks = libadwaita { $version } fehlt { $name }
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } liegt nicht in den Systembibliotheksverzeichnissen, die ein privilegierter Prozess allein durchsucht
error-ui-provider-adwaita-unsafe = der Ort der libadwaita { $path } wurde nicht geöffnet, weil { $fault ->
    [writable] er für die Gruppe oder für alle beschreibbar ist
    [owner] er einem anderen Benutzer gehört
   *[kind] er nicht von der erforderlichen Art ist
}
error-ui-provider-plugin-missing = das Oberflächen-Plugin { $path } ist nicht installiert
error-ui-provider-plugin-cannot-load = das Oberflächen-Plugin { $path } kann nicht geladen werden: { $error }
error-ui-provider-plugin-entry-no-header = Die Einstiegsfunktion des UI-Plugins hat keinen Header zurückgegeben
error-ui-provider-plugin-entry-unaligned-header = Die Einstiegsfunktion des UI-Plugins hat einen nicht ausgerichteten Header zurückgegeben
error-ui-provider-plugin-entry-invalid-factories = Die Einstiegsfunktion des UI-Plugins hat ungültige Factorys zurückgegeben
error-ui-provider-plugin-mismatch = das Oberflächen-Plugin { $path } ist { $found }, dieser Build benötigt aber { $expected }
error-ui-provider-plugin-unsafe = der Ort des Oberflächen-Plugins { $path } wurde nicht geöffnet, weil { $fault ->
        [writable] er für die Gruppe oder für alle beschreibbar ist
        [owner] er einem anderen Benutzer gehört
       *[kind] er nicht von der erforderlichen Art ist
    }
error-ui-provider-not-desktop-toolkit = das ist nicht das Toolkit des Desktops { $desktop }
error-ui-provider-not-desktop-toolkit-unnamed = das ist nicht das Toolkit dieser Sitzung, die keinen Desktop nennt
error-ui-macos-preferences-open = das Einstellungsfenster konnte nicht geöffnet werden: { $reason }
log-ui-windows-tray-menu-build-failed = das Menü des Systembereichs konnte nicht erstellt werden: { $detail }
error-ui-macos-preferences-main-thread = das Einstellungsfenster braucht den Hauptthread
error-ui-macos-preview-main-thread = die Vorschau braucht den Hauptthread
error-ui-macos-preview-bitmap = das Vorschau-Bitmap konnte nicht angelegt werden
error-ui-macos-preview-png = das Vorschau-PNG konnte nicht kodiert werden
error-ui-macos-preview-write = das Vorschau-PNG konnte nicht geschrieben werden ({ $reason })
error-ui-adwaita-no-color-scheme = AdwStyleManager hat keine Eigenschaft color-scheme
error-ui-adwaita-no-color-scheme-value = AdwColorScheme hat keinen Wert {$nick}
error-ui-adwaita-missing-symbol = libadwaita fehlt das Symbol {$symbol}
error-ui-win32-runtime-window-create = das Laufzeitfenster konnte nicht erstellt werden
error-ui-win32-no-runtime-window = es gibt kein Laufzeitfenster, an das sich ein Weckruf senden ließe
error-ui-macos-pasteboard-refused = die Zwischenablage hat den Text abgelehnt
error-ui-macos-pasteboard-unavailable = die Zwischenablage ist nur unter macOS verfügbar
error-ui-macos-preferences-unavailable = das AppKit-Einstellungsfenster gibt es nur unter macOS
error-ui-macos-run-loop-descriptor = die Ausführungsschleife konnte den Deskriptor nicht überwachen (CFFileDescriptorCreate ist fehlgeschlagen)
error-ui-macos-run-loop-source = die Ausführungsschleife konnte den Deskriptor nicht überwachen (CFFileDescriptorCreateRunLoopSource ist fehlgeschlagen)
error-ui-macos-no-run-loop = es gibt keine aktuelle Ausführungsschleife
error-ui-macos-status-item-main-thread = das Statusleistenelement benötigt den Hauptthread
error-ui-macos-status-symbol-missing = das Bild des Menüleistensymbols `{ $name }` konnte nicht gelesen werden
error-ui-macos-status-item-no-button = das Statusleistenelement hat keine Schaltfläche
error-ui-win32-clipboard-lock = der Zwischenablageblock konnte nicht gesperrt werden
error-ui-qt-watch-refused = Qt konnte den Deskriptor nicht überwachen
error-ui-adwaita-gtk-not-initialized = GTK ist in diesem Thread nicht initialisiert
error-ui-adwaita-style-manager-null = adw_style_manager_get_default hat null zurückgegeben
log-ui-provider-adwaita-left-out = das libadwaita-Erscheinungsbild wird ausgelassen: { $reason }
log-ui-provider-portal-unavailable = das Erscheinungsbild-Portal des Desktops ist nicht verfügbar. Das GTK-Theme wird verwendet
log-warning-app-descriptor-duplicate = der Backend-Deskriptor kann nicht dupliziert werden. Stattdessen wird zyklisch abgefragt
log-warning-app-descriptor-watch = der Backend-Deskriptor kann nicht überwacht werden. Stattdessen wird zyklisch abgefragt
log-warning-app-wake-channel-duplicate = der Weckkanal kann nicht dupliziert werden. Eingaben anderer Threads warten auf den Herzschlag
log-warning-app-wake-channel-watch = der Weckkanal kann nicht überwacht werden. Eingaben anderer Threads warten auf den Herzschlag
log-warning-app-backend-retry = der Abgleich des Backends ist fehlgeschlagen. Neuer Versuch
log-warning-app-tray-unavailable = der Systembereich ist nicht verfügbar. Es geht ohne ihn weiter
log-warning-app-autostart-state-unreadable = der Autostart-Zustand konnte nicht gelesen werden
log-warning-decorations-change-failed = Änderung der Fensterdekoration fehlgeschlagen
log-warning-decorations-restore-forgotten-failed = Wiederherstellung der Fensterdekoration eines vergessenen Fensters fehlgeschlagen
log-warning-decorations-release-failed = Freigabe der Fensterdekoration fehlgeschlagen
log-warning-decorations-hold-frames-snapshot-failed = Fenstergeometrie nach Wiederherstellung der Fensterdekoration nicht gehalten
log-warning-decorations-hold-frames-reconcile-failed = Fenstergeometrie nach Wiederherstellung der Fensterdekoration nicht gehalten
log-warning-decorations-fullscreen-unfinished-at-exit = Fensterdekoration eines Vollbildfensters beim Beenden nicht abgeschlossen
log-warning-decorations-restore-failed = Fensterdekoration eines Fensters konnte nicht wiederhergestellt werden
log-warning-decorations-restore-no-frame = Kein Rahmen erschien rechtzeitig an einem Fenster. Die gespeicherten Hinweise bleiben für eine spätere Wiederherstellung
log-warning-preferences-create-dir-failed = Ordner für Anordnungen konnte nicht erstellt werden
log-warning-preferences-open-folder-failed = Ordner konnte nicht in der Dateiverwaltung geöffnet werden
log-warning-diagnostics-observation-failed = Beobachtung fehlgeschlagen
log-warning-effects-transient-tiling-failed = vorübergehender Organisationseffekt fehlgeschlagen
log-warning-events-shortcut-names-no-command = Tastenkürzel nennt keinen Befehl
log-warning-events-shortcut-reregister-failed = Neuregistrierung der Tastenkürzel fehlgeschlagen
log-warning-events-shortcut-needs-accessibility = Tastenkürzel ignoriert: Bedienungshilfen-Berechtigung fehlt (Systemeinstellungen > Datenschutz & Sicherheit > Bedienungshilfen)
log-warning-events-shortcut-needs-accessibility-override = Tastenkürzel ignoriert: Bedienungshilfen-Berechtigung fehlt (Systemeinstellungen > Datenschutz & Sicherheit > Umgehen von Schutzfunktionen für System und Apps)
log-warning-events-mouse-swap-failed = Tauschen per Maus fehlgeschlagen
log-warning-events-mouse-resize-failed = Größenänderung per Maus fehlgeschlagen
log-debug-events-ignored-stale-shortcut-event = veraltetes Tastenkürzel-Ereignis ignoriert
log-debug-events-ignored-stale-geometry-outcome = veraltetes Geometrieergebnis ignoriert
log-debug-events-ignored-focus-for-vanished-window = Fokus für verschwundenes Fenster ignoriert
log-debug-events-pointer-resize-received = Zeigeränderung der Größe empfangen
log-debug-events-pointer-resize-ignored = Größenänderung per Zeiger ignoriert: eine spätere Änderung des Fensters ist im Stapel
log-debug-events-pointer-resize-applied = Größenänderung per Zeiger auf die Teilungen angewendet
log-debug-events-pointer-resize-ratio = Größenänderung per Zeiger empfiehlt ein Hauptbereichsverhältnis
log-debug-events-pointer-resize-kept = kein Verhältnis ergibt den geänderten Rahmen, Layout beibehalten
log-debug-hud-pointer-unreadable = die Zeigerposition konnte nicht gelesen werden, daher wählt der Bildschirmhinweis seinen Bildschirm ohne sie
log-debug-overflow-learned-window-minimum-size = Mindestgröße des Fensters ermittelt
log-debug-overflow-learned-window-size-ceiling = Obergrenze der Fenstergröße ermittelt
log-debug-overflow-dropped-window-size-ceiling = ermittelte Obergrenze der Fenstergröße verworfen
log-warning-overflow-ignored-move = Überlauf-Verschiebung ignoriert
log-warning-pick-cancel-failed = die Auswahl per Klick konnte nicht abgebrochen werden
log-warning-kwin-origin-uid-unreadable = die KWin-Herkunftsprüfung kann die UID dieses Prozesses nicht lesen, daher bleibt die KWin-Integration nicht verfügbar
log-warning-shortcuts-action-unsupported = unbekannte Aktion für das Tastenkürzel
log-warning-startup-no-wake-channel = kein Weckkanal. Systembereich und Signale warten auf den nächsten Takt
log-warning-hud-placement-unsupported = der Bildschirmhinweis kann in dieser Sitzung nicht positioniert werden. Er erscheint dort, wo der Compositor ihn platziert
log-warning-hud-above-unsupported = diese Sitzung kann den Bildschirmhinweis nicht über anderen Fenstern halten. Er wird wie jedes andere Fenster gestapelt
log-warning-startup-first-layout-pass-failed = der erste Anordnungsdurchlauf ist fehlgeschlagen. Die Bereitschaft wartet auf einen späteren Versuch
log-warning-kwin-hello-unverified = ein Hello des KWin-Skripts von { $peer } wurde abgelehnt: der Aufrufer ist nicht als KWin nachgewiesen: { $detail }
log-warning-kwin-hello-incompatible = ein Hello des KWin-Skripts von { $peer } wurde abgelehnt: inkompatible Gegenstelle: { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = Befehlszeile ausgewertet
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = Korrektur für verschwundenes Fenster übersprungen
log-debug-effects-divergence = Beobachtete Diskrepanz bei der Schlichtung
log-debug-effects-correction-sent = Korrektur an Fenstermanager gesendet
log-debug-effects-give-up = Schlichtung hat die Fensterreihenfolge aufgegeben
log-debug-effects-pending-confirmation = Rahmenanweisung zugestellt, Bestätigung steht aus
log-debug-effects-clamp-explained = Vom Fenstermanager begrenzter Rahmen erklärt
log-debug-effects-settle-outcome = Geometrieanforderung vom Fenstermanager abgeschlossen
log-debug-effects-relayout = Ausstehende Neuanordnung, alle Bildschirme werden neu angeordnet
log-debug-effects-output-plan = Rahmenplan für den Bildschirm
log-debug-feedback-relayout-rate = Ursachen für Neuanordnung in der letzten Sekunde
log-debug-feedback-output-change = Fenster wechselte den Bildschirm, während sein Rahmenauftrag unerfüllt ist
log-debug-feedback-short-lived = organisiertes Fenster kurz nach der Aufnahme verschwunden
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = Geometrieanforderung lieferte keine verwendbare Beobachtung
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = Identitätsraum der Kernbildschirme erschöpft
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = die Tastenkürzel-Konfiguration nennt eine nicht definierte Modifikatorgruppe { $modifier }
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = die Tastenkürzel-Konfiguration verwendet eine unbekannte Modifikatortaste { $modifier }
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = das Tastenkürzel { $operation } wartet auf Bestätigung ({ $id })
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = das Tastenkürzel { $operation } wurde abgelehnt ({ $reason })
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = das Tastenkürzel { $operation } wird nicht unterstützt ({ $reason })
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = das Tastenkürzel { $operation } wurde nur teilweise angewendet ({ $detail })
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = ungültiger oder nicht unterstützter Tastenkürzel-Beschleuniger
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = keine unbenutzte Modifikatorgruppe kann dieses Tastenkürzel darstellen, ohne andere Zuweisungen zu ändern
error-config-shortcut-update-failed = Aktualisierung des Tastenkürzels fehlgeschlagen: { $registration }. Zurücksetzen der Konfiguration: { $config }. Zurücksetzen des aktiven Tastenkürzels: { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = Dieser Fenstermanager kann keine Tastenkürzel registrieren, daher wurde das Tastenkürzel nicht gespeichert.
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = Zurücksetzen erfolgreich
# An observation record naming the output whose geometry failed.
error-observation-output-failed = Bildschirm { $id }: { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = Fenster { $id }: { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = das Backend liefert keine Fenster-Metadaten, daher können Fensterregeln und Arbeitsflächen-Zuweisungen nicht greifen
# A folder path does not name an existing directory.
error-ui-folder-not-directory = kein Verzeichnis
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = Zustellung als fehlgeschlagen gemeldet
error-app-ui-no-provider-available = kein Anbieter für die Benutzeroberfläche kann diese Sitzung bedienen
error-ui-winui-run = die WinUI-3-Schnittstelle konnte nicht gestartet werden ({ $reason })
error-ui-winui-callback-panicked = ein WinUI-3-Rückruf ist unerwartet fehlgeschlagen ({ $reason })
error-ui-win32-hud-open = das HUD-Fenster konnte nicht geöffnet werden ({ $reason })
error-ui-qt-preferences-open = das Einstellungsfenster konnte nicht geöffnet werden ({ $reason })
error-ui-qt-hud-open = das HUD-Fenster konnte nicht geöffnet werden ({ $reason })
error-ui-qt-qml-engine-not-running = die QML-Engine läuft nicht

# About section
ui-tab-about-diagnostics = Info und Diagnose
ui-header-desc-about = Version, was dieses System erlaubt und was zu tun ist, wenn etwas nicht funktioniert.
ui-search-synonym-about = info version lizenz über
ui-search-synonym-environment = umgebung desktop wayland x11 compositor
ui-tab-spacing = Abstände
ui-header-desc-spacing = Abstände zwischen Fenstern, Bildschirmränder und Titelleisten.
ui-header-desc-spacing-no-title-bars = Abstände zwischen Fenstern und Bildschirmränder.
ui-search-synonym-appearance = erscheinungsbild aussehen stil design oberfläche
ui-label-ui-style = Stil der Einstellungen
ui-tooltip-ui-style = Der in diesem Fenster verwendete Satz an Bedienelementen.
ui-style-next-start = Wird beim nächsten Start von Tessera wirksam.
ui-ui-style-auto = Automatisch (das Beste für diesen Desktop)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = Version
ui-label-about-license = Lizenz
ui-label-about-interface = Oberfläche
ui-label-about-session = Umgebung
ui-label-about-window-manager = Fenstermanager
ui-label-about-language = Sprache
ui-section-about-system = Dieses System
ui-button-about-view-license = Lizenz anzeigen
ui-button-about-third-party-licenses = Drittanbieter-Lizenzen
ui-button-about-copy = Version und Umgebung kopieren
ui-about-copy-confirmed = Version und Umgebung wurden in die Zwischenablage kopiert.
ui-about-unknown = Nicht gemeldet
ui-about-gnome-shell-extension = GNOME Shell (Tessera-Erweiterung)
ui-about-kwin-script = KWin (Tessera-Skript)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — Bericht
ui-report-interface = Oberfläche: { $value }
ui-report-session = Sitzung: { $value }
ui-report-tiling-on = Fensterorganisation: aktiv
ui-report-tiling-off = Fensterorganisation: deaktiviert
ui-report-monitors = Bildschirme: { $count }
ui-report-windows = Fenster: { $count }
ui-report-rules = Regeln: { $count }
ui-report-cycle = Zyklus: { $layouts }
ui-report-capability-available = { $capability }: verfügbar
ui-report-capability-unavailable = { $capability }: nicht verfügbar
ui-report-capability-workspaces = Arbeitsflächen (auflisten und verschieben)
ui-report-capability-click-picker = Fenster mit einem Klick wählen
ui-report-capability-tray = Symbol im Systembereich
ui-report-capability-agents = Brücke für KI-Agenten
ui-report-privacy = Keine Fenstertitel und keine Pfade.
error-mcp-listen-failed = der MCP-Listener konnte nicht gestartet werden
ui-preferences-mcp-enabled = Verbindungen von Agenten erlauben
ui-preferences-mcp-off-hint = Tessera öffnet keine Verbindung für Agenten.
ui-preferences-mcp-mode = Was Agenten tun dürfen
ui-preferences-mcp-mode-read-only = Nur lesen
ui-preferences-mcp-mode-control = Steuerung
ui-preferences-mcp-tools-title = Freigegebene Werkzeuge
ui-preferences-mcp-tools-read = Lesen
ui-preferences-mcp-tools-control = Steuerung
ui-preferences-mcp-tools-count = { $chosen } von { $total } Werkzeugen freigegeben
error-ui-preferences-mcp-tools-empty = Lassen Sie mindestens ein Werkzeug ausgewählt. Um alles abzuschalten, nutzen Sie den Schalter oben.
error-mcp-socket-unsafe = der Ordner des MCP-Sockets ist für andere Benutzer offen, daher wurde der MCP-Server nicht gestartet
ui-preferences-mcp-status-on = Verbindungen werden angenommen
ui-preferences-mcp-status-off = Ausgeschaltet
ui-preferences-mcp-status-read-only = Modus „Nur lesen“: Der Agent sieht nur die Fenster.
ui-preferences-mcp-status-control = Modus „Steuerung“: Der Agent kann Fenster verschieben, fokussieren und schweben lassen.
ui-preferences-mcp-status-running = Der MCP-Server läuft
ui-preferences-mcp-status-failed = Der MCP-Server konnte nicht gestartet werden
ui-preferences-mcp-status-unsupported = Der MCP-Server ist nur unter Linux, macOS und Windows verfügbar
ui-preferences-mcp-status-not-in-build = Der MCP-Server ist in diesem Build nicht enthalten; er gehört zu Tessera Pro
error-config-invalid-output-layout = die Anordnungen je Bildschirm sind fehlerhaft und wurden nicht angewendet
error-app-layout-malformed = die Anordnung wurde nicht gespeichert, da die Konfiguration einen fehlerhaften Wert enthält
error-config-rule-selector-unsupported = der Regelselektor { $field } wird vom Backend { $backend } nie befüllt, daher trifft die Regel auf kein Fenster zu

# Regelseite
ui-tab-rules = Regeln
ui-header-desc-rules = Was mit Fenstern geschieht, die sich öffnen. Es bewegt sich nichts, solange Sie es nicht anstoßen.
ui-search-synonym-rules = regel regeln zuweisung
ui-label-rules-list = Fensterregeln
ui-rules-mode-tile-unlisted = Anordnen
ui-rules-mode-tile-unlisted-hint = Sie werden angeordnet, bis auf die Ausnahmen.
ui-rules-mode-float-unlisted = Schwebend lassen
ui-rules-mode-float-unlisted-hint = Sie bleiben frei, bis auf die Ausnahmen.
ui-rules-condition-app = alle Fenster
ui-rules-condition-title-contains = Titel enthält „{ $title }“
ui-rules-condition-title-exact = Titel ist „{ $title }“
ui-rules-condition-regex = Titel passt auf { $pattern }
ui-rules-effect-float = Schwebend lassen
ui-rules-effect-workspace = Öffnen auf { $workspace }
ui-rules-effect-both = Schwebt auf { $workspace }
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = Rückgängig
ui-rules-removed = Regel entfernt.
ui-rules-picked-by-click = Fenster per Klick gewählt: { $app }.
ui-rules-restored = Regel wiederhergestellt, mit allen Feldern und an gleicher Stelle.
ui-rule-disabled-kept = Regel deaktiviert. Sie bleibt gespeichert.
ui-rules-empty-action = Fenster wählen…
ui-rules-card-all = Alle Fenster von { $app }
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = Arbeitsfläche: { $area }
ui-rules-badge-float = Schweben
ui-rules-dialog-new = Neue Regel
ui-rules-dialog-pick = Geöffnetes Fenster wählen…
ui-rules-edit = Regel bearbeiten
ui-rules-verdict-edit = Bearbeiten
ui-rules-edit-title = Titeltext
ui-rules-edit-for = Regel für { $app } bearbeiten
ui-rules-remove-for = Regel für { $app } entfernen
ui-rules-remove = Regel entfernen
ui-rules-card-disabled = Deaktiviert
ui-rules-row-disabled = { $sentence } (deaktiviert: { $disabled })
ui-rules-enabled-for = Regel für { $app } ist aktiv
ui-rules-disabled-for = Regel für { $app } ist deaktiviert
ui-rule-enabled = Regel aktiv für die nächsten Fenster.
ui-rules-new = Neue Regel
ui-rule-editor-match-app = Alle dieser Anwendung
ui-rule-editor-match-contains = Titel enthält
ui-rule-editor-match-exact = Titel ist genau
ui-rule-editor-preview-count = { $count ->
        [0] Kein geöffnetes Fenster passt
        [one] { $count } geöffnetes Fenster passt
       *[other] { $count } geöffnete Fenster passen
    }
ui-rule-editor-preview-pick-app = Wählen Sie eine Anwendung, um zu sehen, welche Fenster die Regel erreicht.
ui-rule-editor-preview-future = Die Regel gilt für die nächsten Fenster dieser Anwendung.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = Welche Fenster
ui-rule-editor-title-hint = Wörtlicher Text: Punkte und Klammern werden nicht als reguläre Ausdrücke interpretiert.
ui-rule-editor-area-label = An Arbeitsfläche senden
ui-rule-editor-area-keep = Aktuelle Arbeitsfläche beibehalten
ui-rule-editor-mode-label = Anordnung
ui-rule-editor-apply-existing = Jetzt auch auf diese Fenster anwenden
ui-rule-editor-apply-hint = Ohne Markierung gilt die Regel nur für neu geöffnete Fenster.
ui-rule-editor-needs-effect = Wählen Sie, was die Regel tun soll, bevor Sie sie speichern.
ui-rule-editor-save = Regel speichern
ui-rule-editor-cancel = Abbrechen

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = Die Tessera-Erweiterung für GNOME Shell nach { $path } installieren? Sie lässt Tessera Ihre Fenster unter GNOME Wayland auflisten, fokussieren, verschieben und in der Größe ändern. Tessera aktiviert sie in der Liste der GNOME-Erweiterungen (enabled-extensions). Bei aktiver Anordnung werden Ihre Fenster angeordnet, sobald sie läuft. Sonst wird nichts geändert. Fortfahren? [y/N]
cli-gnome-ext-consent-remove = Die Tessera-Erweiterung deaktivieren und { $path } löschen? Tessera verwaltet dann keine Fenster mehr unter GNOME Wayland. Fortfahren? [y/N]
cli-gnome-ext-declined = Es wurde nichts geändert.
cli-gnome-ext-installed = Tessera-Erweiterung in { $path } installiert.
cli-gnome-ext-enabled = Installiert und aktiv.
cli-gnome-ext-enable-pending = GNOME hat sie nicht aktiviert ({ $detail }). Aktivieren Sie sie in den Erweiterungseinstellungen von GNOME oder führen Sie aus: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Tessera-Erweiterung aus { $path } entfernt. Melden Sie sich ab und wieder an, um sie aus der laufenden GNOME Shell zu entladen.
cli-gnome-ext-not-installed = Die Tessera-Erweiterung ist nicht installiert ({ $path }).
cli-gnome-ext-status-current = Die Tessera-Erweiterung ist installiert und entspricht dieser Tessera-Version ({ $path }).
cli-gnome-ext-status-drifted = Die installierte Tessera-Erweiterung weicht von der Kopie dieser Version ab ({ $path }). Führen Sie `tessera gnome-extension install` aus, um sie zu aktualisieren.
cli-gnome-ext-status-unreadable = Die installierte Tessera-Erweiterung konnte nicht gelesen werden ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = Ein Aufräumschritt konnte nicht abgeschlossen werden ({ $detail }). Prüfen Sie die Erweiterungseinstellungen von GNOME.
error-app-gnome-extension-needs-consent = das Ändern der GNOME-Shell-Erweiterung erfordert Ihre Zustimmung und es gibt kein Terminal zum Nachfragen. Führen Sie den Befehl erneut mit --yes aus, um zuzustimmen
error-app-gnome-extension-failed = die GNOME-Shell-Erweiterung konnte nicht geändert werden

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = Das Tessera-Skript für KWin nach { $path } installieren? Es lässt Tessera Ihre Fenster unter KDE Plasma Wayland auflisten, fokussieren, verschieben und in der Größe ändern. Tessera aktiviert es in den Einstellungen von KWin (kwinrc). Bei aktiver Anordnung werden Ihre Fenster direkt danach angeordnet. Sonst wird nichts geändert. Fortfahren? [y/N]
cli-kwin-script-consent-remove = Das Tessera-KWin-Skript entfernen und { $path } löschen? Tessera verwaltet dann keine Fenster auf KDE Plasma Wayland mehr. Fortfahren? [y/N]
cli-kwin-script-declined = Nichts wurde geändert.
cli-kwin-script-installed = Das Tessera-KWin-Skript wurde in { $path } installiert.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] gemessene Breite
       *[estimated] geschätzte Breite
    } { $mm } mm): { $outcome ->
        [suggest] schlägt { $layout } vor
        [off] kein Vorschlag, Layout-Vorschläge sind ausgeschaltet
        [remembered] kein Vorschlag, die Konfiguration merkt sich ein Layout für diesen Monitor
        [chosen] kein Vorschlag, für diesen Monitor wurde ein Layout gewählt
        [dismissed] kein Vorschlag, er wurde für diese Form verworfen
        [fits] kein Vorschlag, das aktuelle Layout passt zu dieser Form
       *[seen] kein Vorschlag, einer kommt nur, wenn der Monitor verbunden wird oder seine Form ändert
    }
cli-layout-suggest-applied = { $layout } auf { $output } angewendet
cli-kwin-script-enabled = Installiert und aktiv.
cli-kwin-script-removed = Das Tessera-KWin-Skript wurde aus { $path } entfernt.
cli-kwin-script-not-installed = Das Tessera-KWin-Skript ist nicht installiert ({ $path }).
cli-kwin-script-status-current = Das Tessera-KWin-Skript ist installiert und entspricht diesem Tessera-Build ({ $path }).
cli-kwin-script-status-drifted = Das installierte Tessera-KWin-Skript unterscheidet sich von der Kopie dieses Builds ({ $path }). Führen Sie `tessera kwin-script install` aus, um es zu aktualisieren.
cli-kwin-script-status-unreadable = Das installierte Tessera-KWin-Skript konnte nicht gelesen werden ({ $path }): { $detail }
error-app-kwin-script-needs-consent = Das Ändern des Tessera-KWin-Skripts erfordert Ihre Zustimmung, und es ist kein Terminal verfügbar. Führen Sie den Befehl mit --yes erneut aus, um zuzustimmen
error-app-kwin-script-failed = Das Tessera-KWin-Skript konnte nicht geändert werden

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = Integration für GNOME
ui-section-integration-script = Integration für KDE Plasma
ui-integration-gnome-title = GNOME-Shell-Erweiterung
ui-integration-gnome-description = Lässt Tessera Fenster unter GNOME Wayland auflisten, fokussieren, verschieben und in der Größe ändern. Sie wird nur auf Ihren Wunsch installiert.
ui-integration-state-absent = Nicht installiert.
ui-integration-state-installed = Integration deaktiviert.
ui-integration-state-outdated = Installiert, aber aus einer anderen Tessera-Version. Aktualisieren Sie sie, um alle Funktionen zu erhalten, etwa Fenster, die auf ihren Bildschirm an einem anderen Anschluss zurückkehren.
ui-integration-state-unreadable = Die installierte Integration konnte nicht gelesen werden ({ $detail }).
ui-integration-state-connected = Installiert und aktiv.
ui-integration-action-install = Installieren…
ui-integration-action-update = Aktualisieren…
ui-integration-action-remove = Entfernen…
ui-integration-consent-install = Die Tessera-Erweiterung für GNOME Shell nach { $path } installieren? Sie lässt Tessera Ihre Fenster unter GNOME Wayland auflisten, fokussieren, verschieben und in der Größe ändern. Tessera aktiviert sie in der Liste der GNOME-Erweiterungen (enabled-extensions). Bei aktiver Anordnung werden Ihre Fenster angeordnet, sobald sie läuft. Sonst wird nichts geändert.
ui-integration-consent-remove = Die Tessera-Erweiterung deaktivieren und { $path } löschen? Tessera ordnet dann keine Fenster mehr unter GNOME Wayland an.
ui-integration-confirm-install = Installieren
ui-integration-confirm-remove = Entfernen
ui-integration-cancel = Abbrechen
ui-integration-working = Änderung wird angewendet…
ui-control-unavailable-mouse-resize = Auf diesem System lässt sich die Aufteilung nicht durch Ziehen eines Rands anpassen.
ui-control-unavailable-unreachable = Tessera erreicht den Fenstermanager in dieser Sitzung nicht.
ui-mouse-native-tiling-title = Native Fenstersortierung von macOS
ui-mouse-native-tiling-warning = Deaktivieren Sie die eigene Fenstersortierung von macOS (Systemeinstellungen → Schreibtisch & Dock → Fenster: Kachelung am Rand, Kachelung per Wahltaste-Ziehen und Stage Manager). Sonst ändert das System die Größe des abgelegten Fensters und Tessera setzt es zurück auf seinen Platz.
ui-integration-result-installed = Installiert. Melden Sie sich ab und wieder an, um sie zu aktivieren.
ui-integration-result-installed-unenabled = Installiert, aber GNOME hat sie nicht aktiviert ({ $detail }). Aktivieren Sie sie in den Erweiterungseinstellungen von GNOME.
ui-integration-result-all-off = Installiert, aber in GNOME sind alle Erweiterungen deaktiviert. Aktivieren Sie sie in den Erweiterungseinstellungen von GNOME.
ui-integration-script-result-unenabled = Installiert, aber KWin hat sie nicht aktiviert ({ $detail }). Aktivieren Sie das Skript in den Systemeinstellungen auf der Seite „KWin-Skripte“.
ui-integration-result-removed = Entfernt. Melden Sie sich ab und wieder an, um sie aus der laufenden GNOME Shell zu entladen.
ui-integration-script-result-removed = Entfernt. KWin führt das Skript nicht mehr aus.
ui-integration-result-removed-warning = Entfernt, aber ein Aufräumschritt wurde nicht abgeschlossen ({ $detail }). Prüfen Sie die Erweiterungseinstellungen von GNOME.
ui-integration-script-result-removed-warning = Entfernt, aber ein Aufräumschritt wurde nicht abgeschlossen ({ $detail }). Prüfen Sie die Seite „KWin-Skripte“ in den Systemeinstellungen.
ui-integration-error-data-directory = Die Integration konnte nicht geändert werden: Das Datenverzeichnis wurde nicht gefunden ({ $detail }).
ui-integration-error-files = Die Dateien der Integration konnten nicht geändert werden ({ $detail }).
ui-integration-error-interrupted = Die Änderung wurde vor dem Abschluss unterbrochen. Prüfen Sie den hier angezeigten Zustand.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = Fenster werden angeordnet
ui-header-tiling-off = Fenster werden nicht angeordnet
ui-header-tiling-paused = Fensteranordnung pausiert
ui-header-window-lists-unreadable = Fenster nicht lesbar
ui-header-window-lists-unreadable-hint = Tessera hat Zugriff auf die Bedienungshilfen, konnte aber die Fenster keiner anderen App lesen, daher wird nichts angeordnet. Entfernen Sie Tessera unter Systemeinstellungen > Datenschutz & Sicherheit > Bedienungshilfen, öffnen Sie Tessera erneut und erteilen Sie den Zugriff noch einmal.
ui-header-window-lists-unreadable-hint-override = Tessera hat Zugriff auf die Bedienungshilfen, konnte aber die Fenster keiner anderen App lesen, daher wird nichts angeordnet. Entfernen Sie Tessera unter Systemeinstellungen > Datenschutz & Sicherheit > Umgehen von Schutzfunktionen für System und Apps, öffnen Sie Tessera erneut und erteilen Sie den Zugriff noch einmal.
ui-header-tiling-switch = Fenster anordnen
ui-header-tiling-switch-permission = Fenster anordnen: Bedienungshilfen-Berechtigung fehlt

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = Arbeitsfläche
ui-areas-layout-in-use = Verwendete Anordnung
ui-areas-layout-in-use-for = Verwendete Anordnung für { $area }
ui-areas-layout-in-use-for-on = Verwendete Anordnung für { $area } auf { $monitor }
ui-areas-no-area = Keine Arbeitsfläche gemeldet
ui-areas-unsupported = Dieses Fenstersystem kann die geöffneten Fenster nicht auflisten, daher kann hier keines verschoben werden.
ui-areas-search = Anwendung oder Titel suchen
ui-areas-search-placeholder = Nach Anwendung oder Titel filtern
ui-areas-filter-for = Fenster in { $name } filtern
ui-areas-select-hint = Wählen Sie ein oder mehrere Fenster aus
ui-areas-selected = { $count ->
        [one] { $count } Fenster ausgewählt
       *[other] { $count } Fenster ausgewählt
    }
ui-areas-selected-hidden = { $count ->
        [one] { $count } Fenster ausgewählt
       *[other] { $count } Fenster ausgewählt
    } · { $hidden } außerhalb des Filters
ui-areas-move = Verschieben
ui-areas-create-rule = Regel erstellen…
ui-areas-group = { $name } · { $count ->
        [one] { $count } Fenster
       *[other] { $count } Fenster
    }
ui-areas-empty-area = Hier ist kein Fenster
ui-areas-empty-search = Kein Fenster passt zum Filter
ui-areas-empty-search-hint = Löschen Sie den Filter, um alle zu sehen.
ui-areas-heading = Fenster in { $name }
ui-areas-window-label = { $app }, { $title }, Arbeitsfläche { $area }
ui-areas-window-label-untitled = { $app }, Arbeitsfläche { $area }
ui-areas-organized = Angeordnet
ui-areas-floating = Schwebend
ui-areas-full-screen = Vollbild
ui-areas-moved = { $moved ->
       *[1] { $app } nach { $area } verschoben.
        [other] { $moved } Fenster nach { $area } verschoben.
    }
ui-areas-moved-partial = { $moved ->
        [one] { $moved } Fenster nach { $area } verschoben.
       *[other] { $moved } Fenster nach { $area } verschoben.
    } { $failed ->
        [one] { $failed } konnte nicht verschoben werden und bleibt ausgewählt.
       *[other] { $failed } konnten nicht verschoben werden und bleiben ausgewählt.
    }
ui-areas-move-failed = { $failed ->
        [one] Das Fenster konnte nicht nach { $area } verschoben werden und bleibt ausgewählt.
       *[other] { $failed } Fenster konnten nicht nach { $area } verschoben werden und bleiben ausgewählt.
    }
ui-areas-move-reason = { $result } Grund: { $reason }
ui-areas-undo = Rückgängig
ui-areas-move-undone = Verschieben rückgängig gemacht.
ui-areas-count = { $count ->
        [one] { $count } Fenster
       *[other] { $count } Fenster
    }
ui-areas-card-label = { $name }, { $tiled } angeordnet, { $floating } schwebend, Anordnung { $layout }
ui-areas-card-tiled = { $count ->
        [one] { $count } angeordnetes Fenster in { $layout }
       *[other] { $count } angeordnete Fenster in { $layout }
    }
ui-areas-card-floating = { $count ->
        [one] { $count } schwebend
       *[other] { $count } schwebend
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = Sie sind hier
ui-areas-move-to = Verschieben nach…
ui-areas-move-to-for = { $app } verschieben nach
ui-areas-clear-selection = Auswahl aufheben
ui-areas-empty-hint = Fenster, die sich hier öffnen, erscheinen in dieser Liste.
ui-section-areas-on-move = Beim Verschieben
ui-session-main-ratio-label = Größe des Hauptbereichs
log-warning-operation-trace-start-failed = die Operationsspur konnte nicht gestartet werden
log-warning-operation-trace-ndjson-write-failed = die Operationsspur konnte die NDJSON-Datei nicht schreiben
log-warning-operation-trace-csv-write-failed = die Operationsspur konnte die CSV-Datei nicht schreiben
log-warning-open-windows-snapshot-failed = die offenen Fenster konnten nicht zugeordnet werden: die Momentaufnahme des Backends konnte nicht gelesen werden
ui-macos-menu-edit = Bearbeiten
ui-macos-menu-undo = Widerrufen
ui-macos-menu-redo = Wiederholen
ui-macos-menu-cut = Ausschneiden
ui-macos-menu-copy = Kopieren
ui-macos-menu-paste = Einsetzen
ui-macos-menu-select-all = Alles auswählen
ui-macos-menu-window = Fenster
ui-macos-menu-close-window = Fenster schließen
ui-macos-menu-minimize = Im Dock ablegen
ui-macos-menu-hide = Tessera ausblenden
ui-macos-menu-hide-others = Andere ausblenden
ui-macos-menu-show-all = Alle einblenden
ui-macos-fatal-title = Tessera konnte nicht starten
ui-windows-fatal-title = Tessera konnte nicht starten
log-error-app-panic = interner Fehler: Tessera ist auf einen unerwarteten Fehler gestoßen. Bitte melden Sie ihn mit dieser Zeile

# Notification permission, macOS
error-notification-permission-denied = Mitteilungen sind für Tessera in den Systemeinstellungen ausgeschaltet.
error-notification-permission-pending = Die Mitteilungserlaubnis wurde noch nicht beantwortet.
error-notification-no-app-bundle = Mitteilungen erfordern Tessera als installierte App.
ui-label-open-notification-settings = Mitteilungseinstellungen
ui-button-open-notification-settings = Systemeinstellungen öffnen
ui-label-open-autostart-settings = Anmeldeobjekte
ui-button-open-autostart-settings = In Anmeldeobjekten erlauben…
ui-notification-access-title = Benachrichtigungszugriff
ui-notification-access-not-determined = Noch nicht gefragt
ui-notification-access-denied = In den Systemeinstellungen abgelehnt
ui-notification-access-alerts-off = Erlaubt, aber Hinweise sind aus
hud-permission-revoked = Fensterorganisation pausiert: Die Bedienungshilfen-Berechtigung wurde entzogen
hud-shortcut-needs-accessibility = Tessera benötigt Bedienungshilfen: { $path }
hud-permission-granted = Fensterorganisation fortgesetzt: Bedienungshilfen-Berechtigung erteilt
hud-focus-follows-mouse-on = Fokus folgt dem Zeiger: an
hud-focus-follows-mouse-off = Fokus folgt dem Zeiger: aus
hud-tiling-off = Fensterorganisation pausiert
hud-tiling-on = Fensterorganisation fortgesetzt
hud-new-windows-to-main-on = Neue Fenster im Hauptbereich: an
hud-new-windows-to-main-off = Neue Fenster im Hauptbereich: aus
hud-presentation-mode-on = Präsentationsmodus: an
hud-presentation-mode-off = Präsentationsmodus: aus
hud-rule-saved = Regel für { $app } gespeichert
hud-rule-not-saved = Keine Regel gespeichert: Dieses Fenster hat keinen Anwendungsnamen
hud-monitor-outside-scope = Nichts geändert: Der Bildschirm liegt außerhalb des Geltungsbereichs der Organisation
hud-scratchpad-empty = Kein Fenster als Notizfenster festgelegt
hud-window-maximum = { $count ->
    [0] Maximale Fensteranzahl: unbegrenzt
   *[other] Maximale Fensteranzahl: { $count }
}
hud-scratchpad-assigned = Notizfenster: { $app }
error-ui-freedesktop-tray-stopped = der StatusNotifierItem-Dienst wurde beendet
ui-macos-translocated-title = Tessera in den Ordner „Programme“ verschieben
ui-macos-translocated-message = Tessera läuft von einem Disk-Image oder einem unter Quarantäne gestellten Ort, schreibgeschützt und nur vorübergehend. Beenden Sie es, ziehen Sie Tessera.app in den Ordner „Programme“, öffnen Sie es von dort und erlauben Sie es dann unter Datenschutz & Sicherheit > Bedienungshilfen.
ui-macos-translocated-message-override = Tessera läuft von einem Disk-Image oder einem unter Quarantäne gestellten Ort, schreibgeschützt und nur vorübergehend. Beenden Sie es, ziehen Sie Tessera.app in den Ordner „Programme“, öffnen Sie es von dort und erlauben Sie es dann unter Datenschutz & Sicherheit > Umgehen von Schutzfunktionen für System und Apps.
ui-layouts-folder-label = Ordner für Anordnungen
ui-layouts-folder-hint = Anordnungsskripte liegen in diesem Ordner und erscheinen unter „Anordnung hinzufügen“.
ui-label-about-license-named = Lizenz { $license }
ui-about-hidden-title = Was dieses System nicht anbietet
ui-about-hidden-hint = Was dieses System nicht erlaubt, erscheint nicht auf den anderen Seiten. Der Grund steht hier und in { $command }.
ui-about-hidden-none = Alles, was Tessera anbietet, funktioniert auf diesem System.
ui-about-hidden-reason-generic = Dieses System hat keine Möglichkeit dazu.
ui-about-hidden-area-rules = { $count ->
    [one] { $count } inaktive Arbeitsflächenregel
   *[other] { $count } inaktive Arbeitsflächenregeln
}. Sie bleiben in der Konfigurationsdatei gespeichert, aber dieses System kann Fenster nicht in einer gewählten Arbeitsfläche öffnen.
ui-about-area-rules-title = { $count ->
    [one] { $count } inaktive Arbeitsflächenregel
   *[other] { $count } inaktive Arbeitsflächenregeln
}
ui-about-area-rules-body = Sie bleiben in der Konfigurationsdatei gespeichert, aber dieses System kann Fenster nicht in einer gewählten Arbeitsfläche öffnen.
ui-about-warning-save-failed-title = Speichern fehlgeschlagen
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = Arbeitsflächen (auflisten und verschieben)
ui-about-cap-click-pick = Fenster mit einem Klick auswählen
ui-about-cap-mcp-bridge = Brücke für KI-Agenten
ui-about-window-manager-macos = WindowServer (Bedienungshilfen)
ui-about-fold-report-note = ohne Fenstertitel und Pfade
ui-about-fold-recovery-note = Anordnungen wiederherstellen, neu starten oder beenden
ui-about-fold-log-note = zur Fehlersuche
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = aufgeklappt
ui-about-fold-collapsed = zugeklappt
ui-about-license-summary = Freie Software unter der GNU General Public License, Version 3 oder neuer. Komponenten von Drittanbietern behalten ihre eigenen Lizenzen, die nach dem Lizenztext aufgeführt sind. Die Software wird „wie besehen“ ohne jede Gewährleistung bereitgestellt.
ui-section-about-help = Hilfe
ui-debug-no-warnings = Keine Warnungen
ui-debug-recovery-hint = Anordnungen wiederherstellen setzt den Zyklus und die Anordnungen der Arbeitsflächen auf das zurück, was die Konfigurationsdatei festlegt. Regeln und andere Einstellungen bleiben unverändert.
ui-button-reset-layouts = Anordnungen wiederherstellen…
ui-unavailable-workspaces = Dieses System lässt eine Anwendung ihre Arbeitsflächen nicht auflisten.
ui-unavailable-workspaces-windows = Windows lässt eine Anwendung weder virtuelle Desktops auflisten noch Fenster anderer Anwendungen dorthin verschieben.
ui-unavailable-workspaces-macos = macOS hat keine öffentliche API, um Spaces aufzulisten oder zu steuern.
ui-unavailable-follow-space-thrown-windows-macos = Dieses macOS-Einstellungsfenster bietet kein automatisches Folgen zum Zielbereich.
ui-unavailable-usable-area = Das System hält die Fenster unterhalb der Menüleiste.
ui-unavailable-builtin-display = Dieser Computer hat keinen eingebauten Bildschirm.
ui-unavailable-workspace-switches = Diese Sitzung meldet keine Wechsel der Arbeitsfläche.
ui-unavailable-window-pick = Dieser Fenstermanager kann ein Fenster nicht per Klick auswählen.
ui-unavailable-autostart-flatpak = Der Start bei der Anmeldung lässt sich in der Flatpak-Sandbox nicht einstellen.

ui-rules-test-label = Mit einem offenen Fenster testen
ui-rules-test-none = Kein offenes Fenster
ui-rules-verdict-float = Bleibt schwebend
ui-rules-verdict-tile = Kommt in die Anordnung
ui-rules-verdict-area-open = Öffnet auf { $area }
ui-rules-verdict-area-current = Öffnet auf der aktuellen Arbeitsfläche
ui-rules-cause-rule = — Ausnahme „{ $rule }“
ui-rules-cause-small = — Fenster kleiner als { $size } { $unit } schweben
ui-rules-cause-default = — Standard für die übrigen Fenster
ui-rules-cause-area-rule = — Arbeitsflächenregel Nr. { $position }: „{ $rule }“
ui-rules-cause-monitor-rule = — { $position }. Monitorregel: „{ $rule }“
ui-rules-cause-area-none = — keine Arbeitsflächenregel
ui-rules-effect-tile = Organisieren
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = Anwendung { $app }; Bedingung: { $condition }; Aktion: { $effect }
ui-rules-regex-tag = regulärer Ausdruck
ui-rules-row-condition = · { $condition }
ui-rules-area-title = Auf einer Arbeitsfläche öffnen
ui-rules-area-hint = Die erste passende Regel bestimmt die Arbeitsfläche.
ui-rules-monitor-title = Auf einem Monitor öffnen
ui-rules-monitor-hint = Die erste passende Regel bestimmt den Monitor.
ui-rules-order-moved = { $rule } ist jetzt Arbeitsflächenregel { $position }.
ui-rules-order-moved-monitor = { $rule } ist jetzt Monitorregel { $position }.
ui-rules-move-earlier = Regel { $rule } nach vorn verschieben
ui-rules-move-later = Regel { $rule } nach hinten verschieben
ui-rules-already-first = Das ist bereits die erste Regel.
ui-rules-already-last = Das ist bereits die letzte Regel.
ui-rules-only-rule = Das ist die einzige Regel.
ui-rules-order-keys = Um die Reihenfolge zu ändern, ziehen Sie die Regel, nutzen Sie die Schaltflächen oder drücken Sie bei fokussierter Regel { $modifier } und die Pfeiltaste nach oben oder unten.
ui-rules-order-hint = Um die Reihenfolge zu ändern, ziehen Sie die Regel, nutzen Sie die Schaltflächen oder drücken Sie bei fokussierter Regel { $alt }+{ $up } oder { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = Ausnahmen vom Standard
ui-rules-exceptions-hint = Fenster, die das Gegenteil des Standards darunter tun.
ui-rules-exceptions-today = Aktuell lautet die Ausnahme „{ $effect }“.
ui-rules-exceptions-description = Fenster, die das Gegenteil des Standards darunter tun. Aktuell lautet die Ausnahme „{ $effect }“.
ui-rules-others-title = Für alle übrigen Fenster
ui-rules-default-flips = { $count ->
        [one] Mit dieser Wahl lautet { $count } Ausnahme „{ $effect }“.
       *[other] Mit dieser Wahl lauten { $count } Ausnahmen „{ $effect }“.
    }
ui-rule-editor-when = Wenn
ui-rule-editor-then = Dann
ui-rule-editor-effect-area = Auf Arbeitsfläche öffnen
ui-rule-editor-effect-monitor = Auf Monitor öffnen
ui-rule-editor-monitor-any = Jeder Monitor
ui-rule-editor-monitor-missing = Gespeicherter Monitor nicht verbunden: { $monitor }
ui-rule-editor-monitor-ambiguous = Mehrere verbundene Bildschirme passen zu { $monitor }
ui-rule-editor-current-workspace = Aktueller Arbeitsbereich
ui-rules-badge-monitor = Auf Monitor { $monitor }
ui-rules-effect-on-monitor = { $effect } auf { $monitor }
ui-rules-verdict-monitor-open = Öffnet auf { $monitor }
ui-rule-editor-effect-float-help = Das Fenster bleibt außerhalb der Anordnung.
ui-rule-editor-effect-tile-help = Das Fenster kommt – anders als die anderen – in die Anordnung.
ui-rule-editor-needs-app = Geben Sie an, für welche Anwendung die Regel gilt.
ui-rule-editor-app-help = Die Fensterklasse. Wenn Sie ein offenes Fenster auswählen, wird sie automatisch eingetragen.
ui-rule-editor-app-placeholder = Z. B. Firefox
ui-rule-editor-needs-title = Geben Sie den Fenstertitel ein, nach dem die Regel sucht.
ui-rule-editor-regex-note = Von Hand in der Datei geschrieben. Tessera zeigt und behält den Ausdruck. Hier ändern Sie nur, was die Regel bewirkt.
ui-rules-saved = Regel gespeichert. Die offenen Fenster blieben, wie sie waren.
ui-rules-saved-applied = { $count ->
    [one] Regel gespeichert und auf { $count } offenes Fenster angewendet.
   *[other] Regel gespeichert und auf { $count } offene Fenster angewendet.
}
ui-rule-editor-save-failed = Die Regel konnte nicht gespeichert werden. Ihre Eingaben sind noch da. Versuchen Sie es erneut.
ui-rule-editor-save-failed-reason = Die Regel konnte nicht gespeichert werden. Ihre Eingaben sind noch da. Versuchen Sie es erneut. { $reason }
ui-rule-editor-condition = Bedingung

ui-layouts-used-in = In Verwendung auf { $places }
ui-layouts-where-title = Wo verwenden
ui-layouts-all-areas = Alle Arbeitsflächen
ui-layouts-all-areas-inline = allen Arbeitsflächen
ui-layouts-all-monitors = Alle Bildschirme
ui-layouts-use-in = Auf { $place } verwenden
ui-layouts-used-notice = { $layout } wird auf { $place } verwendet. Die Reihenfolge des Zyklus hat sich nicht geändert.
ui-layouts-sample-windows = Beispielfenster
ui-layouts-no-main-pane = Diese Anordnung hat keinen Hauptbereich: Anzahl und Größe ändern hier nichts.
ui-layouts-main-pane-not-in-use = Verwenden Sie diese Anordnung, um ihren Hauptbereich zu ändern.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } ist jetzt an Position { $position } von { $count }.
ui-layouts-change-refused = Die Änderung wurde nicht übernommen. { $reason }
ui-layouts-count-no-room-on = { $count } passen nicht: Die Fenster auf { $output } brauchen mehr Platz.
ui-layouts-count-no-room = { $count } passen nicht: Die Fenster brauchen mehr Platz.
ui-layouts-add-title = Zum Zyklus hinzufügen
ui-layouts-gallery-count = { $available } von { $total } Anordnungen zum Hinzufügen verfügbar.
ui-layouts-gallery-count-custom = { $available } von { $total } Anordnungen zum Hinzufügen verfügbar, zusätzlich zu eigenen Anordnungen.
ui-layouts-add-layout = Anordnung hinzufügen…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = Ziehen Sie eine Anordnung, um ihre Position zu ändern, oder drücken Sie { $alt } + ↑ oder ↓, während sie den Fokus hat.
ui-layouts-reorder-hint-before-alt = Ziehen Sie eine Anordnung, um ihre Position zu ändern, oder drücken Sie{ " " }
ui-layouts-reorder-hint-before-down = { " " }oder{ " " }
ui-layouts-reorder-hint-after-down = , während sie den Fokus hat.
ui-layouts-main-area = Hauptbereich
ui-layouts-row-label = Stelle { $position }: { $name }
ui-layouts-all-in-cycle = Alle Anordnungen sind bereits im Zyklus
ui-macos-menu-about = Über Tessera
ui-shortcuts-filter-clear = Suche löschen
ui-shortcuts-recording-prompt = Kombination drücken…
ui-shortcuts-recording-started = Aufnahme läuft. Drücken Sie die Kombination; Esc bricht ab.
ui-shortcut-cancel = Abbrechen
ui-shortcut-cancel-for = Aufnahme des Tastenkürzels für { $action } abbrechen
ui-nav-result-opened = „{ $label }“ steht unter { $section }.
ui-test-notification-shown = Beispielhinweis auf dem Bildschirm gezeigt.
ui-test-notification-sent = Beispielhinweis an die Systembenachrichtigungen gesendet.

# N-01b
ui-nav-section = Abschnitt
ui-rules-area-empty-title = Keine Arbeitsflächenregeln
ui-rules-area-empty-hint = Legen Sie eine Regel an und aktivieren Sie „Auf Arbeitsfläche öffnen“.
ui-rules-exceptions-empty-title = Keine Ausnahmen
ui-rules-exceptions-empty-hint = Beginnen Sie mit einem offenen Fenster: Wählen Sie die App und legen Sie fest, was damit geschehen soll.
ui-areas-create-rule-for = Regel für { $app } erstellen
ui-areas-move-selected-to = Ausgewählte Fenster verschieben nach
ui-shortcuts-conflict-system-uses = Das System verwendet diese Kombination bereits.
ui-shortcuts-group-label = Anzeigen
ui-shortcut-more-for = Weitere Optionen für { $action }
ui-shortcut-needs-modifier = Nehmen Sie { $ctrl }, { $alt } oder { $super } in die Kombination auf.
ui-shortcuts-bases-saved = Gespeichert. { $count ->
       [one] 1 Tastenkürzel wurde geändert.
       *[other] { $count } Tastenkürzel wurden geändert.
    }
ui-about-warning-shortcut = Tastenkürzel-Konflikt: { $action }. { $owner } verwendet die Kombination bereits.
ui-about-warning-save-failed = Letztes Speichern fehlgeschlagen. { $detail }
ui-form-label = { $label }:

error-app-rule-floating-whitelist = Diese Regel kann Fenster nicht schwebend lassen, solange dies die Standardeinstellung ist. Stellen Sie die Standardeinstellung auf das Anordnen von Fenstern um und speichern Sie dann die Regel.
error-app-rule-unsupported = Diese Regel ist unvollständig oder ihre Wirkung ist in dieser Sitzung nicht verfügbar. Es wurde nichts geändert.
log-debug-hud-background-requested-before-map = HUD-Hintergrund vor dem Einblenden des Fensters angefordert

ui-shortcut-row-spoken = { $action }, Tastenkürzel { $combination }
ui-shortcuts-base-key-for = { $base }, Taste { $key }
ui-shortcuts-count = { $count ->
    [one] 1 Tastenkürzel
   *[other] { $count } Tastenkürzel
}
ui-layouts-removed = Anordnung entfernt: { $layout }.
ui-shortcuts-empty-announcement = Kein Tastenkürzel gefunden. Versuchen Sie einen anderen Namen oder eine andere Taste.

ui-rules-shadowed-warning = Eine frühere Regel trifft bereits auf diese Anwendung zu.
ui-layouts-family-main-stack = Hauptbereich und Stapel
ui-layouts-family-grid-columns = Raster und Spalten
ui-layouts-family-focus-full = Fokus und Vollbild
ui-layouts-family-spiral-flow = Spirale und Fluss
ui-shortcut-swap = Tastenkürzel tauschen
ui-preferences-mcp-undo-last-action = Letzte Agentenaktion rückgängig machen
hud-zoom-on = Fokus-Zoom aktiviert
hud-zoom-off = Fokus-Zoom deaktiviert
hud-profile-switched = Profil: { $profile }
hud-profile-default = Profil: Standard
ui-rule-editor-effect-open-in-main = Im Hauptbereich öffnen
ui-rule-editor-effect-sticky = Auf allen Arbeitsflächen anheften
ui-rule-editor-effect-open-fullscreen = Im Vollbild öffnen

ui-command-toggle-zoom-focused = Zoom für fokussiertes Fenster umschalten
ui-command-assign-scratchpad = Fokussiertes Fenster als Notizfenster festlegen
ui-command-toggle-scratchpad = Notizfenster ein- oder ausblenden
ui-command-focus-left = Fenster links fokussieren
ui-command-focus-right = Fenster rechts fokussieren
ui-command-focus-up = Fenster darüber fokussieren
ui-command-focus-down = Fenster darunter fokussieren
ui-command-swap-left = Fokussiertes Fenster nach links tauschen
ui-command-swap-right = Fokussiertes Fenster nach rechts tauschen
ui-command-swap-up = Fokussiertes Fenster nach oben tauschen
ui-command-swap-down = Fokussiertes Fenster nach unten tauschen
ui-command-focus-previous-window = Vorheriges Fenster fokussieren
ui-command-select-previous-workspace = Zur vorherigen Arbeitsfläche wechseln
ui-command-toggle-presentation-mode = Präsentationsmodus umschalten
ui-command-equalize-splits = Teilungen angleichen
ui-command-flip-bsp-split = BSP-Teilung umkehren
ui-command-focus-mru-back = Vorheriges zuletzt verwendetes Fenster fokussieren
ui-command-focus-next-same-app = Nächstes Fenster derselben App fokussieren
ui-command-focus-prev-same-app = Vorheriges Fenster derselben App fokussieren
ui-command-save-focused-window-rule = Regel für fokussiertes Fenster speichern
ui-label-smart-gaps = Intelligente Außenabstände
ui-tooltip-smart-gaps = Außenabstände ausblenden, wenn nur ein angeordnetes Fenster sichtbar oder ein Fenster vergrößert ist.
ui-smart-gaps-off = Aus
ui-smart-gaps-single-tiled = Einzelnes angeordnetes Fenster
ui-smart-gaps-single-or-zoomed = Einzelnes oder vergrößertes Fenster



ui-areas-monitor-topology = Bildschirmtopologie
ui-areas-monitor-scope = Arbeitsflächen auf { $monitor }
ui-areas-main-pane = Hauptbereich
ui-areas-sticky = Angeheftet
ui-areas-scratchpad = Notizblock
ui-areas-zoomed = Vergrößert
ui-mouse-drag-modifier = Zieh-Modifikator
ui-mouse-shortcuts-link = In Tastenkürzeln bearbeiten
ui-about-health-title = Sitzungszustand
ui-about-health-compositor = Fensterkompositor
ui-about-health-shortcuts = Globale Kürzel
ui-about-health-reconciliation = Abgleich
ui-about-health-autostart = Automatischer Start
ui-about-health-ok = In Ordnung
ui-about-health-compositor-attention = Integration nötig
ui-about-health-compositor-unavailable = Nicht verfügbar
ui-about-health-shortcuts-collision = Kürzelkonflikt
ui-about-health-shortcuts-unregistered = Nicht registriert
ui-about-health-shortcuts-disconnected = Integration getrennt
ui-about-health-reconciliation-warn = Abweichungen erkannt
ui-about-health-reconciliation-unknown = Nicht geprüft
ui-about-health-autostart-on = Aktiviert
ui-about-health-autostart-off = Deaktiviert
ui-about-health-autostart-unavailable = Nicht verfügbar


ui-shell-tiling-paused = Die Fensteranordnung ist pausiert.
ui-shell-tiling-resume = Fortsetzen
ui-nav-search-showing-of = { $shown } von { $total } angezeigt
ui-permission-polling = Automatische Prüfung jede Sekunde…
ui-permission-step-1 = 1. Klicken Sie unten auf „Systemeinstellungen öffnen“ oder „Zugriff anfordern“.
ui-permission-step-2 = 2. Aktivieren Sie Tessera unter Datenschutz & Sicherheit → Bedienungshilfen.
ui-permission-step-2-override = 2. Aktivieren Sie Tessera unter Datenschutz & Sicherheit → Umgehen von Schutzfunktionen für System und Apps.
ui-permission-step-3 = 3. Kehren Sie hierher zurück — Tessera erkennt die Freigabe automatisch.
ui-layouts-custom-fold-summary = Eigene Skripte: { $count }
ui-layouts-custom-status-valid = Gültig
ui-layouts-custom-status-error = Fehler
ui-layouts-cli-new = Neu
ui-layouts-cli-check = Prüfen
ui-layouts-cli-watch = Überwachen
ui-layouts-cli-copy = Befehl kopieren
ui-layouts-cli-title = JS-Studio
ui-layouts-cli-description = Anordnungsskripte im Terminal erstellen, prüfen und beobachten.
ui-layouts-cli-copied = Befehl in die Zwischenablage kopiert.
ui-shortcuts-cheat-sheet = Spickzettel
ui-shortcuts-cheat-sheet-copy = Als Markdown kopieren
ui-shortcuts-cheat-sheet-copied = Tastenkürzel in die Zwischenablage kopiert.



ui-label-workspace-auto-back-and-forth = Automatischer Wechsel zur vorherigen Arbeitsfläche
ui-workspace-auto-back-and-forth-description = Erneutes Auswählen der aktuellen Arbeitsfläche wechselt zurück zur vorherigen Arbeitsfläche.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = Diese Funktion erfordert Tessera Pro. Aktivieren Sie einen Lizenzschlüssel, um sie zu nutzen.
error-access-platform-unavailable = Tessera Pro ist auf dieser Plattform nicht verfügbar.
ui-pro-ended = Tessera Pro ist nicht mehr aktiv.
ui-custom-layout-not-restored = Benutzerdefinierte Anordnung nicht wiederhergestellt, das Skript fehlt oder ist nicht lesbar: { $names }
ui-custom-layout-not-restored-without-pro = Benutzerdefinierte Anordnung nicht wiederhergestellt, sie erfordert Tessera Pro: { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = { $layout } auf { $output } ausprobieren
ui-layouts-suggestion-apply = Verwenden
ui-layouts-reason-portrait = Der Monitor ist im Hochformat.
ui-layouts-reason-ultrawide = Der Monitor ist ultrabreit.
ui-layouts-reason-super-ultrawide = Der Monitor ist besonders breit.
ui-layouts-reason-large = Der Monitor ist groß ({ $width } mm).
ui-layouts-reason-estimated = Der Monitor ist groß (etwa { $width } mm).
ui-layouts-suggestion-dismiss = Verwerfen
ui-layouts-suggestions-switch = Für jeden Monitor eine Anordnung vorschlagen
ui-layouts-suggestions-switch-help = Wenn ein Monitor angeschlossen wird oder seine Form ändert, wird eine passende Anordnung angeboten. Nichts ändert sich, bis Sie sie anwenden.
ui-layouts-suggestion-class-portrait = Hochformat
ui-layouts-suggestion-class-ultrawide = Ultrabreit
ui-layouts-suggestion-class-super-ultrawide = Super-Ultrabreit
ui-layouts-suggestion-class-large = Groß
ui-layouts-width-measured = { $mm } mm breit
ui-layouts-width-estimated = Etwa { $mm } mm breit (geschätzt)
ui-layouts-centered-max-width = Breite der Anordnung „Zentriert“
ui-layouts-centered-max-width-help = Wie viel der Monitorbreite die Anordnung „Zentriert“ nutzt.
ui-layouts-adaptive-min-column = Minimale Spaltenbreite
ui-layouts-adaptive-min-column-help = Die schmalste Spalte, die die Anordnung „Adaptive Spalten“ erzeugt.
ui-unit-millimeters = mm
hud-layout-suggestion = Ein Layoutvorschlag für { $output } wartet in den Einstellungen
error-layout-suggestion-none = Für diesen Monitor wartet kein Layoutvorschlag.

ui-preferences-license-key-label = Haben Sie bereits einen Pro-Schlüssel?
ui-preferences-license-remove = Lizenz entfernen
error-profile-not-found = in der Konfiguration ist kein Profil namens { $name } definiert
error-profile-invalid = ein Profil ist ungültig und wurde nicht verwendet
error-profile-overlay-key = Das Profil { $name } setzt { $key }, das ein Profil nicht ändern kann; das Profil wurde nicht verwendet.
error-profile-name-empty = Das Profil hat keinen Namen.
error-profile-name-long = name darf höchstens { $max } Zeichen haben.
error-profile-name-character = name darf nur a bis z, 0 bis 9 und „-“ enthalten, nicht „{ $got }“.
error-profile-name-taken = Ein anderes Profil davor hat denselben Namen.
error-profile-range = { $key } muss zwischen { $min } und { $max } liegen, nicht { $got }.
error-profile-number = { $key } muss eine ganze Zahl ab 0 sein, nicht { $got }.
error-profile-time = { $key } muss eine Uhrzeit zwischen 00:00 und 23:59 sein, nicht { $got }.
error-profile-day = days darf nur mon, tue, wed, thu, fri, sat und sun enthalten, nicht { $got }.
error-profile-same-times = from und to müssen verschiedene Uhrzeiten sein.
error-profile-no-condition = Das Profil hat keine Bedingung in „when“.
error-profile-empty = { $key } ist leer. Mindestens ein Eintrag ist nötig.
error-profile-rule-twice = Die Regel { $rule } steht in rules-enabled und in rules-disabled.
error-profile-malformed = Tessera kann den Wert von { $key } nicht lesen.
error-profile-unknown-field = Tessera kennt das Feld { $key } nicht.

ui-preferences-open-config-folder = In der Konfigurationsdatei bearbeiten


error-sync-off = die Synchronisierung ist aus: wählen Sie zuerst einen Sync-Ordner
error-sync-folder-invalid = der Sync-Ordner muss ein vorhandener Ordner mit vollständigem Pfad sein
error-sync-folder-inside-tessera = der Sync-Ordner darf nicht im Konfigurations- oder Statusordner von Tessera liegen
error-sync-folder-unwritable = der Sync-Ordner kann nicht gelesen oder geschrieben werden
error-sync-symlink = der Sync-Ordner enthält einen symbolischen Link an der Stelle einer Snapshot-Datei; ihm wird nie gefolgt
error-sync-file-too-large = eine Datei im Sync-Ordner ist zu groß zum Lesen, daher wird dieser Computer nicht synchronisiert
error-sync-session-invalid = eine Sitzungsdatei im Sync-Ordner ist keine gültige gespeicherte Sitzung und wurde daher nicht übernommen
error-sync-snapshot-invalid = ein Computer im Sync-Ordner hat Einstellungen, die nicht gelesen werden können, daher wird er nicht synchronisiert
error-sync-file-unread = diese Datei oder dieser Ordner ist nicht lesbar, zu groß oder kein Text, daher wird nicht synchronisiert und die anderen Computer behalten ihre Version
error-sync-file-name-taken = eine andere Datei hat hier diesen Namen mit anderer Groß- und Kleinschreibung, daher gibt es diese nur auf den anderen Computern
error-sync-file-name-refused = Windows erlaubt diesen Dateinamen nicht, daher gibt es die Datei nur auf den anderen Computern, bis sie dort einen anderen Namen bekommt
error-sync-conflict-not-found = für diesen Schlüssel ist kein Konflikt verzeichnet

ui-folder-chooser-title = Ordner auswählen…
ui-folder-chooser-failed = Der Synchronisierungsordner konnte nicht ausgewählt werden.


ui-window-sessions-save = Speichern
ui-window-sessions-restore = Wiederherstellen
ui-window-sessions-launch-missing = Fehlende Anwendungen starten
ui-window-sessions-rename = Umbenennen
ui-window-sessions-delete = Löschen
ui-window-sessions-restored = Sitzung wiederhergestellt: { $name }
error-session-not-found = es gibt keine gespeicherte Sitzung namens { $name }
error-session-exists = eine gespeicherte Sitzung namens { $name } existiert bereits
error-session-corrupt = die Sitzungsdatei { $path } ist nicht lesbar und wurde daher nicht verändert
error-session-version = die Sitzungsdatei { $path } wurde von einer neueren Tessera-Version gespeichert
error-session-too-large = die Sitzungsdatei { $path } ist zu groß zum Lesen
error-session-busy = eine andere Sitzung wird gerade wiederhergestellt; warten Sie, bis sie fertig ist
error-session-selection = Wählen Sie mindestens ein Fenster aus.
error-session-name = ein Sitzungsname besteht aus Kleinbuchstaben, Ziffern und Bindestrichen, höchstens 64 Zeichen
error-session-write = die Sitzungsdatei { $path } konnte nicht gespeichert werden; die vorherige Datei bleibt erhalten
error-session-partial = die Sitzung { $name } wurde nur teilweise wiederhergestellt

error-access-store-unavailable = Die Platz-Anmeldedaten können auf diesem Computer weder gelesen noch gespeichert werden.
ui-preferences-license-deactivate = Diesen Computer deaktivieren

ui-setting-on = an
ui-setting-off = aus
ui-setting-changed = Geändert · { $label }: { $old } → { $value }
ui-setting-undone = Rückgängig{ $page }: { $label } → { $value }.
ui-setting-empty = Nichts rückgängig zu machen.
ui-restore-page = Diese Seite zurücksetzen…
ui-restore-confirm = Zurücksetzen ({ $count })
ui-restore-standard = Alle Einstellungen haben den Standardwert.
ui-restore-count = Geänderte Einstellungen: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = Nur diese Einstellungen ändern sich:
ui-restore-rules = Ihre Regeln bleiben erhalten.
ui-restore-done = { $page } — Standardwerte wiederhergestellt ({ $count }).
ui-setting-undo-in-area = Kehren Sie zu „{ $area }“ zurück, um diese Änderung rückgängig zu machen.
ui-setting-stale = Eine spätere Änderung wurde beibehalten.
ui-restore-unreadable = Prüfen Sie unlesbare Tastenkürzel in der Datei.
ui-setting-unbound = Kein Kürzel
ui-setting-cycle = Ihr Zyklus
ui-restore-safe = Regeln, Layouts, Sitzungen und Profile bleiben erhalten.
ui-setting-cycle-removed = „{ $name }“ wurde aus dem Zyklus entfernt.
ui-setting-cycle-added = „{ $name }“ wurde zum Zyklus hinzugefügt.
ui-setting-cycle-moved = „{ $name }“ steht im Zyklus jetzt an Position { $position }.


ui-command-restore-window-positions = Anordnen beenden und Fenster zurücksetzen
hud-windows-restored =
    Die Fenster sind wieder an ihrem Platz
    Tessera ordnet die Fenster nicht mehr an.
hud-windows-already =
    Die Fenster sind bereits an ihrem Platz
    Tessera ordnet die Fenster nicht mehr an.
hud-windows-empty =
    Es gibt keine Fenster zum Zurücksetzen
    Tessera ordnet die Fenster nicht mehr an.
hud-windows-unavailable =
    Die Fenster sind noch nicht zurückgesetzt
    Tessera ordnet die Fenster nicht mehr an, kann sie aber gerade nicht lesen. Versuchen Sie es gleich noch einmal.
ui-arrange-again = Erneut anordnen
hud-arrange-tray = Wählen Sie im Infobereich „{ $entry }“.

ui-working-progress = { $name } — { $placed } von { $total } am Platz
ui-working-moving = { $app } wird verschoben
ui-working-opening = { $app } wird geöffnet
ui-working-checking = Fehlende Fenster werden geprüft
ui-working-cancel = Abbrechen
ui-working-done = Alles ist am Platz.
ui-working-stopped = Abgebrochen. Verschobene Fenster bleiben am Platz.
ui-working-monitor = Monitor getrennt. Hauptmonitor wird verwendet.
ui-working-closed = Geschlossen und Start deaktiviert.
ui-working-missing = Anwendung nicht installiert.
ui-working-timeout = Kein Fenster erschien rechtzeitig.
ui-working-workspace = Arbeitsfläche nicht verfügbar.
ui-working-failed = Fenster konnte nicht geöffnet oder verschoben werden.
ui-working-canceled = Vor diesem Fenster abgebrochen.
ui-working-moved-by-user = Sie haben dieses Fenster verschoben. Es bleibt dort.
ui-working-retry = Erneut versuchen
ui-working-license = Zum Öffnen ist Tessera Pro erforderlich. Alle Fenster sind unverändert. Die Sitzung bleibt gespeichert.
ui-working-close = Schließen



ui-section-application-updates = Aktualisierungen
ui-label-notify-new-version = Über neue Versionen informieren
ui-help-notify-new-version = Tessera liest täglich die öffentliche Versionsliste. Es sendet keine Kennung. Wie bei jeder Website sieht der Server Ihre Internetadresse.
ui-label-running-version = Installierte Version { $version }
ui-button-check-new-version = Jetzt prüfen
ui-new-version-never = Noch nicht geprüft.
ui-new-version-reading = Prüfung läuft…
ui-new-version-none = Sie haben die neueste Version.
ui-new-version-failed = Die Versionsliste konnte nicht gelesen werden. Prüfen Sie Ihre Internetverbindung und versuchen Sie es erneut.
ui-new-version-available = Tessera { $version } ist verfügbar
ui-new-version-card = Sie verwenden { $version }. Die Seite mit den Änderungen öffnet sich im Browser.
ui-button-new-version-notes = Neuerungen ansehen
hud-new-version = Sie verwenden { $version }. Tessera lädt nichts herunter und installiert nichts. Siehe Info und Diagnose.
ui-unavailable-new-version-flatpak = Das Tessera-Flatpak hat keinen Netzwerkzugriff und sucht daher nicht nach neuen Versionen.

error-config-paused = Zum Ändern der Einstellungen die Datei korrigieren
error-window-stopped = Tessera ordnet nicht mehr an: Der Kontakt zum Fenstersystem ging verloren
ui-config-back = Konfiguration gelesen: Anordnung fortgesetzt. Tessera hat die korrigierte Datei ohne Neustart gelesen.
ui-config-off = Konfiguration gelesen. Anordnung bleibt aus: Die Datei enthält „tiling-enabled: false“.
ui-config-paused = Anordnung pausiert
ui-config-line = Konfigurationsfehler in Zeile { $line }
ui-config-setting = Die Konfigurationsdatei enthält einen ungültigen Wert für { $setting }
ui-config-read = Tessera kann die Konfiguration nicht lesen
ui-config-paused-detail = Anordnung pausiert.
ui-config-unchanged = Tessera hat die Datei nicht geändert.
ui-config-open = Datei öffnen
ui-config-preferences = Einstellungen öffnen
ui-config-unmoved = Kein Fenster verschoben. Datei unverändert.
ui-config-tray = Anordnung pausiert: Fehler in Zeile { $line }
ui-config-resumed = Tessera ordnet wieder an
ui-config-restarted = Tessera wurde neu gestartet
ui-config-still = Die Fenster bleiben an ihrem Platz.
ui-config-retry = Die Datei wurde erneut gelesen und enthält noch einen Fehler.
ui-config-retry-line = Die Datei wurde erneut gelesen. Der Fehler in Zeile { $line } besteht weiterhin.
ui-config-detail = Tessera versteht diese Zeile nicht: { $detail }
ui-config-lost = Kein Kontakt zum Fenstersystem: Die Anordnung ist angehalten. Starten Sie Tessera neu.
ui-config-no-contact = Kein Kontakt
ui-config-state-paused = Pausiert
ui-config-stopped = Anordnung angehalten
ui-config-tray-stopped = Anordnung angehalten: kein Kontakt zum Fenstersystem
ui-config-login-read = Anordnung pausiert: Tessera kann die Konfiguration nicht lesen
ui-config-login-setting = Anordnung pausiert: ungültiger Wert für { $setting }
ui-config-login-line = Anordnung pausiert: Fehler in Zeile { $line } der Konfiguration


hud-problem-sizes = Fenstergrößen konnten nicht gespeichert werden.
hud-problem-disk = Der Datenträger ist voll oder der Ordner ist schreibgeschützt.
hud-problem-keys = { $count ->
    [one] Das System hat ein Tastenkürzel abgelehnt.
   *[other] Das System hat { $count } Tastenkürzel abgelehnt.
    }
hud-problem-held = Ein anderes Programm verwendet möglicherweise dieselben Tasten.
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera, Warnung: { $text }
hud-spoken-error = Tessera, Fehler: { $text }
hud-notified-error = Fehler: { $text }
hud-problem-settings = { $count ->
    [one] Eine Einstellung der Datei wurde nicht verwendet
   *[other] { $count } Einstellungen der Datei wurden nicht verwendet
    }
hud-problem-first = Die erste Fensteranordnung ist fehlgeschlagen.
hud-problem-start = { $count } Hinweise beim Start
hud-problem-held-count = { $count } Hinweise während der Präsentation
hud-problem-count = { $count } Hinweise
hud-problem-see = Siehe Info und Diagnose.
ui-problem-view = Probleme anzeigen
ui-problem-unknown = Tessera kennt „{ $setting }“ nicht.
ui-problem-unknown-title = Unbekannte Einstellung in der Konfigurationsdatei
ui-problem-value = Tessera kann den Wert von „{ $setting }“ nicht verwenden.
ui-problem-value-title = Ungültiger Wert in der Konfigurationsdatei
ui-problem-rest = { $text } Die anderen Einstellungen gelten.
ui-problem-retry = Erneut versuchen
ui-problem-file = In Datei anzeigen
ui-problem-arrange = Neu anordnen
ui-problem-log = Tessera-Protokoll
ui-problem-open = Protokollordner öffnen
ui-problem-register = Erneut registrieren
ui-problem-reread = Korrigiert, erneut lesen
ui-problem-saved = Größen und Layouts gespeichert.
ui-problem-failed = Speichern weiterhin nicht möglich.
ui-problem-registered = Tastenkürzel registriert.
ui-problem-read = Datei fehlerfrei eingelesen.
ui-problem-arranged = Fenster angeordnet.
ui-problem-no-answer = Ein Fenster hat nicht rechtzeitig geantwortet. Die Fenster blieben an ihrem Platz.

ui-integration-action-enable = Aktivieren…
ui-integration-retry = Erneut versuchen…
ui-integration-result-on = Installiert und aktiv.
ui-integration-script-title = KWin-Skript (KDE Plasma)
ui-integration-script-description = Lässt Tessera Fenster unter KDE Plasma Wayland auflisten, fokussieren, verschieben und in der Größe ändern. Es wird nur auf Ihren Wunsch installiert.
ui-integration-script-missing = Die Integration für KDE Plasma fehlt
ui-integration-script-question-enable = Die Integration für KDE Plasma aktivieren?
ui-integration-script-question-install = Die Integration für KDE Plasma installieren?
ui-integration-script-question-remove = Die Integration für KDE Plasma entfernen?
ui-integration-script-question-update = Die Integration für KDE Plasma aktualisieren?
ui-integration-script-old = Die Integration für KDE Plasma passt nicht zu dieser Version von Tessera
ui-integration-script-off = Die Integration für KDE Plasma ist deaktiviert
ui-integration-script-waiting = Warten auf Antwort von KWin.
ui-integration-script-consent-install = Das Tessera-Skript für KWin nach { $path } installieren? Es lässt Tessera Ihre Fenster unter KDE Plasma Wayland auflisten, fokussieren, verschieben und in der Größe ändern. Tessera aktiviert es in den Einstellungen von KWin (kwinrc). Bei aktiver Anordnung werden Ihre Fenster direkt danach angeordnet. Sonst wird nichts geändert.
ui-integration-shell-missing = Die Integration für GNOME fehlt
ui-integration-shell-question-enable = Die Integration für GNOME aktivieren?
ui-integration-shell-question-install = Die Integration für GNOME installieren?
ui-integration-shell-question-remove = Die Integration für GNOME entfernen?
ui-integration-shell-question-update = Die Integration für GNOME aktualisieren?
ui-integration-shell-old = Die Integration für GNOME passt nicht zu dieser Version von Tessera
ui-integration-shell-off = Die Integration für GNOME ist deaktiviert
ui-integration-shell-waiting = Warten auf Antwort von GNOME Shell.
ui-integration-script-consent-remove = Das Tessera-Skript für KWin deaktivieren und { $path } löschen? Tessera ordnet dann keine Fenster mehr unter KDE Plasma Wayland an.
cli-kwin-script-enable-failed = KWin hat es nicht aktiviert ({ $detail }). Aktivieren Sie es in den Systemeinstellungen auf der Seite „KWin-Skripte“.
cli-kwin-script-cleanup-warning = Ein Aufräumschritt konnte nicht abgeschlossen werden ({ $detail }). Prüfen Sie die Seite „KWin-Skripte“ in den Systemeinstellungen.
cli-gnome-ext-next-login = Melden Sie sich ab und wieder an, um sie zu aktivieren.
ui-control-unavailable-integration = Tessera erreicht den Fenstermanager noch nicht. Was fehlt, sehen Sie auf der Seite „Arbeitsflächen und Fenster“.
ui-integration-paused = Die Fensteranordnung ist pausiert.
cli-kwin-script-next-login = Melden Sie sich ab und wieder an, um es zu aktivieren.
ui-integration-missing-detail = Ohne die Integration kann Tessera keine Fenster verschieben.
ui-integration-old-detail = Mit der installierten Version kann Tessera keine Fenster verschieben.
ui-integration-off-detail = Bei deaktivierter Integration kann Tessera keine Fenster verschieben.
ui-integration-installing = Integration wird installiert…
ui-integration-updating = Integration wird aktualisiert…
ui-integration-enabling = Integration wird aktiviert…
ui-integration-install-failed = Installation der Integration fehlgeschlagen
ui-integration-update-failed = Aktualisierung der Integration fehlgeschlagen
ui-integration-enable-failed = Aktivierung der Integration fehlgeschlagen
ui-integration-tray-install = Integration installieren…
ui-integration-tray-update = Integration aktualisieren…
ui-integration-tray-enable = Integration aktivieren…
ui-integration-confirm-update = Aktualisieren
ui-integration-confirm-enable = Aktivieren

ui-command-show-shortcuts = Tastenkürzel auf dem Bildschirm anzeigen
ui-tray-shortcuts = Tastenkürzel anzeigen
ui-panel-hold = Halten und drücken
ui-panel-toggle = öffnet und schließt
ui-panel-close = schließt
ui-panel-change = Tastenkürzel ändern…
ui-panel-active = aktiv
ui-panel-title = Tastenkürzel
ui-panel-layouts = Anordnungen
ui-panel-windows = Fenster
ui-panel-monitors = Monitore
ui-panel-areas = Monitore und Arbeitsflächen
ui-panel-line-size = Hauptbereich: kleiner · größer
ui-panel-line-count = Hauptfenster: mehr · weniger
ui-panel-line-focus = Fokus: vorheriges · nächstes
ui-panel-line-swap = Tauschen: vorheriges · nächstes
ui-panel-line-focus-main = Hauptfenster fokussieren
ui-panel-line-swap-main = Mit Hauptfenster tauschen
ui-panel-line-float = Schweben oder anordnen
ui-panel-line-tiling = Anordnung ein- oder ausschalten
ui-panel-line-focus-side = Fokus: vorheriger · nächster
ui-panel-line-focus-number = { $count ->
        [2] Monitor { $first } oder { $last } fokussieren
       *[other] Monitor { $first } bis { $last } fokussieren
    }
ui-panel-line-move-side = Verschieben: vorheriger · nächster
ui-panel-line-move-number = { $count ->
        [2] Auf Monitor { $first } oder { $last } verschieben
       *[other] Auf Monitor { $first } bis { $last } verschieben
    }
ui-panel-line-area-side = Auf benachbarte Arbeitsfläche verschieben
ui-panel-line-area-number = { $count ->
        [2] Auf Arbeitsfläche { $first } oder { $last } verschieben
       *[other] Auf Arbeitsfläche { $first } bis { $last } verschieben
    }



ui-welcome-title = Willkommen bei Tessera
ui-welcome-intro = Tessera ordnet offene Fenster so an, dass sie einander nicht verdecken.
ui-welcome-before = Vorher
ui-welcome-after = Nachher: { $layout }
ui-welcome-five = Fünf Tastenkürzel für den Einstieg
ui-welcome-all = Alle Tastenkürzel
ui-welcome-login = Tessera bei der Anmeldung öffnen
ui-welcome-arrange = Meine Fenster anordnen
ui-welcome-later = Jetzt nicht
ui-welcome-permission = Zugriff erlauben…
ui-welcome-missing = Die Berechtigung für Bedienungshilfen fehlt
ui-welcome-missing-detail = Ohne sie kann Tessera keine Fenster verschieben.
ui-welcome-missing-asked = Aktivieren Sie Tessera in den Systemeinstellungen unter Datenschutz & Sicherheit → Bedienungshilfen.
ui-welcome-missing-asked-override = Aktivieren Sie Tessera in den Systemeinstellungen unter Datenschutz & Sicherheit → Umgehen von Schutzfunktionen für System und Apps.
ui-welcome-connecting = Warten auf eine Antwort der Fensterverwaltung.
ui-welcome-wait = Warten auf Ihre Antwort
ui-welcome-granted = Kein Fenster wurde verschoben. Tessera wartet auf Ihre Antwort.
hud-tiling-left-off = Tessera ist geöffnet und die Anordnung ist deaktiviert
hud-first-arrangement = Ihre Fenster sind angeordnet
ui-welcome-tray = Tessera-Menü im Infobereich
ui-welcome-menu = Tessera-Menü in der Menüleiste
ui-welcome-tooltip = Tessera wartet auf Ihre Antwort, bevor es die Fenster anordnet
ui-welcome-unavailable = Der automatische Start ist nicht verfügbar.
ui-welcome-installed = Integration installiert
ui-welcome-relogin = Melden Sie sich ab und wieder an. Öffnen Sie anschließend Tessera, um Ihre Fenster anzuordnen.
ui-welcome-open = Willkommen öffnen
ui-swap-offer-title = Dieser Tausch passt hier nicht
ui-swap-conflict-column = { $first } und { $second } passen nicht in dieselbe Spalte.
ui-swap-conflict-row = { $first } und { $second } passen nicht in dieselbe Zeile.
ui-swap-conflict-one-column = Die Fenster von { $app } passen nicht in dieselbe Spalte.
ui-swap-conflict-one-row = Die Fenster von { $app } passen nicht in dieselbe Zeile.
ui-swap-conflict-anonymous = Eine Anwendung
ui-swap-conflict-single = { $app } passt nicht in den zugewiesenen Bereich.
ui-swap-conflict-unknown = Diese Fenster passen hier nicht zusammen.
ui-swap-offer-fits = In dieser anderen Anordnung passen sie.
ui-swap-offer-outside = Diese Anordnung ist nicht in Ihrem Zyklus.
ui-swap-offer-incomplete = Tessera konnte die Prüfung anderer Anordnungen nicht abschließen.
ui-swap-offer-no-fit = { $count ->
    [one] Keine andere Anordnung bietet Platz für das Fenster.
   *[other] Keine andere Anordnung bietet Platz für die { $count } Fenster.
    }
ui-swap-offer-apply = Diese Anordnung verwenden und tauschen
ui-swap-offer-dismiss = Verwerfen
ui-swap-offer-undo = Rückgängig
ui-swap-offer-receipt = { $first } und { $second } haben die Plätze getauscht.
ui-swap-offer-receipt-one = Die Fenster von { $app } haben die Plätze getauscht.
ui-swap-offer-now = Jetzt
ui-swap-offer-suggested = Vorgeschlagen
ui-swap-offer-description-now = Aktuelle Anordnung: { $layout }.
ui-swap-offer-description-suggested = Vorgeschlagene Anordnung: { $layout }.
ui-swap-offer-open-layouts = Öffnen Sie Anordnungen, um zu antworten.

error-profile-time-missing = Der Zeitangabe fehlt { $key }.
