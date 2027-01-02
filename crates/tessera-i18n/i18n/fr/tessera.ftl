# Machine-assisted translation; pending native-speaker review.
#
# French messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = Français
language-direction = ltr

ui-tray-state-on = Organisation active
ui-tray-state-off = Organisation désactivée
ui-tray-organize = Organiser les fenêtres
ui-tray-give-permission = Donner l’autorisation…
ui-tray-layout = Disposition : { $layout }
ui-tray-layout-in = Disposition sur { $where }
ui-tray-profile = Profil
ui-tray-profile-automatic = Automatique
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = Organisation en pause : autorisation d’accessibilité manquante
ui-feedback-open-permissions = Donner l’autorisation…
ui-tray-preferences = Préférences…
ui-tray-quit = Quitter Tessera
ui-verbatim = { $value }
ui-tray-help = Aide
ui-tray-about = À propos et diagnostic
ui-tray-copy-report = Copier le rapport
ui-tray-reset-layouts = Restaurer les dispositions depuis la configuration…
ui-tray-relaunch = Relancer Tessera
error-ui-clipboard-failed = impossible de copier le rapport dans le presse-papiers ({ $reason })
error-ui-license-open-failed = impossible d’ouvrir la page de la licence ({ $reason })
error-ui-clipboard-no-display = impossible de copier le rapport dans le presse-papiers : aucun écran disponible
error-ui-clipboard-not-kept = impossible de copier le rapport dans le presse-papiers : le compositeur n’a pas conservé le texte copié
ui-tray-tooltip = Tessera : { $state }, disposition { $layout }
ui-tray-tooltip-permission = Tessera : organisation en pause, autorisation d’accessibilité manquante
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = la zone de notification n’est pas prise en charge sur la plateforme : { $platform }
error-tray-service-unavailable = service de la zone de notification indisponible : { $reason }
error-tray-spawn-failed = échec du lancement du service de la zone de notification : { $reason }

error-layout-empty-area = la zone est vide après l’application des marges
error-layout-invalid-main-pane-count = le nombre de fenêtres dans la zone principale doit être au moins égal à 1
error-layout-invalid-main-pane-ratio = la proportion de la zone principale doit être une valeur finie comprise entre 0 et 1
error-layout-degenerate-geometry = la zone est trop petite pour la disposition demandée
error-layout-floors-exceed-area = les fenêtres ne tiennent pas dans la zone à leur taille minimale
error-control-stored-no-room = la valeur est enregistrée, mais aucune fenêtre n’a bougé : les fenêtres de l’écran ne tiennent pas


ui-workspace-name = Espace de travail { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = le fichier de configuration n’est pas un YAML valide
error-config-unknown-layout = la configuration mentionne une disposition que cette version ne fournit pas
error-config-unsupported-key = Tessera ne connaît pas ce réglage
error-config-missing-file = aucun fichier de configuration n’a été trouvé à l’emplacement attendu
error-config-read-failed = le fichier de configuration n’a pas pu être lu
error-config-save-failed = le fichier de configuration n’a pas pu être enregistré
error-config-serialize-failed = la configuration n’a pas pu être reconvertie en fichier
error-config-save-not-editable = le fichier de configuration ne peut pas être modifié sur place ; il est resté inchangé
error-config-saved-unsynced = le fichier de configuration a été écrit, mais sa persistance n’a pas pu être confirmée ; la configuration écrite est en vigueur
error-config-changed-during-save = le fichier de configuration a changé pendant l’enregistrement ; rien n’a été écrit
error-config-invalid-regex = l’expression rationnelle du titre de la fenêtre est invalide
error-config-invalid-workspace-assignment = une affectation de fenêtres aux espaces de travail est mal formée et n’a pas été appliquée
error-config-invalid-workspace-layout = une option de disposition d’espace de travail est hors limites ou mal formée et n’a pas été appliquée
error-config-layout-workspace-index = une disposition d’espace de travail enregistrée a pour clé autre chose qu’un numéro d’espace de travail
error-config-layout-unknown = une disposition d’espace de travail enregistrée nomme la disposition { $layout }, que cette version ne fournit pas
error-config-layout-missing = une entrée de disposition d’espace de travail enregistrée n’a aucune disposition valide
error-config-layout-ratio = une disposition d’espace de travail enregistrée a un ratio du volet principal hors limites : { $got }
error-config-layout-count = une disposition d’espace de travail enregistrée a un nombre de fenêtres du volet principal inférieur à 1 : { $got }
error-config-layout-shape = une entrée de disposition d’espace de travail enregistrée doit être un nom de disposition ou une table, trouvé : { $got }
error-config-layout-outputs-shape = les dispositions par écran d’un espace de travail doivent associer des noms d’écran à des dispositions, trouvé : { $got }
error-config-layout-splits-shape = les positions de division d’un espace de travail doivent associer des noms d’écran à des listes, trouvé : { $got }
error-config-layout-splits-range = les positions de division doivent être des entiers de { $low } à { $high }, trouvé : { $got }
error-config-layout-flips-shape = les divisions inversées d’un espace de travail doivent associer des noms d’écran à des listes de true et false, trouvé : { $got }
error-config-legacy-glob-window-title = les motifs de titre de fenêtre exigent des expressions rationnelles ; mettez à jour manuellement les motifs glob hérités
error-config-unknown-language = la configuration indique une langue que cette version ne fournit pas ; la langue du système est utilisée
error-config-unknown-preference-value = la configuration donne à un réglage une valeur que cette version ne connaît pas ; sa valeur par défaut est utilisée
error-config-unknown-layout-shortcut = Le raccourci { $field } nécessite une disposition intégrée.
error-config-invalid-shortcut = la configuration des raccourcis est invalide
error-config-invalid-chord-empty = le raccourci de { $field } a un modificateur, une touche ou un groupe de modificateurs vide
error-config-invalid-chord-unknown-group = le raccourci de { $field } utilise le groupe de modificateurs non défini { $group }
error-config-invalid-chord-duplicate-group = le raccourci de { $field } utilise deux fois le groupe de modificateurs { $group }
error-config-invalid-chord-unknown-key = le raccourci de { $field } utilise la touche non définie { $key }
error-config-invalid-expected-mod-and-key = le raccourci de { $field } doit avoir un groupe de modificateurs et une touche, tous deux en texte
error-config-invalid-expected-binding-value = le raccourci de { $field } doit être false ou une table avec un groupe de modificateurs et une touche
error-config-invalid-extension-shadows-chord = les champs supplémentaires de { $field } ne doivent pas utiliser les noms mod ou key
error-config-invalid-expected-modifier-list = le groupe de modificateurs { $field } doit être une liste
error-config-invalid-expected-modifier-strings = le groupe de modificateurs { $field } ne doit contenir que des valeurs de texte
error-config-invalid-default-binding-removed = le raccourci { $field } a été retiré ; désactivez-le plutôt
error-config-invalid-unknown-command = { $field } n’est pas une commande de cette version
error-config-invalid-duplicate-chord = le raccourci de { $field } est déjà utilisé par une autre commande
error-config-invalid-expected-sequence = { $field } doit être une liste
error-config-invalid-expected-identity-or-mapping = chaque entrée de { $field } doit être un identifiant ou une table
error-config-invalid-expected-window-title-strings = les titres de fenêtre de { $field } doivent être du texte
error-config-invalid-expected-window-title-sequence = les titres de fenêtre de { $field } doivent être une liste
error-config-invalid-expected-identity = chaque entrée de { $field } a besoin d’un identifiant ou d’une identité non vide
error-config-invalid-unrecognized-identity-keys = une entrée de { $field } utilise des clés d’identité inconnues ({ $found }) ; clés acceptées : { $accepted }
error-config-invalid-unmatched-extension-template = une règle de { $field } a des champs supplémentaires et serait perdue ; retirez-la d’abord explicitement
error-config-invalid-preference-type = le réglage { $field } a une valeur d’un mauvais type
error-config-invalid-preferences-unreadable = les réglages de { $field } ne peuvent pas être lus: { $detail }
error-config-invalid-percentage-out-of-range = le réglage { $field } doit être un pourcentage de { $min } à { $max }
error-config-invalid-null-value = le réglage { $field } ne peut pas être nul
error-config-invalid-resize-step-refused = le réglage { $field } n'accepte pas de pas de redimensionnement
error-config-invalid-layouts-refused = le réglage { $field } n'accepte pas de dispositions
# --- Application startup and runtime diagnostics ---

error-app-config-path = le chemin du fichier de configuration n’a pas pu être déterminé
error-app-config-migration = Impossible de déplacer la configuration vers son nouveau dossier
error-app-config-load = le fichier de configuration n’a pas pu être chargé
error-app-config-save = le fichier de configuration n’a pas pu être enregistré
error-app-config-save-open = Impossible d’enregistrer. La modification s’applique maintenant et Tessera réessaie. Si vous rechargez la configuration avant, la modification est perdue.
log-info-app-config-defaults = aucun fichier de configuration trouvé ; utilisation des valeurs par défaut intégrées
log-info-app-config-migrated = configuration déplacée de { $from } vers { $to }
log-info-app-config-linked = configuration liée de { $from } vers { $to }
log-warning-app-config-duplicate = configuration trouvée dans { $former } et dans { $current } : celle de { $current } est conservée
log-warning-app-language-override = la langue demandée n’est pas prise en charge ; utilisation de l’anglais
error-app-backend = le moteur de gestion des fenêtres n’a pas pu être initialisé
error-app-backend-runtime = le moteur de gestion des fenêtres n’a pas pu terminer l’opération
error-app-backend-unsupported = le moteur de gestion des fenêtres ne prend pas en charge cette opération
error-app-output-without-window = cet écran n’a aucune fenêtre à activer
error-app-backend-unsupported-picker = sélecteur de fenêtre
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = la capacité requise pour cette opération n’est pas disponible dans cette session
error-app-backend-missing-operation = le moteur de gestion des fenêtres n’offre pas une opération dont l’organisation a besoin
error-app-tiling-needs-permission = L’organisation a besoin de l’autorisation d’accessibilité, qui n’a pas encore été accordée.
error-app-kwin-service-name-taken = un autre processus possède déjà app.tesseratiling.Tessera.KWin sur le bus de session, donc le script KWin lui parlerait à la place de Tessera ; arrêtez ce processus puis redémarrez Tessera
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = impossible de se connecter à l’affichage X11
error-app-unavailable-x11-screen = la configuration X11 ne répertorie aucun écran
error-app-unavailable-ewmh-atoms = les atomes EWMH n’ont pas pu être lus
error-app-unavailable-wm-check-absent = aucun gestionnaire de fenêtres compatible EWMH n’est en cours d’exécution
error-app-unavailable-wrong-wm = le gestionnaire de fenêtres est { $found } et non { $expected }
error-app-unavailable-wm-query-failed = le nom du gestionnaire de fenêtres n’a pas pu être lu : { $detail }
error-app-unavailable-gnome-extension = L’intégration avec GNOME est absente. Installez-la avec `tessera gnome-extension install`, puis fermez et rouvrez votre session
error-app-unavailable-gnome-extension-incompatible = l'extension d'intégration Wayland de GNOME Shell est incompatible : { $detail }
error-app-unavailable-gnome-extension-unverified = l'extension d'intégration Wayland de GNOME Shell n'est pas vérifiée : { $detail }
error-app-gnome-extension-drifted = l'extension GNOME Shell installée diffère de la copie fournie avec Tessera : { $detail }
error-app-gnome-extension-missing = l'extension GNOME Shell installée est introuvable, elle ne peut donc pas être comparée à la copie fournie : { $detail }
error-app-gnome-extension-unreadable = l'extension GNOME Shell installée ne peut pas être lue : { $detail }
error-app-unavailable-gnome-extension-refused-peer = l'extension d'intégration Wayland de GNOME Shell a refusé ce processus comme contrôleur : { $detail }
error-app-unavailable-kwin-script = L’intégration avec KDE Plasma est absente. Installez-la avec `tessera kwin-script install`
error-app-unavailable-kwin-script-incompatible = le script d’intégration Wayland de KWin est incompatible : { $detail }
error-app-unavailable-kwin-peer-unverified = l’appelant de l’intégration KWin n’est pas vérifié comme étant KWin : { $detail }
error-app-unavailable-missing-operation = la session n’offre pas l’opération { $operation } dont l’organisation a besoin
error-app-unavailable-inspection-failed = la session d’inspection n’a pas pu être ouverte : { $detail }
error-app-unavailable-win32-client = le client Win32 n’a pas pu démarrer : { $detail }
error-app-degraded-physical-outputs = Seuls les écrans physiques sont disponibles ; le regroupement des écrans logiques n’est pas disponible.
error-app-degraded-shortcut-inventory = xfconf-query est absent : les raccourcis XFCE déjà utilisés ne peuvent pas être lus
error-app-degraded-accessibility-permission = autorisation d’accessibilité de macOS non accordée : les fenêtres ne peuvent être ni déplacées ni redimensionnées
error-app-degraded-drag-drop-polled = le suivi du déplacement des fenêtres est moins efficace sur cet affichage
error-app-degraded-kwin-script-drifted = le script KWin installé vient d’une autre version de Tessera : la disposition des fenêtres fonctionne, et la mise à jour du script ajoute les fonctions manquantes, comme le retour des fenêtres sur leur écran branché à un autre port
error-app-degraded-gnome-extension-drifted = l’extension GNOME Shell installée vient d’une autre version de Tessera : la disposition des fenêtres fonctionne, et la mise à jour de l’extension suivie d’une reconnexion ajoute les fonctions manquantes, comme le retour des fenêtres sur leur écran branché à un autre port
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = { $operation } n’est pas implémentée par cet adaptateur
error-app-unsupported-inspection-read-only = une session d’inspection en lecture seule ne prend pas d’instantanés
error-app-unsupported-output-not-connected = l’écran { $output } n’est pas connecté
error-app-unsupported-undocumented-com = cela n’est accessible que par des interfaces COM non documentées, que Tessera n’utilise pas
error-app-unsupported-permission-required = nécessite une autorisation qui n’a pas été accordée
error-app-unsupported-no-public-workspace-api = la plateforme n’a pas d’API publique pour les espaces de travail, et Tessera n’utilise pas d’API privées
error-app-unsupported-no-public-maximize-api = la plateforme n’a pas d’API publique pour maximiser les fenêtres
error-app-unsupported-attribute-not-settable = { $attribute } ne peut pas être défini sur cette fenêtre
error-app-unsupported-attribute-unsupported = { $attribute } n’est pas pris en charge sur cette fenêtre
error-app-unsupported-platform-call = { $call } n’est pas pris en charge (code { $code })
error-app-unsupported-not-applied = l’opération n’a pas été appliquée ({ $reason })
error-app-operation-permission-required = la requête a été refusée : une autorisation est nécessaire
ui-autostart-approval-title = Autorisation requise dans Éléments de connexion
error-app-autostart-requires-approval = Autorisez Tessera dans Réglages Système › Éléments de connexion.
error-app-operation-request-failed = la requête n’a pas pu être transmise
error-app-autostart-failed = le démarrage à l’ouverture de session n’a pas pu être modifié
error-app-operation-confirmation-timeout = la requête n’a pas été confirmée avant l’échéance
error-app-operation-incomplete-observation = la requête n’a été appliquée que partiellement
error-app-operation-superseded = la requête a été remplacée par une plus récente
error-app-operation-external-change = la requête a été devancée par un autre changement
error-app-operation-decorations-refused = la barre de titre et la bordure de cette fenêtre ne peuvent pas être modifiées
error-app-operation-window-fullscreen = une fenêtre en plein écran ne peut être ni déplacée ni redimensionnée
error-app-operation-window-fixed = la fenêtre a une taille fixe et ne peut être ni déplacée ni redimensionnée
error-app-operation-extension-disabled = l’intégration du gestionnaire de fenêtres a été désactivée pendant que la requête était en attente
error-app-operation-stale-epoch = la requête appartenait à une connexion antérieure avec l’intégration du gestionnaire de fenêtres
error-app-operation-window-not-found = la fenêtre n’existe plus
error-app-operation-workspace-not-found = l’espace de travail n’existe pas
error-app-lifecycle = le cycle de vie de l’application n’a pas pu être mené à terme
error-app-decorations-restore = la barre de titre et la bordure d’une fenêtre n’ont pas pu être restaurées
error-app-windows-not-back = certaines fenêtres n’ont pas encore retrouvé leur place. La fenêtre d’une application lente peut encore arriver
error-app-logging-init = la sortie des journaux n’a pas pu être démarrée
error-app-command = la commande d’organisation demandée n’a pas pu être menée à terme
error-command-unavailable = cette version de Tessera n’inclut pas cette commande
error-app-application-id = l’application a un identifiant d’application inattendu
error-app-already-running = Tessera est déjà en cours d’exécution dans cette session
error-app-service-not-running = Tessera n’est pas en cours d’exécution dans cette session, il n’y a donc rien à recharger
error-app-not-running = Tessera n’est pas en cours d’exécution dans cette session. Démarrez-le et réessayez
error-app-starting = Tessera est encore en cours de démarrage et n’a pas pu exécuter la commande. Réessayez dans quelques secondes
error-app-awaiting-desktop = Tessera n’est pas encore connecté au bureau et ne peut donc pas organiser les fenêtres. Il se connecte tout seul ; après un plantage, cela peut prendre une demi-minute. Sinon, exécutez `tessera --debug-info` pour en voir la raison
ui-app-reopen-forwarded = Tessera est déjà en cours d’exécution ; ouverture des Préférences dans l’instance active
error-app-usage = les arguments de la ligne de commande sont invalides
error-app-platform-unsupported = cette plateforme ne prend pas en charge la fonctionnalité demandée
error-app-tray = l’icône de la zone de notification n’a pas pu être affichée
error-app-platform-unsupported-backend = cette session de bureau n’a pas de moteur de gestion des fenêtres
error-app-platform-unsupported-ui = cette plateforme n’a pas de fournisseur d’interface utilisateur
error-app-gui-exe-gui-only = cet exécutable sert uniquement à démarrer Tessera, utilisez la commande tessera pour l’aide et les autres commandes
error-app-command-unknown-output = la commande d’organisation demandée mentionne un écran inconnu
error-app-command-no-window = il n’y a aucune fenêtre active sur laquelle agir
error-app-command-no-tiled-window = il n’y a aucune fenêtre organisée sur l’écran actif
error-app-command-no-output = aucun écran connecté ne correspond à la requête
error-app-command-monitor-without-workspaces = cet écran affiche les mêmes fenêtres sur tous les espaces de travail, la fenêtre reste donc ici
error-app-command-unsupported = cette commande n’est pas prise en charge sur cette plateforme
error-app-command-invalid-value = la commande a reçu une valeur que Tessera ne peut pas utiliser
error-app-command-geometry-refused = la disposition ne peut pas faire tenir les fenêtres dans la zone disponible
error-app-relaunch-current-exe = le chemin de l’exécutable en cours n’a pas pu être lu
error-app-relaunch-exec = Tessera n’a pas pu se relancer lui-même
error-app-not-debug-mode = cette commande n’est pas un mode de diagnostic
error-service-unit-status = systemd a signalé un état de service inattendu
error-service-timeout = le gestionnaire de services n’a pas répondu à temps
cli-debug-info-config-missing = absente
cli-debug-info-config-loaded = chargée, { $diagnostics ->
        [one] { $diagnostics } diagnostic
       *[other] { $diagnostics } diagnostics
    }
cli-debug-info-config-invalid = invalide : { $error }
cli-debug-info-ui-provider-none = aucun ({ $error })
cli-debug-info-ui-override-unused = { $forced } non utilisé
cli-debug-info-monitor-primary = (principal)
cli-debug-info-desktops = { $count } (actuel { $current })
cli-debug-info-desktops-unavailable = indisponible (ce système n’a pas d’API de bureaux)
cli-debug-info-hidden-controls-none = aucun
cli-debug-info-not-implemented = non implémentée par cet adaptateur
cli-debug-info-stage-manager = Stage Manager est activé : les fenêtres masquées dans d’autres scènes peuvent manquer à l’organisation.
cli-debug-info-ui-provider = l’interface utilisateur utilise le fournisseur { $provider }
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] l’interface utilisateur est repassée au fournisseur { $provider }
       *[other] { $forced } n’a pas pu être utilisé ; l’interface utilisateur est repassée au fournisseur { $provider }
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    Usage : tessera [OPTIONS] [COMMANDE]

    Options :
      -h, --help       Affiche ce message d’aide
      --version        Affiche la version
      --preferences    Ouvre les préférences
      --autostart      S’exécute en arrière-plan
      --debug-info     Affiche les informations de diagnostic
      --log, -v        Active la journalisation détaillée

    Commandes :
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = l’application n’a pas pu démarrer correctement
error-service-command = la commande du service n’a pas pu être menée à terme
error-service-entry-exec = l’entrée de démarrage automatique n’a pas de ligne Exec utilisable
error-service-not-installed = le LaunchAgent de Tessera n’est pas installé ; exécutez d’abord "tessera service install"
cli-mcp-disabled = le serveur MCP est désactivé ; définissez mcp-enabled: true dans la configuration
cli-mcp-daemon-not-running = le démon Tessera n’est pas en cours d’exécution ou son écouteur MCP n’a pas démarré, il n’y a donc rien à quoi se connecter
cli-mcp-daemon-closed = le démon Tessera a fermé la connexion sans répondre ; il sert peut-être déjà le nombre maximal d’agents MCP
cli-mcp-daemon-untrusted = le socket MCP de Tessera n’est pas fiable : son dossier ou le socket n’est pas privé pour votre utilisateur (propriétaire ou permissions), ou le processus d’un autre utilisateur a répondu ; rien n’a été relayé
error-service-exit-status = la commande du service s’est terminée avec un code d’erreur
error-service-terminated = la commande du service a été interrompue avant la fin
cli-service-status = LaunchAgent de Tessera : { $plist ->
        [installed] installé
       *[missing] non installé
    } ; { $state ->
        [running] chargé dans launchd et en cours d’exécution (PID { $pid })
        [loaded] chargé dans launchd, arrêté
       *[unloaded] non chargé dans launchd, arrêté
    }
