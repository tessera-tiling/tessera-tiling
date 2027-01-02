error-custom-layout-invalid-request = la requête de disposition personnalisée est invalide
error-custom-layout-protocol-version = le processus de travail de la disposition personnalisée utilise une version de protocole incompatible
error-custom-layout-js-exception = le script de la disposition personnalisée a échoué
error-custom-layout-invalid-geometry = la disposition personnalisée a renvoyé une géométrie de fenêtre invalide
error-custom-layout-timeout = la disposition personnalisée a dépassé sa limite de temps d’exécution
error-custom-layout-unsupported-operation = l’opération de la disposition personnalisée n’est pas prise en charge
error-custom-layout-internal = le processus de travail de la disposition personnalisée a échoué
error-custom-layout-sandbox-unavailable = le bac à sable du système d’exploitation pour la disposition personnalisée n’est pas disponible
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = impossible de charger le script d’une disposition personnalisée
log-warning-custom-layout-too-large = le script de disposition personnalisée dépasse la taille limite
log-warning-mcp-allowed-tool-unknown = l’outil MCP autorisé configuré est inconnu de cette version
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = le cadre de la fenêtre est vide
# A script extends a native layout this build does not know.
error-layout-unknown-extension = extension de disposition native inconnue { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = identifiant de fenêtre non valide { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = la disposition { $layout } n’expose pas { $command }
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = le fil d’évaluation des dispositions a paniqué
ui-tab-agents = Agents IA
ui-header-desc-agents = Confiez vos fenêtres à Claude, Codex ou un autre agent. Vous décidez de ce qu’il voit et modifie.
ui-search-entry-agents = Agents IA (MCP)
ui-preferences-mcp-enabled-help = Seuls les programmes que vous ouvrez sur cet ordinateur peuvent se connecter.
ui-search-synonym-mcp = agents IA MCP assistant
ui-mcp-permission-title = Autorisation
ui-mcp-connect-title = Connecter un agent
ui-mcp-command-copied = Texte copié.
ui-button-mcp-copy = Copier
ui-mcp-activity-title = Actions des agents
ui-mcp-activity-undo-title = Dernier changement de disposition
ui-mcp-connect-format-cli = Commande CLI
ui-mcp-connect-format-json = JSON mcpServers
ui-mcp-connect-format-label = Format de connexion
# Pro page
ui-tab-activate = Activer
ui-header-desc-pro = Votre clé de licence et les fonctions qu’elle débloque.
error-license-malformed = Cette clé de licence n’a pas un format valide.
error-license-unknown-key-id = Cette clé de licence a été signée avec une clé que cette version ne connaît pas. Mettez Tessera à jour et réessayez.
error-license-bad-signature = La signature de cette clé de licence n’est pas valide.
error-license-unsupported-version = Cette clé de licence utilise un format que cette version ne prend pas en charge. Mettez Tessera à jour et réessayez.
error-license-id-not-allowed = Cette clé de licence n’est plus acceptée.
error-license-no-pro-entitlement = Cette clé de licence n’inclut pas Tessera Pro.
error-license-too-large = Cette clé de licence est trop longue.
error-license-file-unreadable = Le fichier de licence { $path } est illisible ou ne contient pas de clé valide. Il n’a pas été modifié.
error-license-file-write = Impossible d’écrire le fichier de licence { $path }.
error-license-removed-meanwhile = La licence a été retirée de cet ordinateur pendant l’activation, la clé n’a donc pas été enregistrée. Pour utiliser Pro, activez de nouveau la clé.
error-license-backup-exists = Impossible de mettre de côté le fichier de licence { $path }, car sa copie de sauvegarde existe déjà. Réessayez dans un instant.
cli-license-status = Tessera Pro : { $status ->
        [licensed] actif
       *[free] inactif
    } (fichier de licence { $path })
cli-license-mismatch = Avertissement : cette commande lit { $path } et trouve Tessera Pro { $status ->
        [licensed] actif
       *[free] inactif
    }, contrairement au Tessera en cours d’exécution. Les deux utilisent peut-être des dossiers d’état différents.
# Pro page.
ui-pro-about-license-summary = Ce programme est régi par le contrat de licence utilisateur final de Tessera. Son cœur est un logiciel libre sous licence publique générale GNU, version 3 ou ultérieure. Les composants tiers conservent leurs propres licences. Le logiciel est fourni « en l’état », sans garantie d’aucune sorte.
ui-pro-heading = Tessera Pro
ui-pro-description = Licence individuelle. Payez une fois, sans abonnement.
ui-pro-features-heading = Ce que Pro débloque
ui-pro-feature-custom-layouts = Dispositions JavaScript personnalisées
ui-pro-feature-mcp = Serveur MCP pour les agents IA
ui-pro-feature-presets = Préréglages de disposition nommés
ui-pro-feature-custom-layouts-detail = Écrivez vos propres règles pour placer les fenêtres.
ui-pro-feature-mcp-detail = Contrôlez Tessera avec des agents et des outils compatibles.
ui-pro-feature-presets-detail = Enregistrez des combinaisons de dispositions pour les réutiliser.
ui-pro-feature-context-profiles-detail = Changez les réglages selon le contexte de travail.
ui-pro-feature-sync-detail = Utilisez les mêmes réglages sur tous vos ordinateurs, grâce à un dossier à vous.
ui-pro-feature-window-sessions-detail = Enregistrez ce qui est ouvert et la place de chaque fenêtre, puis rouvrez tout plus tard.
ui-pro-license-heading = Votre licence
ui-pro-status-free = Gratuit : les fonctions Pro sont verrouillées.
ui-pro-status-licensed = Licence au nom de { $name }
ui-pro-status-licensed-generic = Sous licence
ui-pro-key-activate = Activer
ui-pro-remove-confirm = Retirer la licence de cet ordinateur
ui-pro-remove-effect = Les pages Pro disparaissent et leurs fonctions s’arrêtent. Rien n’est supprimé.
ui-pro-buy = Acheter Pro
ui-pro-recover = Récupérer une clé
cli-profile-list-empty = Aucun profil n’est défini dans la configuration.
cli-profile-status-active = Profil actif : { $name }
cli-profile-status-none = Aucun profil n’est actif : la configuration de base s’applique.
cli-profile-status-manual = Choisi à la main. Lancez « tessera profile auto » pour que les conditions choisissent de nouveau.
cli-profile-status-automatic = Choisi automatiquement selon les conditions des profils.
cli-profile-used = Le profil { $name } reste utilisé jusqu’à ce que vous lanciez « tessera profile auto ».
cli-profile-auto = Les conditions des profils choisissent de nouveau le profil actif.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = Profils
ui-header-desc-profiles = Un profil change certains réglages tant que ses conditions sont remplies. Ensuite, la configuration de base revient.
ui-profiles-heading = Profils de contexte
ui-profiles-order-hint = En automatique, le premier dont tout est rempli devient actif. Les boutons de déplacement changent l’ordre.
ui-profiles-use-now = Utiliser maintenant
ui-profiles-active = Profil actif : { $name }
ui-profiles-default = Aucun profil actif : la configuration de base s’applique.
ui-profiles-invalid = Non valide : { $reason }
ui-profiles-in-use = Utilisé
ui-profiles-changes = Change { $changes }
ui-profiles-set = { $name } : { $value }
ui-profiles-reason = { $reason ->
        [manual] Choisi par vous. Il reste jusqu’à ce que vous reveniez au mode automatique.
        [matched] C’est le premier de la liste dont tout est rempli maintenant.
        [settling] Un autre profil s’appliquera quand les conditions seront stables.
        [held] Un autre profil attend que l’application active se stabilise.
       *[none] Aucun profil ne remplit toutes ses conditions.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] Les écrans connectés
        [time] L’heure locale
        [focused-app] L’application active
       *[network] Le réseau
    } ne peut pas être lu ici, donc les conditions qui en dépendent ne sont pas remplies.
ui-pro-feature-context-profiles = Profils de contexte
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = Synchronisation : désactivée
cli-sync-folder = Synchronisation : activée, via { $folder }
cli-sync-machine = Cette machine : { $label } ({ $machine })
cli-sync-last-export = Dernier export : { $when }
cli-sync-last-import = Dernier import : { $when }
cli-sync-never = jamais
cli-sync-ago = il y a { $seconds } s
cli-sync-machines = Machines vues : { $machines }
cli-sync-waiting = En attente du client de synchronisation : { $machines }
cli-sync-conflict = Conflit sur { $key } : cette machine a { $local }, { $label } a { $remote }
cli-sync-absent = (manquant)
cli-sync-last-error = Dernière erreur : { $error }
ui-tab-sync = Synchronisation
ui-header-desc-sync = Gardez les mêmes réglages sur chaque machine grâce à un dossier partagé.
ui-sync-heading = Synchroniser les ordinateurs
ui-sync-description = Utilisez les mêmes réglages sous macOS, Windows et Linux grâce à votre dossier.
ui-sync-folder-unset = Aucun dossier choisi
ui-sync-disable = Désactiver
ui-sync-status-idle = À jour
ui-sync-status-waiting-client = En attente du client de synchronisation : { $machines }
ui-sync-take-local = Garder cette valeur
ui-sync-take-remote = Utiliser celle de { $label }
ui-sync-restored = Ces fichiers ou dossiers avaient disparu ; Tessera a donc rétabli ce qu’il avait synchronisé en dernier.
ui-sync-conflict-notice = Rien n’a été perdu. Chaque ordinateur conserve sa valeur jusqu’à votre choix. Les autres modifications des deux ordinateurs sont déjà appliquées.
ui-sync-privacy-note = Le dossier contient vos réglages en fichiers texte non chiffrés. Les sessions enregistrées nomment les applications que vous utilisez.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = Sessions de fenêtres
ui-header-desc-window-sessions = Enregistrez vos applications ouvertes et l’emplacement de chaque fenêtre, puis restaurez-les plus tard.
ui-window-sessions-heading = Enregistrer la session actuelle
ui-window-sessions-name = Nom
ui-window-sessions-name-help = Lettres minuscules, chiffres et tirets.
ui-window-sessions-launch-missing-help = Lors de la restauration, lance les applications installées qui ne sont pas ouvertes.
ui-window-sessions-saved-heading = Sessions enregistrées
ui-window-sessions-empty = Aucune session enregistrée
ui-window-sessions-misnamed = Fichiers absents de la liste : { $files }. Le nom d’une session ne peut contenir que des lettres minuscules de a à z, des chiffres et des tirets, avec 64 caractères au maximum.
ui-window-sessions-delete-confirm = La session « { $name } » sera supprimée. Les applications et les fenêtres ne changent pas.
ui-window-sessions-entries = { $count ->
    [one] { $count } fenêtre
   *[other] { $count } fenêtres
}
ui-window-sessions-saved-at = { $entries } · enregistrée le { $date }
ui-window-sessions-report = Dernière restauration : { $name }
ui-window-sessions-outcome-placed = Placée
ui-window-sessions-outcome-already-placed = Déjà en place
ui-window-sessions-outcome-launched = Lancée et placée
ui-window-sessions-outcome-not-launchable = Introuvable pour le lancement
ui-window-sessions-outcome-not-running = Pas ouverte
ui-window-sessions-outcome-unmanaged = Pas une fenêtre d’application ; ignorée
ui-window-sessions-outcome-timed-out = N’est pas apparue à temps
ui-window-sessions-outcome-output-missing = Écran absent ; placée sur l’écran principal
ui-window-sessions-outcome-workspace-unsupported = Espace de travail non pris en charge sur ce système ou cet écran
ui-window-sessions-outcome-failed = Impossible de la placer
ui-tray-restore-session = Restaurer une session
cli-session-list-empty = Aucune session de fenêtres n’est enregistrée.
error-lease-pending = Cette clé de licence doit être activée en ligne sur cet ordinateur.
error-lease-too-large = Le bail du poste est trop long.
error-lease-malformed = Le bail du poste n’est pas dans un format valide. Activez la clé à nouveau.
error-lease-unknown-key-id = Le bail du poste a été signé avec une clé que cette version ne connaît pas. Mettez Tessera à jour.
error-lease-bad-signature = Le bail du poste a une signature non valide. Activez la clé à nouveau.
error-lease-unsupported-version = Le bail du poste utilise un format que cette version ne prend pas en charge. Mettez Tessera à jour.
error-lease-seat-mismatch = Le bail du poste appartient à un autre ordinateur ou poste. Activez la clé à nouveau.
error-lease-lifetime-too-long = Le bail du poste dure plus longtemps que permis. Activez la clé à nouveau.
error-lease-future-issued = Le bail du poste a été émis dans le futur. Vérifiez l’horloge du système.
error-lease-expired = Le bail du poste a expiré. Connectez-vous à internet pour que Tessera puisse le renouveler.
error-lease-clock-rollback = L’horloge du système retarde sur la dernière heure de confiance. Corrigez l’horloge. Si elle est déjà à l’heure, connectez-vous à Internet pour utiliser Tessera Pro.
error-seat-damaged = Les données de cette installation sont endommagées. Réactivez la clé.
error-seat-confirm = Voulez-vous réactiver la clé même si cela peut utiliser un autre de vos 3 postes ?
ui-pro-install-yes = Oui
error-seat-store-locked = Le trousseau d’identifiants du système est verrouillé. Déverrouillez-le et réessayez.
error-seat-store-waiting = En attente du trousseau d’identifiants du système. Répondez à la demande d’accès si elle apparaît.
error-seat-store-denied = Impossible d’accéder au trousseau d’identifiants du système. Vérifiez ses réglages d’accès et réessayez.
error-seat-issuer-unreachable = Le service d’activation est injoignable. Vérifiez la connexion à internet et réessayez.
error-seat-issuer-uncertain = Le service d’activation n’a pas répondu à temps. Réessayez : la même demande sera reprise.
error-seat-issuer-unavailable = Le service d’activation est indisponible. Réessayez plus tard.
error-seat-invalid-key = Le service d’activation ne connaît pas cette clé de licence.
error-seat-update-required = Cette version de Tessera ne peut plus renouveler son poste. Mettez Tessera à jour.
error-seat-rate-limited = Trop de demandes d’activation. Réessayez dans quelques minutes.
error-seat-license-inactive = Cette licence n’est plus active.
error-seat-exists = Cet ordinateur occupe déjà un poste pour cette clé, mais son identifiant local est manquant. Le poste est libéré à la fin de son bail ; réessayez alors, ou utilisez la page de récupération.
error-seat-limit-reached = Les 3 postes de cette licence sont utilisés. Désactivez Tessera sur un autre ordinateur et réessayez à la fin de son bail, au plus tôt { $time }.
error-seat-cloned = Ce poste a été copié sur un autre ordinateur, il a donc été suspendu. Activez la clé à nouveau sur cet ordinateur.
error-seat-inactive = Le poste de cet ordinateur a été libéré. Activez la clé à nouveau pour utiliser Tessera Pro ici.
ui-pro-activation-note = L’activation se fait en ligne et utilise l’un des 3 postes de la licence. Tessera renouvelle le poste tous les 7 jours et fonctionne hors ligne.
ui-pro-license-waiting = En attente du trousseau d’identifiants du système ou du service d’activation. Le système peut vous demander de déverrouiller le trousseau. Tessera continue d’organiser vos fenêtres.
ui-pro-lease-until = Bail du poste valable jusqu’au { $time }
ui-pro-deactivate-confirm = Libérer le poste de cet ordinateur
ui-pro-data-retained = Avez-vous déjà utilisé Pro sur cet ordinateur ? Vos sessions, profils, dispositions personnalisées et préréglages sont toujours conservés et redeviennent disponibles à l’activation.
ui-pro-remove-note = Retirer la clé fonctionne hors ligne et ne libère pas le poste ; désactivez d’abord pour le laisser à un autre ordinateur.
cli-license-lease = Bail du poste valable jusqu’au { $time }

ui-mcp-tool-description-get-tiling-state = Disposition actuelle, proportions et nombre de fenêtres principales, état du mosaïquage.
ui-mcp-tool-description-list-windows = Fenêtres gérées et leur position ; leurs titres ne sont pas exposés.
ui-mcp-tool-description-list-workspaces = Espaces de travail connus du moteur.
ui-mcp-tool-description-list-outputs = Écrans connectés, avec identifiants et géométrie.
ui-mcp-tool-description-get-active-window = Fenêtre active, le cas échéant.
ui-mcp-tool-description-get-capabilities = Ce que le moteur actif peut observer et modifier.
ui-mcp-tool-description-get-reconciliation = Indique si les cadres observés correspondent aux positions demandées.
ui-mcp-tool-description-select-layout = Sélectionner une disposition par sa clé.
ui-mcp-tool-description-select-custom-layout = Sélectionner une disposition personnalisée par sa clé.
ui-mcp-tool-description-cycle-layout = Passer à la disposition configurée suivante ou précédente.
ui-mcp-tool-description-set-main-ratio = Définir la proportion du panneau principal.
ui-mcp-tool-description-adjust-main-pane = Agrandir ou réduire le panneau principal selon le pas configuré.
ui-mcp-tool-description-focus-direction = Activer la fenêtre voisine dans une direction.
ui-mcp-tool-description-swap-direction = Échanger la fenêtre active avec sa voisine dans une direction.
ui-mcp-tool-description-focus-main = Activer le panneau principal.
ui-mcp-tool-description-swap-main = Échanger la fenêtre active avec le panneau principal, ou revenir.
ui-mcp-tool-description-swap-windows = Échanger deux fenêtres par identifiant. Deux fenêtres mosaïquées sur des écrans différents échangent aussi leurs écrans.
ui-mcp-tool-description-move-window-to-output = Déplacer une fenêtre vers un autre écran.
ui-mcp-tool-description-throw-focused-to-workspace = Déplacer la fenêtre active vers un espace de travail.
ui-mcp-tool-description-set-tiling = Activer ou désactiver le mosaïquage.
ui-mcp-tool-description-focus-window = Activer une fenêtre par identifiant.
ui-mcp-tool-description-set-window-floating = Définir le mode flottant d’une fenêtre.
ui-mcp-tool-description-set-window-sticky = Afficher une fenêtre dans tous les espaces de travail.
ui-mcp-tool-description-move-window-to-workspace = Déplacer une fenêtre vers un espace de travail.
ui-mcp-tool-description-restore-last-arrangement = Restaurer la disposition précédant la dernière modification de l’agent.
ui-mcp-tool-description-assign-scratchpad = Attribuer la fenêtre active au tiroir flottant.
ui-mcp-tool-description-toggle-scratchpad = Afficher ou masquer le tiroir flottant attribué.
ui-mcp-tool-description-toggle-zoom-focused = Agrandir ou restaurer la fenêtre mosaïquée active.
ui-mcp-tool-description-focus-previous-window = Activer la fenêtre active précédemment.
ui-mcp-tool-description-select-previous-workspace = Revenir à l’espace de travail actif précédemment.
ui-mcp-tool-description-toggle-presentation-mode = Basculer le mode présentation : couper l’HUD, masquer le tiroir et appliquer les espaces intelligents.
ui-mcp-tool-description-list-presets = Lister les préréglages de disposition enregistrés.
ui-mcp-tool-description-save-preset = Enregistrer la disposition actuelle sous un nom.
ui-mcp-tool-description-apply-preset = Appliquer un préréglage à l’espace de travail actif.
ui-mcp-tool-description-equalize-splits = Réinitialiser les proportions des panneaux et séparateurs à parts égales.
ui-mcp-tool-description-flip-bsp-split = Inverser l’orientation du séparateur BSP actif.
ui-mcp-tool-description-set-main-pane-count = Définir le nombre de fenêtres du panneau principal.
ui-mcp-tool-description-focus-same-app = Activer la fenêtre suivante ou précédente de la même application.
ui-mcp-tool-description-save-focused-window-rule = Enregistrer une règle flottante ou mosaïque pour la fenêtre active.
ui-mcp-tool-description-apply-batch = Appliquer atomiquement jusqu’à 8 commandes de modification.
ui-mcp-tool-description-session-rules = Règles de fenêtres flottantes et d’espaces de travail ; les motifs de titre de fenêtre sont masqués.
ui-mcp-tool-description-config-current = Les préférences en vigueur.
ui-profiles-automatic = Choisir le profil automatiquement
ui-sync-folder = Dossier
ui-sync-now = Synchroniser maintenant
ui-sync-conflicts = Modifié sur les deux ordinateurs
ui-pro-feature-window-sessions = Sessions de fenêtres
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
ui-sync-change = Changer de dossier…
ui-sync-start = Choisissez un dossier déjà copié par votre service de stockage en ligne pour démarrer la synchronisation.
ui-sync-saved = Dernière sauvegarde le { $date }
ui-sync-update-other = Mettez Tessera à jour sur cet autre ordinateur. En attendant, aucun échange ni aucune perte.
ui-sync-retire = Vous ne vous servez plus de cet autre ordinateur ? Supprimez le dossier qui commence par { $id } dans { $path }.
ui-sync-newer = Utilise une version plus récente de Tessera
ui-sync-received = Dernière modification reçue il y a { $minutes } min
ui-sync-unreachable = Tessera ne trouve pas le dossier
ui-sync-missing-detail = Vos réglages restent actifs et seront synchronisés dès son retour.
ui-sync-retry = Rechercher à nouveau
ui-sync-out-of-reach = Inaccessible
ui-sync-wait-folder = En attente du dossier
ui-sync-update-here = Mettez Tessera à jour sur cet ordinateur. En attendant, aucun échange ni aucune perte.
ui-sync-wait-update = En attente de la mise à jour des autres ordinateurs
ui-sync-computers = Ordinateurs
ui-sync-alone = Choisissez le même dossier sur l’autre ordinateur avec Tessera Pro.
ui-sync-gap = Espace entre les fenêtres
ui-sync-layouts = Dispositions et cycle
ui-sync-cycle = Votre cycle de dispositions
ui-sync-this = Cet ordinateur · { $status }
ui-sync-choice = Choisissez les valeurs des réglages modifiés sur les deux ordinateurs
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = La combinaison de base 1 utilise la touche adaptée à chaque système :
ui-sync-monitors-note = Les écrans utilisés et la disposition de chacun
ui-sync-edges-note = Celle de cet ordinateur et de chaque écran
ui-sync-style-note = Chaque système a le sien
ui-sync-tiling-note = L’activation ou la désactivation ici n’affecte pas les autres ordinateurs
ui-sync-unknown = Disposition inconnue
ui-sync-unknown-id = Disposition inconnue ({ $id })
ui-sync-empty-cycle = Aucune disposition
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = Aucun autre ordinateur
ui-sync-here = Ici : { $value }
ui-sync-there = { $label } : { $value }
ui-sync-removed = Des caractères impossibles à afficher ont été omis ici. La valeur enregistrée les conserve.
ui-sync-shared = Sur tous les ordinateurs
ui-sync-rules = Règles des fenêtres
ui-sync-shortcuts = Raccourcis
ui-sync-sessions = Sessions de fenêtres et profils de contexte
ui-sync-local = Sur cet ordinateur uniquement
ui-sync-monitors = Écrans
ui-sync-edges = Distance aux bords de l’écran
ui-sync-style = Style des préférences
ui-sync-tiling = Organiser les fenêtres
ui-sync-paths = Chemins des fichiers et dossiers
ui-sync-permissions = Clé de licence et autorisations des agents
ui-mcp-action-apply-batch = Regrouper les changements
ui-mcp-action-list-windows = Voir les fenêtres, sans leurs titres
ui-mcp-action-get-active-window = Voir la fenêtre active
ui-mcp-action-focus-window = Activer une fenêtre
ui-mcp-action-focus-direction = Activer la fenêtre voisine
ui-mcp-action-focus-main = Activer le volet principal
ui-mcp-action-focus-previous-window = Revenir à la fenêtre précédente
ui-mcp-action-focus-same-app = Activer une autre fenêtre de la même application
ui-mcp-action-swap-direction = Échanger avec la fenêtre voisine
ui-mcp-action-swap-main = Échanger avec le volet principal
ui-mcp-action-swap-windows = Échanger deux fenêtres
ui-mcp-action-set-window-floating = Faire flotter ou disposer
ui-mcp-action-set-window-sticky = Épingler sur tous les espaces
ui-mcp-action-toggle-zoom-focused = Agrandir la fenêtre active
ui-mcp-action-assign-scratchpad = Ranger dans le tiroir
ui-mcp-action-toggle-scratchpad = Afficher ou masquer le tiroir
ui-mcp-action-get-tiling-state = Voir la disposition actuelle
ui-mcp-action-list-presets = Voir les préréglages
ui-mcp-action-get-reconciliation = Vérifier les positions
ui-mcp-action-select-layout = Choisir une disposition
ui-mcp-action-select-custom-layout = Choisir une disposition personnalisée
ui-mcp-action-cycle-layout = Changer de disposition
ui-mcp-action-apply-preset = Appliquer un préréglage
ui-mcp-action-set-main-ratio = Définir la taille du volet principal
ui-mcp-action-adjust-main-pane = Ajuster le volet principal
ui-mcp-action-set-main-pane-count = Définir le nombre de fenêtres principales
ui-mcp-action-equalize-splits = Égaliser les tailles
ui-mcp-action-flip-bsp-split = Pivoter la séparation
ui-mcp-action-restore-last-arrangement = Annuler la dernière modification de l’agent
ui-mcp-action-list-workspaces = Voir les espaces de travail
ui-mcp-action-list-outputs = Voir les écrans
ui-mcp-action-move-window-to-output = Déplacer vers un autre écran
ui-mcp-action-move-window-to-workspace = Déplacer vers un espace
ui-mcp-action-throw-focused-to-workspace = Envoyer la fenêtre active vers un espace
ui-mcp-action-select-previous-workspace = Revenir à l’espace précédent
ui-mcp-action-session-rules = Voir les règles
ui-mcp-action-config-current = Voir les préférences
ui-mcp-action-get-capabilities = Voir les fonctions du système
ui-mcp-action-save-focused-window-rule = Créer une règle de fenêtre
ui-mcp-action-save-preset = Enregistrer la disposition
ui-mcp-action-set-tiling = Activer ou désactiver la mosaïque
ui-mcp-action-toggle-presentation-mode = Mode présentation
ui-mcp-subject-windows = Fenêtres
ui-mcp-subject-layouts = Dispositions
ui-mcp-subject-places = Espaces de travail et écrans
ui-mcp-subject-settings = Réglages de Tessera
ui-mcp-subject-monitors = Écrans
ui-mcp-level-none = Rien
ui-mcp-level-see = Voir
ui-mcp-level-change = Modifier
ui-mcp-tools-title = Ce qu’un agent peut faire
ui-mcp-enabled-off = Désactivé : aucun agent ne peut accéder à Tessera.
ui-mcp-all-see = Un agent voit ces rubriques sans rien modifier.
ui-mcp-all-see-off = Après activation, un agent voit ces rubriques sans rien modifier.
ui-mcp-change-subject = Un agent peut voir et modifier : { $subject }.
ui-mcp-change-off = Après activation, un agent peut voir et modifier : { $subject }.
ui-mcp-see-subject = Un agent peut seulement voir : { $subject }.
ui-mcp-see-off = Après activation, un agent peut seulement voir : { $subject }.
ui-mcp-only-see = Lecture seule : { $subject }.
ui-mcp-no-subject = Aucun accès : { $subject }.
ui-mcp-exceptions = Avec des exceptions : { $subject }.
ui-mcp-partial = Accès partiel : { $count } actions sur { $total }.
ui-mcp-word-windows = fenêtres
ui-mcp-windows-none = Ne voit pas vos fenêtres.
ui-mcp-windows-see = Voit les fenêtres ouvertes sans leur titre.
ui-mcp-windows-change = Voit, active, permute, agrandit et range les fenêtres.
ui-mcp-word-layouts = dispositions
ui-mcp-layouts-none = Ne voit pas la disposition actuelle.
ui-mcp-layouts-see = Voit la disposition actuelle et les préréglages.
ui-mcp-layouts-change = Voit et change la disposition et ajuste les tailles.
ui-mcp-word-places = espaces de travail et écrans
ui-mcp-places-none = Ne voit ni vos espaces de travail ni vos écrans.
ui-mcp-places-see = Voit ceux qui existent.
ui-mcp-places-change = Les voit et déplace les fenêtres de l’un à l’autre.
ui-mcp-word-settings = réglages
ui-mcp-settings-none = Ne voit pas vos réglages.
ui-mcp-settings-see = Voit vos règles et vos préférences.
ui-mcp-settings-change = Les voit, crée des règles et des préréglages durables et suspend le pavage.
ui-mcp-word-monitors = écrans
ui-mcp-monitors-none = Ne voit pas vos écrans.
ui-mcp-monitors-change = Les voit et déplace les fenêtres d’un écran à l’autre.
ui-mcp-keep-one = Gardez une permission. Le bouton du haut bloque tout accès.
ui-mcp-batch-help = Jusqu’à 8 changements autorisés, hors dispositions personnalisées et annulation.
ui-mcp-unknown-title = Noms inconnus
ui-mcp-no-access = Aucun accès
ui-mcp-remove = Retirer
ui-mcp-undo = Annuler
ui-mcp-undone = Annulé
ui-mcp-retry = Réessayer
ui-mcp-choose = Choisissez le vôtre et copiez le texte.
ui-mcp-connect-button = Connecter un agent…
ui-mcp-which = Quel agent utilisez-vous ?
ui-mcp-other = Autre agent
ui-mcp-terminal = Exécutez ceci dans le terminal.
ui-mcp-open-claude = Ouvrez une nouvelle session Claude Code.
ui-mcp-open-codex = Ouvrez une nouvelle session Codex.
ui-mcp-file = Dans Claude, ouvrez Paramètres, Développeur, Modifier la configuration. Ajoutez ceci au fichier.
ui-mcp-open-desktop = Quittez complètement Claude et rouvrez-le.
ui-mcp-server = Collez ceci dans les paramètres du serveur MCP de l’agent.
ui-mcp-restart = Redémarrez l’agent.
ui-mcp-keep-others = Si mcpServers existe, ajoutez seulement « tessera » et gardez les autres entrées.
ui-mcp-path-refused = Tessera est dans un dossier dont le chemin contient l’un de ces signes : $ ` % “ ” „. Les terminaux de Windows les modifient, il n’y a donc pas de commande à copier. Déplacez Tessera dans un dossier sans ces signes.
ui-mcp-check = Pour vérifier la connexion, lancez
ui-mcp-active = Actif

ui-mcp-none-connected = Aucun agent connecté
ui-mcp-connected = En ligne : { $names }
ui-mcp-away = { $name } est hors ligne. Dernier contact { $time }. La connexion reprend à la prochaine utilisation.
ui-mcp-reported = Chaque agent indique son nom.
ui-mcp-another = Connecter un autre agent…
ui-mcp-unnamed = Agent sans nom
ui-mcp-now = à l’instant
ui-mcp-minutes = { $count ->
    [one] il y a { $count } minute
   *[other] il y a { $count } minutes
    }
ui-mcp-wait = En attente de connexion. Elle apparaîtra ici.
ui-mcp-arrived = { $name } est en ligne. Vous pouvez fermer cette fenêtre.

ui-mcp-recent = { $count ->
    [one] { $count } action récente
   *[other] { $count } actions récentes
    }
ui-mcp-see-all = Tout voir…
ui-mcp-done = Effectué
ui-mcp-no-change = Déjà en place
ui-mcp-refused = Refusé
ui-mcp-unconfirmed = Sans confirmation
ui-mcp-history = Activité des agents
ui-mcp-history-note = Les 50 dernières actions depuis le démarrage de Tessera. Les titres des fenêtres ne sont jamais conservés.
ui-mcp-kept = Vos modifications ultérieures sont conservées.
ui-mcp-refused-count = { $count ->
    [one] { $count } refusée
   *[other] { $count } refusées
}

ui-working-open = Ouvrir
ui-working-set = Définir un raccourci
ui-working-change = Modifier
ui-working-remove = Supprimer
ui-working-choose = Enregistrer les fenêtres ouvertes…
ui-working-windows = Fenêtres ouvertes
ui-working-windows-help = Choisissez les fenêtres à inclure dans la session.
ui-working-none = Aucune fenêtre ouverte à enregistrer.
ui-working-set-for = Définir un raccourci pour { $name }
ui-working-change-for = Modifier le raccourci de { $name }
ui-working-remove-for = Supprimer le raccourci de { $name }
ui-working-pick = Choisir une fenêtre
ui-working-one = Enregistrer 1 fenêtre
ui-working-save = Enregistrer { $count } fenêtres
ui-working-replace = Les fenêtres seront remplacées et le raccourci conservé.
ui-working-space = Les sessions utilisent l’espace actuel.
ui-working-refused = Le système a refusé ce raccourci.



ui-pe-new = Nouveau profil…
ui-pe-edit = Modifier le profil
ui-pe-fix = Corriger…
ui-pe-up = Monter
ui-pe-down = Descendre
ui-pe-file = Voir dans le fichier de configuration
ui-pe-empty = Aucun profil. Utilisez les écrans, dispositions et espacements actuels.
ui-pe-name = Nom
ui-pe-slug = Dans le fichier · { $value }
ui-pe-when = Quand tout est vrai
ui-pe-connected = Écran { $value } connecté
ui-pe-missing = Écran { $value } déconnecté
ui-pe-monitors = Écrans connectés
ui-pe-net = Réseau
ui-pe-network = Réseau · { $value }
ui-pe-mac = macOS masque le nom Wi-Fi. Tout réseau de cette interface convient.
ui-pe-windows = Tessera ne lit pas le réseau sous Windows.
ui-pe-offline = Aucun réseau disponible
ui-pe-app = Application active
ui-pe-time = Horaire
ui-pe-from = Début (hh:mm)
ui-pe-to = Fin (hh:mm)
ui-pe-mon = Lun
ui-pe-tue = Mar
ui-pe-wed = Mer
ui-pe-thu = Jeu
ui-pe-fri = Ven
ui-pe-sat = Sam
ui-pe-sun = Dim
ui-pe-changes = Ce qui change
ui-pe-layout = Disposition sur { $value }
ui-pe-gap = Espace entre fenêtres (px)
ui-pe-pad = Marge d’écran (px)
ui-pe-kept = Saisi à la main dans le fichier
ui-pe-unknown = Tessera ne connaît pas ces champs. À l’enregistrement, ils deviennent des commentaires dans le fichier :
ui-pe-preview = Contenu du fichier
ui-pe-save = Enregistrer le profil
ui-pe-delete = Supprimer le profil
ui-pe-confirm = Supprimer « { $value } » ?
ui-pe-warning = Les réglages manuels seront aussi supprimés.
ui-pe-failed = Aucun changement. { $value }
ui-pe-now = S’applique maintenant
ui-pe-true = Conditions remplies
ui-pe-false = Conditions non remplies
ui-pe-manual = Choix manuel malgré les conditions non remplies
ui-pe-first = « { $value } » passe avant
ui-pe-because = { $verdict } : { $reasons }.
ui-pe-and = { $first } et { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } est connecté
       *[other] { $names } sont connectés
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } n’est pas connecté
       *[other] { $names } ne sont pas connectés
    }
ui-pe-none-connected = aucun de ces écrans n’est connecté : { $names }
ui-pe-at-least = écrans connectés : { $count }, au moins { $limit } requis
ui-pe-at-most = écrans connectés : { $count }, au plus { $limit }
ui-pe-in-time = { $now } est dans { $range }
ui-pe-out-of-time = { $now } est hors de { $range }
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = tous les jours
ui-pe-weekdays = du lundi au vendredi
ui-pe-in-focus = { $name } au premier plan
ui-pe-not-in-focus = { $name } n’est pas au premier plan
ui-pe-on-network = réseau { $name }
ui-pe-other-network = le réseau n’est pas { $name }
ui-pe-on-interface = réseau par { $name }
ui-pe-other-interface = le réseau ne passe pas par { $name }
ui-pe-no-network = aucun réseau
ui-pe-name-hidden = macOS n’indique pas le nom du réseau Wi-Fi ({ $name })
ui-pe-name-unread = Tessera ne peut pas lire le nom Wi-Fi sur ce système ({ $name })
ui-pe-unread = { $fact } ({ $reason })
ui-pe-known = Connu
ui-pe-pending = Pas encore observé
ui-pe-permission = Autorisation manquante
ui-pe-service = Service indisponible
ui-pe-unsupported = Indisponible sur ce système
ui-pe-need-name = Nommez le profil.
ui-pe-long = 64 caractères maximum.
ui-pe-duplicate = Nom déjà utilisé.
ui-pe-bad-time = Choisissez deux heures différentes.
ui-pe-need-day = Choisissez un jour.
ui-pe-need-when = Choisissez une condition.
ui-pe-need-set = Choisissez une modification.
ui-pe-bad-px = Utilisez 0 à 100 px.
ui-pe-invalid = Vérifiez les champs manuels.

ui-pe-range-overnight = de { $from } à { $to } le lendemain, en commençant { $days }

ui-pe-in-range = l’heure est dans { $range }

ui-pe-out-of-range = l’heure est hors de { $range }