cli-service-status-systemd = Service utilisateur Tessera : { $unit ->
        [installed] installé
       *[missing] non installé
    } ; { $enabled ->
        [enabled] activé
       *[disabled] non activé
    } ; { $state ->
        [running] en cours d’exécution
        [failed] en échec
        [starting] en cours de démarrage
        [stopping] en cours d’arrêt
       *[stopped] arrêté
    }
error-app-preferences-change = la modification des préférences n’a pas pu être appliquée
error-app-preferences-partial = les préférences ont été appliquées partiellement ; la configuration en cours d’exécution ou enregistrée a peut-être changé
error-app-preferences-config = les préférences n’ont pas pu être appliquées à la configuration

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Préférences de Tessera
ui-section-layout = Disposition
ui-section-scope = Portée de l’organisation
ui-section-arrangement = Répartition
ui-section-shortcuts = Raccourcis clavier
ui-section-actions = Actions
ui-label-layout = Disposition par défaut
ui-label-scope = Portée
ui-label-output = Écran
ui-label-independent-per-output = Une disposition par écran
ui-label-padding = Distance aux bords de l'écran
ui-label-padding-slider = Distance aux bords de l’écran (curseur)
ui-tooltip-padding = La même valeur sur les quatre côtés.
ui-disabled-padding-uneven = Les quatre côtés ont des valeurs différentes. Pour les modifier un par un, utilisez « { ui-label-padding-sides } ».
ui-label-padding-sides = Ajuster chaque côté
ui-tooltip-padding-sides = Pour laisser de la place à une barre ou à un panneau d’un seul côté.
ui-label-padding-each-side = Distance de chaque côté
ui-label-padding-top = Haut
ui-label-padding-right = Droite
ui-label-padding-bottom = Bas
ui-label-padding-left = Gauche
ui-label-hud-duration = Durée d'affichage
ui-label-hud-duration-slider = Durée d’affichage (curseur)
ui-tooltip-hud-duration = De 600 à 5000 millisecondes.
ui-label-main-pane-count = Fenêtres dans la zone principale
ui-label-main-pane-ratio = Taille de la zone principale
ui-section-main-pane = Zone principale
ui-label-small-window-threshold = Largeur et hauteur inférieures à
ui-tooltip-small-window-threshold = La largeur et la hauteur doivent toutes deux être sous la valeur.
ui-disabled-small-window-threshold = Pour fixer cette limite, activez « { ui-label-float-small-windows } ».
ui-limit-minimum = Le minimum est { $value }.
ui-limit-maximum = Le maximum est { $value }.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = fenêtres
ui-unit-milliseconds = ms
ui-unit-percent = %
ui-caption-with-unit = { $label } ({ $unit })
ui-help-number-commit = Pris en compte en appuyant sur Entrée ou en quittant le champ.
ui-button-close = Fermer
ui-window-minimize = Réduire
ui-window-maximize = Agrandir
ui-label-rule-app = Application visée
ui-action-scope-all-outputs = Tous les écrans
ui-action-scope-output = Un écran
ui-action-scope-output-named = Écran { $name }
ui-monitor-fallback-name = Écran { $number }
ui-action-arrangement-shared = Disposition partagée entre les écrans
ui-action-arrangement-independent = Disposition indépendante par écran
error-ui-margin-invalid = Les marges acceptent des nombres entiers de 0 à 4294967295.
error-ui-padding-invalid = La distance aux bords de l'écran accepte des nombres entiers de 0 à 4294967295.
error-ui-main-pane-count-invalid = La zone principale accepte de 1 à 32 fenêtres.
error-ui-main-pane-ratio-invalid = La taille de la zone principale accepte des nombres entiers de { $min } à { $max }.
error-ui-small-window-threshold-invalid = Le seuil des petites fenêtres accepte des nombres entiers de { $min } à { $max }.
error-ui-shortcut-accelerator-invalid = Les raccourcis nécessitent un modificateur et une touche, comme <Alt>space.
error-ui-window-rule-invalid = Les règles de fenêtre sont des motifs non vides séparés par des virgules.
error-ui-accent-color-invalid = Les couleurs s'écrivent avec un # et six chiffres hexadécimaux, comme #336699.

ui-layout-tall = Principal à gauche
ui-layout-tall-right = Principal à droite
ui-layout-wide = Principal en haut
ui-layout-two-pane = Deux zones
ui-layout-two-pane-right = Deux zones à droite
ui-layout-three-column-left = Trois colonnes à gauche
ui-layout-middle-wide = Principal au centre
ui-layout-three-column-right = Trois colonnes à droite
ui-layout-four-column-left = Quatre colonnes à gauche
ui-layout-four-column-right = Quatre colonnes à droite
ui-layout-maximized = Maximisé
ui-layout-column = Colonnes
ui-layout-row = Lignes
ui-layout-floating = Flottante
ui-layout-widescreen-tall = Principal à gauche en écran large
ui-layout-widescreen-tall-right = Principal à droite en écran large
ui-layout-bsp = Division binaire
ui-layout-grid = Grille
ui-layout-centered = Centré
ui-layout-adaptive-columns = Colonnes adaptatives

hud-layout-changed = Disposition : { $name }
hud-layout-changed-in = Disposition : { $name } ({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = Disposition
hud-scope-changed = Portée : { $name }
hud-arrangement-changed = Répartition : { $name }
hud-geometry-adjusted = Le gestionnaire de fenêtres a ajusté { $requested } à { $effective }
hud-geometry-rejected = Le gestionnaire de fenêtres a rejeté la géométrie pour { $layout }
hud-window-count = { $count ->
    [one] { $count } fenêtre
   *[other] { $count } fenêtres
}
hud-window-not-placed = Impossible de placer { $app }
hud-mcp-agent-changed = Agents IA connectés : { $count }

hud-window-title = HUD de Tessera
ui-no-output = Aucun écran détecté

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = Application
ui-header-desc-application = Comment Tessera se présente : langue, démarrage, icône et avis.
ui-tab-session = Espaces de travail et fenêtres
ui-header-desc-session = Ce que Tessera organise maintenant. Changez la disposition d’un espace de travail ou déplacez des fenêtres d’ici même.
ui-header-desc-session-monitors = Ce que Tessera organise sur chaque écran. Changez la disposition ou déplacez des fenêtres d’ici même.
ui-tab-layouts = Dispositions
ui-tab-shortcuts = Raccourcis
ui-tab-mouse = Souris

# General preferences pane
ui-label-window-margins = Utiliser des marges entre les fenêtres
ui-tooltip-window-margins = Désactiver n’efface pas la taille choisie.
ui-label-window-margin-size = Taille des marges
ui-label-window-margin-size-slider = Taille des marges (curseur)
ui-tooltip-window-margin-size = Taille des marges entre les fenêtres.
ui-label-smart-window-margins = Supprimer les marges avec une seule fenêtre
ui-tooltip-smart-window-margins = Utilise tout l’espace quand il n’y a qu’une fenêtre.
ui-disabled-smart-window-margins = Pour utiliser cette option, activez « { ui-label-window-margins } ».
ui-label-window-minimum-width = Largeur minimale
ui-tooltip-window-minimum-width = Limite pour une fenêtre organisée. Pour faire flotter les petites fenêtres, voir { ui-tab-rules } → { ui-label-float-small-windows }.
ui-label-window-minimum-height = Hauteur minimale
ui-tooltip-window-minimum-height = Limite pour une fenêtre organisée.
ui-label-window-max-count = Nombre maximal de fenêtres
ui-tooltip-window-max-count = Nombre maximal de fenêtres organisées à la fois.
ui-label-new-windows-to-main = Ouvrir les nouvelles fenêtres dans la zone principale
ui-tooltip-new-windows-to-main = La nouvelle fenêtre entre dans la zone principale de la disposition.
ui-section-return-monitors = Écrans
ui-label-return-monitor = Replacer les fenêtres quand un écran est reconnecté
ui-return-monitor-workspace = Chaque fenêtre ouverte retrouve son écran, son espace de travail et sa position.
ui-return-monitor-place = Chaque fenêtre ouverte retrouve son écran et sa position.
ui-label-follow-space-thrown-windows = Suivre la fenêtre vers l’espace de travail de destination
ui-tooltip-follow-space-thrown-windows = Désactivé, vous restez où vous êtes et la fenêtre part seule.
ui-tooltip-independent-per-output = Désactivé, tous les écrans utilisent la même disposition.
ui-tooltip-independent-per-output-on = Activé, chaque écran a sa propre disposition.
ui-label-disable-padding-on-builtin-display = Supprimer les bordures sur l’écran intégré
ui-tooltip-disable-padding-on-builtin-display = Garde l’espacement sur les écrans externes.
ui-label-restore-layouts-on-launch = Restaurer les dispositions au lancement
ui-tooltip-restore-layouts-on-launch = Rétablit l’organisation de la dernière session.
ui-label-show-tray-icon = Afficher l'icône dans la zone de notification
ui-label-autostart = Lancer à l'ouverture de session
ui-tooltip-show-tray-icon = Sans l'icône, ouvrez Tessera depuis le menu des applications.
ui-label-show-menubar-icon = Afficher l'icône dans la barre des menus
ui-tooltip-show-menubar-icon = Sans l'icône, ouvrez Tessera depuis le Finder ou Spotlight.
ui-tooltip-autostart = Ouvre Tessera automatiquement à l'ouverture du bureau.
ui-label-ignore-menu-bar = Utiliser la zone réservée par les tableaux de bord
ui-label-ignore-menu-bar-gnome = Utiliser la zone réservée par les tableaux de bord de GNOME
ui-label-ignore-menu-bar-plasma = Utiliser la zone réservée par les tableaux de bord de Plasma
ui-label-ignore-menu-bar-xfce = Utiliser la zone réservée par les tableaux de bord de XFCE
ui-label-ignore-menu-bar-windows = Utiliser la zone réservée par les barres de Windows
ui-tooltip-ignore-menu-bar = Les fenêtres peuvent passer sous les panneaux et barres du système.
ui-tooltip-ignore-menu-bar-macos = Peut placer des fenêtres sous la barre des menus et le Dock.
ui-label-enables-layout-hud = Au changement de disposition
ui-tooltip-enables-layout-hud = Affiche le nom et le dessin de la disposition choisie.
ui-label-enables-layout-hud-on-space-change = Au changement d'espace de travail
ui-tooltip-enables-layout-hud-on-space-change = Affiche le nom de l'espace actif.
ui-label-enables-window-count-hud = Inclure le nombre de fenêtres
ui-tooltip-enables-window-count-hud = Ajoute le nombre à l'avis.
ui-label-notification-style = Afficher les avis dans
ui-notification-style-system-help = Elles restent dans le centre de notifications.
ui-notification-style-system = Notifications du système
ui-notification-style-system-macos = Notifications de macOS
ui-notification-style-system-windows = Notifications de Windows
ui-notification-style-system-gnome = Notifications de GNOME
ui-notification-style-system-plasma = Notifications de Plasma
ui-notification-style-system-xfce = Notifications de XFCE
ui-notification-style-overlay-help = Une brève carte au centre de l’écran, avec le schéma de la disposition.
ui-notification-style-hud = Affichage tête haute (HUD)
ui-label-language = Langue
ui-tooltip-language = Le mode automatique suit la langue du système.
ui-language-auto = Automatique (suivre le système)
ui-label-theme = Thème
ui-description-theme = Suivre le système correspond à l’apparence du système.
ui-choice-theme-auto = Suivre le système
ui-choice-theme-light = Clair
ui-choice-theme-dark = Sombre
ui-label-accent-follow = Suivre la couleur du système
ui-description-accent-follow = Utilise la couleur d’accentuation du système. Désactivez pour choisir une couleur.
ui-label-accent-color = Couleur d’accentuation
ui-description-accent-color-locked = Désactivez « Suivre la couleur du système » pour choisir une couleur.
ui-description-accent-color = La couleur utilisée par les accents et les aperçus.
ui-label-window-decorations = Barres de titre et bordures
ui-window-decorations-keep = Conserver sur toutes les fenêtres
ui-window-decorations-hide-tiled = Masquer sur les fenêtres organisées
ui-window-decorations-hide-tiled-help = La fenêtre organisée occupe tout l’espace. Les flottantes gardent les leurs.
ui-unavailable-workspace-move = Ce système ne permet pas de déplacer une fenêtre vers un autre espace de travail, ce n’est donc pas disponible.
ui-workspace-assignments-unsupported = Le système de fenêtres ne permet pas à Tessera d’envoyer une fenêtre vers un espace de travail, les affectations d’espace ne sont donc pas proposées.
ui-decorations-refused-client-side = { $count ->
    [one] Une fenêtre organisée conserve sa barre de titre : elle dessine sa propre barre de titre.
   *[other] { $count } fenêtres organisées conservent leur barre de titre : elles dessinent leur propre barre de titre.
}
ui-decorations-refused-fullscreen = { $count ->
    [one] Une fenêtre organisée conserve ses décorations tant qu’elle est en plein écran ; elles sont masquées ensuite.
   *[other] { $count } fenêtres organisées conservent leurs décorations tant qu’elles sont en plein écran ; elles sont masquées ensuite.
}
ui-decorations-refused-shaped = { $count ->
    [one] Une fenêtre organisée conserve ses décorations : c’est une fenêtre de forme personnalisée, et le gestionnaire de fenêtres ne modifie jamais les décorations d’une telle fenêtre.
   *[other] { $count } fenêtres organisées conservent leurs décorations : ce sont des fenêtres de forme personnalisée, et le gestionnaire de fenêtres ne modifie jamais les décorations de telles fenêtres.
}
ui-decorations-refused-window-type = { $count ->
    [one] Une fenêtre organisée est d’un type que le gestionnaire de fenêtres ne décore jamais (bureau, dock ou écran de démarrage).
   *[other] { $count } fenêtres organisées sont d’un type que le gestionnaire de fenêtres ne décore jamais (bureau, dock ou écran de démarrage).
}

# Layouts preferences pane
ui-label-add-layout = Ajouter une disposition
ui-button-add-layout = Ajouter une disposition…
ui-layouts-added = { $name } ajoutée à la fin du cycle.
ui-label-remove-layout = Retirer { $name } du cycle
ui-label-move-layout = Déplacer { $name }
ui-layouts-move = Déplacer…
ui-layouts-move-start = Placer au début
ui-layouts-move-earlier = Placer avant
ui-layouts-move-later = Placer après
ui-layouts-move-end = Placer à la fin
ui-label-open-custom-layouts-folder = Dossier des dispositions
ui-layouts-custom-error-title = Erreur dans une disposition personnalisée
ui-button-open-custom-layouts-folder = Ouvrir le dossier
ui-button-relaunch-now = Redémarrer maintenant
ui-label-test-notification = Tester l'avis
ui-help-test-notification = Montre maintenant un avis d'exemple, à l'emplacement choisi.
ui-button-test-notification = Tester l'avis
ui-test-notification-message = Les avis de Tessera s'affichent ainsi.
ui-label-window-resize-interval = Pas de redimensionnement
ui-tooltip-window-resize-interval = De combien chaque raccourci agrandit ou réduit la zone principale.
error-ui-window-resize-interval = Saisissez un pourcentage compris entre 1 et 100.

# Floating preferences pane
ui-label-floating-is-blacklist = Fenêtres sans règle
ui-label-float-small-windows = Détacher les petites fenêtres de l’organisation
ui-tooltip-float-small-windows = S’applique à toute application. La largeur et la hauteur doivent être sous la valeur. Le minimum pour organiser se trouve dans { ui-tab-layouts } → { ui-label-window-minimum-width }.

# Mouse preferences pane
ui-label-mouse-follows-focus = Déplacer le pointeur vers la fenêtre activée
ui-tooltip-mouse-follows-focus = Quand vous changez de fenêtre au clavier, le pointeur va en son centre.
ui-label-focus-follows-mouse = Activer la fenêtre sous le pointeur
ui-tooltip-focus-follows-mouse = Survoler une fenêtre change l’endroit où vous tapez.
ui-label-mouse-swaps-windows = Échanger les positions en faisant glisser une fenêtre
ui-tooltip-mouse-swaps-windows = Déposer sur une autre fenêtre échange les deux.
ui-label-mouse-resizes-windows = Ajuster la division en faisant glisser un bord
ui-button-open-shortcuts = Ouvrir Raccourcis
ui-tooltip-mouse-resizes-windows = La séparation entre les fenêtres suit le glissement.
ui-diagram-mouse-follows-focus = Le pointeur saute au centre de la fenêtre activée.
ui-diagram-focus-follows-mouse = La fenêtre sous le pointeur devient la fenêtre active, sans clic.
ui-diagram-mouse-swaps-windows = Deux fenêtres échangent leur place.
ui-diagram-mouse-resizes-windows = La séparation entre deux fenêtres se déplace.

# Debug preferences pane
ui-label-show-debug-info = Afficher les informations de débogage
ui-tooltip-show-debug-info = Détails techniques supplémentaires dans le journal.
ui-button-copy-debug-info = Copier le rapport
ui-tooltip-copy-debug-info = Copie dans le presse-papiers les données de diagnostic du système, de l’écran et des dispositions
ui-preferences-unconnected = Ces réglages ne sont pas encore connectés à cette session. Les modifications ne peuvent pas être enregistrées.
error-ui-preference-number = Saisissez un nombre entier compris entre 0 et 4294967295.
error-ui-adwaita-init-failed = échec de l’initialisation de libadwaita : { $reason }
error-notification-unsupported-platform = les notifications du système ne sont pas prises en charge sur cette plateforme
error-notification-hud-unavailable = la superposition de notification du HUD est indisponible
error-notification-delivery-failed = échec de l’envoi de la notification ({ $reason })
error-notification-server-silent = le serveur de notifications n’a pas répondu à la dernière remise
ui-hint-screen-padding-asymmetric = L’espacement du bord de l’écran diffère selon les côtés ; il est donc affiché tel que configuré et ne peut pas être modifié ici. Modifiez le fichier de configuration pour le changer.
ui-label-floating-applications = Motifs de classe des applications
error-ui-rule-empty = Saisissez un motif non vide et sélectionnez une application avant d’ajouter un titre.
ui-debug-no-snapshot = Aucun instantané de diagnostic n’a été fourni par cette session.
ui-feedback-retry = Réessayer
ui-feedback-retry-saved = Enregistré.
ui-change-no-answer = La session n’a pas répondu à temps ; la modification n’a pas été appliquée.
ui-toast-tiling-on = Organisation activée.
ui-toast-tiling-off = Organisation désactivée.
ui-feedback-retry-failed = Toujours pas enregistré.
ui-feedback-not-saved = Impossible d’enregistrer
ui-feedback-not-saved-detail-hint = Votre modification reste à l’écran, mais n’a pas encore été enregistrée. La raison se trouve dans À propos et diagnostic.
ui-feedback-not-saved-toast = Impossible d’enregistrer. La modification s’applique maintenant, mais n’a pas encore été écrite.
ui-feedback-rule-not-saved-toast = Impossible d’enregistrer. Les règles restent comme avant.
ui-preference-draft-not-saved = Non enregistrée ni confirmée ; la valeur affichée par ce contrôle est un brouillon non appliqué.
ui-preference-pending = { $control }{ "\u00A0" }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = Utilisez des combinaisons de touches GTK telles que <Control><Alt>Return. Videz un champ pour désactiver la commande.
ui-shortcut-disabled = Désactivé
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = Maj
ui-key-super = Super
ui-key-win = Win
ui-key-space = Espace
ui-key-return = Entrée
ui-key-escape = Échap
ui-key-tab = Tab
ui-key-backspace = Retour arrière
ui-key-delete = Suppr
ui-key-insert = Inser
ui-key-home = Début
ui-key-end = Fin
ui-key-page-up = Page préc.
ui-key-page-down = Page suiv.
ui-shortcut-change = Modifier
ui-shortcut-disable = Désactiver
ui-shortcut-dialog-restore = Rétablir par défaut
ui-shortcuts-filter = Rechercher un raccourci
ui-shortcuts-filter-placeholder = Ex. : disposition ou espace
ui-shortcuts-group-layouts = Dispositions
ui-shortcuts-group-windows = Fenêtres
ui-shortcuts-group-monitors = Écrans
ui-shortcuts-group-areas = Espaces de travail
ui-shortcuts-group-session = Session
ui-shortcuts-group-conflicts = Conflits
ui-shortcuts-not-registered-title = Raccourcis non enregistrés
ui-shortcuts-not-registered = Les raccourcis ne sont pas enregistrés auprès du bureau : les conflits n’ont pas pu être vérifiés et les combinaisons peuvent ne pas fonctionner.
ui-shortcuts-integration-disconnected = L’intégration au gestionnaire de fenêtres est déconnectée. Vos modifications sont enregistrées et les raccourcis seront de nouveau enregistrés à sa reconnexion.
ui-shortcuts-filter-all = Tous
ui-shortcuts-filter-primary = Principaux
ui-shortcuts-filter-conflicts = Conflits ({ $count })
ui-shortcuts-more = Plus…
ui-shortcuts-bases-title = Combinaisons de base
ui-shortcuts-bases-summary = les modificateurs que les raccourcis partagent
ui-shortcuts-bases-hint = Chaque raccourci est une combinaison de base plus une touche. Modifier une combinaison de base modifie tous les raccourcis qui l'utilisent.
ui-shortcuts-base = Combinaison de base { $number }
ui-shortcuts-base-uses = { $count ->
        [one] Utilisée par { $count } raccourci.
       *[other] Utilisée par { $count } raccourcis.
    }
ui-shortcuts-base-unset = Non définie. Cochez les touches pour créer.
error-ui-modifier-group-empty = La combinaison de base { $number } demande au moins une touche.
error-ui-modifier-group-in-use = La combinaison de base { $number } est encore utilisée par des raccourcis : { $count }.
error-ui-modifier-group-shift-only = Une combinaison de base demande Ctrl, Alt ou Super.
ui-shortcuts-empty-title = Aucun raccourci trouvé
ui-shortcuts-empty-hint = Essayez un autre nom ou une autre touche.
ui-shortcuts-bases-note = les modificateurs communs aux raccourcis
ui-shortcut-change-for = Modifier le raccourci de { $action }
ui-shortcut-disable-for = Désactiver le raccourci de { $action }
ui-shortcut-restore-default-for = Rétablir le raccourci par défaut de { $action }
ui-shortcut-default-again = Retour au raccourci par défaut, car une autre action utilise les touches : { $names }
ui-shortcut-announce-set = Raccourci de { $action } : { $combination }
ui-shortcut-announce-disabled = Raccourci de { $action } désactivé
ui-shortcut-collision-occupied = Déjà utilisée par { $owner }.
ui-shortcut-collision-occupied-unknown = Déjà utilisée par une autre application.
ui-shortcut-collision-duplicate = Une autre action de Tessera utilise la même combinaison.
ui-shortcut-holder-other-app = Une autre application
ui-shortcut-holder-tessera = Une autre action de Tessera
ui-shortcut-collision-grabbed = Une autre application détient déjà cette combinaison ; elle ne fonctionne donc pas.
ui-shortcut-collision-system = macOS réserve cette combinaison à un raccourci système ; elle ne fonctionne donc pas.
ui-shortcut-collision-unmapped = Le système ne reconnaît pas cette touche ; le raccourci ne fonctionne donc pas.
ui-shortcut-collision-absent = Cette touche est absente de la disposition de clavier actuelle ; le raccourci ne fonctionne donc pas.
ui-shortcut-collision-unmodified = Cette touche saisit du texte ; GNOME ne l’autorise donc pas comme raccourci global sans Ctrl, Alt ou Super. L’entrée reste dans la configuration.
error-ui-shortcut-in-use = Cette combinaison est déjà utilisée par { $owner }.
error-ui-page-control-untitled = Impossible de reconstruire la page : le contrôle { $control } n’a pas de titre.
ui-command-cycle-layout = Disposition suivante
ui-command-cycle-layout-backward = Disposition précédente
ui-command-shrink-main = Rétrécir la zone principale
ui-command-expand-main = Agrandir la zone principale
ui-command-increase-main = Plus de fenêtres dans la zone principale
ui-command-decrease-main = Moins de fenêtres dans la zone principale
ui-command-increase-window-max-count = Augmenter le nombre maximal de fenêtres
ui-command-decrease-window-max-count = Diminuer le nombre maximal de fenêtres
ui-command-custom = Commande de disposition personnalisée { $number }
ui-command-focus-ccw = Donner le focus à la fenêtre précédente
ui-command-focus-cw = Donner le focus à la fenêtre suivante
ui-command-focus-main = Donner le focus à la fenêtre principale
ui-command-focus-screen-ccw = Donner le focus à l’écran précédent
ui-command-focus-screen-cw = Donner le focus à l’écran suivant
ui-command-swap-screen-ccw = Envoyer la fenêtre vers l’écran précédent
ui-command-swap-screen-cw = Envoyer la fenêtre vers l’écran suivant
ui-command-swap-ccw = Échanger avec la fenêtre précédente
ui-command-swap-cw = Échanger avec la fenêtre suivante
ui-command-swap-main = Échanger avec la fenêtre principale
ui-command-reevaluate-windows = Réorganiser les fenêtres maintenant
ui-command-throw-space-left = Envoyer la fenêtre vers l’espace de travail de gauche
ui-command-throw-space-right = Envoyer la fenêtre vers l’espace de travail de droite
ui-command-throw-space = Envoyer la fenêtre vers l’espace de travail { $number }
ui-command-focus-screen = Donner le focus à l’écran { $number }
ui-command-throw-screen = Envoyer la fenêtre vers l’écran { $number }
ui-command-toggle-float = Rendre flottante ou organiser la fenêtre
ui-command-toggle-sticky = Basculer l’épinglage de la fenêtre ayant le focus
ui-command-display-current-layout = Afficher la disposition actuelle
ui-command-toggle-focus-follows-mouse = Basculer « activer la fenêtre sous le pointeur »
ui-command-toggle-tiling = Basculer l’organisation
ui-command-enable-tiling = Activer l’organisation
ui-command-disable-tiling = Désactiver l’organisation
ui-command-select-layout = Sélectionner la disposition { $layout }
ui-command-select-tall-layout = Utiliser Principal à gauche
ui-command-select-wide-layout = Utiliser Principal en haut
ui-command-select-maximized-layout = Utiliser Maximisé
ui-command-select-column-layout = Utiliser Colonnes
ui-command-relaunch = Relancer Tessera

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = Général
ui-nav-label-organization = Organisation
ui-nav-label-input = Saisie
ui-nav-search-placeholder = Rechercher
ui-nav-search-label = Rechercher dans les préférences
ui-nav-sections-label = Rubriques
ui-nav-section-label = Section
ui-nav-back = Retour
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = Annuler
ui-nav-search-no-results = Rien trouvé.
ui-nav-search-no-results-hint = Essayez un autre mot, ou consultez dans À propos et diagnostic ce que ce système permet.
ui-nav-search-nothing-found = Rien trouvé. Essayez un autre mot, ou consultez dans À propos et diagnostic ce que ce système permet.
ui-nav-search-clear = Effacer la recherche
ui-nav-result-in-section = Dans { $section }
ui-nav-search-result-count = { $count ->
    [one] { $count } résultat
   *[other] { $count } résultats
}
ui-footer-autosave-notice = Les modifications valides sont enregistrées automatiquement
# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = Votre cycle de dispositions et où chacune est utilisée.
ui-header-desc-shortcuts = Chaque commande de Tessera peut avoir un raccourci. Cherchez par action ou par touche ; l’enregistrement se fait dans la ligne même.
ui-header-desc-mouse = Chaque option dit ce qui se passe. Chaque geste a un équivalent au clavier.

# Where an adjustment ends up
ui-destination-saved = Enregistré
ui-destination-session = Cette session
ui-destination-unavailable = Indisponible
ui-destination-saved-hint = Cette modification est écrite dans le fichier de configuration et survit à un redémarrage.
ui-destination-session-hint = Cette modification ne s’applique qu’à la session en cours et est oubliée au prochain démarrage.
ui-destination-unavailable-hint = Cette option ne peut pas encore être modifiée, elle reste donc telle quelle.

# Autorisation d’accessibilité de macOS
ui-permissions-title = Autorisations
ui-permission-accessibility-title = Accessibilité
ui-permission-accessibility-purpose = Tessera a besoin de l’accès Accessibilité pour déplacer et redimensionner les fenêtres des autres apps. Sans lui, aucune fenêtre n’est touchée.
ui-permission-status = État : { $state }
ui-permission-state-granted = Accordée
ui-permission-state-denied = Non accordée
ui-permission-state-revoked = Révoquée
ui-permission-state-unknown = Inconnue
ui-permission-granted = Autorisation accordée
ui-permission-granted-tiling-on = Tessera organise vos fenêtres.
ui-permission-granted-tiling-off = L’organisation des fenêtres est désactivée. Pour l’activer, utilisez l’interrupteur de la barre de titre.
ui-permission-revoked-hint = L’accès a été retiré dans Réglages Système. La gestion des fenêtres est suspendue jusqu’à ce qu’il soit de nouveau accordé.
ui-permission-denied-hint = Si vous avez déjà autorisé Tessera et que l’accès n’est toujours pas accordé, dans Confidentialité et sécurité > Accessibilité, retirez Tessera puis ajoutez-le de nouveau.
ui-permission-denied-hint-override = Si vous avez déjà autorisé Tessera et que l’accès n’est toujours pas accordé, dans Confidentialité et sécurité > Ignorer les protections du système et des apps, retirez Tessera puis ajoutez-le de nouveau.
ui-permission-request = Demander l’accès
ui-permission-open-settings = Ouvrir Réglages Système
ui-permission-benefit-arrange = Déplace et redimensionne les fenêtres selon vos dispositions
ui-permission-benefit-no-recording = N'enregistre jamais votre écran
ui-permission-benefit-local = Les informations sur les fenêtres restent sur votre Mac

# Section groups and states
ui-section-mouse-focus = Focus et pointeur
ui-section-mouse-movement = Glisser
ui-section-destination-group = { $title } ({ $destination })
ui-section-general-monitors = Écrans
ui-section-application-notifications = Avis
ui-section-application-language-look = Langue et apparence
ui-section-application-startup-tray = Démarrage et zone de notification
ui-section-spacing-between-windows = Entre fenêtres
ui-section-spacing-screen-edges = Bords de l'écran
ui-section-spacing-usable-area = Zone utilisable
ui-section-spacing-title-bars = Barres de titre
ui-fold-more-options = Plus d’options
ui-fold-spacing-more-summary = Espacement intelligent, écran intégré
ui-spacing-preview-description = Aperçu illustratif de l’espacement
ui-spacing-preview-alt = Aperçu : { $layout } avec une marge de { $gap } { $unit } et une bordure de { $edge } { $unit }
ui-hint-window-margin-stored = Conservé à { $px } { $unit }. S’applique de nouveau quand les marges sont activées.
ui-debug-report-settings = Réglages
ui-section-debug-summary = Session
ui-section-debug-details = Rapport
ui-section-layouts-cycle = Votre cycle
ui-section-layouts-initial = Au démarrage
ui-section-layouts-new-windows = Nouvelles fenêtres et ajustements
ui-section-layouts-capacity = Quand les fenêtres ne tiennent pas
ui-section-layouts-monitors = Écrans
ui-section-layouts-custom = Dispositions personnalisées
ui-layouts-fold-new-windows = où elles s’ouvrent et pas des raccourcis
ui-layouts-fold-capacity = limites et marche à suivre
ui-layouts-fold-custom = dossier des scripts
ui-label-initial-layout = Disposition initiale
ui-tooltip-initial-layout = Utilisée quand aucune disposition n’est mémorisée.
ui-layouts-in-use = Utilisée
ui-layouts-cycle-order = ordre de { $keys }
ui-layouts-add-row = + Ajouter une disposition…
ui-section-layouts-available = Dispositions disponibles
ui-layout-in-cycle = Déjà dans le cycle des dispositions
ui-layout-mark-default = Par défaut
ui-layout-preview-description = Un schéma de la disposition, et non la géométrie réellement appliquée aux fenêtres.
ui-section-layouts-preview = Aperçu
ui-layouts-in-use-in = Utilisée dans { $areas }
ui-layout-tall-description = Fenêtre principale à gauche, les autres empilées à droite.
ui-layout-tall-right-description = Fenêtre principale à droite, les autres empilées à gauche.
ui-layout-wide-description = Fenêtre principale en haut, les autres sur une rangée en dessous.
ui-layout-two-pane-description = Deux fenêtres côte à côte ; les autres restent derrière la seconde.
ui-layout-two-pane-right-description = Fenêtre principale à droite, toutes les autres se partageant le côté gauche.
ui-layout-three-column-left-description = Fenêtre principale dans la colonne de gauche, les autres réparties sur deux colonnes.
ui-layout-middle-wide-description = Fenêtre principale au centre, les autres en colonnes de part et d’autre.
ui-layout-three-column-right-description = Fenêtre principale dans la colonne de droite, les autres réparties sur deux colonnes.
ui-layout-four-column-left-description = Quatre colonnes, avec la fenêtre principale dans la deuxième.
ui-layout-four-column-right-description = Quatre colonnes, avec la fenêtre principale dans la troisième.
ui-layout-maximized-description = Une fenêtre à la fois occupe tout l’écran.
ui-layout-column-description = Fenêtres côte à côte ; la zone principale fixe la largeur des premières.
ui-layout-row-description = Fenêtres empilées ; la zone principale fixe la hauteur des premières.
ui-layout-floating-description = Tessera ne positionne pas les fenêtres dans cette disposition.
ui-layout-widescreen-tall-description = Fenêtres principales en colonnes pleine hauteur à gauche, les autres empilées à droite.
ui-layout-widescreen-tall-right-description = Fenêtres principales en colonnes pleine hauteur à droite, les autres empilées à gauche.
ui-layout-bsp-description = Chaque nouvelle fenêtre coupe en deux l’espace de la précédente.
ui-layout-grid-description = Chaque fenêtre reçoit une part égale de l’écran.
ui-layout-centered-description = Une fenêtre seule est centrée ; avec plusieurs, la principale va au centre.
ui-layout-adaptive-columns-description = Le nombre de colonnes suit la largeur physique de l’écran.
ui-section-empty-shortcuts = Aucun raccourci n’est défini pour cette commande.

# Diagnostics
ui-debug-refresh = Actualiser le diagnostic
ui-debug-refreshed = L’instantané a été actualisé.
ui-debug-copy-confirmed = Le rapport a été copié dans le presse-papiers.
ui-debug-privacy-warning = Ce rapport décrit la session en cours : versions, environnement, état de la session, classes de fenêtres et géométrie. Il n'inclut jamais de titres de fenêtre ni de chemins absolus.
ui-debug-snapshot-missing = Cette session n’a pas encore fourni d’instantané.
ui-debug-snapshot-collected = L’instantané a été collecté depuis la session en cours.
ui-debug-snapshot-failed = L’instantané n’a pas pu être collecté. Les détails ci-dessous décrivent l’interface à la place.
ui-section-debug-problems = Problèmes
ui-section-debug-recovery = Récupération
ui-section-debug-advanced = Journal avancé
ui-debug-recovery-relaunch-keeps = Conserve vos réglages et dispositions enregistrées ; les fenêtres reprennent leur place et Tessera les organise de nouveau.
ui-debug-recovery-reset-layouts-keeps = Remet les dispositions comme le fichier de configuration les définit et réorganise les fenêtres ; vos réglages et le fichier ne changent pas.
ui-reset-layouts-confirm-title = Restaurer les dispositions ?
ui-reset-layouts-confirm-body = Le cycle et les dispositions des espaces de travail reviennent à ce que définit le fichier de configuration. Les règles et les autres préférences restent telles quelles.
ui-reset-layouts-confirm = Restaurer
ui-reset-layouts-cancel = Annuler
ui-reset-layouts-done = Dispositions restaurées. Les règles et les autres préférences ont été conservées.
ui-debug-session-windows = Fenêtres de cette session : { $count }
ui-debug-session-row-layout = Disposition
ui-debug-session-row-windows = Fenêtres organisées
ui-button-debug-open-shortcuts = Voir dans Raccourcis
ui-debug-conflicts-count = { $count ->
    [one] { $count } conflit de raccourci
   *[other] { $count } conflits de raccourci
}
ui-debug-divergence-frame-mismatch = La fenêtre { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } est à { $observed } au lieu de { $requested }. { $exhausted ->
        [true] Tessera a abandonné après { $attempts ->
            [one] { $attempts } tentative
           *[other] { $attempts } tentatives
        }.
       *[other] Tentative { $attempts }.
    }
ui-debug-divergence-still-mapped = La fenêtre { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } est toujours affichée à l’écran bien que Tessera l’ait réduite. { $exhausted ->
        [true] Tessera a abandonné après { $attempts ->
            [one] { $attempts } tentative
           *[other] { $attempts } tentatives
        }.
       *[other] Tentative { $attempts }.
    }
ui-debug-divergence-wrong-workspace = La fenêtre { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } est sur { $observed } au lieu de { $expected }. { $exhausted ->
        [true] Tessera a abandonné après { $attempts ->
            [one] { $attempts } tentative
           *[other] { $attempts } tentatives
        }.
       *[other] Tentative { $attempts }.
    }
ui-debug-divergence-missing = La fenêtre { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } a un ordre en attente mais ne figure plus dans la liste des fenêtres.
ui-debug-observation-stage-snapshot = Échec de la lecture de la liste des fenêtres : { $detail }
ui-debug-observation-stage-event-drain = Échec de la lecture des événements du gestionnaire de fenêtres : { $detail }
ui-debug-observation-stage-workspace-data = Échec de la lecture des espaces de travail : { $detail }
ui-debug-observation-stage-active-window = Échec de la lecture de la fenêtre active : { $detail }
ui-debug-observation-stage-lock-modifier-masks = Échec de la lecture des modificateurs de verrouillage (Verr. maj., Verr. num.) : { $detail }
ui-debug-observation-stage-window-metadata = Échec de la lecture de la classe et du type d’une fenêtre : { $detail }
ui-debug-observation-stage-work-area = Échec de la lecture de la zone utile d’un écran : { $detail }
ui-debug-observation-stage-settle = Échec de la lecture de la réponse à une requête de géométrie : { $detail }
ui-debug-observation-stage-integration = L’intégration du gestionnaire de fenêtres est injoignable et l’organisation est suspendue jusqu’à sa reprise : { $detail }
ui-debug-observation-stage-window-list = Tessera a accès à l’Accessibilité mais n’a pu lire les fenêtres d’aucune autre app. Retirez Tessera dans Réglages Système > Confidentialité et sécurité > Accessibilité, rouvrez Tessera et accordez de nouveau l’accès.
ui-debug-observation-stage-window-list-override = Tessera a accès à l’Accessibilité mais n’a pu lire les fenêtres d’aucune autre app. Retirez Tessera dans Réglages Système > Confidentialité et sécurité > Ignorer les protections du système et des apps, rouvrez Tessera et accordez de nouveau l’accès.
ui-debug-observation-stage-window-read = Tessera ne parvient pas à lire une fenêtre qui échoue encore ({ $detail }) ; il a cessé de l’attendre et la juge désormais sur sa dernière position et taille connues. Fermer puis rouvrir la fenêtre règle généralement le problème.
ui-debug-operation-absent = L’organisation des fenêtres est désactivée. La fonction « { $operation } » est indisponible dans cette session.
ui-operation-window-enumerate = lister les fenêtres
ui-operation-window-observe = observer les fenêtres
ui-operation-window-geometry-read = lire la géométrie des fenêtres
ui-operation-window-move = déplacer les fenêtres
ui-operation-window-resize = redimensionner les fenêtres
ui-operation-window-focus-read = lire la fenêtre active
ui-operation-output-enumerate = lister les écrans
ui-operation-output-geometry-read = lire la géométrie des écrans
ui-operation-output-observe = observer les écrans
ui-debug-config-preferences-undecodable = Les préférences enregistrées sont illisibles ; les valeurs par défaut sont affichées et les valeurs enregistrées sont conservées.
ui-debug-config-bindings-undecodable = Les raccourcis enregistrés sont illisibles ; aucun n’est affiché et les valeurs enregistrées sont conservées.
ui-debug-workspace-index-out-of-range = Une disposition enregistrée mentionne l’espace de travail d’indice { $index }, que ce bureau n’a pas ; elle est ignorée.
ui-debug-workspace-assignment-out-of-range = La fenêtre { $window } est affectée à l’espace de travail d’indice { $index }, que ce bureau n’a pas.
ui-debug-workspace-assignment-without-workspaces = La fenêtre { $window } est affectée à un espace de travail, mais son écran affiche les mêmes fenêtres sur tous.
ui-debug-rule-monitor-unavailable = La règle n’a pas pu déplacer la fenêtre { $window } vers son écran.
ui-debug-rule-workspace-unavailable = La règle n’a pas pu déplacer la fenêtre { $window } vers son espace de travail.
ui-debug-rule-monitor-ambiguous = Plusieurs écrans connectés correspondent à la règle de la fenêtre { $window }.

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = espacement
ui-search-synonym-panels = barre panneau dock chevauche couvre
ui-search-synonym-margins = marges marge
ui-search-synonym-monitors = moniteurs moniteur écrans écran sortie sorties
ui-search-synonym-layouts = dispositions disposition
ui-search-synonym-shortcuts = raccourcis raccourci
ui-search-synonym-floating = flottante flottantes flottant
ui-search-synonym-mouse = souris
ui-search-synonym-debug = débogage
ui-search-synonym-padding = espacement espacements
ui-search-synonym-padding-sides = haut droite bas gauche écran espacement du bord supérieur droit inférieur de l’écran
ui-search-synonym-cycle = cycle
ui-search-synonym-language = langue paramètres régionaux traduction
ui-search-synonym-notifications = notifications notification hud
ui-search-synonym-overflow = dépassement politique excès
ui-search-synonym-overflow-warning = dépassement avertissement alerte annonce
ui-search-synonym-tiling = tuilage tuile mosaïque
ui-search-synonym-main-area = zone principale panneau principal maître
ui-search-synonym-workspaces = espace de travail espaces de travail bureau

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = Déplacer les fenêtres entre espaces
ui-search-entry-move-between-monitors = Déplacer les fenêtres entre écrans
ui-search-entry-follow-to-area = Suivre vers l’espace de destination
ui-search-entry-layouts-cycle = Cycle des dispositions
ui-search-entry-test-rule = Tester une règle avec une fenêtre ouverte
ui-search-entry-area-rules-order = Ordre des règles d’espace
ui-search-entry-window-margins = Marges entre les fenêtres
ui-search-entry-reserved-area = Zone réservée par les tableaux de bord
ui-search-entry-swap-on-drag = Échanger les positions en faisant glisser
ui-search-entry-tray-icon = Icône dans la zone de notification
ui-search-entry-notices = Avis et affichage à l’écran
ui-search-entry-notice-duration = Durée de l’avis à l’écran
ui-search-entry-version-environment = Version et environnement
ui-search-entry-restore-layouts = Restaurer les dispositions

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = Déplacer vers un autre écran
ui-overflow-policy-float = Laisser flottantes
ui-overflow-policy-shrink-neighbors = Rétrécir les voisines
ui-overflow-policy-minimize = Réduire
ui-overflow-policy-label = Au-delà de la limite
ui-overflow-hud-warning-label = Avertir quand la limite est atteinte
ui-overflow-policy-help = Que faire des fenêtres en trop.
ui-overflow-hud-warning-help = Affiche un avis lors de cette action.
hud-overflow-applied = Limite de fenêtres atteinte : { $policy } appliqué à { $window }
hud-size-limit-floated = La fenêtre { $window } ne tient pas dans ses limites de taille et flotte maintenant
hud-windows-do-not-fit = Les fenêtres de l’écran { $output } ne tiennent pas
hud-minimum-size-does-not-fit = La taille minimale des fenêtres définie dans les préférences ne tient pas sur l’écran { $output }
hud-resize-clamped = La fenêtre { $window } a atteint sa limite de taille
hud-reorganized = { $count ->
    [one] { $count } fenêtre en place
   *[other] { $count } fenêtres en place
}
hud-reorganized-nothing = Les fenêtres sont déjà en place
hud-reorganized-returned = De retour dans la disposition : { $windows }
hud-reorganized-waiting = Pas de place dans la disposition : { $windows }
hud-reorganized-blocked = Écran { $output } non organisé : { $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = Aucune fenêtre ouverte n’a été trouvée.
ui-window-picker-unsupported = Ce système de fenêtrage ne peut pas lister les fenêtres ouvertes. Saisissez l’application (classe, identifiant de bundle ou nom) à la main.
ui-window-picker-failed = Les fenêtres ouvertes n’ont pas pu être lues. { $detail }
ui-window-list-error-window-gone = Une fenêtre s’est fermée pendant sa lecture ; réessayez.
ui-window-list-error-protocol = Le système de fenêtrage n’a pas répondu à la requête { $operation } : { $detail }
ui-window-list-error-malformed = Une fenêtre a publié une propriété { $property } non valide : { $detail }
ui-window-list-error-other = Le système de fenêtrage a signalé une erreur : { $detail }
ui-window-picker-no-title = (aucun titre affiché)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = Cliquer sur une fenêtre
ui-tooltip-pick-by-click = Cliquez sur n’importe quelle fenêtre pour renseigner sa classe d’application. Échap annule ; après { $seconds ->
        [one] { $seconds } seconde
       *[other] { $seconds } secondes
    }, la sélection est abandonnée.
ui-click-pick-waiting = Cliquez sur la fenêtre à choisir… Échap annule.
ui-click-pick-cancelled = Aucune fenêtre n’a été choisie.
ui-click-pick-failed = La fenêtre n’a pas pu être choisie. { $detail }
ui-click-pick-unnamed = La fenêtre n’indique pas son application.
ui-click-pick-picked = Fenêtre choisie d’un clic : { $app }. Échap aurait annulé le choix.

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = conflit de raccourcis : { $chord } est déjà associé à { $command }
log-warning-events-session-invalidated = la session a été invalidée ; l’organisation est suspendue jusqu’à l’arrivée d’un instantané validé
log-warning-effects-dropped-session-resync = Les fenêtres ne sont pas organisées pour le moment : Tessera attend de les relire après un changement dans la session. Il reprend de lui-même.
log-warning-events-permission-revoked = l’autorisation d’accessibilité a été retirée ; la gestion des fenêtres est suspendue jusqu’à ce qu’elle soit de nouveau accordée
log-info-events-permission-granted = l’autorisation d’accessibilité a été accordée ; la gestion des fenêtres reprend
log-warning-events-backend-reopen-failed = le backend de gestion des fenêtres n’a pas pu être rouvert après le changement d’autorisation
log-info-backend-experimental = ce backend de gestion des fenêtres est expérimental et n’est pas encore pris en charge
log-warning-shortcut-collision-duplicate = conflit de raccourcis : { $chord } est associé à plus d’une action de Tessera
log-warning-shortcut-collision-grabbed = conflit de raccourcis : { $chord } est déjà utilisé par une autre application
log-warning-shortcut-collision-system = conflit de raccourcis : { $chord } est réservé à un raccourci système
log-warning-shortcut-collision-unresolved = conflit de raccourcis : { $chord } ne peut pas être enregistré : { $reason }
log-warning-shortcut-unresolved-unmapped = la touche n’a aucun keysym connu
log-warning-shortcut-unresolved-absent = la touche est absente de la carte du clavier actuelle
log-warning-shortcut-unresolved-unmodified = la touche saisit du texte et n’a ni Ctrl, ni Alt, ni Super (non prise en charge sous GNOME)

ui-label-per-workspace-layouts = Mémoriser une disposition par espace de travail
ui-label-workspace-assignments = Affectation de fenêtres aux espaces de travail
ui-label-assignment-id = Application

ui-help-workspace-layouts = Chaque espace de travail reprend son propre choix.
ui-disabled-per-workspace-layouts = Pour choisir une disposition pour cet espace de travail, activez « { ui-label-per-workspace-layouts } ».
error-ui-provider-no-display = aucun affichage : DISPLAY et WAYLAND_DISPLAY ne sont pas définies
error-ui-provider-winui-runtime-files-missing = les fichiers du runtime WinUI 3 manquent à côté de l'exécutable
error-ui-provider-winui-framework-not-installed = le runtime WinUI 3 n'est pas installé
error-ui-provider-not-compiled = le fournisseur de cette plateforme n’est pas compilé dans cette version
error-ui-provider-iced-renderers-failed = ni le moteur de rendu GPU ni le moteur logiciel n'a pu démarrer
error-ui-provider-adwaita-cannot-load = impossible de charger { $path } : { $error }
error-ui-provider-adwaita-no-version = { $path } n’indique aucune version : { $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } est plus ancienne que le minimum { $minimum }
error-ui-provider-adwaita-lacks = libadwaita { $version } ne dispose pas de { $name }
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } n’est pas dans les répertoires système de bibliothèques, que seul un processus élevé explore
error-ui-provider-adwaita-unsafe = l’emplacement de libadwaita { $path } n’a pas été ouvert car { $fault ->
    [writable] son groupe ou tout le monde peut écrire
    [owner] il appartient à un autre utilisateur
   *[kind] il n’est pas du type d’objet du système de fichiers attendu
}
error-ui-provider-plugin-missing = le module d’interface { $path } n’est pas installé
error-ui-provider-plugin-cannot-load = impossible de charger le module d’interface { $path } : { $error }
error-ui-provider-plugin-entry-no-header = la fonction d’entrée du module d’interface a renvoyé un en-tête vide
error-ui-provider-plugin-entry-unaligned-header = la fonction d’entrée du module d’interface a renvoyé un en-tête mal aligné
error-ui-provider-plugin-entry-invalid-factories = la fonction d’entrée du module d’interface a renvoyé des fabriques non valides
error-ui-provider-plugin-mismatch = le module d’interface { $path } est { $found }, mais cette version nécessite { $expected }
error-ui-provider-plugin-unsafe = l’emplacement du module d’interface { $path } n’a pas été ouvert car { $fault ->
        [writable] son groupe ou tout le monde peut y écrire
        [owner] il appartient à un autre utilisateur
       *[kind] il n’est pas du type d’objet du système de fichiers attendu
    }
error-ui-provider-not-desktop-toolkit = ce n’est pas la boîte à outils du bureau { $desktop }
error-ui-provider-not-desktop-toolkit-unnamed = ce n’est pas la boîte à outils de cette session, qui n’indique aucun bureau
error-ui-macos-preferences-open = impossible d’ouvrir la fenêtre des préférences : { $reason }
log-ui-windows-tray-menu-build-failed = impossible de créer le menu de la zone de notification : { $detail }
error-ui-macos-preferences-main-thread = la fenêtre de préférences a besoin du thread principal
error-ui-macos-preview-main-thread = l'aperçu a besoin du thread principal
error-ui-macos-preview-bitmap = le bitmap de l'aperçu n'a pas pu être alloué
error-ui-macos-preview-png = le PNG de l'aperçu n'a pas pu être encodé
error-ui-macos-preview-write = le PNG de l'aperçu n'a pas pu être écrit ({ $reason })
error-ui-adwaita-no-color-scheme = AdwStyleManager n'a pas de propriété color-scheme
error-ui-adwaita-no-color-scheme-value = AdwColorScheme n'a pas la valeur {$nick}
error-ui-adwaita-missing-symbol = libadwaita n'a pas le symbole {$symbol}
error-ui-win32-runtime-window-create = la fenêtre d'exécution n'a pas pu être créée
error-ui-win32-no-runtime-window = il n'y a aucune fenêtre d'exécution pour réveiller l'interface
error-ui-macos-pasteboard-refused = le presse-papiers a refusé le texte
error-ui-macos-pasteboard-unavailable = le presse-papiers a besoin d’un hôte macOS
error-ui-macos-preferences-unavailable = la fenêtre de préférences AppKit n'existe que sous macOS
error-ui-macos-run-loop-descriptor = la boucle d'exécution n'a pas pu surveiller le descripteur (CFFileDescriptorCreate a échoué)
error-ui-macos-run-loop-source = la boucle d'exécution n'a pas pu surveiller le descripteur (CFFileDescriptorCreateRunLoopSource a échoué)
error-ui-macos-no-run-loop = il n'y a pas de boucle d'exécution courante
error-ui-macos-status-item-main-thread = l’élément de la barre d’état nécessite le thread principal
error-ui-macos-status-symbol-missing = l'image de l'icône de la barre des menus `{ $name }` n'a pas pu être lue
error-ui-macos-status-item-no-button = l’élément de la barre d’état n’a pas de bouton
error-ui-win32-clipboard-lock = le bloc du presse-papiers n'a pas pu être verrouillé
error-ui-qt-watch-refused = Qt n'a pas pu surveiller le descripteur
error-ui-adwaita-gtk-not-initialized = GTK n'est pas initialisé sur ce thread
error-ui-adwaita-style-manager-null = adw_style_manager_get_default a renvoyé null
log-ui-provider-adwaita-left-out = l’apparence libadwaita est écartée : { $reason }
log-ui-provider-portal-unavailable = le portail d’apparence du bureau est indisponible ; utilisation du thème GTK
log-warning-app-descriptor-duplicate = le descripteur du moteur ne peut pas être dupliqué ; interrogation périodique à la place
log-warning-app-descriptor-watch = le descripteur du moteur ne peut pas être surveillé ; interrogation périodique à la place
log-warning-app-wake-channel-duplicate = le canal de réveil ne peut pas être dupliqué ; les entrées inter-threads attendent le battement
log-warning-app-wake-channel-watch = le canal de réveil ne peut pas être surveillé ; les entrées inter-threads attendent le battement
log-warning-app-backend-retry = la réconciliation du moteur a échoué ; nouvelle tentative
log-warning-app-tray-unavailable = la zone de notification est indisponible ; poursuite sans elle
log-warning-app-autostart-state-unreadable = l’état du démarrage automatique n’a pas pu être lu
log-warning-decorations-change-failed = échec de la modification des décorations
log-warning-decorations-restore-forgotten-failed = échec de la restauration des décorations d’une fenêtre oubliée
log-warning-decorations-release-failed = échec de la libération des décorations
log-warning-decorations-hold-frames-snapshot-failed = cadres non maintenus après la restauration des décorations
log-warning-decorations-hold-frames-reconcile-failed = cadres non maintenus après la restauration des décorations
log-warning-decorations-fullscreen-unfinished-at-exit = décorations d’une fenêtre en plein écran non terminées à la sortie
log-warning-decorations-restore-failed = impossible de restaurer les décorations d’une fenêtre
log-warning-decorations-restore-no-frame = aucun cadre n’est apparu sur une fenêtre à temps ; les indications enregistrées restent pour une restauration ultérieure
log-warning-preferences-create-dir-failed = impossible de créer le dossier des dispositions
log-warning-preferences-open-folder-failed = impossible d’ouvrir le dossier dans le gestionnaire de fichiers
log-warning-diagnostics-observation-failed = échec de l’observation
log-warning-effects-transient-tiling-failed = échec de l’effet d’organisation transitoire
log-warning-events-shortcut-names-no-command = le raccourci ne désigne aucune commande
log-warning-events-shortcut-reregister-failed = échec du réenregistrement des raccourcis
log-warning-events-shortcut-needs-accessibility = raccourci ignoré : l'autorisation Accessibilité est absente (Réglages Système > Confidentialité et sécurité > Accessibilité)
log-warning-events-shortcut-needs-accessibility-override = raccourci ignoré : l'autorisation Accessibilité est absente (Réglages Système > Confidentialité et sécurité > Ignorer les protections du système et des apps)
log-warning-events-mouse-swap-failed = échec de l’échange à la souris
log-warning-events-mouse-resize-failed = échec du redimensionnement à la souris
log-debug-events-ignored-stale-shortcut-event = événement de raccourci obsolète ignoré
log-debug-events-ignored-stale-geometry-outcome = résultat de géométrie obsolète ignoré
log-debug-events-ignored-focus-for-vanished-window = focus ignoré pour une fenêtre disparue
log-debug-events-pointer-resize-received = redimensionnement au pointeur reçu
log-debug-events-pointer-resize-ignored = redimensionnement au pointeur ignoré : un redimensionnement ultérieur de la fenêtre figure dans le lot
log-debug-events-pointer-resize-applied = redimensionnement au pointeur appliqué aux divisions
log-debug-events-pointer-resize-ratio = le redimensionnement au pointeur recommande un ratio du panneau principal
log-debug-events-pointer-resize-kept = aucun ratio ne reproduit le cadre redimensionné, disposition conservée
log-debug-hud-pointer-unreadable = la position du pointeur n’a pas pu être lue, l’avis à l’écran choisit donc son écran sans elle
log-debug-overflow-learned-window-minimum-size = taille minimale de la fenêtre apprise
log-debug-overflow-learned-window-size-ceiling = limite maximale de taille détectée pour la fenêtre
log-debug-overflow-dropped-window-size-ceiling = limite maximale de taille détectée pour la fenêtre supprimée
log-warning-overflow-ignored-move = déplacement de dépassement ignoré
log-warning-pick-cancel-failed = la sélection par clic n’a pas pu être annulée
log-warning-kwin-origin-uid-unreadable = la vérification d’origine de KWin ne peut pas lire l’uid de ce processus, l’intégration KWin reste donc indisponible
log-warning-shortcuts-action-unsupported = action de raccourci inconnue
log-warning-startup-no-wake-channel = aucun canal de réveil ; la zone de notification et les signaux attendent le prochain cycle
log-warning-hud-placement-unsupported = l’avis à l’écran ne peut pas être positionné dans cette session ; il apparaît là où le compositeur le place
log-warning-hud-above-unsupported = cette session ne peut pas garder l’avis à l’écran au-dessus des autres fenêtres ; il s’empile comme n’importe quelle autre fenêtre
log-warning-startup-first-layout-pass-failed = la première passe de disposition a échoué ; la disponibilité attend une tentative ultérieure
log-warning-kwin-hello-unverified = un Hello du script KWin provenant de { $peer } a été refusé : l’appelant n’est pas prouvé être KWin : { $detail }
log-warning-kwin-hello-incompatible = un Hello du script KWin provenant de { $peer } a été refusé : pair incompatible : { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = ligne de commande analysée
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = correction ignorée pour une fenêtre disparue
log-debug-effects-divergence = divergence de conciliation observée
log-debug-effects-correction-sent = correction envoyée au gestionnaire de fenêtres
log-debug-effects-give-up = la conciliation a abandonné l'ordre de la fenêtre
log-debug-effects-pending-confirmation = ordre de cadre transmis, confirmation en attente
log-debug-effects-clamp-explained = cadre contraint par le gestionnaire de fenêtres expliqué
log-debug-effects-settle-outcome = requête de géométrie résolue par le gestionnaire de fenêtres
log-debug-effects-relayout = réorganisation due, tous les écrans sont redisposés
log-debug-effects-output-plan = plan de cadres donné à l’écran
log-debug-feedback-relayout-rate = causes de réagencement dans la dernière seconde
log-debug-feedback-output-change = la fenêtre a changé d’écran alors que son ordre de cadre n’est pas satisfait
log-debug-feedback-short-lived = fenêtre organisée disparue peu après son admission
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = la requête de géométrie n’a renvoyé aucune observation exploitable
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = espace d’identités d’écran du cœur épuisé
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = la configuration des raccourcis mentionne un groupe de modificateurs non défini { $modifier }
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = la configuration des raccourcis utilise un modificateur de raccourci inconnu { $modifier }
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = le raccourci { $operation } est en attente de confirmation ({ $id })
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = le raccourci { $operation } a été refusé ({ $reason })
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = le raccourci { $operation } n’est pas pris en charge ({ $reason })
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = le raccourci { $operation } est partiel ({ $detail })
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = accélérateur de raccourci non valide ou non pris en charge
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = aucun groupe de modificateurs inutilisé ne peut représenter ce raccourci sans modifier d’autres associations
error-config-shortcut-update-failed = échec de la mise à jour du raccourci : { $registration } ; annulation de la configuration : { $config } ; annulation du raccourci actif : { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = Ce gestionnaire de fenêtres ne peut pas enregistrer de raccourcis, donc le raccourci n’a pas été enregistré.
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = annulation réussie
# An observation record naming the output whose geometry failed.
error-observation-output-failed = écran { $id } : { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = fenêtre { $id } : { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = le backend ne fournit aucune métadonnée de fenêtre : les règles de fenêtre et les affectations d'espace de travail ne peuvent pas s'appliquer
# A folder path does not name an existing directory.
error-ui-folder-not-directory = n’est pas un dossier
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = la remise a signalé un échec
error-app-ui-no-provider-available = aucun fournisseur d’interface utilisateur ne peut servir cette session
error-ui-winui-run = impossible de démarrer l’interface WinUI 3 ({ $reason })
error-ui-winui-callback-panicked = un rappel WinUI 3 a échoué de manière inattendue ({ $reason })
error-ui-win32-hud-open = impossible d’ouvrir la fenêtre du HUD ({ $reason })
error-ui-qt-preferences-open = impossible d’ouvrir la fenêtre des préférences ({ $reason })
error-ui-qt-hud-open = impossible d’ouvrir la fenêtre du HUD ({ $reason })
error-ui-qt-qml-engine-not-running = le moteur QML n’est pas en cours d’exécution

# About section
ui-tab-about-diagnostics = À propos et diagnostic
ui-header-desc-about = Version, ce que ce système permet et quoi faire si quelque chose ne fonctionne pas.
ui-search-synonym-about = propos version licence informations
ui-search-synonym-environment = environnement bureau wayland x11 compositeur
ui-tab-spacing = Espacement
ui-header-desc-spacing = Espacement entre les fenêtres, bords de l’écran et barres de titre.
ui-header-desc-spacing-no-title-bars = Espacement entre les fenêtres et bords de l’écran.
ui-search-synonym-appearance = apparence aspect style thème interface
ui-label-ui-style = Style des préférences
ui-tooltip-ui-style = L’ensemble de contrôles utilisé dans cette fenêtre.
ui-style-next-start = Prend effet au prochain démarrage de Tessera.
ui-ui-style-auto = Automatique (le mieux adapté à ce bureau)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = Version
ui-label-about-license = Licence
ui-label-about-interface = Interface
ui-label-about-session = Environnement
ui-label-about-window-manager = Gestionnaire de fenêtres
ui-label-about-language = Langue
ui-section-about-system = Ce système
ui-button-about-view-license = Voir la licence
ui-button-about-third-party-licenses = Licences tierces
ui-button-about-copy = Copier la version et l’environnement
ui-about-copy-confirmed = La version et l’environnement ont été copiés dans le presse-papiers.
ui-about-unknown = Non communiqué
ui-about-gnome-shell-extension = GNOME Shell (extension de Tessera)
ui-about-kwin-script = KWin (script de Tessera)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — rapport
ui-report-interface = Interface : { $value }
ui-report-session = Session : { $value }
ui-report-tiling-on = Organisation : active
ui-report-tiling-off = Organisation : désactivée
ui-report-monitors = Écrans : { $count }
ui-report-windows = Fenêtres : { $count }
ui-report-rules = Règles : { $count }
ui-report-cycle = Cycle : { $layouts }
ui-report-capability-available = { $capability } : disponible
ui-report-capability-unavailable = { $capability } : indisponible
ui-report-capability-workspaces = Espaces de travail (lister et déplacer)
ui-report-capability-click-picker = Choisir une fenêtre d'un clic
ui-report-capability-tray = Icône dans la zone de notification
ui-report-capability-agents = Passerelle pour agents IA
ui-report-privacy = Ni titres de fenêtre ni chemins.
error-mcp-listen-failed = l’écouteur MCP n’a pas pu démarrer
ui-preferences-mcp-enabled = Autoriser les agents à se connecter
ui-preferences-mcp-off-hint = Tessera n’ouvre aucune connexion pour les agents.
ui-preferences-mcp-mode = Ce que les agents peuvent faire
ui-preferences-mcp-mode-read-only = Lecture seule
ui-preferences-mcp-mode-control = Contrôle
ui-preferences-mcp-tools-title = Outils autorisés
ui-preferences-mcp-tools-read = Lecture
ui-preferences-mcp-tools-control = Contrôle
ui-preferences-mcp-tools-count = { $chosen ->
    [one] { $chosen } outil autorisé sur { $total }
   *[other] { $chosen } outils autorisés sur { $total }
}
error-ui-preferences-mcp-tools-empty = Laissez au moins un outil coché. Pour tout désactiver, utilisez l'interrupteur ci-dessus.
error-mcp-socket-unsafe = le dossier du socket MCP est ouvert aux autres utilisateurs ; le serveur MCP n’a donc pas démarré
ui-preferences-mcp-status-on = Connexions acceptées
ui-preferences-mcp-status-off = Coupé
ui-preferences-mcp-status-read-only = Mode lecture seule : l'agent voit seulement les fenêtres.
ui-preferences-mcp-status-control = Mode Contrôle : l’agent peut déplacer, activer et faire flotter les fenêtres.
ui-preferences-mcp-status-running = Le serveur MCP est en cours d’exécution
ui-preferences-mcp-status-failed = Le serveur MCP n’a pas pu démarrer
ui-preferences-mcp-status-unsupported = Le serveur MCP n’est disponible que sous Linux, macOS et Windows
ui-preferences-mcp-status-not-in-build = Le serveur MCP n’est pas inclus dans cette version ; il est fourni avec Tessera Pro
error-config-invalid-output-layout = les dispositions par écran sont mal formées et n’ont pas été appliquées
error-app-layout-malformed = la disposition n’a pas été enregistrée car la configuration contient une valeur mal formée
error-config-rule-selector-unsupported = le sélecteur de règle { $field } n’est jamais renseigné par le backend { $backend } ; la règle ne correspond donc à aucune fenêtre

# Page des règles
ui-tab-rules = Règles
ui-header-desc-rules = Que faire des fenêtres qui s’ouvrent. Rien ne bouge sans que vous le demandiez.
ui-search-synonym-rules = règle règles affectation
ui-label-rules-list = Règles de fenêtres
ui-rules-mode-tile-unlisted = Organiser
ui-rules-mode-tile-unlisted-hint = Elles entrent dans la disposition, sauf les exceptions.
ui-rules-mode-float-unlisted = Laisser flottantes
ui-rules-mode-float-unlisted-hint = Elles restent libres, sauf les exceptions.
ui-rules-condition-app = toutes les fenêtres
ui-rules-condition-title-contains = le titre contient « { $title } »
ui-rules-condition-title-exact = le titre est « { $title } »
ui-rules-condition-regex = le titre correspond à { $pattern }
ui-rules-effect-float = Laisser flottante
ui-rules-effect-workspace = Ouvrir sur { $workspace }
ui-rules-effect-both = Flotte sur { $workspace }
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = Annuler
ui-rules-removed = Règle supprimée.
ui-rules-picked-by-click = Fenêtre choisie d’un clic : { $app }.
ui-rules-restored = Règle restaurée, avec tous les champs et à la même position.
ui-rule-disabled-kept = Règle désactivée. Elle reste enregistrée.
ui-rules-empty-action = Choisir une fenêtre…
ui-rules-card-all = Toutes les fenêtres de { $app }
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = Espace : { $area }
ui-rules-badge-float = Flotter
ui-rules-dialog-new = Nouvelle règle
ui-rules-dialog-pick = Choisir une fenêtre ouverte…
ui-rules-edit = Modifier la règle
ui-rules-verdict-edit = Édition
ui-rules-edit-title = Texte du titre
ui-rules-edit-for = Modifier la règle de { $app }
ui-rules-remove-for = Supprimer la règle de { $app }
ui-rules-remove = Supprimer la règle
ui-rules-card-disabled = Désactivée
ui-rules-row-disabled = { $sentence } (désactivée : { $disabled })
ui-rules-enabled-for = Règle de { $app } active
ui-rules-disabled-for = Règle de { $app } désactivée
ui-rule-enabled = Règle active pour les prochaines fenêtres.
ui-rules-new = Nouvelle règle
ui-rule-editor-match-app = Toutes celles de cette application
ui-rule-editor-match-contains = Le titre contient
ui-rule-editor-match-exact = Le titre est exactement
ui-rule-editor-preview-count = { $count ->
        [0] Aucune fenêtre ouverte ne correspond
        [one] { $count } fenêtre ouverte correspond
       *[other] { $count } fenêtres ouvertes correspondent
    }
ui-rule-editor-preview-pick-app = Choisissez une application pour voir quelles fenêtres la règle atteint.
ui-rule-editor-preview-future = La règle s’applique aux prochaines fenêtres de cette application.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = Quelles fenêtres
ui-rule-editor-title-hint = Texte littéral : les points et les parenthèses ne deviennent pas des expressions.
ui-rule-editor-area-label = Envoyer vers l’espace de travail
ui-rule-editor-area-keep = Garder l’espace de travail actuel
ui-rule-editor-mode-label = Organisation
ui-rule-editor-apply-existing = Appliquer aussi à ces fenêtres maintenant
ui-rule-editor-apply-hint = Si la case n’est pas cochée, la règle ne s’applique qu’aux fenêtres qui s’ouvrent.
ui-rule-editor-needs-effect = Choisissez ce que la règle fait avant de l’enregistrer.
ui-rule-editor-save = Enregistrer la règle
ui-rule-editor-cancel = Annuler

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = Installer l’extension Tessera pour GNOME Shell dans { $path } ? Elle permet à Tessera de lister, activer, déplacer et redimensionner vos fenêtres sous GNOME Wayland. Tessera l’active dans la liste des extensions de GNOME (enabled-extensions). Si la disposition est activée, vos fenêtres sont organisées dès qu’elle fonctionne. Rien d’autre n’est modifié. Continuer ? [y/N]
cli-gnome-ext-consent-remove = Désactiver l’extension Tessera et supprimer { $path } ? Tessera cessera de gérer les fenêtres sous GNOME Wayland. Continuer ? [y/N]
cli-gnome-ext-declined = Rien n’a été modifié.
cli-gnome-ext-installed = Extension Tessera installée dans { $path }.
cli-gnome-ext-enabled = Installée et active.
cli-gnome-ext-enable-pending = GNOME ne l’a pas activée ({ $detail }). Activez-la dans les réglages des extensions de GNOME ou exécutez : gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Extension Tessera supprimée de { $path }. Fermez puis rouvrez votre session pour la décharger du GNOME Shell en cours d’exécution.
cli-gnome-ext-not-installed = L’extension Tessera n’est pas installée ({ $path }).
cli-gnome-ext-status-current = L’extension Tessera est installée et correspond à cette version de Tessera ({ $path }).
cli-gnome-ext-status-drifted = L’extension Tessera installée diffère de la copie de cette version ({ $path }) ; exécutez `tessera gnome-extension install` pour la mettre à jour.
cli-gnome-ext-status-unreadable = L’extension Tessera installée n’a pas pu être lue ({ $path }) : { $detail }
cli-gnome-ext-cleanup-warning = Une étape de nettoyage n’a pas pu être terminée ({ $detail }) ; vérifiez les réglages des extensions de GNOME.
error-app-gnome-extension-needs-consent = modifier l’extension GNOME Shell nécessite votre consentement et il n’y a pas de terminal où le demander ; relancez la commande avec --yes pour accepter
error-app-gnome-extension-failed = l’extension GNOME Shell n’a pas pu être modifiée

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = Installer le script Tessera pour KWin dans { $path } ? Il permet à Tessera de lister, activer, déplacer et redimensionner vos fenêtres sous KDE Plasma Wayland. Tessera l’active dans les réglages de KWin (kwinrc). Si la disposition est activée, vos fenêtres sont organisées juste après. Rien d’autre n’est modifié. Continuer ? [y/N]
cli-kwin-script-consent-remove = Retirer le script KWin de Tessera et supprimer { $path } ? Tessera ne gérera plus vos fenêtres sur KDE Plasma Wayland. Continuer ? [y/N]
cli-kwin-script-declined = Rien n’a été modifié.
cli-kwin-script-installed = Script KWin de Tessera installé dans { $path }.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] largeur mesurée
       *[estimated] largeur estimée
    } { $mm } mm): { $outcome ->
        [suggest] suggère { $layout }
        [off] aucune suggestion, les suggestions de disposition sont désactivées
        [remembered] aucune suggestion, la configuration retient une disposition pour cet écran
        [chosen] aucune suggestion, une disposition a été choisie pour cet écran
        [dismissed] aucune suggestion, elle a été écartée pour cette forme
        [fits] aucune suggestion, la disposition actuelle convient à cette forme
       *[seen] aucune suggestion, elle n’est proposée que lorsque l’écran se connecte ou change de forme
    }
cli-layout-suggest-applied = { $layout } appliquée à { $output }
cli-kwin-script-enabled = Installé et actif.
cli-kwin-script-removed = Script KWin de Tessera supprimé de { $path }.
cli-kwin-script-not-installed = Le script KWin de Tessera n’est pas installé ({ $path }).
cli-kwin-script-status-current = Le script KWin de Tessera est installé et correspond à cette version de Tessera ({ $path }).
cli-kwin-script-status-drifted = Le script KWin de Tessera installé diffère de la copie de cette version ({ $path }). Exécutez `tessera kwin-script install` pour le mettre à jour.
cli-kwin-script-status-unreadable = Le script KWin de Tessera installé n’a pas pu être lu ({ $path }) : { $detail }
error-app-kwin-script-needs-consent = Modifier le script KWin de Tessera requiert votre consentement et aucun terminal n’est disponible. Exécutez la commande à nouveau avec --yes pour accepter
error-app-kwin-script-failed = Le script KWin de Tessera n’a pas pu être modifié

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = Intégration avec GNOME
ui-section-integration-script = Intégration avec KDE Plasma
ui-integration-gnome-title = Extension GNOME Shell
ui-integration-gnome-description = Permet à Tessera de lister, activer, déplacer et redimensionner les fenêtres sous GNOME Wayland. Elle n’est installée que si vous le demandez.
ui-integration-state-absent = Non installée.
ui-integration-state-installed = Intégration désactivée.
ui-integration-state-outdated = Installée, mais d'une autre version de Tessera. Mettez-la à jour pour avoir toutes les fonctions, comme le retour des fenêtres sur leur écran branché à un autre port.
ui-integration-state-unreadable = L’intégration installée n’a pas pu être lue ({ $detail }).
ui-integration-state-connected = Installée et active.
ui-integration-action-install = Installer…
ui-integration-action-update = Mettre à jour…
ui-integration-action-remove = Supprimer…
ui-integration-consent-install = Installer l’extension Tessera pour GNOME Shell dans { $path } ? Elle permet à Tessera de lister, activer, déplacer et redimensionner vos fenêtres sous GNOME Wayland. Tessera l’active dans la liste des extensions de GNOME (enabled-extensions). Si la disposition est activée, vos fenêtres sont organisées dès qu’elle fonctionne. Rien d’autre n’est modifié.
ui-integration-consent-remove = Désactiver l’extension Tessera et supprimer { $path } ? Tessera cessera d’organiser les fenêtres sous GNOME Wayland.
ui-integration-confirm-install = Installer
ui-integration-confirm-remove = Supprimer
ui-integration-cancel = Annuler
ui-integration-working = Application du changement…
ui-control-unavailable-mouse-resize = Ce système ne permet pas d’ajuster la division en faisant glisser un bord.
ui-control-unavailable-unreachable = Tessera ne peut pas joindre le gestionnaire de fenêtres dans cette session.
ui-mouse-native-tiling-title = Placement de fenêtres natif de macOS
ui-mouse-native-tiling-warning = Désactivez le placement de fenêtres de macOS (Réglages Système → Bureau et Dock → Fenêtres : placement aux bords, placement avec Option et Stage Manager). Sinon le système redimensionne la fenêtre relâchée et Tessera la remet à son emplacement.
ui-integration-result-installed = Installée. Fermez la session puis reconnectez-vous pour l’activer.
ui-integration-result-installed-unenabled = Installée, mais GNOME ne l’a pas activée ({ $detail }). Activez-la dans les réglages des extensions de GNOME.
ui-integration-result-all-off = Installée, mais toutes les extensions sont désactivées dans GNOME. Activez-les dans les réglages des extensions de GNOME.
ui-integration-script-result-unenabled = Installée, mais KWin ne l’a pas activée ({ $detail }). Activez le script dans la Configuration du système, à la page « Scripts KWin ».
ui-integration-result-removed = Supprimée. Fermez la session puis reconnectez-vous pour la décharger du GNOME Shell en cours d’exécution.
ui-integration-script-result-removed = Supprimée. KWin n’exécute plus le script.
ui-integration-result-removed-warning = Supprimée, mais une étape de nettoyage n’a pas abouti ({ $detail }). Vérifiez les réglages des extensions de GNOME.
ui-integration-script-result-removed-warning = Supprimée, mais une étape de nettoyage n’a pas abouti ({ $detail }). Vérifiez la page « Scripts KWin » dans la Configuration du système.
ui-integration-error-data-directory = L’intégration n’a pas pu être modifiée : le dossier de données est introuvable ({ $detail }).
ui-integration-error-files = Les fichiers de l’intégration n’ont pas pu être modifiés ({ $detail }).
ui-integration-error-interrupted = La modification a été interrompue avant la fin. Vérifiez l’état affiché ici.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = Fenêtres organisées
ui-header-tiling-off = Fenêtres non organisées
ui-header-tiling-paused = Organisation en pause
ui-header-window-lists-unreadable = Fenêtres illisibles
ui-header-window-lists-unreadable-hint = Tessera a accès à l’Accessibilité mais n’a pu lire les fenêtres d’aucune autre app : rien n’est organisé. Retirez Tessera dans Réglages Système > Confidentialité et sécurité > Accessibilité, rouvrez Tessera et accordez de nouveau l’accès.
ui-header-window-lists-unreadable-hint-override = Tessera a accès à l’Accessibilité mais n’a pu lire les fenêtres d’aucune autre app : rien n’est organisé. Retirez Tessera dans Réglages Système > Confidentialité et sécurité > Ignorer les protections du système et des apps, rouvrez Tessera et accordez de nouveau l’accès.
ui-header-tiling-switch = Organiser les fenêtres
ui-header-tiling-switch-permission = Organiser les fenêtres : autorisation d’accessibilité manquante

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = Espace de travail
ui-areas-layout-in-use = Disposition utilisée
ui-areas-layout-in-use-for = Disposition utilisée pour { $area }
ui-areas-layout-in-use-for-on = Disposition utilisée pour { $area } sur { $monitor }
ui-areas-no-area = Aucun espace de travail signalé
ui-areas-unsupported = Ce système de fenêtrage ne peut pas lister les fenêtres ouvertes ; aucune ne peut donc être déplacée d’ici.
ui-areas-search = Rechercher une application ou un titre
ui-areas-search-placeholder = Filtrer par application ou titre
ui-areas-filter-for = Filtrer les fenêtres dans { $name }
ui-areas-select-hint = Sélectionnez une ou plusieurs fenêtres
ui-areas-selected = { $count ->
        [one] { $count } fenêtre sélectionnée
       *[other] { $count } fenêtres sélectionnées
    }
ui-areas-selected-hidden = { $count ->
        [one] { $count } fenêtre sélectionnée
       *[other] { $count } fenêtres sélectionnées
    } · { $hidden } hors du filtre
ui-areas-move = Déplacer
ui-areas-create-rule = Créer une règle…
ui-areas-group = { $name } · { $count ->
        [one] { $count } fenêtre
       *[other] { $count } fenêtres
    }
ui-areas-empty-area = Aucune fenêtre ici
ui-areas-empty-search = Aucune fenêtre ne correspond au filtre
ui-areas-empty-search-hint = Effacez le filtre pour tout voir.
ui-areas-heading = Fenêtres dans { $name }
ui-areas-window-label = { $app }, { $title }, espace de travail { $area }
ui-areas-window-label-untitled = { $app }, espace de travail { $area }
ui-areas-organized = Organisée
ui-areas-floating = Flottante
ui-areas-full-screen = Plein écran
ui-areas-moved = { $moved ->
       *[1] { $app } déplacé vers { $area }.
        [other] { $moved } fenêtres déplacées vers { $area }.
    }
ui-areas-moved-partial = { $moved ->
        [one] { $moved } fenêtre déplacée vers { $area }.
       *[other] { $moved } fenêtres déplacées vers { $area }.
    } { $failed ->
        [one] { $failed } n’a pas pu être déplacée et reste sélectionnée.
       *[other] { $failed } n’ont pas pu être déplacées et restent sélectionnées.
    }
ui-areas-move-failed = { $failed ->
        [one] La fenêtre n’a pas pu être déplacée vers { $area } et reste sélectionnée.
       *[other] { $failed } fenêtres n’ont pas pu être déplacées vers { $area } et restent sélectionnées.
    }
ui-areas-move-reason = { $result } Raison : { $reason }
ui-areas-undo = Annuler
ui-areas-move-undone = Déplacement annulé.
ui-areas-count = { $count ->
        [one] { $count } fenêtre
       *[other] { $count } fenêtres
    }
ui-areas-card-label = { $name }, { $tiled } organisées, { $floating } flottantes, disposition { $layout }
ui-areas-card-tiled = { $count ->
        [one] { $count } fenêtre organisée dans { $layout }
       *[other] { $count } fenêtres organisées dans { $layout }
    }
ui-areas-card-floating = { $count ->
        [one] { $count } flottante
       *[other] { $count } flottantes
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = Vous êtes ici
ui-areas-move-to = Déplacer vers…
ui-areas-move-to-for = Déplacer { $app } vers
ui-areas-clear-selection = Effacer la sélection
ui-areas-empty-hint = Les fenêtres qui s’ouvrent ici apparaissent dans cette liste.
ui-section-areas-on-move = Au déplacement
ui-session-main-ratio-label = Taille de la zone principale
log-warning-operation-trace-start-failed = la trace de l'opération n'a pas pu démarrer
log-warning-operation-trace-ndjson-write-failed = la trace de l'opération n'a pas pu écrire le fichier NDJSON
log-warning-operation-trace-csv-write-failed = la trace de l'opération n'a pas pu écrire le fichier CSV
log-warning-open-windows-snapshot-failed = les fenêtres ouvertes n’ont pas pu être situées : l’instantané du backend n’a pas pu être lu
ui-macos-menu-edit = Édition
ui-macos-menu-undo = Annuler
ui-macos-menu-redo = Rétablir
ui-macos-menu-cut = Couper
ui-macos-menu-copy = Copier
ui-macos-menu-paste = Coller
ui-macos-menu-select-all = Tout sélectionner
ui-macos-menu-window = Fenêtre
ui-macos-menu-close-window = Fermer la fenêtre
ui-macos-menu-minimize = Placer dans le Dock
ui-macos-menu-hide = Masquer Tessera
ui-macos-menu-hide-others = Masquer les autres
ui-macos-menu-show-all = Tout afficher
ui-macos-fatal-title = Tessera n’a pas pu démarrer
ui-windows-fatal-title = Tessera n’a pas pu démarrer
log-error-app-panic = erreur interne : Tessera a rencontré une défaillance inattendue ; signalez-la avec cette ligne

# Notification permission, macOS
error-notification-permission-denied = Les notifications de Tessera sont désactivées dans Réglages Système.
error-notification-permission-pending = L’autorisation des notifications n’a pas encore reçu de réponse.
error-notification-no-app-bundle = Les notifications exigent Tessera installé comme application.
ui-label-open-notification-settings = Réglages des notifications
ui-button-open-notification-settings = Ouvrir Réglages Système
ui-label-open-autostart-settings = Éléments de connexion
ui-button-open-autostart-settings = Autoriser dans Éléments de connexion…
ui-notification-access-title = Accès aux notifications
ui-notification-access-not-determined = Pas encore demandé
ui-notification-access-denied = Refusées dans Réglages Système
ui-notification-access-alerts-off = Autorisées, mais les alertes sont désactivées
hud-permission-revoked = Organisation suspendue : l’autorisation d’Accessibilité a été retirée
hud-shortcut-needs-accessibility = Tessera a besoin d’Accessibilité : { $path }
hud-permission-granted = Organisation reprise : autorisation d’Accessibilité accordée
hud-focus-follows-mouse-on = Focus au survol : activé
hud-focus-follows-mouse-off = Focus au survol : désactivé
hud-tiling-off = Organisation suspendue
hud-tiling-on = Organisation reprise
hud-new-windows-to-main-on = Nouvelles fenêtres dans la zone principale : activé
hud-new-windows-to-main-off = Nouvelles fenêtres dans la zone principale : désactivé
hud-presentation-mode-on = Mode présentation : activé
hud-presentation-mode-off = Mode présentation : désactivé
hud-rule-saved = Règle enregistrée pour { $app }
hud-rule-not-saved = Aucune règle enregistrée : cette fenêtre n’a pas de nom d’application
hud-monitor-outside-scope = Aucun changement : l’écran est hors de la portée de l’organisation
hud-scratchpad-empty = Aucune fenêtre dans le bloc-notes
hud-window-maximum = { $count ->
    [0] Nombre maximal de fenêtres : illimité
   *[other] Nombre maximal de fenêtres : { $count }
}
hud-scratchpad-assigned = Fenêtre du bloc-notes : { $app }
error-ui-freedesktop-tray-stopped = le service StatusNotifierItem s’est arrêté
ui-macos-translocated-title = Déplacez Tessera dans le dossier Applications
ui-macos-translocated-message = Tessera s’exécute depuis une image disque ou un emplacement en quarantaine, en lecture seule et temporaire. Quittez-le, faites glisser Tessera.app dans le dossier Applications, ouvrez-le depuis là, puis autorisez-le dans Confidentialité et sécurité > Accessibilité.
ui-macos-translocated-message-override = Tessera s’exécute depuis une image disque ou un emplacement en quarantaine, en lecture seule et temporaire. Quittez-le, faites glisser Tessera.app dans le dossier Applications, ouvrez-le depuis là, puis autorisez-le dans Confidentialité et sécurité > Ignorer les protections du système et des apps.
ui-layouts-folder-label = Dossier des dispositions
ui-layouts-folder-hint = Les scripts de disposition se trouvent dans ce dossier et apparaissent dans « Ajouter une disposition ».
ui-label-about-license-named = Licence { $license }
ui-about-hidden-title = Ce que ce système ne propose pas
ui-about-hidden-hint = Ce que ce système ne permet pas n’apparaît pas dans les autres pages. Le motif est ici et dans { $command }.
ui-about-hidden-none = Tout ce que propose Tessera fonctionne sur ce système.
ui-about-hidden-reason-generic = Ce système n’a aucun moyen de le faire.
ui-about-hidden-area-rules = { $count ->
    [one] { $count } règle d’espace inactive
   *[other] { $count } règles d’espace inactives
}. Elles restent enregistrées dans le fichier de configuration, mais ce système ne permet pas d’ouvrir des fenêtres dans un espace choisi.
ui-about-area-rules-title = { $count ->
    [one] { $count } règle d’espace inactive
   *[other] { $count } règles d’espace inactives
}
ui-about-area-rules-body = Elles restent enregistrées dans le fichier de configuration, mais ce système ne permet pas d’ouvrir des fenêtres dans un espace choisi.
ui-about-warning-save-failed-title = Échec de l’enregistrement
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = Espaces de travail (lister et déplacer)
ui-about-cap-click-pick = Choisir une fenêtre d’un clic
ui-about-cap-mcp-bridge = Passerelle pour agents d’IA
ui-about-window-manager-macos = WindowServer (Accessibilité)
ui-about-fold-report-note = sans titres de fenêtre ni chemins
ui-about-fold-recovery-note = restaurer les dispositions, redémarrer ou quitter
ui-about-fold-log-note = pour examiner les problèmes
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = développé
ui-about-fold-collapsed = réduit
ui-about-license-summary = Logiciel libre sous la licence publique générale GNU, version 3 ou ultérieure. Les composants tiers gardent leurs propres licences, listées après le texte de la licence. Le logiciel est fourni « en l’état », sans garantie d’aucune sorte.
ui-section-about-help = Aide
ui-debug-no-warnings = Aucun avertissement
ui-debug-recovery-hint = Restaurer les dispositions ramène le cycle et les dispositions des espaces de travail à ce que définit le fichier de configuration. Les règles et les autres préférences restent telles quelles.
ui-button-reset-layouts = Restaurer les dispositions…
ui-unavailable-workspaces = Ce système ne permet pas à une application de lister ses espaces de travail.
ui-unavailable-workspaces-windows = Windows ne permet pas à une application de lister les bureaux virtuels ni d’y déplacer les fenêtres d’autres applications.
ui-unavailable-workspaces-macos = macOS n’a pas d’API publique pour lister ou contrôler les Spaces.
ui-unavailable-follow-space-thrown-windows-macos = Cette fenêtre de réglages de macOS ne propose pas le suivi automatique jusqu’à l’espace de destination.
ui-unavailable-usable-area = Le système garde les fenêtres sous la barre des menus.
ui-unavailable-builtin-display = Cet ordinateur n’a pas d’écran intégré.
ui-unavailable-workspace-switches = Cette session ne signale pas les changements d’espace de travail.
ui-unavailable-window-pick = Ce gestionnaire de fenêtres ne peut pas choisir une fenêtre d’un clic.
ui-unavailable-autostart-flatpak = Le lancement à l’ouverture de session ne peut pas être réglé depuis le bac à sable Flatpak.

ui-rules-test-label = Tester avec une fenêtre ouverte
ui-rules-test-none = Aucune fenêtre ouverte
ui-rules-verdict-float = Reste flottante
ui-rules-verdict-tile = Rejoint la disposition
ui-rules-verdict-area-open = S’ouvre sur { $area }
ui-rules-verdict-area-current = S’ouvre sur l’espace où vous êtes
ui-rules-cause-rule = — exception « { $rule } »
ui-rules-cause-small = — les fenêtres plus petites que { $size } { $unit } flottent
ui-rules-cause-default = — valeur par défaut pour les autres fenêtres
ui-rules-cause-area-rule = — règle d’espace de travail n° { $position } : « { $rule } »
ui-rules-cause-monitor-rule = — { $position }ᵉ règle de moniteur : « { $rule } »
ui-rules-cause-area-none = — aucune règle d’espace
ui-rules-effect-tile = Organiser
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = Application { $app} ; condition : { $condition} ; action : { $effect}
ui-rules-regex-tag = expression régulière
ui-rules-row-condition = · { $condition }
ui-rules-area-title = Ouvrir sur un espace
ui-rules-area-hint = La première règle qui correspond décide de l’espace.
ui-rules-monitor-title = Ouvrir sur un moniteur
ui-rules-monitor-hint = La première règle qui correspond décide du moniteur.
ui-rules-order-moved = { $rule } est maintenant la règle d’espace { $position }.
ui-rules-order-moved-monitor = { $rule } est maintenant la règle de moniteur { $position }.
ui-rules-move-earlier = Déplacer la règle { $rule } plus tôt
ui-rules-move-later = Déplacer la règle { $rule } plus tard
ui-rules-already-first = C’est déjà la première règle.
ui-rules-already-last = C’est déjà la dernière règle.
ui-rules-only-rule = C’est la seule règle.
ui-rules-order-keys = Pour changer l’ordre, faites glisser, utilisez les boutons ou, avec le focus sur la règle, appuyez sur { $modifier } et la flèche haut ou bas.
ui-rules-order-hint = Pour changer l’ordre, faites glisser, utilisez les boutons ou, avec le focus sur la règle, appuyez sur { $alt }+{ $up } ou { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = Exceptions à la valeur par défaut
ui-rules-exceptions-hint = Fenêtres qui font le contraire de la valeur par défaut ci-dessous.
ui-rules-exceptions-today = Aujourd’hui, l’exception est « { $effect } ».
ui-rules-exceptions-description = Fenêtres qui font le contraire de la valeur par défaut ci-dessous. Aujourd’hui, l’exception est « { $effect } ».
ui-rules-others-title = Pour toutes les autres fenêtres
ui-rules-default-flips = { $count ->
        [one] Avec ce choix, { $count } exception dit « { $effect } ».
       *[other] Avec ce choix, { $count } exceptions disent « { $effect } ».
    }
ui-rule-editor-when = Quand
ui-rule-editor-then = Alors
ui-rule-editor-effect-area = Ouvrir sur l’espace de travail
ui-rule-editor-effect-monitor = Ouvrir sur un moniteur
ui-rule-editor-monitor-any = N’importe quel moniteur
ui-rule-editor-monitor-missing = Moniteur enregistré déconnecté : { $monitor }
ui-rule-editor-monitor-ambiguous = Plusieurs écrans connectés correspondent à { $monitor }
ui-rule-editor-current-workspace = Espace actuel
ui-rules-badge-monitor = Moniteur : { $monitor }
ui-rules-effect-on-monitor = { $effect } sur { $monitor }
ui-rules-verdict-monitor-open = S’ouvre sur { $monitor }
ui-rule-editor-effect-float-help = La fenêtre reste en dehors de la disposition.
ui-rule-editor-effect-tile-help = La fenêtre rejoint la disposition, contrairement aux autres.
ui-rule-editor-needs-app = Indiquez pour quelle application la règle s’applique.
ui-rule-editor-app-help = La classe de la fenêtre. Choisir une fenêtre ouverte la remplit à votre place.
ui-rule-editor-app-placeholder = Par ex. Firefox
ui-rule-editor-needs-title = Saisissez le titre de fenêtre que la règle recherche.
ui-rule-editor-regex-note = Écrite à la main dans le fichier. Tessera affiche et conserve l’expression ; ici, vous ne changez que ce que fait la règle.
ui-rules-saved = Règle enregistrée. Les fenêtres ouvertes sont restées comme elles étaient.
ui-rules-saved-applied = { $count ->
    [one] Règle enregistrée et appliquée à { $count } fenêtre ouverte.
   *[other] Règle enregistrée et appliquée à { $count } fenêtres ouvertes.
}
ui-rule-editor-save-failed = Impossible d’enregistrer la règle. Ce que vous avez saisi est toujours là. Réessayez.
ui-rule-editor-save-failed-reason = Impossible d’enregistrer la règle. Ce que vous avez saisi est toujours là. Réessayez. { $reason }
ui-rule-editor-condition = Critère

ui-layouts-used-in = Utilisée sur { $places }
ui-layouts-where-title = Où l'utiliser
ui-layouts-all-areas = Tous les espaces de travail
ui-layouts-all-areas-inline = tous les espaces de travail
ui-layouts-all-monitors = Tous les écrans
ui-layouts-use-in = Utiliser sur { $place }
ui-layouts-used-notice = { $layout } utilisée sur { $place }. L’ordre du cycle n’a pas changé.
ui-layouts-sample-windows = Fenêtres d'exemple
ui-layouts-no-main-pane = Cette disposition n'a pas de zone principale : son nombre et sa taille ne changent rien ici.
ui-layouts-main-pane-not-in-use = Utilisez cette disposition pour modifier sa zone principale.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } est passé à la position { $position } sur { $count }.
ui-layouts-change-refused = Le changement n’a pas été appliqué. { $reason }
ui-layouts-count-no-room-on = { $count } ne tiennent pas : les fenêtres de { $output } ont besoin de plus de place.
ui-layouts-count-no-room = { $count } ne tiennent pas : les fenêtres ont besoin de plus de place.
ui-layouts-add-title = Ajouter au cycle
ui-layouts-gallery-count = { $available } dispositions sur { $total } disponibles à ajouter.
ui-layouts-gallery-count-custom = { $available } dispositions sur { $total } disponibles à ajouter, en plus des dispositions personnalisées.
ui-layouts-add-layout = Ajouter une disposition…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = Faites glisser une disposition pour changer sa position, ou appuyez sur { $alt } + ↑ ou ↓ quand elle a le focus.
ui-layouts-reorder-hint-before-alt = Faites glisser une disposition pour changer sa position, ou appuyez sur{ " " }
ui-layouts-reorder-hint-before-down = { " " }ou{ " " }
ui-layouts-reorder-hint-after-down = { " " }quand elle a le focus.
ui-layouts-main-area = Zone principale
ui-layouts-row-label = Position { $position } : { $name }
ui-layouts-all-in-cycle = Toutes les dispositions sont déjà dans le cycle
ui-macos-menu-about = À propos de Tessera
ui-shortcuts-filter-clear = Effacer la recherche
ui-shortcuts-recording-prompt = Appuyez sur la combinaison…
ui-shortcuts-recording-started = Enregistrement. Appuyez sur la combinaison ; Échap annule.
ui-shortcut-cancel = Annuler
ui-shortcut-cancel-for = Annuler l’enregistrement du raccourci de { $action }
ui-nav-result-opened = « { $label } » se trouve dans { $section }.
ui-test-notification-shown = Avis d'exemple affiché à l'écran.
ui-test-notification-sent = Avis d’exemple envoyé aux notifications du système.

# N-01b
ui-nav-section = Section
ui-rules-area-empty-title = Aucune règle d’espace
ui-rules-area-empty-hint = Créez une règle et cochez « Ouvrir sur l’espace ».
ui-rules-exceptions-empty-title = Aucune exception
ui-rules-exceptions-empty-hint = Partez d’une fenêtre ouverte : choisissez l’application et dites quoi en faire.
ui-areas-create-rule-for = Créer une règle pour { $app }
ui-areas-move-selected-to = Déplacer les fenêtres sélectionnées vers
ui-shortcuts-conflict-system-uses = Le système utilise déjà cette combinaison.
ui-shortcuts-group-label = Afficher
ui-shortcut-more-for = Plus d’options pour { $action }
ui-shortcut-needs-modifier = Incluez { $ctrl }, { $alt } ou { $super } dans la combinaison.
ui-shortcuts-bases-saved = Enregistré. { $count ->
       [one] { $count } raccourci a changé.
       *[other] { $count } raccourcis ont changé.
    }
ui-about-warning-shortcut = Conflit de raccourci : { $action }. { $owner } utilise déjà la combinaison.
ui-about-warning-save-failed = Échec du dernier enregistrement. { $detail }
ui-form-label = { $label }{ "\u00A0" }:

error-app-rule-floating-whitelist = Cette règle ne peut pas laisser les fenêtres flottantes tant que ce comportement est défini par défaut. Choisissez d’organiser les fenêtres par défaut, puis enregistrez la règle.
error-app-rule-unsupported = Cette règle est incomplète ou son effet est indisponible dans cette session. Rien n’a été modifié.
log-debug-hud-background-requested-before-map = fond du HUD demandé avant l’affichage de la fenêtre

ui-shortcut-row-spoken = { $action }, raccourci { $combination }
ui-shortcuts-base-key-for = { $base }, touche { $key }
ui-shortcuts-count = { $count ->
    [one] { $count } raccourci
   *[other] { $count } raccourcis
}
ui-layouts-removed = Disposition supprimée : { $layout }.
ui-shortcuts-empty-announcement = Aucun raccourci trouvé. Essayez un autre nom ou une autre touche.

ui-rules-shadowed-warning = Une règle précédente correspond déjà à cette application.
ui-layouts-family-main-stack = Principal et pile
ui-layouts-family-grid-columns = Grille et colonnes
ui-layouts-family-focus-full = Focus et plein écran
ui-layouts-family-spiral-flow = Spirale et flux
ui-shortcut-swap = Échanger le raccourci
ui-preferences-mcp-undo-last-action = Annuler la dernière action de l'agent
hud-zoom-on = Zoom sur le focus activé
hud-zoom-off = Zoom sur le focus désactivé
hud-profile-switched = Profil : { $profile }
hud-profile-default = Profil : par défaut
ui-rule-editor-effect-open-in-main = Ouvrir dans la zone principale
ui-rule-editor-effect-sticky = Épingler sur tous les espaces de travail
ui-rule-editor-effect-open-fullscreen = Ouvrir en plein écran

ui-command-toggle-zoom-focused = Basculer le zoom de la fenêtre ayant le focus
ui-command-assign-scratchpad = Définir la fenêtre ayant le focus comme bloc-notes
ui-command-toggle-scratchpad = Afficher ou masquer la fenêtre du bloc-notes
ui-command-focus-left = Donner le focus à la fenêtre à gauche
ui-command-focus-right = Donner le focus à la fenêtre à droite
ui-command-focus-up = Donner le focus à la fenêtre au-dessus
ui-command-focus-down = Donner le focus à la fenêtre au-dessous
ui-command-swap-left = Échanger la fenêtre ayant le focus vers la gauche
ui-command-swap-right = Échanger la fenêtre ayant le focus vers la droite
ui-command-swap-up = Échanger la fenêtre ayant le focus vers le haut
ui-command-swap-down = Échanger la fenêtre ayant le focus vers le bas
ui-command-focus-previous-window = Donner le focus à la fenêtre précédente
ui-command-select-previous-workspace = Basculer vers l’espace de travail précédent
ui-command-toggle-presentation-mode = Basculer le mode présentation
ui-command-equalize-splits = Égaliser les divisions
ui-command-flip-bsp-split = Inverser la division BSP
ui-command-focus-mru-back = Cibler la fenêtre récente précédente
ui-command-focus-next-same-app = Cibler la fenêtre suivante de la même application
ui-command-focus-prev-same-app = Cibler la fenêtre précédente de la même application
ui-command-save-focused-window-rule = Enregistrer une règle pour la fenêtre active
ui-label-smart-gaps = Marges externes intelligentes
ui-tooltip-smart-gaps = Supprimer les marges externes lorsqu’une seule fenêtre organisée est visible ou qu’une fenêtre est agrandie.
ui-smart-gaps-off = Désactivé
ui-smart-gaps-single-tiled = Fenêtre organisée unique
ui-smart-gaps-single-or-zoomed = Fenêtre unique ou agrandie



ui-areas-monitor-topology = Topologie des écrans
ui-areas-monitor-scope = Espaces de travail sur { $monitor }
ui-areas-main-pane = Volet principal
ui-areas-sticky = Épinglée
ui-areas-scratchpad = Bloc-notes
ui-areas-zoomed = Agrandie
ui-mouse-drag-modifier = Modificateur de glissement
ui-mouse-shortcuts-link = Modifier dans Raccourcis
ui-about-health-title = Santé de la session
ui-about-health-compositor = Compositeur de fenêtres
ui-about-health-shortcuts = Raccourcis globaux
ui-about-health-reconciliation = Réconciliation
ui-about-health-autostart = Démarrage automatique
ui-about-health-ok = Sain
ui-about-health-compositor-attention = Intégration requise
ui-about-health-compositor-unavailable = Indisponible
ui-about-health-shortcuts-collision = Conflit de raccourcis
ui-about-health-shortcuts-unregistered = Non enregistré
ui-about-health-shortcuts-disconnected = Intégration déconnectée
ui-about-health-reconciliation-warn = Divergences détectées
ui-about-health-reconciliation-unknown = Non vérifié
ui-about-health-autostart-on = Activé
ui-about-health-autostart-off = Désactivé
ui-about-health-autostart-unavailable = Indisponible


ui-shell-tiling-paused = L’organisation des fenêtres est en pause.
ui-shell-tiling-resume = Reprendre
ui-nav-search-showing-of = Affichage de { $shown } sur { $total }
ui-permission-polling = Vérification automatique toutes les secondes…
ui-permission-step-1 = 1. Cliquez sur « Ouvrir les Réglages Système » ou « Demander l’accès » ci-dessous.
ui-permission-step-2 = 2. Activez Tessera dans Confidentialité et sécurité → Accessibilité.
ui-permission-step-2-override = 2. Activez Tessera dans Confidentialité et sécurité → Ignorer les protections du système et des apps.
ui-permission-step-3 = 3. Revenez ici : Tessera détecte l’autorisation automatiquement.
ui-layouts-custom-fold-summary = Scripts personnalisés : { $count }
ui-layouts-custom-status-valid = Valide
ui-layouts-custom-status-error = Erreur
ui-layouts-cli-new = Nouveau
ui-layouts-cli-check = Vérifier
ui-layouts-cli-watch = Surveiller
ui-layouts-cli-copy = Copier la commande
ui-layouts-cli-title = Studio JS
ui-layouts-cli-description = Créez, validez et surveillez des scripts de disposition depuis le terminal.
ui-layouts-cli-copied = Commande copiée dans le presse-papiers.
ui-shortcuts-cheat-sheet = Aide-mémoire
ui-shortcuts-cheat-sheet-copy = Copier en Markdown
ui-shortcuts-cheat-sheet-copied = Raccourcis copiés dans le presse-papiers.



ui-label-workspace-auto-back-and-forth = Aller-retour automatique d’espace de travail
ui-workspace-auto-back-and-forth-description = Sélectionner à nouveau l’espace de travail actif bascule vers l’espace de travail précédent.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = Cette fonction nécessite Tessera Pro. Activez une clé de licence pour l’utiliser.
error-access-platform-unavailable = Tessera Pro n’est pas disponible sur cette plateforme.
ui-pro-ended = Tessera Pro n’est plus actif.
ui-custom-layout-not-restored = Disposition personnalisée non restaurée, le script est absent ou illisible : { $names }
ui-custom-layout-not-restored-without-pro = Disposition personnalisée non restaurée, car elle nécessite Tessera Pro : { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = Essayez { $layout } sur { $output }
ui-layouts-suggestion-apply = Utiliser
ui-layouts-reason-portrait = L’écran est en mode portrait.
ui-layouts-reason-ultrawide = L’écran est ultra-large.
ui-layouts-reason-super-ultrawide = L’écran est super ultra-large.
ui-layouts-reason-large = L’écran est grand ({ $width } mm).
ui-layouts-reason-estimated = L’écran est grand (environ { $width } mm).
ui-layouts-suggestion-dismiss = Ignorer
ui-layouts-suggestions-switch = Suggérer une disposition pour chaque écran
ui-layouts-suggestions-switch-help = Quand un écran est branché ou change de forme, propose une disposition adaptée. Rien ne change tant que vous ne l’appliquez pas.
ui-layouts-suggestion-class-portrait = Vertical
ui-layouts-suggestion-class-ultrawide = Ultra-large
ui-layouts-suggestion-class-super-ultrawide = Super ultra-large
ui-layouts-suggestion-class-large = Grand
ui-layouts-width-measured = { $mm } mm de large
ui-layouts-width-estimated = Environ { $mm } mm de large (estimé)
ui-layouts-centered-max-width = Largeur de la disposition Centrée
ui-layouts-centered-max-width-help = La part de la largeur de l’écran qu’utilise la disposition Centrée.
ui-layouts-adaptive-min-column = Largeur minimale de colonne
ui-layouts-adaptive-min-column-help = La colonne la plus étroite que crée la disposition Colonnes adaptatives.
ui-unit-millimeters = mm
hud-layout-suggestion = Une suggestion de disposition pour { $output } attend dans les Préférences
error-layout-suggestion-none = Aucune suggestion de disposition n’attend pour cet écran.

ui-preferences-license-key-label = Vous avez déjà une clé Pro ?
ui-preferences-license-remove = Retirer la licence
error-profile-not-found = aucun profil nommé { $name } n’est défini dans la configuration
error-profile-invalid = un profil n’est pas valide et n’a pas été utilisé
error-profile-overlay-key = Le profil { $name } définit { $key }, qu’un profil ne peut pas modifier : le profil n’a pas été utilisé.
error-profile-name-empty = Le profil n’a pas de nom.
error-profile-name-long = name peut avoir au maximum { $max } caractères.
error-profile-name-character = name accepte seulement a à z, 0 à 9 et « - », pas « { $got } ».
error-profile-name-taken = Un autre profil placé avant a le même nom.
error-profile-range = { $key } doit être entre { $min } et { $max }, pas { $got }.
error-profile-number = { $key } doit être un nombre entier à partir de 0, pas { $got }.
error-profile-time = { $key } doit être une heure entre 00:00 et 23:59, pas { $got }.
error-profile-day = days accepte seulement mon, tue, wed, thu, fri, sat et sun, pas { $got }.
error-profile-same-times = from et to doivent être des heures différentes.
error-profile-no-condition = Le profil n’a aucune condition dans « when ».
error-profile-empty = { $key } est vide. Il faut au moins un élément.
error-profile-rule-twice = La règle { $rule } est à la fois dans rules-enabled et dans rules-disabled.
error-profile-malformed = Tessera ne peut pas lire la valeur de { $key }.
error-profile-unknown-field = Tessera ne connaît pas le champ { $key }.

ui-preferences-open-config-folder = Modifier dans le fichier de configuration


error-sync-off = la synchronisation est désactivée : choisissez d’abord un dossier de synchronisation
error-sync-folder-invalid = le dossier de synchronisation doit être un dossier existant donné par son chemin complet
error-sync-folder-inside-tessera = le dossier de synchronisation ne peut pas se trouver dans le dossier de configuration ou d’état de Tessera
error-sync-folder-unwritable = le dossier de synchronisation ne peut être ni lu ni écrit
error-sync-symlink = le dossier de synchronisation contient un lien symbolique à la place d’un fichier de l’instantané ; il n’est jamais suivi
error-sync-file-too-large = un fichier du dossier de synchronisation est trop volumineux pour être lu ; cet ordinateur n’est donc pas synchronisé
error-sync-session-invalid = un fichier de session du dossier de synchronisation n’est pas une session enregistrée valide ; il n’a donc pas été repris
error-sync-snapshot-invalid = un ordinateur du dossier de synchronisation a des réglages illisibles ; il n’est donc pas synchronisé
error-sync-file-unread = ce fichier ou ce dossier est illisible, trop volumineux ou n’est pas du texte ; il n’est donc pas synchronisé et les autres ordinateurs gardent leur version
error-sync-file-name-taken = un autre fichier porte ici ce nom avec d’autres majuscules ou minuscules ; celui-ci n’existe donc que sur les autres ordinateurs
error-sync-file-name-refused = Windows n’autorise pas ce nom de fichier ; le fichier n’existe donc que sur les autres ordinateurs tant qu’il n’y reçoit pas un autre nom
error-sync-conflict-not-found = aucun conflit n’est enregistré pour cette clé

ui-folder-chooser-title = Choisir un dossier…
ui-folder-chooser-failed = Impossible de choisir un dossier de synchronisation.


ui-window-sessions-save = Enregistrer
ui-window-sessions-restore = Restaurer
ui-window-sessions-launch-missing = Lancer les applications manquantes
ui-window-sessions-rename = Renommer
ui-window-sessions-delete = Supprimer
ui-window-sessions-restored = Session restaurée : { $name }
error-session-not-found = aucune session enregistrée ne s’appelle { $name }
error-session-exists = une session enregistrée nommée { $name } existe déjà
error-session-corrupt = le fichier de session { $path } est illisible ; il n’a donc pas été modifié
error-session-version = le fichier de session { $path } a été enregistré par une version plus récente de Tessera
error-session-too-large = le fichier de session { $path } est trop volumineux pour être lu
error-session-busy = une autre session est en cours de restauration ; attendez qu’elle se termine
error-session-selection = Sélectionnez au moins une fenêtre.
error-session-name = un nom de session utilise des minuscules, des chiffres et des traits d’union, 64 caractères au plus
error-session-write = le fichier de session { $path } n’a pas pu être enregistré ; le fichier précédent a été conservé
error-session-partial = la session { $name } n’a été restaurée qu’en partie

error-access-store-unavailable = L’identifiant du poste ne peut être ni lu ni enregistré sur cet ordinateur.
ui-preferences-license-deactivate = Désactiver cet ordinateur

ui-setting-on = activé
ui-setting-off = désactivé
ui-setting-changed = Modification · { $label }: { $old } → { $value }
ui-setting-undone = Annulé{ $page }: { $label } → { $value }.
ui-setting-empty = Rien à annuler.
ui-restore-page = Réinitialiser cette page…
ui-restore-confirm = Réinitialiser ({ $count })
ui-restore-standard = Tous les réglages ont leur valeur par défaut.
ui-restore-count = Réglages modifiés: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = Seuls ces réglages changent:
ui-restore-rules = Vos règles ne sont pas réinitialisées.
ui-restore-done = { $page } — Valeurs par défaut rétablies ({ $count }).
ui-setting-undo-in-area = Revenez à « { $area } » pour annuler cette modification.
ui-setting-stale = Une modification ultérieure a été conservée.
ui-restore-unreadable = Vérifiez les raccourcis illisibles du fichier.
ui-setting-unbound = Aucun raccourci
ui-setting-cycle = Votre cycle
ui-restore-safe = Aucune règle, disposition, session ou profil ne sera supprimé.
ui-setting-cycle-removed = « { $name } » a été retiré du cycle.
ui-setting-cycle-added = « { $name } » a été ajouté au cycle.
ui-setting-cycle-moved = « { $name } » passe en position { $position } dans le cycle.


ui-command-restore-window-positions = Arrêter d’organiser et remettre les fenêtres en place
hud-windows-restored =
    Les fenêtres ont retrouvé leur place
    Tessera n’organise plus les fenêtres.
hud-windows-already =
    Les fenêtres sont déjà en place
    Tessera n’organise plus les fenêtres.
hud-windows-empty =
    Aucune fenêtre à remettre en place
    Tessera n’organise plus les fenêtres.
hud-windows-unavailable =
    Les fenêtres n’ont pas encore retrouvé leur place
    Tessera n’organise plus les fenêtres, mais ne peut pas les lire pour l’instant. Réessayez dans un instant.
ui-arrange-again = Réorganiser
hud-arrange-tray = Dans la zone de notification, choisissez « { $entry } ».

ui-working-progress = { $name } — { $placed } sur { $total } en place
ui-working-moving = Déplacement de { $app }
ui-working-opening = Ouverture de { $app }
ui-working-checking = Recherche des fenêtres manquantes
ui-working-cancel = Annuler
ui-working-done = Tout est en place.
ui-working-stopped = Annulé. Les fenêtres déplacées restent en place.
ui-working-monitor = Écran déconnecté. Utilisation de l’écran principal.
ui-working-closed = Fermée et lancement désactivé.
ui-working-missing = Application non installée.
ui-working-timeout = Aucune fenêtre à temps.
ui-working-workspace = Espace indisponible.
ui-working-failed = Impossible d’ouvrir ou de déplacer la fenêtre.
ui-working-canceled = Annulé avant cette fenêtre.
ui-working-moved-by-user = Vous avez déplacé cette fenêtre. Elle reste à cet endroit.
ui-working-retry = Réessayer
ui-working-license = Tessera Pro est nécessaire. Aucune fenêtre déplacée. La session reste enregistrée.
ui-working-close = Fermer



ui-section-application-updates = Mises à jour
ui-label-notify-new-version = Me prévenir des nouvelles versions
ui-help-notify-new-version = Tessera consulte la liste publique des versions une fois par jour. Aucun identifiant n’est envoyé. Comme sur tout site web, le serveur voit votre adresse internet.
ui-label-running-version = Version installée { $version }
ui-button-check-new-version = Vérifier maintenant
ui-new-version-never = Aucune vérification effectuée.
ui-new-version-reading = Vérification…
ui-new-version-none = Vous avez la dernière version.
ui-new-version-failed = Impossible de lire la liste des versions. Vérifiez votre connexion internet et réessayez.
ui-new-version-available = Tessera { $version } est disponible
ui-new-version-card = Vous utilisez la version { $version }. La page des nouveautés s’ouvre dans votre navigateur.
ui-button-new-version-notes = Voir les nouveautés
hud-new-version = Vous utilisez la version { $version }. Tessera ne télécharge et n’installe rien. Consultez À propos et diagnostic.
ui-unavailable-new-version-flatpak = Le Flatpak de Tessera n’a pas accès au réseau et ne recherche donc pas de nouvelles versions.

error-config-paused = Corrigez le fichier pour modifier les réglages
error-window-stopped = Tessera a arrêté la disposition : il a perdu le contact avec le système de fenêtres
ui-config-back = Configuration lue : la disposition reprend. Tessera a lu le fichier corrigé, sans redémarrer.
ui-config-off = Configuration lue. La disposition reste désactivée : le fichier contient « tiling-enabled: false ».
ui-config-paused = Disposition en pause
ui-config-line = Erreur de configuration à la ligne { $line }
ui-config-setting = Le fichier de configuration contient une valeur incorrecte pour { $setting }
ui-config-read = Tessera ne peut pas lire la configuration
ui-config-paused-detail = Disposition en pause.
ui-config-unchanged = Tessera n’a pas modifié le fichier.
ui-config-open = Ouvrir le fichier
ui-config-preferences = Ouvrir les préférences
ui-config-unmoved = Aucune fenêtre déplacée. Le fichier est intact.
ui-config-tray = Disposition en pause : erreur à la ligne { $line }
ui-config-resumed = Tessera dispose à nouveau les fenêtres
ui-config-restarted = Tessera a redémarré
ui-config-still = Les fenêtres restent en place.
ui-config-retry = Le fichier a été relu et contient encore une erreur.
ui-config-retry-line = Le fichier a été relu. L’erreur de la ligne { $line } est toujours là.
ui-config-detail = Tessera ne comprend pas cette ligne : { $detail }
ui-config-lost = Aucun contact avec le système de fenêtres : la disposition est arrêtée. Relancez Tessera.
ui-config-no-contact = Aucun contact
ui-config-state-paused = En pause
ui-config-stopped = Disposition arrêtée
ui-config-tray-stopped = Disposition arrêtée : aucun contact avec le système de fenêtres
ui-config-login-read = Disposition en pause : Tessera ne peut pas lire la configuration
ui-config-login-setting = Disposition en pause : valeur incorrecte pour { $setting }
ui-config-login-line = Disposition en pause : erreur à la ligne { $line } de la configuration


hud-problem-sizes = Impossible d’enregistrer la taille des fenêtres.
hud-problem-disk = Le disque est plein ou le dossier est en lecture seule.
hud-problem-keys = { $count ->
    [one] Le système a refusé un raccourci.
   *[other] Le système a refusé { $count } raccourcis.
    }
hud-problem-held = Un autre programme utilise peut-être les mêmes touches.
hud-spoken = Tessera : { $text }
hud-spoken-warning = Tessera, avertissement : { $text }
hud-spoken-error = Tessera, erreur : { $text }
hud-notified-error = Erreur : { $text }
hud-problem-settings = { $count ->
    [one] Un réglage du fichier n’a pas été utilisé
   *[other] { $count } réglages du fichier n’ont pas été utilisés
    }
hud-problem-first = La première disposition des fenêtres a échoué.
hud-problem-start = { $count } avis au démarrage
hud-problem-held-count = { $count } avis pendant la présentation
hud-problem-count = { $count } avis
hud-problem-see = Voir À propos et diagnostic.
ui-problem-view = Voir les problèmes
ui-problem-unknown = Tessera ne connaît pas « { $setting } ».
ui-problem-unknown-title = Réglage inconnu dans le fichier de configuration
ui-problem-value = Tessera ne peut pas utiliser la valeur de « { $setting } ».
ui-problem-value-title = Valeur non valide dans le fichier de configuration
ui-problem-rest = { $text } Les autres réglages sont utilisés.
ui-problem-retry = Réessayer
ui-problem-file = Voir dans le fichier
ui-problem-arrange = Réorganiser
ui-problem-log = Journal de Tessera
ui-problem-open = Ouvrir le dossier du journal
ui-problem-register = Réenregistrer
ui-problem-reread = Corrigé, relire
ui-problem-saved = Tailles et dispositions enregistrées.
ui-problem-failed = Échec de l’enregistrement.
ui-problem-registered = Raccourcis enregistrés.
ui-problem-read = Fichier relu sans erreur.
ui-problem-arranged = Fenêtres organisées.
ui-problem-no-answer = Une fenêtre n’a pas répondu à temps. Les fenêtres sont restées en place.

ui-integration-action-enable = Activer…
ui-integration-retry = Réessayer…
ui-integration-result-on = Installée et active.
ui-integration-script-title = Script de KWin (KDE Plasma)
ui-integration-script-description = Permet à Tessera de lister, activer, déplacer et redimensionner les fenêtres sous KDE Plasma Wayland. Il n’est installé que si vous le demandez.
ui-integration-script-missing = L’intégration avec KDE Plasma est absente
ui-integration-script-question-enable = Activer l’intégration avec KDE Plasma ?
ui-integration-script-question-install = Installer l’intégration avec KDE Plasma ?
ui-integration-script-question-remove = Supprimer l’intégration avec KDE Plasma ?
ui-integration-script-question-update = Mettre à jour l’intégration avec KDE Plasma ?
ui-integration-script-old = L’intégration avec KDE Plasma ne correspond pas à cette version de Tessera
ui-integration-script-off = L’intégration avec KDE Plasma est désactivée
ui-integration-script-waiting = En attente de la réponse de KWin.
ui-integration-script-consent-install = Installer le script Tessera pour KWin dans { $path } ? Il permet à Tessera de lister, activer, déplacer et redimensionner vos fenêtres sous KDE Plasma Wayland. Tessera l’active dans les réglages de KWin (kwinrc). Si la disposition est activée, vos fenêtres sont organisées juste après. Rien d’autre n’est modifié.
ui-integration-shell-missing = L’intégration avec GNOME est absente
ui-integration-shell-question-enable = Activer l’intégration avec GNOME ?
ui-integration-shell-question-install = Installer l’intégration avec GNOME ?
ui-integration-shell-question-remove = Supprimer l’intégration avec GNOME ?
ui-integration-shell-question-update = Mettre à jour l’intégration avec GNOME ?
ui-integration-shell-old = L’intégration avec GNOME ne correspond pas à cette version de Tessera
ui-integration-shell-off = L’intégration avec GNOME est désactivée
ui-integration-shell-waiting = En attente de la réponse de GNOME Shell.
ui-integration-script-consent-remove = Désactiver le script Tessera pour KWin et supprimer { $path } ? Tessera cessera d’organiser les fenêtres sous KDE Plasma Wayland.
cli-kwin-script-enable-failed = KWin ne l’a pas activé ({ $detail }). Activez-le dans la Configuration du système, à la page « Scripts KWin ».
cli-kwin-script-cleanup-warning = Une étape de nettoyage n’a pas pu être terminée ({ $detail }). Vérifiez la page « Scripts KWin » dans la Configuration du système.
cli-gnome-ext-next-login = Fermez la session puis reconnectez-vous pour l’activer.
ui-control-unavailable-integration = Tessera ne peut pas encore joindre le gestionnaire de fenêtres. Voyez ce qui manque à la page « Espaces de travail et fenêtres ».
ui-integration-paused = L’organisation des fenêtres est en pause.
cli-kwin-script-next-login = Fermez la session puis reconnectez-vous pour l’activer.
ui-integration-missing-detail = Sans cette intégration, Tessera ne peut pas déplacer les fenêtres.
ui-integration-old-detail = Avec la version installée, Tessera ne peut pas déplacer les fenêtres.
ui-integration-off-detail = Tant que cette intégration est désactivée, Tessera ne peut pas déplacer les fenêtres.
ui-integration-installing = Installation de l’intégration…
ui-integration-updating = Mise à jour de l’intégration…
ui-integration-enabling = Activation de l’intégration…
ui-integration-install-failed = Échec de l’installation de l’intégration
ui-integration-update-failed = Échec de la mise à jour de l’intégration
ui-integration-enable-failed = Échec de l’activation de l’intégration
ui-integration-tray-install = Installer l’intégration…
ui-integration-tray-update = Mettre à jour l’intégration…
ui-integration-tray-enable = Activer l’intégration…
ui-integration-confirm-update = Mettre à jour
ui-integration-confirm-enable = Activer

ui-command-show-shortcuts = Afficher les raccourcis à l’écran
ui-tray-shortcuts = Raccourcis à l’écran
ui-panel-hold = Maintenir puis appuyer
ui-panel-toggle = ouvre et ferme
ui-panel-close = ferme
ui-panel-change = Modifier les raccourcis…
ui-panel-active = actif
ui-panel-title = Raccourcis
ui-panel-layouts = Dispositions
ui-panel-windows = Fenêtres
ui-panel-monitors = Écrans
ui-panel-areas = Écrans et espaces
ui-panel-line-size = Zone principale : réduire · agrandir
ui-panel-line-count = Fenêtres principales : plus · moins
ui-panel-line-focus = Focus : précédente · suivante
ui-panel-line-swap = Échanger : précédente · suivante
ui-panel-line-focus-main = Focus sur la principale
ui-panel-line-swap-main = Échanger avec la principale
ui-panel-line-float = Flotter ou organiser
ui-panel-line-tiling = Activer ou suspendre Tessera
ui-panel-line-focus-side = Focus : précédent · suivant
ui-panel-line-focus-number = { $count ->
        [2] Focus sur l’écran { $first } ou { $last }
       *[other] Focus sur l’écran { $first } à { $last }
    }
ui-panel-line-move-side = Déplacer : précédent · suivant
ui-panel-line-move-number = { $count ->
        [2] Déplacer vers l’écran { $first } ou { $last }
       *[other] Déplacer vers l’écran { $first } à { $last }
    }
ui-panel-line-area-side = Déplacer vers l’espace voisin
ui-panel-line-area-number = { $count ->
        [2] Déplacer vers l’espace { $first } ou { $last }
       *[other] Déplacer vers l’espace { $first } à { $last }
    }



ui-welcome-title = Bienvenue dans Tessera
ui-welcome-intro = Tessera organise les fenêtres ouvertes pour éviter tout chevauchement.
ui-welcome-before = Avant
ui-welcome-after = Après : { $layout }
ui-welcome-five = Cinq raccourcis pour commencer
ui-welcome-all = Tous les raccourcis
ui-welcome-login = Ouvrir Tessera à la connexion
ui-welcome-arrange = Organiser mes fenêtres
ui-welcome-later = Pas maintenant
ui-welcome-permission = Autoriser…
ui-welcome-missing = L’autorisation d’accessibilité manque
ui-welcome-missing-detail = Sans elle, Tessera ne peut pas déplacer les fenêtres.
ui-welcome-missing-asked = Dans Réglages Système, activez Tessera dans Confidentialité et sécurité → Accessibilité.
ui-welcome-missing-asked-override = Dans Réglages Système, activez Tessera dans Confidentialité et sécurité → Ignorer les protections du système et des apps.
ui-welcome-connecting = En attente de la réponse du gestionnaire de fenêtres.
ui-welcome-wait = En attente de votre réponse
ui-welcome-granted = Aucune fenêtre n’a bougé. Tessera attend votre réponse.
hud-tiling-left-off = Tessera est ouvert et l’organisation est désactivée
hud-first-arrangement = Vos fenêtres sont organisées
ui-welcome-tray = Menu Tessera dans la zone de notification
ui-welcome-menu = Menu Tessera dans la barre des menus
ui-welcome-tooltip = Tessera attend votre réponse pour organiser les fenêtres
ui-welcome-unavailable = Le démarrage automatique est indisponible.
ui-welcome-installed = Intégration installée
ui-welcome-relogin = Déconnectez-vous puis reconnectez-vous pour activer l’intégration. Ouvrez ensuite Tessera pour organiser vos fenêtres.
ui-welcome-open = Ouvrir l’accueil
ui-swap-offer-title = Cet échange ne tient pas ici
ui-swap-conflict-column = { $first } et { $second } ne tiennent pas dans la même colonne.
ui-swap-conflict-row = { $first } et { $second } ne tiennent pas dans la même ligne.
ui-swap-conflict-one-column = Les fenêtres de { $app } ne tiennent pas dans la même colonne.
ui-swap-conflict-one-row = Les fenêtres de { $app } ne tiennent pas dans la même ligne.
ui-swap-conflict-anonymous = Une application
ui-swap-conflict-single = { $app } ne tient pas dans l’espace attribué.
ui-swap-conflict-unknown = Ces fenêtres ne tiennent pas ensemble ici.
ui-swap-offer-fits = Elles tiennent dans cette autre disposition.
ui-swap-offer-outside = Cette disposition ne fait pas partie de votre cycle.
ui-swap-offer-incomplete = Tessera n’a pas pu terminer la vérification des autres dispositions.
ui-swap-offer-no-fit = { $count ->
    [one] Aucune autre disposition ne peut accueillir la fenêtre.
   *[other] Aucune autre disposition ne peut accueillir les { $count } fenêtres.
    }
ui-swap-offer-apply = Utiliser cette disposition et échanger
ui-swap-offer-dismiss = Ignorer
ui-swap-offer-undo = Annuler
ui-swap-offer-receipt = { $first } et { $second } ont échangé leur place.
ui-swap-offer-receipt-one = Les fenêtres de { $app } ont échangé leur place.
ui-swap-offer-now = Actuelle
ui-swap-offer-suggested = Suggérée
ui-swap-offer-description-now = Disposition actuelle : { $layout }.
ui-swap-offer-description-suggested = Disposition suggérée : { $layout }.
ui-swap-offer-open-layouts = Ouvrez Dispositions pour répondre.

error-profile-time-missing = L’horaire n’a pas de champ { $key }.
