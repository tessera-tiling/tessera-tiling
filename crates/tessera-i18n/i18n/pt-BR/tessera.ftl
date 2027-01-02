# Mensagens em português do Brasil para o Tessera. Toda chave presente em
# `en/tessera.ftl` precisa existir aqui.
#
# Os ids são minúsculos e separados por hífen segundo a área: error-*, ui-*, hud-*.
# Identificadores do Fluent não aceitam ponto.

# O nome do idioma deste catálogo, no próprio idioma (o autônimo). O seletor de
# idioma lista cada idioma incluído por esse nome.
language-name = Português (Brasil)
language-direction = ltr

ui-tray-state-on = Organização ativa
ui-tray-state-off = Organização desativada
ui-tray-organize = Organizar janelas
ui-tray-give-permission = Dar permissão…
ui-tray-layout = Layout: { $layout }
ui-tray-layout-in = Layout em { $where }
ui-tray-profile = Perfil
ui-tray-profile-automatic = Automático
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = Organização pausada: falta a permissão de Acessibilidade
ui-feedback-open-permissions = Dar permissão…
ui-tray-preferences = Preferências…
ui-tray-quit = Sair do Tessera
ui-verbatim = { $value }
ui-tray-help = Ajuda
ui-tray-about = Sobre e diagnóstico
ui-tray-copy-report = Copiar relatório
ui-tray-reset-layouts = Restaurar layouts da configuração…
ui-tray-relaunch = Reiniciar o Tessera
error-ui-clipboard-failed = não foi possível copiar o relatório para a área de transferência ({ $reason })
error-ui-license-open-failed = não foi possível abrir a página da licença ({ $reason })
error-ui-clipboard-no-display = não foi possível copiar o relatório para a área de transferência: não há tela disponível
error-ui-clipboard-not-kept = não foi possível copiar o relatório para a área de transferência: o compositor não manteve o texto copiado
ui-tray-tooltip = Tessera: { $state }, layout { $layout }
ui-tray-tooltip-permission = Tessera: organização pausada, falta a permissão de Acessibilidade
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = a bandeja não é suportada na plataforma: { $platform }
error-tray-service-unavailable = serviço da bandeja indisponível: { $reason }
error-tray-spawn-failed = falha ao iniciar o serviço da bandeja: { $reason }

error-layout-empty-area = a área ficou vazia depois de aplicar as margens
error-layout-invalid-main-pane-count = a área principal precisa ter pelo menos 1 janela
error-layout-invalid-main-pane-ratio = a proporção da área principal precisa ser um valor finito entre 0 e 1
error-layout-degenerate-geometry = a área é pequena demais para o layout solicitado
error-layout-floors-exceed-area = as janelas não cabem na área no tamanho mínimo delas
error-control-stored-no-room = o valor foi salvo, mas nenhuma janela se moveu: as janelas do monitor não cabem


ui-workspace-name = Área de trabalho { $number }

# Diagnósticos de configuração. A camada de YAML informa um id e um dado não
# traduzido, então estas frases não têm argumentos.
error-config-parse = o arquivo de configuração não é YAML válido
error-config-unknown-layout = a configuração cita um layout que esta versão não oferece
error-config-unsupported-key = o Tessera não conhece este ajuste
error-config-missing-file = não há arquivo de configuração no local esperado
error-config-read-failed = não foi possível ler o arquivo de configuração
error-config-save-failed = não foi possível salvar o arquivo de configuração
error-config-serialize-failed = não foi possível converter a configuração de volta em um arquivo
error-config-save-not-editable = o arquivo de configuração não pode ser editado no lugar. Ele foi mantido sem alterações
error-config-saved-unsynced = o arquivo de configuração foi gravado, mas não foi possível confirmar que a gravação persistiu em disco. Vale o que foi gravado
error-config-changed-during-save = o arquivo de configuração foi alterado durante a gravação. Nada foi gravado
error-config-invalid-regex = o padrão de expressão regular do título de janela é inválido
error-config-invalid-workspace-assignment = uma regra de atribuição de área de trabalho está malformada e não foi aplicada
error-config-invalid-workspace-layout = uma opção de layout de área de trabalho está fora dos limites ou malformada e não foi aplicada
error-config-layout-workspace-index = um layout de área de trabalho armazenado tem como chave algo que não é um número de área de trabalho
error-config-layout-unknown = um layout de área de trabalho armazenado cita o layout { $layout }, que esta versão não inclui
error-config-layout-missing = uma entrada de layout de área de trabalho armazenada não tem um layout válido
error-config-layout-ratio = um layout de área de trabalho armazenado tem a proporção da área principal fora dos limites: { $got }
error-config-layout-count = um layout de área de trabalho armazenado tem a quantidade de janelas da área principal abaixo de 1: { $got }
error-config-layout-shape = uma entrada de layout de área de trabalho armazenada deve ser um nome de layout ou um mapeamento, encontrado { $got }
error-config-layout-outputs-shape = os layouts por monitor de uma área de trabalho devem associar nomes de monitor a layouts, encontrado { $got }
error-config-layout-splits-shape = as posições de divisão de uma área de trabalho devem associar nomes de monitor a listas, encontrado { $got }
error-config-layout-splits-range = as posições de divisão devem ser números inteiros de { $low } a { $high }, encontrado { $got }
error-config-layout-flips-shape = as divisões invertidas de uma área de trabalho devem associar nomes de monitor a listas de true e false, encontrado { $got }
error-config-legacy-glob-window-title = padrões de título de janela exigem expressões regulares. Atualize padrões glob legados manualmente
error-config-unknown-language = a configuração cita um idioma que esta versão não inclui. Usando o idioma do sistema
error-config-unknown-preference-value = a configuração dá a uma opção um valor desconhecido. Usando o padrão
error-config-unknown-layout-shortcut = O atalho { $field } exige um layout integrado.
error-config-invalid-shortcut = a configuração de atalhos é inválida
error-config-invalid-chord-empty = o atalho de { $field } tem um modificador, uma tecla ou um grupo de modificadores vazio
error-config-invalid-chord-unknown-group = o atalho de { $field } usa o grupo de modificadores indefinido { $group }
error-config-invalid-chord-duplicate-group = o atalho de { $field } usa o grupo de modificadores { $group } duas vezes
error-config-invalid-chord-unknown-key = o atalho de { $field } usa a tecla indefinida { $key }
error-config-invalid-expected-mod-and-key = o atalho de { $field } precisa de um grupo de modificadores e de uma tecla, ambos em texto
error-config-invalid-expected-binding-value = o atalho de { $field } deve ser false ou um mapeamento com grupo de modificadores e tecla
error-config-invalid-extension-shadows-chord = os campos extras de { $field } não podem usar os nomes mod ou key
error-config-invalid-expected-modifier-list = o grupo de modificadores { $field } deve ser uma lista
error-config-invalid-expected-modifier-strings = o grupo de modificadores { $field } deve listar apenas valores de texto
error-config-invalid-default-binding-removed = o atalho { $field } foi removido. Desative-o em vez disso
error-config-invalid-unknown-command = { $field } não é um comando desta versão
error-config-invalid-duplicate-chord = o atalho de { $field } já é usado por outro comando
error-config-invalid-expected-sequence = { $field } deve ser uma lista
error-config-invalid-expected-identity-or-mapping = cada item de { $field } deve ser um identificador ou um mapeamento
error-config-invalid-expected-window-title-strings = os títulos de janela em { $field } devem ser texto
error-config-invalid-expected-window-title-sequence = os títulos de janela em { $field } devem ser uma lista
error-config-invalid-expected-identity = cada item de { $field } precisa de um id ou de uma identidade não vazia
error-config-invalid-unrecognized-identity-keys = um item de { $field } usa chaves de identidade desconhecidas ({ $found }). Chaves aceitas: { $accepted }
error-config-invalid-unmatched-extension-template = uma regra em { $field } tem campos extras e seria perdida. Remova-a explicitamente antes
error-config-invalid-preference-type = a opção { $field } tem um valor do tipo errado
error-config-invalid-preferences-unreadable = as opções de { $field } não puderam ser lidas: { $detail }
error-config-invalid-percentage-out-of-range = a opção { $field } deve ser uma porcentagem de { $min } a { $max }
error-config-invalid-null-value = a opção { $field } não pode ser nula
error-config-invalid-resize-step-refused = a opção { $field } não aceita passo de redimensionamento
error-config-invalid-layouts-refused = a opção { $field } não aceita layouts

# Diagnósticos de inicialização e execução do aplicativo.
error-app-config-path = não foi possível determinar o caminho do arquivo de configuração
error-app-config-migration = Não foi possível mover a configuração para a nova pasta
error-app-config-load = não foi possível carregar o arquivo de configuração
error-app-config-save = não foi possível salvar o arquivo de configuração
error-app-config-save-open = Não foi possível salvar. A alteração vale agora, e o Tessera tenta de novo. Recarregar a configuração antes disso descarta a alteração.
log-info-app-config-defaults = nenhum arquivo de configuração foi encontrado. Usando os padrões internos
log-info-app-config-migrated = configuração movida de { $from } para { $to }
log-info-app-config-linked = configuração vinculada de { $from } para { $to }
log-warning-app-config-duplicate = configuração encontrada em { $former } e em { $current }: mantida a de { $current }
log-warning-app-language-override = o idioma solicitado não é suportado. Usando inglês
error-app-backend = não foi possível inicializar o backend de gerenciamento de janelas
error-app-backend-runtime = o backend de gerenciamento de janelas não conseguiu concluir a operação
error-app-backend-unsupported = o backend de gerenciamento de janelas não oferece suporte a esta operação
error-app-output-without-window = esse monitor não tem nenhuma janela para focar
error-app-backend-unsupported-picker = seletor de janelas
# A operação que o backend não conseguiu atender. As frases abaixo não recebem
# argumentos de propósito: a operação é nomeada por quem chama, no detalhe.
error-app-backend-capability-unavailable = a capacidade para esta operação não está disponível nesta sessão
error-app-backend-missing-operation = o backend de gerenciamento de janelas não oferece uma operação necessária à organização
error-app-tiling-needs-permission = A organização precisa da permissão de Acessibilidade, que ainda não foi concedida.
error-app-kwin-service-name-taken = outro processo já possui app.tesseratiling.Tessera.KWin no barramento de sessão, então o script do KWin falaria com ele em vez do Tessera. Encerre esse processo e reinicie o Tessera
# Recusas de sonda: os valores técnicos são argumentos; as frases são fixas.
error-app-unavailable-x11-connection = não foi possível conectar ao display X11
error-app-unavailable-x11-screen = a configuração do X11 não lista nenhuma tela
error-app-unavailable-ewmh-atoms = não foi possível ler os átomos EWMH
error-app-unavailable-wm-check-absent = nenhum gerenciador de janelas compatível com EWMH está em execução
error-app-unavailable-wrong-wm = o gerenciador de janelas é { $found }, não { $expected }
error-app-unavailable-wm-query-failed = não foi possível ler o nome do gerenciador de janelas: { $detail }
error-app-unavailable-gnome-extension = Falta a integração com o GNOME. Instale-a com `tessera gnome-extension install`, depois saia da sessão e entre de novo
error-app-unavailable-gnome-extension-incompatible = a extensão de integração Wayland do GNOME Shell é incompatível: { $detail }
error-app-unavailable-gnome-extension-unverified = a extensão de integração Wayland do GNOME Shell não foi verificada: { $detail }
error-app-gnome-extension-drifted = a extensão do GNOME Shell instalada difere da cópia distribuída com o Tessera: { $detail }
error-app-gnome-extension-missing = a extensão do GNOME Shell instalada não foi encontrada, então não pode ser comparada com a cópia distribuída: { $detail }
error-app-gnome-extension-unreadable = a extensão do GNOME Shell instalada não pode ser lida: { $detail }
error-app-unavailable-gnome-extension-refused-peer = a extensão de integração Wayland do GNOME Shell recusou este processo como controlador: { $detail }
error-app-unavailable-kwin-script = Falta a integração com o KDE Plasma. Instale-a com `tessera kwin-script install`
error-app-unavailable-kwin-script-incompatible = o script de integração Wayland do KWin é incompatível: { $detail }
error-app-unavailable-kwin-peer-unverified = o chamador da integração do KWin não foi comprovado como KWin: { $detail }
error-app-unavailable-missing-operation = a sessão não oferece a operação { $operation } exigida pela organização
error-app-unavailable-inspection-failed = não foi possível abrir a sessão de inspeção: { $detail }
error-app-unavailable-win32-client = o cliente Win32 não pôde iniciar: { $detail }
error-app-degraded-physical-outputs = Apenas monitores físicos estão disponíveis. O agrupamento de monitores lógicos não está disponível.
error-app-degraded-shortcut-inventory = xfconf-query ausente: os atalhos do XFCE já ocupados não podem ser lidos
error-app-degraded-accessibility-permission = permissão de Acessibilidade do macOS não concedida: as janelas não podem ser movidas nem redimensionadas
error-app-degraded-drag-drop-polled = o rastreamento de arrastar janelas é menos eficiente nesta tela
error-app-degraded-kwin-script-drifted = o script do KWin instalado é de outra versão do Tessera: a organização das janelas funciona, e atualizar o script traz as funções que faltam, como as janelas que voltam ao seu monitor em outra porta
error-app-degraded-gnome-extension-drifted = a extensão do GNOME Shell instalada é de outra versão do Tessera: a organização das janelas funciona, e atualizar a extensão e entrar de novo na sessão traz as funções que faltam, como as janelas que voltam ao seu monitor em outra porta
# O motivo de uma operação que o backend não consegue executar não ser suportada.
error-app-unsupported-not-implemented = a operação { $operation } não está implementada por este adaptador
error-app-unsupported-inspection-read-only = uma sessão de inspeção somente leitura não tira instantâneos
error-app-unsupported-output-not-connected = o monitor { $output } não está conectado
error-app-unsupported-undocumented-com = isto só é alcançável por interfaces COM não documentadas, que o Tessera não usa
error-app-unsupported-permission-required = precisa de uma permissão que não foi concedida
error-app-unsupported-no-public-workspace-api = a plataforma não tem API pública de áreas de trabalho, e o Tessera não usa APIs privadas
error-app-unsupported-no-public-maximize-api = a plataforma não tem API pública para maximizar janelas
error-app-unsupported-attribute-not-settable = o atributo { $attribute } não pode ser alterado nesta janela
error-app-unsupported-attribute-unsupported = o atributo { $attribute } não é suportado nesta janela
error-app-unsupported-platform-call = a chamada { $call } não é suportada (código { $code })
error-app-unsupported-not-applied = a operação não foi aplicada ({ $reason })
error-app-operation-permission-required = a solicitação foi recusada: é necessária uma permissão
ui-autostart-approval-title = Aprovação necessária nos Itens de login
error-app-autostart-requires-approval = Permita o Tessera em Ajustes do Sistema › Itens de login.
error-app-operation-request-failed = não foi possível entregar a solicitação
error-app-autostart-failed = não foi possível alterar o início ao entrar
error-app-operation-confirmation-timeout = a solicitação não foi confirmada antes do prazo
error-app-operation-incomplete-observation = a solicitação foi aplicada apenas em parte
error-app-operation-superseded = a solicitação foi substituída por uma mais recente
error-app-operation-external-change = a solicitação foi sobreposta por outra alteração
error-app-operation-decorations-refused = não é possível alterar a barra de título e a borda desta janela
error-app-operation-window-fullscreen = uma janela em tela cheia não pode ser movida nem redimensionada
error-app-operation-window-fixed = a janela tem tamanho fixo e não pode ser movida nem redimensionada
error-app-operation-extension-disabled = a integração com o gerenciador de janelas foi desativada enquanto a solicitação estava pendente
error-app-operation-stale-epoch = a solicitação pertencia a uma conexão anterior com a integração do gerenciador de janelas
error-app-operation-window-not-found = a janela não existe mais
error-app-operation-workspace-not-found = a área de trabalho não existe
error-app-lifecycle = não foi possível concluir o ciclo de vida do aplicativo
error-app-decorations-restore = não foi possível restaurar a barra de título e a borda de uma janela
error-app-windows-not-back = nem todas as janelas voltaram ao lugar ainda. A janela de um aplicativo lento ainda pode chegar
error-app-logging-init = não foi possível iniciar a saída de logs
error-app-command = não foi possível concluir o comando de organização solicitado
error-command-unavailable = esta compilação do Tessera não inclui este comando
error-app-application-id = o aplicativo está com um ID de aplicativo inesperado
error-app-already-running = o Tessera já está em execução nesta sessão
error-app-service-not-running = o Tessera não está em execução nesta sessão, então não há nada para recarregar
error-app-not-running = o Tessera não está em execução nesta sessão. Inicie-o e tente novamente
error-app-starting = o Tessera ainda está iniciando e não pôde executar o comando. Tente novamente em alguns segundos
error-app-awaiting-desktop = o Tessera ainda não está conectado à área de trabalho e por isso não pode organizar as janelas. Ele se conecta sozinho; depois de uma falha, isso pode levar meio minuto. Se não se conectar, execute `tessera --debug-info` para ver o motivo
ui-app-reopen-forwarded = O Tessera já está em execução. Abrindo as Preferências na instância em execução
error-app-usage = os argumentos da linha de comando são inválidos
error-app-platform-unsupported = esta plataforma não oferece o recurso solicitado
error-app-tray = não foi possível exibir o ícone na bandeja
error-app-platform-unsupported-backend = esta sessão do desktop não tem um backend de gerenciamento de janelas
error-app-platform-unsupported-ui = esta plataforma não tem um provedor de interface
error-app-gui-exe-gui-only = este executável apenas inicia o Tessera. Use o comando tessera para ajuda e outros comandos
error-app-command-unknown-output = o comando de organização solicitado cita um monitor desconhecido
error-app-command-no-window = não há janela ativa para receber o comando
error-app-command-no-tiled-window = não há janela organizada no monitor ativo
error-app-command-no-output = nenhum monitor conectado corresponde à solicitação
error-app-command-monitor-without-workspaces = este monitor mostra as mesmas janelas em todas as áreas de trabalho, por isso a janela fica aqui
error-app-command-unsupported = este comando não é suportado nesta plataforma
error-app-command-invalid-value = o comando recebeu um valor que o Tessera não consegue usar
error-app-command-geometry-refused = o layout não consegue acomodar as janelas na área disponível
error-app-relaunch-current-exe = não foi possível ler o caminho do executável em execução
error-app-relaunch-exec = o Tessera não conseguiu se reiniciar
error-app-not-debug-mode = este comando não é um modo de diagnóstico
error-service-unit-status = o systemd informou um estado de serviço inesperado
error-service-timeout = o gerenciador de serviços não respondeu a tempo
cli-debug-info-config-missing = ausente
cli-debug-info-config-loaded = carregada, { $diagnostics ->
        [0] { $diagnostics } diagnósticos
        [one] { $diagnostics } diagnóstico
       *[other] { $diagnostics } diagnósticos
    }
cli-debug-info-config-invalid = inválida: { $error }
cli-debug-info-ui-provider-none = nenhum ({ $error })
cli-debug-info-ui-override-unused = { $forced } não usado
cli-debug-info-monitor-primary = (principal)
cli-debug-info-desktops = { $count } (atual { $current })
cli-debug-info-desktops-unavailable = indisponível (este sistema não tem API de áreas de trabalho)
cli-debug-info-hidden-controls-none = nenhum
cli-debug-info-not-implemented = não implementada por este adaptador
cli-debug-info-stage-manager = O Stage Manager está ligado: janelas ocultas em outros palcos podem ficar fora da organização.
cli-debug-info-ui-provider = a interface usa o provedor { $provider }
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] a interface passou para o provedor { $provider }
       *[other] não foi possível usar { $forced }. A interface passou para o provedor { $provider }
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    Uso: tessera [OPÇÕES] [COMANDO]

    Opções:
      -h, --help       Exibe esta ajuda
      --version        Exibe a versão
      --preferences    Abre as preferências
      --autostart     Executa em segundo plano
      --debug-info    Exibe informações de diagnóstico
      --log, -v       Ativa registros detalhados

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
error-app-gtk = o aplicativo não pôde iniciar corretamente
error-service-command = não foi possível concluir o comando do serviço
error-service-entry-exec = a entrada de inicialização automática não tem uma linha Exec utilizável
error-service-not-installed = o LaunchAgent do Tessera não está instalado. Execute "tessera service install" primeiro
cli-mcp-disabled = o servidor MCP está desativado. Defina mcp-enabled: true na configuração
cli-mcp-daemon-not-running = o daemon do Tessera não está em execução ou seu ouvinte MCP não iniciou, então não há onde se conectar
cli-mcp-daemon-closed = o daemon do Tessera encerrou a conexão sem responder. Ele pode já estar atendendo o número máximo de agentes MCP
cli-mcp-daemon-untrusted = o socket MCP do Tessera não é confiável: a pasta ou o socket não é privado do seu usuário (dono ou permissões), ou o processo de outro usuário respondeu. Nada foi retransmitido
error-service-exit-status = o comando do serviço terminou com um código de erro
error-service-terminated = o comando do serviço foi encerrado antes de terminar
cli-service-status = LaunchAgent do Tessera: { $plist ->
        [installed] instalado
       *[missing] não instalado
    }, { $state ->
        [running] carregado no launchd e em execução (PID { $pid })
        [loaded] carregado no launchd, parado
       *[unloaded] não carregado no launchd, parado
    }
cli-service-status-systemd = Serviço de usuário do Tessera: { $unit ->
        [installed] instalado
       *[missing] não instalado
    }, { $enabled ->
        [enabled] habilitado
       *[disabled] não habilitado
    }, { $state ->
        [running] em execução
        [failed] com falha
        [starting] iniciando
        [stopping] parando
       *[stopped] parado
    }
error-app-preferences-change = não foi possível aplicar a alteração das preferências
error-app-preferences-partial = as preferências foram aplicadas parcialmente. A configuração salva ou o estado em execução pode ter mudado
error-app-preferences-config = não foi possível aplicar as preferências na configuração

# --- Interface GTK: janela de preferências, ações do aplicativo e sobreposição na tela ---

ui-preferences-title = Preferências do Tessera
ui-section-layout = Layout
ui-section-scope = Escopo da organização
ui-section-arrangement = Distribuição
ui-section-shortcuts = Atalhos de teclado
ui-section-actions = Ações
ui-label-layout = Layout padrão
ui-label-scope = Escopo
ui-label-output = Monitor
ui-label-independent-per-output = Um layout para cada monitor
ui-label-padding = Distância das bordas da tela
ui-label-padding-slider = Distância das bordas da tela (controle deslizante)
ui-tooltip-padding = O mesmo valor nos quatro lados.
ui-disabled-padding-uneven = Os quatro lados têm valores diferentes. Mude um por um em “{ ui-label-padding-sides }”.
ui-label-padding-sides = Ajustar cada lado
ui-tooltip-padding-sides = Para deixar espaço para uma barra ou um painel só de um lado.
ui-label-padding-each-side = Distância de cada lado
ui-label-padding-top = Acima
ui-label-padding-right = Direita
ui-label-padding-bottom = Abaixo
ui-label-padding-left = Esquerda
ui-label-hud-duration = Tempo na tela
ui-label-hud-duration-slider = Tempo na tela (controle deslizante)
ui-tooltip-hud-duration = De 600 a 5000 milissegundos.
ui-label-main-pane-count = Janelas na área principal
ui-label-main-pane-ratio = Tamanho da área principal
ui-section-main-pane = Área principal
ui-label-small-window-threshold = Largura e altura menores que
ui-tooltip-small-window-threshold = As duas medidas precisam estar abaixo do valor.
ui-disabled-small-window-threshold = Ative “{ ui-label-float-small-windows }” para definir este limite.
ui-limit-minimum = O mínimo é { $value }.
ui-limit-maximum = O máximo é { $value }.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = janelas
ui-unit-milliseconds = ms
ui-unit-percent = %
ui-caption-with-unit = { $label } ({ $unit })
ui-help-number-commit = Vale ao confirmar com Enter ou ao sair do campo.
ui-button-close = Fechar
ui-window-minimize = Minimizar
ui-window-maximize = Maximizar
ui-label-rule-app = Aplicativo
ui-action-scope-all-outputs = Todos os monitores
ui-action-scope-output = Um monitor
ui-action-scope-output-named = Monitor { $name }
ui-monitor-fallback-name = Tela { $number }
ui-action-arrangement-shared = Layout compartilhado entre monitores
ui-action-arrangement-independent = Layout independente por monitor
error-ui-margin-invalid = As margens aceitam números inteiros de 0 a 4294967295.
error-ui-padding-invalid = A distância das bordas da tela aceita números inteiros de 0 a 4294967295.
error-ui-main-pane-count-invalid = A área principal aceita de 1 a 32 janelas.
error-ui-main-pane-ratio-invalid = O tamanho da área principal aceita números inteiros de { $min } a { $max }.
error-ui-small-window-threshold-invalid = O limite de janelas pequenas aceita números inteiros de { $min } a { $max }.
error-ui-shortcut-accelerator-invalid = Atalhos precisam de um modificador e uma tecla, como <Alt>space.
error-ui-window-rule-invalid = As regras de janelas são padrões separados por vírgula, sem itens vazios.
error-ui-accent-color-invalid = As cores são um # e seis dígitos hexadecimais, como #336699.

ui-layout-tall = Principal à esquerda
ui-layout-tall-right = Principal à direita
ui-layout-wide = Principal acima
ui-layout-two-pane = Dois painéis
ui-layout-two-pane-right = Dois painéis à direita
ui-layout-three-column-left = Três colunas à esquerda
ui-layout-middle-wide = Principal ao centro
ui-layout-three-column-right = Três colunas à direita
ui-layout-four-column-left = Quatro colunas à esquerda
ui-layout-four-column-right = Quatro colunas à direita
ui-layout-maximized = Maximizada
ui-layout-column = Colunas
ui-layout-row = Linhas
ui-layout-floating = Flutuante
ui-layout-widescreen-tall = Principal à esquerda em tela larga
ui-layout-widescreen-tall-right = Principal à direita em tela larga
ui-layout-bsp = Divisão binária
ui-layout-grid = Grade
ui-layout-centered = Centralizado
ui-layout-adaptive-columns = Colunas adaptáveis

hud-layout-changed = Layout: { $name }
hud-layout-changed-in = Layout: { $name } ({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = Layout
hud-scope-changed = Escopo: { $name }
hud-arrangement-changed = Distribuição: { $name }
hud-geometry-adjusted = O gerenciador de janelas ajustou { $requested } para { $effective }
hud-geometry-rejected = O gerenciador de janelas rejeitou a geometria de { $layout }
hud-window-count = { $count ->
    [0] { $count } janelas
    [one] { $count } janela
   *[other] { $count } janelas
}
hud-window-not-placed = Não foi possível posicionar { $app }
hud-mcp-agent-changed = Agentes de IA conectados: { $count }

hud-window-title = Sobreposição na tela do Tessera
ui-no-output = Nenhum monitor detectado

# --- Janela de preferências em 6 abas (Paridade) ---

# Abas de preferências
ui-tab-application = Aplicativo
ui-header-desc-application = Como o Tessera se apresenta: idioma, início, ícone e avisos.
ui-tab-session = Áreas e janelas
ui-header-desc-session = O que o Tessera está organizando agora. Troque o layout de uma área ou mova janelas daqui mesmo.
ui-header-desc-session-monitors = O que o Tessera está organizando em cada monitor. Troque o layout ou mova janelas daqui mesmo.
ui-tab-layouts = Layouts
ui-tab-shortcuts = Atalhos
ui-tab-mouse = Mouse
# Painel de preferências gerais
ui-label-window-margins = Usar margens entre janelas
ui-tooltip-window-margins = Desligar não apaga o tamanho escolhido.
ui-label-window-margin-size = Tamanho da margem
ui-label-window-margin-size-slider = Tamanho da margem (controle deslizante)
ui-tooltip-window-margin-size = Tamanho das margens entre as janelas.
ui-label-smart-window-margins = Remover margens com uma só janela
ui-tooltip-smart-window-margins = Usa todo o espaço quando houver apenas uma janela.
ui-disabled-smart-window-margins = Ative “{ ui-label-window-margins }” para usar esta opção.
ui-label-window-minimum-width = Largura mínima
ui-tooltip-window-minimum-width = Limite para uma janela organizada. Para flutuar janelas pequenas, veja { ui-tab-rules } → { ui-label-float-small-windows }.
ui-label-window-minimum-height = Altura mínima
ui-tooltip-window-minimum-height = Limite para uma janela organizada.
ui-label-window-max-count = Quantidade máxima de janelas
ui-tooltip-window-max-count = Máximo de janelas organizadas por vez.
ui-label-new-windows-to-main = Abrir novas janelas na área principal
ui-tooltip-new-windows-to-main = A janela nova entra na região principal do layout.
ui-section-return-monitors = Monitores
ui-label-return-monitor = Devolver as janelas quando o monitor voltar
ui-return-monitor-workspace = Cada janela aberta volta para o monitor, a área e o lugar que tinha.
ui-return-monitor-place = Cada janela aberta volta para o monitor e o lugar que tinha.
ui-label-follow-space-thrown-windows = Ir junto para a área de destino
ui-tooltip-follow-space-thrown-windows = Desligado, você continua onde está e a janela vai sozinha.
ui-tooltip-independent-per-output = Desligado, todos os monitores usam o mesmo layout.
ui-tooltip-independent-per-output-on = Ligado, cada monitor tem o próprio layout.
ui-label-disable-padding-on-builtin-display = Remover bordas na tela integrada
ui-tooltip-disable-padding-on-builtin-display = Mantém o espaçamento nos monitores externos.
ui-label-restore-layouts-on-launch = Restaurar layouts ao iniciar
ui-tooltip-restore-layouts-on-launch = Recupera a organização da última sessão.
ui-label-show-tray-icon = Mostrar ícone na bandeja
ui-label-autostart = Iniciar ao entrar na sessão
ui-tooltip-show-tray-icon = Sem o ícone, abra o Tessera pelo menu de aplicativos.
ui-label-show-menubar-icon = Mostrar ícone na barra de menus
ui-tooltip-show-menubar-icon = Sem o ícone, abra o Tessera pelo Finder ou pelo Spotlight.
ui-tooltip-autostart = Abre o Tessera automaticamente ao entrar no desktop.
ui-label-ignore-menu-bar = Usar a área reservada pelos painéis
ui-label-ignore-menu-bar-gnome = Usar a área reservada pelos painéis do GNOME
ui-label-ignore-menu-bar-plasma = Usar a área reservada pelos painéis do Plasma
ui-label-ignore-menu-bar-xfce = Usar a área reservada pelos painéis do XFCE
ui-label-ignore-menu-bar-windows = Usar a área reservada pelos painéis do Windows
ui-tooltip-ignore-menu-bar = As janelas podem ficar sob os painéis e as barras do sistema.
ui-tooltip-ignore-menu-bar-macos = Pode posicionar janelas sob a barra de menus e o Dock.
ui-label-enables-layout-hud = Ao trocar de layout
ui-tooltip-enables-layout-hud = Mostra o nome e o desenho do layout escolhido.
ui-label-enables-layout-hud-on-space-change = Ao mudar de área de trabalho
ui-tooltip-enables-layout-hud-on-space-change = Mostra o nome da área ativa.
ui-label-enables-window-count-hud = Incluir quantidade de janelas
ui-tooltip-enables-window-count-hud = Acrescenta a contagem ao aviso.
ui-label-notification-style = Mostrar avisos em
ui-notification-style-system-help = Ficam na central de notificações.
ui-notification-style-system = Notificações do sistema
ui-notification-style-system-macos = Notificações do macOS
ui-notification-style-system-windows = Notificações do Windows
ui-notification-style-system-gnome = Notificações do GNOME
ui-notification-style-system-plasma = Notificações do Plasma
ui-notification-style-system-xfce = Notificações do XFCE
ui-notification-style-overlay-help = Um cartão breve no centro do monitor, com o desenho do layout.
ui-notification-style-hud = Sobreposição na tela
ui-label-language = Idioma
ui-tooltip-language = Automático segue o idioma do sistema.
ui-language-auto = Automático (seguir o sistema)
ui-label-theme = Tema
ui-description-theme = Seguir o padrão do sistema acompanha a aparência do sistema.
ui-choice-theme-auto = Seguir o padrão do sistema
ui-choice-theme-light = Claro
ui-choice-theme-dark = Escuro
ui-label-accent-follow = Seguir a cor do sistema
ui-description-accent-follow = Usa a cor de destaque do sistema operacional. Desligue para escolher uma cor.
ui-label-accent-color = Cor de destaque
ui-description-accent-color-locked = Desligue “Seguir a cor do sistema” para escolher uma cor.
ui-description-accent-color = A cor que os destaques e as prévias usam.
ui-label-window-decorations = Barras de título e bordas
ui-window-decorations-keep = Manter em todas as janelas
ui-window-decorations-hide-tiled = Ocultar nas janelas organizadas
ui-window-decorations-hide-tiled-help = A janela organizada ganha o espaço inteiro. As flutuantes mantêm as suas.
ui-unavailable-workspace-move = Este sistema não oferece um meio de mover uma janela para outra área de trabalho, por isso o recurso não está disponível.
ui-workspace-assignments-unsupported = O sistema de janelas não permite que o Tessera envie uma janela a uma área de trabalho, por isso as atribuições de área não são oferecidas.
ui-decorations-refused-client-side = { $count ->
    [0] { $count } janelas organizadas mantêm a barra de título: elas desenham a própria barra de título.
    [one] Uma janela organizada mantém a barra de título: ela desenha a própria barra de título.
   *[other] { $count } janelas organizadas mantêm a barra de título: elas desenham a própria barra de título.
}
ui-decorations-refused-fullscreen = { $count ->
    [0] { $count } janelas organizadas mantêm as decorações enquanto estão em tela cheia. Elas são ocultadas depois.
    [one] Uma janela organizada mantém as decorações enquanto está em tela cheia. Elas são ocultadas depois.
   *[other] { $count } janelas organizadas mantêm as decorações enquanto estão em tela cheia. Elas são ocultadas depois.
}
ui-decorations-refused-shaped = { $count ->
    [0] { $count } janelas organizadas mantêm as decorações: elas têm formato próprio, e o gerenciador de janelas nunca muda as decorações de janelas assim.
    [one] Uma janela organizada mantém as decorações: ela tem formato próprio, e o gerenciador de janelas nunca muda as decorações de uma janela assim.
   *[other] { $count } janelas organizadas mantêm as decorações: elas têm formato próprio, e o gerenciador de janelas nunca muda as decorações de janelas assim.
}
ui-decorations-refused-window-type = { $count ->
    [0] { $count } janelas organizadas são de um tipo que o gerenciador de janelas nunca decora (fundo da área de trabalho, painel ou tela de abertura).
    [one] Uma janela organizada é de um tipo que o gerenciador de janelas nunca decora (fundo da área de trabalho, painel ou tela de abertura).
   *[other] { $count } janelas organizadas são de um tipo que o gerenciador de janelas nunca decora (fundo da área de trabalho, painel ou tela de abertura).
}
# Painel de preferências de layouts
ui-label-add-layout = Adicionar layout
ui-button-add-layout = Adicionar layout…
ui-layouts-added = { $name } adicionado ao fim do ciclo.
ui-label-remove-layout = Tirar { $name } do ciclo
ui-label-move-layout = Mover { $name }
ui-layouts-move = Mover…
ui-layouts-move-start = Mover para o início
ui-layouts-move-earlier = Mover para antes
ui-layouts-move-later = Mover para depois
ui-layouts-move-end = Mover para o fim
ui-label-open-custom-layouts-folder = Pasta de layouts
ui-layouts-custom-error-title = Erro em layout personalizado
ui-button-open-custom-layouts-folder = Abrir pasta
ui-button-relaunch-now = Reiniciar agora
ui-label-test-notification = Testar aviso
ui-help-test-notification = Mostra um aviso de exemplo agora, no lugar escolhido.
ui-button-test-notification = Testar aviso
ui-test-notification-message = Os avisos do Tessera aparecem assim.
ui-label-window-resize-interval = Passo de redimensionamento
ui-tooltip-window-resize-interval = Quanto cada atalho aumenta ou reduz a área principal.
error-ui-window-resize-interval = Digite uma porcentagem entre 1 e 100.
# Painel de preferências de janelas flutuantes
ui-label-floating-is-blacklist = Janelas sem regra
ui-label-float-small-windows = Flutuar janelas pequenas
ui-tooltip-float-small-windows = Vale para qualquer aplicativo. A largura e a altura precisam estar abaixo do valor. O mínimo para organizar fica em { ui-tab-layouts } → Largura e altura mínimas.
# Painel de preferências de mouse
ui-label-mouse-follows-focus = Mover o ponteiro para a janela ativada
ui-tooltip-mouse-follows-focus = Ao trocar de janela pelo teclado, o ponteiro vai para o centro dela.
ui-label-focus-follows-mouse = Ativar a janela sob o ponteiro
ui-tooltip-focus-follows-mouse = Passar o mouse sobre uma janela muda onde você digita.
ui-label-mouse-swaps-windows = Trocar posições ao arrastar uma janela
ui-tooltip-mouse-swaps-windows = Soltar sobre outra janela troca as duas de lugar.
ui-label-mouse-resizes-windows = Ajustar a divisão ao arrastar uma borda
ui-button-open-shortcuts = Abrir Atalhos
ui-tooltip-mouse-resizes-windows = A divisão entre as janelas acompanha o arrasto.
ui-diagram-mouse-follows-focus = O ponteiro salta para o centro da janela ativada.
ui-diagram-focus-follows-mouse = A janela sob o ponteiro passa a ser a ativa, sem clique.
ui-diagram-mouse-swaps-windows = Duas janelas trocam de lugar.
ui-diagram-mouse-resizes-windows = A divisão entre duas janelas se move.
# Painel de preferências de depuração
ui-label-show-debug-info = Exibir informações de depuração
ui-tooltip-show-debug-info = Detalhes técnicos adicionais no registro.
ui-button-copy-debug-info = Copiar relatório
ui-tooltip-copy-debug-info = Copia os dados de diagnóstico do sistema, do monitor e do layout para a área de transferência

ui-preferences-unconnected = Estas configurações ainda não estão conectadas à sessão. As alterações não podem ser salvas.
error-ui-preference-number = Digite um número inteiro entre 0 e 4294967295.
error-ui-adwaita-init-failed = a libadwaita não pôde ser inicializada: { $reason }
error-notification-unsupported-platform = notificações do sistema não são suportadas nesta plataforma
error-notification-hud-unavailable = a sobreposição de notificação na tela não está disponível
error-notification-delivery-failed = falha ao entregar notificação ({ $reason })
error-notification-server-silent = o servidor de notificações não respondeu à última entrega
ui-hint-screen-padding-asymmetric = O espaçamento da tela difere entre os lados, por isso aparece como está configurado e não pode ser editado aqui. Edite o arquivo de configuração para alterá-lo.
ui-label-floating-applications = Padrões de classe dos aplicativos
error-ui-rule-empty = Digite um padrão não vazio e selecione um aplicativo antes de adicionar um título.
ui-debug-no-snapshot = Esta sessão não forneceu nenhum instantâneo de diagnóstico.
ui-feedback-retry = Tentar de novo
ui-feedback-retry-saved = Salvo.
ui-change-no-answer = A sessão não respondeu a tempo; a alteração não foi aplicada.
ui-toast-tiling-on = Organização ativada.
ui-toast-tiling-off = Organização desativada.
ui-feedback-retry-failed = Ainda não salvo.
ui-feedback-not-saved = Não foi possível salvar
ui-feedback-not-saved-detail-hint = Sua alteração continua na tela, mas ainda não foi gravada. O motivo está em Sobre e diagnóstico.
ui-feedback-not-saved-toast = Não foi possível salvar. A alteração vale agora, mas ainda não foi gravada.
ui-feedback-rule-not-saved-toast = Não foi possível salvar. As regras continuam como estavam.
ui-preference-draft-not-saved = Não salvo nem confirmado. O valor exibido neste controle é um rascunho não aplicado.
ui-preference-pending = { $control }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = Use combinações de teclas do GTK, como <Control><Alt>Return. Limpe um campo para desativar o comando.
ui-shortcut-disabled = Desativado
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = Shift
ui-key-super = Super
ui-key-win = Win
ui-key-space = Espaço
ui-key-return = Enter
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = Backspace
ui-key-delete = Delete
ui-key-insert = Insert
ui-key-home = Home
ui-key-end = End
ui-key-page-up = Page Up
ui-key-page-down = Page Down
ui-shortcut-change = Alterar
ui-shortcut-disable = Desativar
ui-shortcut-dialog-restore = Restaurar padrão
ui-shortcuts-filter = Buscar atalho
ui-shortcuts-filter-placeholder = Ex.: layout ou espaço
ui-shortcuts-group-layouts = Layouts
ui-shortcuts-group-windows = Janelas
ui-shortcuts-group-monitors = Monitores
ui-shortcuts-group-areas = Áreas
ui-shortcuts-group-session = Sessão
ui-shortcuts-group-conflicts = Conflitos
ui-shortcuts-not-registered-title = Atalhos não registrados
ui-shortcuts-not-registered = Os atalhos não estão registrados no ambiente de trabalho. Por isso os conflitos não puderam ser verificados e as combinações podem não funcionar.
ui-shortcuts-integration-disconnected = A integração com o gerenciador de janelas está desconectada. Suas alterações foram salvas e os atalhos serão registrados de novo quando ela reconectar.
ui-shortcuts-filter-all = Todos
ui-shortcuts-filter-primary = Principais
ui-shortcuts-filter-conflicts = Conflitos ({ $count })
ui-shortcuts-more = Mais…
ui-shortcuts-bases-title = Combinações base
ui-shortcuts-bases-summary = os modificadores que os atalhos compartilham
ui-shortcuts-bases-hint = Cada atalho é uma combinação base mais uma tecla. Trocar uma combinação base muda de uma vez todos os atalhos que a usam.
ui-shortcuts-base = Combinação base { $number }
ui-shortcuts-base-uses = { $count ->
        [one] Usada por { $count } atalho.
       *[other] Usada por { $count } atalhos.
    }
ui-shortcuts-base-unset = Não definida. Marque as teclas para criar.
error-ui-modifier-group-empty = A combinação base { $number } precisa de ao menos uma tecla.
error-ui-modifier-group-in-use = A combinação base { $number } ainda é usada por atalhos: { $count }.
error-ui-modifier-group-shift-only = Uma combinação base precisa de Ctrl, Alt ou Super.
ui-shortcuts-empty-title = Nenhum atalho encontrado
ui-shortcuts-empty-hint = Tente outro nome ou outra tecla.
ui-shortcuts-bases-note = os modificadores que os atalhos compartilham
ui-shortcut-change-for = Alterar o atalho de { $action }
ui-shortcut-disable-for = Desativar o atalho de { $action }
ui-shortcut-restore-default-for = Restaurar o atalho padrão de { $action }
ui-shortcut-default-again = De volta ao atalho padrão, porque outra ação usa as teclas: { $names }
ui-shortcut-announce-set = Atalho de { $action }: { $combination }
ui-shortcut-announce-disabled = Atalho de { $action } desativado
ui-shortcut-collision-occupied = Já usada por { $owner }.
ui-shortcut-collision-occupied-unknown = Já usada por outro aplicativo.
ui-shortcut-collision-duplicate = Outra ação do Tessera usa a mesma combinação.
ui-shortcut-holder-other-app = Outro aplicativo
ui-shortcut-holder-tessera = Outra ação do Tessera
ui-shortcut-collision-grabbed = Outro aplicativo já detém esta combinação, então ela não funciona.
ui-shortcut-collision-system = O macOS reserva esta combinação para um atalho do sistema, então ela não funciona.
ui-shortcut-collision-unmapped = O sistema não reconhece esta tecla, então o atalho não funciona.
ui-shortcut-collision-absent = Esta tecla não existe no layout de teclado atual, então o atalho não funciona.
ui-shortcut-collision-unmodified = Esta tecla digita texto, então o GNOME não a permite como atalho global sem Ctrl, Alt ou Super. A entrada continua na configuração.
error-ui-shortcut-in-use = Esta combinação já é usada por { $owner }.
error-ui-page-control-untitled = Não foi possível montar a página de novo: o controle { $control } não tem título.
ui-command-cycle-layout = Próximo layout
ui-command-cycle-layout-backward = Layout anterior
ui-command-shrink-main = Reduzir a área principal
ui-command-expand-main = Ampliar a área principal
ui-command-increase-main = Mais janelas na área principal
ui-command-decrease-main = Menos janelas na área principal
ui-command-increase-window-max-count = Aumentar a quantidade máxima de janelas
ui-command-decrease-window-max-count = Diminuir a quantidade máxima de janelas
ui-command-custom = Comando de layout personalizado { $number }
ui-command-focus-ccw = Focar a janela anterior
ui-command-focus-cw = Focar a próxima janela
ui-command-focus-main = Focar a janela principal
ui-command-focus-screen-ccw = Focar o monitor anterior
ui-command-focus-screen-cw = Focar o próximo monitor
ui-command-swap-screen-ccw = Mover janela para o monitor anterior
ui-command-swap-screen-cw = Mover janela para o próximo monitor
ui-command-swap-ccw = Trocar com a janela anterior
ui-command-swap-cw = Trocar com a próxima janela
ui-command-swap-main = Trocar com a janela principal
ui-command-reevaluate-windows = Reorganizar janelas agora
ui-command-throw-space-left = Mover janela para a área à esquerda
ui-command-throw-space-right = Mover janela para a área à direita
ui-command-throw-space = Mover janela para a área { $number }
ui-command-focus-screen = Focar o monitor { $number }
ui-command-throw-screen = Mover janela para o monitor { $number }
ui-command-toggle-float = Flutuar ou organizar a janela
ui-command-toggle-sticky = Alternar fixação da janela em foco
ui-command-display-current-layout = Mostrar o layout atual
ui-command-toggle-focus-follows-mouse = Alternar “ativar a janela sob o ponteiro”
ui-command-toggle-tiling = Ativar ou desativar a organização
ui-command-enable-tiling = Ativar a organização
ui-command-disable-tiling = Desativar a organização
ui-command-select-layout = Selecionar layout { $layout }
ui-command-select-tall-layout = Usar Principal à esquerda
ui-command-select-wide-layout = Usar Principal acima
ui-command-select-maximized-layout = Usar Maximizada
ui-command-select-column-layout = Usar Colunas
ui-command-relaunch = Reiniciar o Tessera






# --- Reformulação das preferências: navegação lateral, busca e estados ---

# Casca de navegação
ui-nav-brand = Tessera
ui-nav-label-general = Geral
ui-nav-label-organization = Organização
ui-nav-label-input = Entrada
ui-nav-search-placeholder = Buscar
ui-nav-search-label = Buscar nas preferências
ui-nav-sections-label = Seções
ui-nav-section-label = Seção
ui-nav-back = Voltar
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = Desfazer
ui-nav-search-no-results = Nada encontrado.
ui-nav-search-no-results-hint = Tente outra palavra, ou veja em Sobre e diagnóstico o que este sistema permite.
ui-nav-search-nothing-found = Nada encontrado. Tente outra palavra, ou veja em Sobre e diagnóstico o que este sistema permite.
ui-nav-search-clear = Limpar busca
ui-nav-result-in-section = Em { $section }
ui-nav-search-result-count = { $count ->
    [0] { $count } resultados
    [one] { $count } resultado
   *[other] { $count } resultados
}
ui-footer-autosave-notice = Alterações válidas são salvas automaticamente
# Cabeçalhos de contexto (breadcrumbs, títulos e descrições)
# Cabeçalhos de contexto (títulos e descrições)


ui-header-desc-layouts = Seu ciclo de layouts e onde cada um é usado.
ui-header-desc-shortcuts = Todo comando do Tessera pode ter um atalho. Busque por ação ou tecla, e grave na própria linha.
ui-header-desc-mouse = Cada opção diz o que acontece. Os gestos têm equivalente pelo teclado.

# Onde cada ajuste vale
ui-destination-saved = Salvo
ui-destination-session = Nesta sessão
ui-destination-unavailable = Indisponível
ui-destination-saved-hint = Esta alteração é gravada no arquivo de configuração e sobrevive a um reinício.
ui-destination-session-hint = Esta alteração vale apenas para a sessão atual e é esquecida no próximo início.
ui-destination-unavailable-hint = Esta opção ainda não pode ser alterada, então permanece como está.

# Permissão de Acessibilidade do macOS
ui-permissions-title = Permissões
ui-permission-accessibility-title = Acessibilidade
ui-permission-accessibility-purpose = O Tessera precisa de acesso de Acessibilidade para mover e redimensionar as janelas de outros aplicativos. Sem ele, nenhuma janela é tocada.
ui-permission-status = Situação: { $state }
ui-permission-state-granted = Concedida
ui-permission-state-denied = Não concedida
ui-permission-state-revoked = Revogada
ui-permission-state-unknown = Desconhecida
ui-permission-granted = Permissão concedida
ui-permission-granted-tiling-on = O Tessera está organizando suas janelas.
ui-permission-granted-tiling-off = A organização de janelas está desativada. Para ativar, use a chave na barra de título.
ui-permission-revoked-hint = O acesso foi retirado em Ajustes do Sistema. O gerenciamento de janelas fica pausado até ser concedido de novo.
ui-permission-denied-hint = Se você já permitiu o Tessera e o acesso continua não concedido, remova o Tessera em Privacidade e Segurança > Acessibilidade e adicione-o de novo.
ui-permission-denied-hint-override = Se você já permitiu o Tessera e o acesso continua não concedido, remova o Tessera em Privacidade e Segurança > Ignorar Proteção do Sistema e dos Apps e adicione-o de novo.
ui-permission-request = Solicitar acesso
ui-permission-open-settings = Abrir Ajustes do Sistema
ui-permission-benefit-arrange = Move e redimensiona janelas conforme seus layouts
ui-permission-benefit-no-recording = Nunca grava a sua tela
ui-permission-benefit-local = As informações das janelas ficam no seu Mac

# Grupos e estados das seções
ui-section-mouse-focus = Foco e ponteiro
ui-section-mouse-movement = Arrastar
ui-section-destination-group = { $title } ({ $destination })
ui-section-general-monitors = Monitores
ui-section-application-notifications = Avisos
ui-section-application-language-look = Idioma e aparência
ui-section-application-startup-tray = Inicialização e bandeja
ui-section-spacing-between-windows = Entre janelas
ui-section-spacing-screen-edges = Bordas da tela
ui-section-spacing-usable-area = Área utilizável
ui-section-spacing-title-bars = Barras de título
ui-fold-more-options = Mais opções
ui-fold-spacing-more-summary = Espaçamento inteligente, tela integrada
ui-spacing-preview-description = Prévia ilustrativa do espaçamento
ui-spacing-preview-alt = Prévia: { $layout } com margem de { $gap } { $unit } e borda de { $edge } { $unit }
ui-hint-window-margin-stored = Guardado em { $px } { $unit }. Volta a valer quando as margens forem ligadas.
ui-debug-report-settings = Configurações
ui-section-debug-summary = Sessão
ui-section-debug-details = Relatório
ui-section-layouts-cycle = Seu ciclo
ui-section-layouts-initial = Ao iniciar
ui-section-layouts-new-windows = Janelas novas e ajustes
ui-section-layouts-capacity = Quando as janelas não couberem
ui-section-layouts-monitors = Monitores
ui-section-layouts-custom = Layouts personalizados
ui-layouts-fold-new-windows = onde abrem e passo dos atalhos
ui-layouts-fold-capacity = limites e o que fazer
ui-layouts-fold-custom = pasta de scripts
ui-label-initial-layout = Layout inicial
ui-tooltip-initial-layout = Usado quando não há um layout memorizado.
ui-layouts-in-use = Em uso
ui-layouts-cycle-order = ordem de { $keys }
ui-layouts-add-row = + Adicionar layout…
ui-section-layouts-available = Layouts disponíveis
ui-layout-in-cycle = Já está no ciclo de layouts
ui-layout-mark-default = Padrão
ui-layout-preview-description = Um esquema do layout. Não é a geometria aplicada às janelas.
ui-section-layouts-preview = Prévia
ui-layouts-in-use-in = Em uso em { $areas }
ui-layout-tall-description = A janela principal fica à esquerda. As demais se empilham à direita.
ui-layout-tall-right-description = A janela principal fica à direita. As demais se empilham à esquerda.
ui-layout-wide-description = A janela principal fica acima. As demais dividem a faixa de baixo.
ui-layout-two-pane-description = Duas janelas lado a lado. As outras ficam atrás da segunda.
ui-layout-two-pane-right-description = Janela principal à direita e todas as demais dividindo o lado esquerdo.
ui-layout-three-column-left-description = Janela principal na coluna da esquerda e as demais divididas em duas colunas.
ui-layout-middle-wide-description = A principal no meio e as demais em colunas dos dois lados.
ui-layout-three-column-right-description = Janela principal na coluna da direita e as demais divididas em duas colunas.
ui-layout-four-column-left-description = Quatro colunas, com a janela principal na segunda.
ui-layout-four-column-right-description = Quatro colunas, com a janela principal na terceira.
ui-layout-maximized-description = Uma janela por vez ocupa a tela inteira.
ui-layout-column-description = Janelas lado a lado. A área principal define a largura das primeiras.
ui-layout-row-description = Janelas empilhadas. A área principal define a altura das primeiras.
ui-layout-floating-description = O Tessera não posiciona as janelas neste layout.
ui-layout-widescreen-tall-description = Janelas principais em colunas de altura total à esquerda e as demais empilhadas à direita.
ui-layout-widescreen-tall-right-description = Janelas principais em colunas de altura total à direita e as demais empilhadas à esquerda.
ui-layout-bsp-description = Cada janela nova divide ao meio o espaço da anterior.
ui-layout-grid-description = Cada janela recebe uma parte igual da tela.
ui-layout-centered-description = Uma janela sozinha fica no centro; com mais janelas, a principal fica no meio.
ui-layout-adaptive-columns-description = O número de colunas acompanha a largura física do monitor.
ui-section-empty-shortcuts = Nenhum atalho está definido para este comando.

# Diagnóstico
ui-debug-refresh = Atualizar diagnóstico
ui-debug-refreshed = O instantâneo foi atualizado.
ui-debug-copy-confirmed = O relatório foi copiado para a área de transferência.
ui-debug-privacy-warning = Este relatório descreve a sessão em execução: versões, ambiente, estado da sessão, classes de janelas e geometria. Nunca inclui títulos de janela nem caminhos absolutos.
ui-debug-snapshot-missing = Esta sessão ainda não forneceu um instantâneo.
ui-debug-snapshot-collected = O instantâneo foi coletado da sessão em execução.
ui-debug-snapshot-failed = Não foi possível coletar o instantâneo. Os detalhes abaixo descrevem a interface no lugar dele.
ui-section-debug-problems = Problemas
ui-section-debug-recovery = Recuperação
ui-section-debug-advanced = Registro avançado
ui-debug-recovery-relaunch-keeps = Mantém suas configurações e layouts salvos. As janelas voltam aos seus lugares, e o Tessera refaz a organização.
ui-debug-recovery-reset-layouts-keeps = Restaura os layouts a partir do arquivo de configuração e organiza as janelas de novo. Suas configurações e o arquivo ficam como estão.
ui-reset-layouts-confirm-title = Restaurar layouts?
ui-reset-layouts-confirm-body = O ciclo e os layouts das áreas voltam ao que o arquivo de configuração define. Regras e outras preferências ficam como estão.
ui-reset-layouts-confirm = Restaurar
ui-reset-layouts-cancel = Cancelar
ui-reset-layouts-done = Layouts restaurados. Regras e outras preferências foram preservadas.
ui-debug-session-windows = Janelas nesta sessão: { $count }
ui-debug-session-row-layout = Layout
ui-debug-session-row-windows = Janelas organizadas
ui-button-debug-open-shortcuts = Ver em Atalhos
ui-debug-conflicts-count = { $count ->
    [one] { $count } conflito de atalho
   *[other] { $count } conflitos de atalho
}
ui-debug-divergence-frame-mismatch = A janela { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } está em { $observed } em vez de { $requested }. { $exhausted ->
        [true] O Tessera desistiu após { $attempts ->
            [0] { $attempts } tentativas
            [one] { $attempts } tentativa
           *[other] { $attempts } tentativas
        }.
       *[other] Tentativa { $attempts }.
    }
ui-debug-divergence-still-mapped = A janela { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } continua na tela, embora o Tessera a tenha minimizado. { $exhausted ->
        [true] O Tessera desistiu após { $attempts ->
            [0] { $attempts } tentativas
            [one] { $attempts } tentativa
           *[other] { $attempts } tentativas
        }.
       *[other] Tentativa { $attempts }.
    }
ui-debug-divergence-wrong-workspace = A janela { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } está em { $observed } em vez de { $expected }. { $exhausted ->
        [true] O Tessera desistiu após { $attempts ->
            [0] { $attempts } tentativas
            [one] { $attempts } tentativa
           *[other] { $attempts } tentativas
        }.
       *[other] Tentativa { $attempts }.
    }
ui-debug-divergence-missing = A janela { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } tem uma ordem pendente, mas não está mais na lista de janelas.
ui-debug-observation-stage-snapshot = Falha ao ler a lista de janelas: { $detail }
ui-debug-observation-stage-event-drain = Falha ao ler os eventos do gerenciador de janelas: { $detail }
ui-debug-observation-stage-workspace-data = Falha ao ler as áreas de trabalho: { $detail }
ui-debug-observation-stage-active-window = Falha ao ler a janela ativa: { $detail }
ui-debug-observation-stage-lock-modifier-masks = Falha ao ler os modificadores de trava (Caps Lock, Num Lock): { $detail }
ui-debug-observation-stage-window-metadata = Falha ao ler a classe e o tipo de uma janela: { $detail }
ui-debug-observation-stage-work-area = Falha ao ler a área útil de um monitor: { $detail }
ui-debug-observation-stage-settle = Falha ao ler a resposta a uma solicitação de geometria: { $detail }
ui-debug-observation-stage-integration = A integração com o gerenciador de janelas está inacessível e a organização fica suspensa até ela responder de novo: { $detail }
ui-debug-observation-stage-window-list = O Tessera tem acesso a Acessibilidade, mas não conseguiu ler as janelas de nenhum outro app. Remova o Tessera em Ajustes do Sistema > Privacidade e Segurança > Acessibilidade, reabra o Tessera e conceda o acesso de novo.
ui-debug-observation-stage-window-list-override = O Tessera tem acesso a Acessibilidade, mas não conseguiu ler as janelas de nenhum outro app. Remova o Tessera em Ajustes do Sistema > Privacidade e Segurança > Ignorar Proteção do Sistema e dos Apps, reabra o Tessera e conceda o acesso de novo.
ui-debug-observation-stage-window-read = O Tessera não consegue ler uma janela que continua falhando ({ $detail }). Ele parou de esperar por ela e agora a avalia pela última posição e tamanho conhecidos. Fechar e reabrir a janela costuma resolver.
ui-debug-operation-absent = A organização de janelas está desativada. O recurso “{ $operation }” não está disponível nesta sessão.
ui-operation-window-enumerate = listar janelas
ui-operation-window-observe = observar janelas
ui-operation-window-geometry-read = ler a geometria das janelas
ui-operation-window-move = mover janelas
ui-operation-window-resize = redimensionar janelas
ui-operation-window-focus-read = ler a janela em foco
ui-operation-output-enumerate = listar monitores
ui-operation-output-geometry-read = ler a geometria dos monitores
ui-operation-output-observe = observar monitores
ui-debug-config-preferences-undecodable = As preferências salvas não puderam ser lidas, então os padrões são exibidos. Os valores salvos são mantidos.
ui-debug-config-bindings-undecodable = Os atalhos salvos não puderam ser lidos, então nenhum é exibido. Os valores salvos são mantidos.
ui-debug-workspace-index-out-of-range = Um layout salvo cita a área de trabalho de índice { $index }, que não existe nesta sessão. Ele é ignorado.
ui-debug-workspace-assignment-out-of-range = A janela { $window } está atribuída à área de trabalho de índice { $index }, que não existe nesta sessão.
ui-debug-workspace-assignment-without-workspaces = A janela { $window } está atribuída a uma área de trabalho, mas o monitor dela mostra as mesmas janelas em todas.
ui-debug-rule-monitor-unavailable = A regra não conseguiu mover a janela { $window } para o monitor escolhido.
ui-debug-rule-workspace-unavailable = A regra não conseguiu mover a janela { $window } para a área de trabalho escolhida.
ui-debug-rule-monitor-ambiguous = Mais de um monitor conectado corresponde à regra da janela { $window }.

# Sinônimos da busca, indexados no idioma ativo
ui-search-synonym-spacing = espaçamento
ui-search-synonym-panels = barra painel dock sobrepõe cobre
ui-search-synonym-margins = margens margem
ui-search-synonym-monitors = monitores monitor saída saídas output
ui-search-synonym-layouts = disposições disposição
ui-search-synonym-shortcuts = atalhos atalho
ui-search-synonym-floating = flutuante flutuantes
ui-search-synonym-mouse = mouse
ui-search-synonym-debug = depuração
ui-search-synonym-padding = espaçamento espaçamentos
ui-search-synonym-padding-sides = superior direita inferior esquerda tela espaçamento direito esquerdo da
ui-search-synonym-cycle = ciclo
ui-search-synonym-language = língua tradução
ui-search-synonym-notifications = notificações notificação hud
ui-search-synonym-overflow = transbordamento política excesso
ui-search-synonym-overflow-warning = transbordamento aviso alerta anúncio
ui-search-synonym-tiling = mosaico ladrilhar ladrilhamento
ui-search-synonym-main-area = painel principal painéis principais área principal
ui-search-synonym-workspaces = espaço de trabalho espaços de trabalho espaço workspace

# --- Busca das preferências: os rótulos do índice ---
ui-search-entry-move-between-areas = Mover janelas entre áreas
ui-search-entry-move-between-monitors = Mover janelas entre monitores
ui-search-entry-follow-to-area = Ir junto para a área de destino
ui-search-entry-layouts-cycle = Ciclo de layouts
ui-search-entry-test-rule = Testar regra com uma janela aberta
ui-search-entry-area-rules-order = Ordem das regras de área
ui-search-entry-window-margins = Margens entre janelas
ui-search-entry-reserved-area = Área reservada pelos painéis
ui-search-entry-swap-on-drag = Trocar posições ao arrastar
ui-search-entry-tray-icon = Ícone na bandeja
ui-search-entry-notices = Avisos e sobreposição na tela
ui-search-entry-notice-duration = Tempo do aviso na tela
ui-search-entry-version-environment = Versão e ambiente
ui-search-entry-restore-layouts = Restaurar layouts

# --- Política de transbordamento de janelas ---

ui-overflow-policy-move-to-output = Mover para outro monitor
ui-overflow-policy-float = Deixar flutuantes
ui-overflow-policy-shrink-neighbors = Reduzir as vizinhas
ui-overflow-policy-minimize = Minimizar
ui-overflow-policy-label = Ao passar do limite
ui-overflow-hud-warning-label = Avisar quando o limite for atingido
ui-overflow-policy-help = O que fazer com as janelas que sobram.
ui-overflow-hud-warning-help = Mostra um aviso ao aplicar esse comportamento.
hud-overflow-applied = Limite de janelas atingido: { $policy } aplicado a { $window }
hud-size-limit-floated = A janela { $window } não cabe nos seus limites de tamanho e agora flutua
hud-windows-do-not-fit = As janelas do monitor { $output } não cabem
hud-minimum-size-does-not-fit = O tamanho mínimo de janela das preferências não cabe no monitor { $output }
hud-resize-clamped = A janela { $window } atingiu seu limite de tamanho
hud-reorganized = { $count ->
    [0] { $count } janelas no lugar
    [one] { $count } janela no lugar
   *[other] { $count } janelas no lugar
}
hud-reorganized-nothing = As janelas já estão no lugar
hud-reorganized-returned = De volta ao layout: { $windows }
hud-reorganized-waiting = Sem espaço no layout: { $windows }
hud-reorganized-blocked = Monitor { $output } não organizado: { $reason }

# --- Seletor de janelas: janelas abertas como alvo de regras ---

ui-window-picker-empty = Nenhuma janela aberta foi encontrada.
ui-window-picker-unsupported = Este sistema de janelas não consegue listar as janelas abertas. Digite o aplicativo (classe, id do pacote ou nome) manualmente.
ui-window-picker-failed = Não foi possível ler as janelas abertas. { $detail }
ui-window-list-error-window-gone = Uma janela fechou enquanto era lida. Tente de novo.
ui-window-list-error-protocol = O sistema de janelas não respondeu à solicitação { $operation }: { $detail }
ui-window-list-error-malformed = Uma janela publicou uma propriedade { $property } inválida: { $detail }
ui-window-list-error-other = O sistema de janelas informou um erro: { $detail }
ui-window-picker-no-title = (título não exibido)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = Clicar numa janela
ui-tooltip-pick-by-click = Clique em qualquer janela para preencher a classe do aplicativo. Esc cancela. Depois de { $seconds ->
        [0] { $seconds } segundos
        [one] { $seconds } segundo
       *[other] { $seconds } segundos
    } a escolha desiste.
ui-click-pick-waiting = Clique na janela a escolher… Esc cancela.
ui-click-pick-cancelled = Nenhuma janela foi escolhida.
ui-click-pick-failed = Não foi possível escolher a janela. { $detail }
ui-click-pick-unnamed = A janela não informa o aplicativo.
ui-click-pick-picked = Janela escolhida com um clique: { $app }. Esc cancelaria a escolha.

# --- Colisões de atalhos ---

log-warning-shortcut-collision-occupied = colisão de atalho: { $chord } já está associado a { $command }
log-warning-events-session-invalidated = a sessão foi invalidada. A organização fica suspensa até que chegue um instantâneo validado
log-warning-effects-dropped-session-resync = As janelas não estão sendo organizadas agora: o Tessera aguarda para lê-las de novo após uma mudança na sessão. Ele retoma sozinho.
log-warning-events-permission-revoked = a permissão de Acessibilidade foi retirada. O gerenciamento de janelas fica pausado até ser concedida de novo
log-info-events-permission-granted = a permissão de Acessibilidade foi concedida. O gerenciamento de janelas é retomado
log-warning-events-backend-reopen-failed = não foi possível reabrir o backend de gerenciamento de janelas após a mudança de permissão
log-info-backend-experimental = este backend de gerenciamento de janelas é experimental e ainda não é suportado
log-warning-shortcut-collision-duplicate = colisão de atalho: { $chord } está associado a mais de uma ação do Tessera
log-warning-shortcut-collision-grabbed = colisão de atalho: { $chord } já está em uso por outro aplicativo
log-warning-shortcut-collision-system = colisão de atalho: { $chord } está reservado a um atalho do sistema
log-warning-shortcut-collision-unresolved = colisão de atalho: { $chord } não pode ser registrado: { $reason }
log-warning-shortcut-unresolved-unmapped = a tecla não tem keysym conhecido
log-warning-shortcut-unresolved-absent = a tecla não existe no mapa de teclado atual
log-warning-shortcut-unresolved-unmodified = a tecla digita texto e não tem Ctrl, Alt nem Super (sem suporte no GNOME)

ui-label-per-workspace-layouts = Memorizar um layout por área
ui-label-workspace-assignments = Atribuição de janelas a áreas de trabalho
ui-label-assignment-id = Aplicativo

ui-help-workspace-layouts = Cada área de trabalho retoma a própria escolha.
ui-disabled-per-workspace-layouts = Ative “{ ui-label-per-workspace-layouts }” para escolher um layout para esta área de trabalho.
error-ui-provider-no-display = sem tela: DISPLAY e WAYLAND_DISPLAY não estão definidas
error-ui-provider-winui-runtime-files-missing = os arquivos do runtime do WinUI 3 não estão ao lado do executável
error-ui-provider-winui-framework-not-installed = o runtime do WinUI 3 não está instalado
error-ui-provider-not-compiled = o provedor desta plataforma não está compilado nesta versão
error-ui-provider-iced-renderers-failed = nem o renderizador de GPU nem o de software pôde iniciar
error-ui-provider-adwaita-cannot-load = não foi possível carregar { $path }: { $error }
error-ui-provider-adwaita-no-version = { $path } não informa a versão: { $error }
error-ui-provider-adwaita-too-old = a libadwaita { $found } é mais antiga que o mínimo { $minimum }
error-ui-provider-adwaita-lacks = a libadwaita { $version } não tem { $name }
error-ui-provider-adwaita-not-in-system-dirs = a libadwaita { $soname } não está nas pastas de bibliotecas do sistema, únicas pastas pesquisadas por um processo elevado
error-ui-provider-adwaita-unsafe = o local da libadwaita { $path } não foi aberto porque { $fault ->
    [writable] o grupo ou qualquer usuário pode gravar nele
    [owner] ele pertence a outro usuário
   *[kind] ele não é do tipo de objeto do sistema de arquivos exigido
}
error-ui-provider-plugin-missing = o plugin de interface { $path } não está instalado
error-ui-provider-plugin-cannot-load = não foi possível carregar o plugin de interface { $path }: { $error }
error-ui-provider-plugin-entry-no-header = a função de entrada do plugin de interface retornou um cabeçalho vazio
error-ui-provider-plugin-entry-unaligned-header = a função de entrada do plugin de interface retornou um cabeçalho desalinhado
error-ui-provider-plugin-entry-invalid-factories = a função de entrada do plugin de interface retornou fábricas inválidas
error-ui-provider-plugin-mismatch = o plugin de interface { $path } é { $found }, mas esta compilação exige { $expected }
error-ui-provider-plugin-unsafe = o local do plugin de interface { $path } não foi aberto porque { $fault ->
        [writable] o grupo ou qualquer usuário pode gravar nele
        [owner] ele pertence a outro usuário
       *[kind] ele não é do tipo de objeto do sistema de arquivos exigido
    }
error-ui-provider-not-desktop-toolkit = este não é o toolkit do desktop { $desktop }
error-ui-provider-not-desktop-toolkit-unnamed = este não é o toolkit desta sessão, que não informa nenhum desktop
error-ui-macos-preferences-open = não foi possível abrir a janela de preferências: { $reason }
log-ui-windows-tray-menu-build-failed = não foi possível criar o menu da bandeja: { $detail }
error-ui-macos-preferences-main-thread = a janela de preferências precisa da thread principal
error-ui-macos-preview-main-thread = a pré-visualização precisa da thread principal
error-ui-macos-preview-bitmap = não foi possível alocar o bitmap da pré-visualização
error-ui-macos-preview-png = não foi possível codificar o PNG da pré-visualização
error-ui-macos-preview-write = não foi possível gravar o PNG da pré-visualização ({ $reason })
error-ui-adwaita-no-color-scheme = o AdwStyleManager não tem a propriedade color-scheme
error-ui-adwaita-no-color-scheme-value = o AdwColorScheme não tem o valor {$nick}
error-ui-adwaita-missing-symbol = a libadwaita não tem o símbolo {$symbol}
error-ui-win32-runtime-window-create = a janela de execução não pôde ser criada
error-ui-win32-no-runtime-window = não há janela de execução pela qual acordar a interface
error-ui-macos-pasteboard-refused = a área de transferência recusou o texto
error-ui-macos-pasteboard-unavailable = a área de transferência está disponível apenas no macOS
error-ui-macos-preferences-unavailable = a janela de preferências do AppKit só existe no macOS
error-ui-macos-run-loop-descriptor = o laço de execução não pôde observar o descritor (CFFileDescriptorCreate falhou)
error-ui-macos-run-loop-source = o laço de execução não pôde observar o descritor (CFFileDescriptorCreateRunLoopSource falhou)
error-ui-macos-no-run-loop = não há laço de execução atual
error-ui-macos-status-item-main-thread = o item da barra de status precisa da thread principal
error-ui-macos-status-symbol-missing = não foi possível ler a imagem `{ $name }` do ícone da barra de menus
error-ui-macos-status-item-no-button = o item da barra de status não tem botão
error-ui-win32-clipboard-lock = o bloco da área de transferência não pôde ser bloqueado
error-ui-qt-watch-refused = o Qt não pôde observar o descritor
error-ui-adwaita-gtk-not-initialized = o GTK não foi inicializado nesta thread
error-ui-adwaita-style-manager-null = adw_style_manager_get_default retornou nulo
log-ui-provider-adwaita-left-out = o visual libadwaita fica de fora: { $reason }
log-ui-provider-portal-unavailable = o portal de aparência da sessão está indisponível. Usando o tema GTK
log-warning-app-descriptor-duplicate = o descritor do backend não pode ser duplicado. Consultando periodicamente
log-warning-app-descriptor-watch = o descritor do backend não pode ser monitorado. Consultando periodicamente
log-warning-app-wake-channel-duplicate = o canal de despertar não pode ser duplicado. Entradas de outras threads esperam o pulso
log-warning-app-wake-channel-watch = o canal de despertar não pode ser monitorado. Entradas de outras threads esperam o pulso
log-warning-app-backend-retry = a reconciliação do backend falhou. Tentando de novo
log-warning-app-tray-unavailable = a bandeja não está disponível. Continuando sem ela
log-warning-app-autostart-state-unreadable = não foi possível ler o estado da inicialização automática
log-warning-decorations-change-failed = a alteração de decoração falhou
log-warning-decorations-restore-forgotten-failed = a restauração de decoração de janela esquecida falhou
log-warning-decorations-release-failed = a liberação de decoração falhou
log-warning-decorations-hold-frames-snapshot-failed = molduras não foram mantidas após restaurar decorações
log-warning-decorations-hold-frames-reconcile-failed = molduras não foram mantidas após restaurar decorações
log-warning-decorations-fullscreen-unfinished-at-exit = decorações de janela em tela cheia não foram concluídas ao sair
log-warning-decorations-restore-failed = não foi possível restaurar as decorações de uma janela
log-warning-decorations-restore-no-frame = nenhuma moldura apareceu em uma janela a tempo. As informações salvas ficam para uma restauração posterior
log-warning-preferences-create-dir-failed = não foi possível criar a pasta de layouts
log-warning-preferences-open-folder-failed = não foi possível abrir a pasta no gerenciador de arquivos
log-warning-diagnostics-observation-failed = a observação falhou
log-warning-effects-transient-tiling-failed = o efeito transitório da organização falhou
log-warning-events-shortcut-names-no-command = o atalho não indica nenhum comando
log-warning-events-shortcut-reregister-failed = o novo registro de atalhos falhou
log-warning-events-shortcut-needs-accessibility = atalho ignorado: falta a permissão de Acessibilidade (Ajustes do Sistema > Privacidade e Segurança > Acessibilidade)
log-warning-events-shortcut-needs-accessibility-override = atalho ignorado: falta a permissão de Acessibilidade (Ajustes do Sistema > Privacidade e Segurança > Ignorar Proteção do Sistema e dos Apps)
log-warning-events-mouse-swap-failed = a troca com o mouse falhou
log-warning-events-mouse-resize-failed = o redimensionamento com o mouse falhou
log-debug-events-ignored-stale-shortcut-event = evento de atalho obsoleto ignorado
log-debug-events-ignored-stale-geometry-outcome = resultado de geometria obsoleto ignorado
log-debug-events-ignored-focus-for-vanished-window = foco ignorado porque a janela desapareceu
log-debug-events-pointer-resize-received = redimensionamento com o ponteiro recebido
log-debug-events-pointer-resize-ignored = redimensionamento com o ponteiro ignorado: há um posterior da janela no lote
log-debug-events-pointer-resize-applied = redimensionamento com o ponteiro aplicado às divisões
log-debug-events-pointer-resize-ratio = o redimensionamento com o ponteiro recomenda uma proporção da área principal
log-debug-events-pointer-resize-kept = nenhuma proporção reproduz a moldura redimensionada, layout mantido
log-debug-hud-pointer-unreadable = não foi possível ler a posição do ponteiro, então o aviso na tela escolhe a tela sem ela
log-debug-overflow-learned-window-minimum-size = tamanho mínimo da janela determinado
log-debug-overflow-learned-window-size-ceiling = limite máximo de tamanho da janela identificado
log-debug-overflow-dropped-window-size-ceiling = limite máximo de tamanho identificado para a janela descartado
log-warning-overflow-ignored-move = movimento de transbordamento ignorado
log-warning-pick-cancel-failed = a escolha por clique não pôde ser cancelada
log-warning-kwin-origin-uid-unreadable = a verificação de origem do KWin não consegue ler o uid deste processo, então a integração com o KWin continua indisponível
log-warning-shortcuts-action-unsupported = ação de atalho desconhecida
log-warning-startup-no-wake-channel = sem canal de despertar. A bandeja e os sinais aguardam o próximo ciclo
log-warning-hud-placement-unsupported = o aviso na tela não pode ser posicionado nesta sessão. Ele aparece onde o compositor o colocar
log-warning-hud-above-unsupported = esta sessão não consegue manter o aviso na tela acima das outras janelas. Ele se empilha como qualquer outra janela
log-warning-startup-first-layout-pass-failed = a primeira passagem de layout falhou. A prontidão aguarda uma tentativa posterior
log-warning-kwin-hello-unverified = um Hello do script do KWin vindo de { $peer } foi recusado: o chamador não foi comprovado como KWin: { $detail }
log-warning-kwin-hello-incompatible = um Hello do script do KWin vindo de { $peer } foi recusado: par incompatível: { $detail }

# Prefixo da única linha de stderr de uma falha fatal: nome do programa e mensagem.
cli-error-prefix = tessera: { $message }

# --- Textos de usuário que antes eram literais em Rust ---

# A linha de comandos inteira foi interpretada, antes de qualquer subcomando (log de depuração).
log-debug-cli-parsed = linha de comando interpretada
# Uma correção para uma janela que desapareceu foi descartada (log de depuração).
log-debug-effects-correction-skipped = correção ignorada porque a janela desapareceu
log-debug-effects-divergence = divergência de conciliação observada
log-debug-effects-correction-sent = correção enviada ao gerenciador de janelas
log-debug-effects-give-up = conciliação desistiu da ordem da janela
log-debug-effects-pending-confirmation = ordem de moldura entregue, aguardando confirmação
log-debug-effects-clamp-explained = moldura limitada pelo gerenciador de janelas explicada
log-debug-effects-settle-outcome = solicitação de geometria estabelecida pelo gerenciador de janelas
log-debug-effects-relayout = reorganização pendente, reorganizando todos os monitores
log-debug-effects-output-plan = plano de molduras dado ao monitor
log-debug-feedback-relayout-rate = causas de relayout no último segundo
log-debug-feedback-output-change = janela mudou de monitor com a ordem de moldura não satisfeita
log-debug-feedback-short-lived = janela organizada sumiu logo após ser admitida
# O backend respondeu a uma solicitação de moldura sem observação para aplicar.
error-app-backend-unusable-observation = a solicitação de geometria não retornou uma observação utilizável
# As identidades de monitor em tempo de execução não podem crescer mais.
error-app-output-identity-space-exhausted = o espaço de identidade de monitor do núcleo foi esgotado
# Uma vinculação de atalho nomeia um grupo de modificador que a configuração nunca define.
error-config-shortcut-modifier-group-undefined = a configuração de atalhos nomeia um grupo de modificadores não definido { $modifier }
# Uma vinculação de atalho usa uma palavra de modificador que a configuração não conhece.
error-config-shortcut-modifier-unsupported = a configuração de atalhos usa um modificador desconhecido { $modifier }
# A alteração do atalho não foi confirmada antes do prazo.
error-config-shortcut-operation-pending = o atalho { $operation } aguarda confirmação ({ $id })
# A alteração do atalho foi negada pelo backend.
error-config-shortcut-operation-denied = o atalho { $operation } foi negado ({ $reason })
# A alteração do atalho não é suportada nesta sessão.
error-config-shortcut-operation-unsupported = o atalho { $operation } não é suportado ({ $reason })
# A alteração do atalho foi aplicada apenas em parte.
error-config-shortcut-operation-partial = o atalho { $operation } foi aplicado apenas em parte ({ $detail })
# O acelerador gravado na configuração não pode ser interpretado de volta.
error-config-shortcut-accelerator-invalid = atalho inválido ou não suportado
# Nenhum grupo de modificador livre pode representar este atalho sem alterar outras vinculações.
error-config-shortcut-no-free-modifier-group = nenhum grupo de modificadores livre pode representar este atalho sem alterar outras associações
error-config-shortcut-update-failed = a atualização do atalho falhou: { $registration }. Reversão da configuração: { $config }. Reversão do atalho ativo: { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = Este gerenciador de janelas não consegue registrar atalhos, então o atalho não foi salvo.
# A metade do relato de reversão que deu certo.
error-config-shortcut-rollback-succeeded = reversão concluída
# Um registro de observação nomeando o monitor cuja geometria falhou.
error-observation-output-failed = monitor { $id }: { $error }
# Um registro de observação nomeando a janela cujos metadados falharam.
error-observation-window-failed = janela { $id }: { $error }
# O backend não informa metadados de janela: regras e atribuições não podem casar.
error-observation-window-metadata-unsupported = o backend não informa metadados de janela, então regras de janela e atribuições de área de trabalho não podem ser aplicadas
# O caminho de uma pasta não nomeia um diretório existente.
error-ui-folder-not-directory = não é um diretório
# Uma tentativa de entrega reportou falha sem nomear o motivo.
error-notification-delivery-unconfirmed = a entrega foi reportada como falha
error-app-ui-no-provider-available = nenhum provedor de interface pode atender esta sessão
error-ui-winui-run = não foi possível iniciar a interface WinUI 3 ({ $reason })
error-ui-winui-callback-panicked = um retorno de chamada do WinUI 3 falhou inesperadamente ({ $reason })
error-ui-win32-hud-open = não foi possível abrir a janela da sobreposição na tela ({ $reason })
error-ui-qt-preferences-open = não foi possível abrir a janela de preferências ({ $reason })
error-ui-qt-hud-open = não foi possível abrir a janela da sobreposição na tela ({ $reason })
error-ui-qt-qml-engine-not-running = o mecanismo QML não está em execução

# About section
ui-tab-about-diagnostics = Sobre e diagnóstico
ui-header-desc-about = Versão, o que este sistema permite e o que fazer se algo não funcionar.
ui-search-synonym-about = sobre versão licença informações
ui-search-synonym-environment = ambiente desktop wayland x11 compositor
ui-tab-spacing = Espaçamento
ui-header-desc-spacing = Espaçamento entre janelas, bordas da tela e barras de título.
ui-header-desc-spacing-no-title-bars = Espaçamento entre janelas e bordas da tela.
ui-search-synonym-appearance = aparência visual estilo tema interface
ui-label-ui-style = Visual das Preferências
ui-tooltip-ui-style = O conjunto de controles usado nesta janela.
ui-style-next-start = Vale na próxima abertura do Tessera.
ui-ui-style-auto = Automático (o melhor para este desktop)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = Versão
ui-label-about-license = Licença
ui-label-about-interface = Interface
ui-label-about-session = Ambiente
ui-label-about-window-manager = Gerenciador de janelas
ui-label-about-language = Idioma
ui-section-about-system = Este sistema
ui-button-about-view-license = Ver licença
ui-button-about-third-party-licenses = Licenças de terceiros
ui-button-about-copy = Copiar versão e ambiente
ui-about-copy-confirmed = A versão e o ambiente foram copiados para a área de transferência.
ui-about-unknown = Não informado
ui-about-gnome-shell-extension = GNOME Shell (extensão do Tessera)
ui-about-kwin-script = KWin (script do Tessera)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — relatório
ui-report-interface = Interface: { $value }
ui-report-session = Sessão: { $value }
ui-report-tiling-on = Organização: ativa
ui-report-tiling-off = Organização: desativada
ui-report-monitors = Monitores: { $count }
ui-report-windows = Janelas: { $count }
ui-report-rules = Regras: { $count }
ui-report-cycle = Ciclo: { $layouts }
ui-report-capability-available = { $capability }: disponível
ui-report-capability-unavailable = { $capability }: indisponível
ui-report-capability-workspaces = Áreas de trabalho (listar e mover)
ui-report-capability-click-picker = Escolher janela com um clique
ui-report-capability-tray = Ícone na bandeja
ui-report-capability-agents = Ponte para agentes de IA
ui-report-privacy = Sem títulos de janela nem caminhos.
error-mcp-listen-failed = o ouvinte MCP não pôde iniciar
ui-preferences-mcp-enabled = Permitir que agentes se conectem
ui-preferences-mcp-off-hint = O Tessera não abre nenhuma conexão para agentes.
ui-preferences-mcp-mode = O que os agentes podem fazer
ui-preferences-mcp-mode-read-only = Somente leitura
ui-preferences-mcp-mode-control = Controle
ui-preferences-mcp-tools-title = Ferramentas liberadas
ui-preferences-mcp-tools-read = Leitura
ui-preferences-mcp-tools-control = Controle
ui-preferences-mcp-tools-count = { $chosen ->
    [0] { $chosen } ferramentas liberadas de { $total }
    [one] { $chosen } ferramenta liberada de { $total }
   *[other] { $chosen } ferramentas liberadas de { $total }
}
error-ui-preferences-mcp-tools-empty = Deixe ao menos uma ferramenta marcada. Para desligar tudo, use o interruptor acima.
error-mcp-socket-unsafe = a pasta do socket MCP está aberta a outros usuários, por isso o servidor MCP não foi iniciado
ui-preferences-mcp-status-on = Aceitando conexões
ui-preferences-mcp-status-off = Desligado
ui-preferences-mcp-status-read-only = Modo Somente leitura: o agente só vê as janelas.
ui-preferences-mcp-status-control = Modo Controle: o agente pode mover, focar e flutuar janelas.
ui-preferences-mcp-status-running = O servidor MCP está em execução
ui-preferences-mcp-status-failed = O servidor MCP não conseguiu iniciar
ui-preferences-mcp-status-unsupported = O servidor MCP está disponível apenas no Linux, no macOS e no Windows
ui-preferences-mcp-status-not-in-build = O servidor MCP não faz parte desta versão; ele vem com o Tessera Pro
error-config-invalid-output-layout = os layouts por monitor estão malformados e não foram aplicados
error-app-layout-malformed = o layout não foi salvo porque a configuração contém um valor malformado
error-config-rule-selector-unsupported = o seletor de regra { $field } nunca é preenchido pelo backend { $backend }, então a regra nunca casa com uma janela

# Página de regras
ui-tab-rules = Regras
ui-header-desc-rules = O que fazer com as janelas que abrirem. Nada se move agora sem você pedir.
ui-search-synonym-rules = regra regras atribuição
ui-label-rules-list = Regras de janelas
ui-rules-mode-tile-unlisted = Organizar
ui-rules-mode-tile-unlisted-hint = Entram no layout, salvo as exceções.
ui-rules-mode-float-unlisted = Deixar flutuantes
ui-rules-mode-float-unlisted-hint = Ficam livres, salvo as exceções.
ui-rules-condition-app = todas as janelas
ui-rules-condition-title-contains = título contém “{ $title }”
ui-rules-condition-title-exact = título é “{ $title }”
ui-rules-condition-regex = título casa com { $pattern }
ui-rules-effect-float = Deixar flutuante
ui-rules-effect-workspace = Abrir em { $workspace }
ui-rules-effect-both = Flutua em { $workspace }
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = Desfazer
ui-rules-removed = Regra removida.
ui-rules-picked-by-click = Janela escolhida com um clique: { $app }.
ui-rules-restored = Regra restaurada, com todos os campos e na mesma posição.
ui-rule-disabled-kept = Regra desativada. Ela continua salva.
ui-rules-empty-action = Escolher janela…
ui-rules-card-all = Todas as janelas de { $app }
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = Área: { $area }
ui-rules-badge-float = Flutuar
ui-rules-dialog-new = Nova regra
ui-rules-dialog-pick = Escolher janela aberta…
ui-rules-edit = Editar regra
ui-rules-verdict-edit = Editar
ui-rules-edit-title = Texto do título
ui-rules-edit-for = Editar a regra de { $app }
ui-rules-remove-for = Remover a regra de { $app }
ui-rules-remove = Remover regra
ui-rules-card-disabled = Desativada
ui-rules-row-disabled = { $sentence } (desativada: { $disabled })
ui-rules-enabled-for = Regra de { $app } ativa
ui-rules-disabled-for = Regra de { $app } desativada
ui-rule-enabled = Regra ativa para as próximas janelas.
ui-rules-new = Nova regra
ui-rule-editor-match-app = Todas deste aplicativo
ui-rule-editor-match-contains = Título contém
ui-rule-editor-match-exact = Título é exatamente
ui-rule-editor-preview-count = { $count ->
        [0] Nenhuma janela aberta corresponde
        [one] { $count } janela aberta corresponde
       *[other] { $count } janelas abertas correspondem
    }
ui-rule-editor-preview-pick-app = Escolha um aplicativo para ver quais janelas a regra alcança.
ui-rule-editor-preview-future = A regra vale para as próximas janelas deste aplicativo.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = Quais janelas
ui-rule-editor-title-hint = Texto literal: pontos e parênteses não viram expressão.
ui-rule-editor-area-label = Enviar para área
ui-rule-editor-area-keep = Manter área atual
ui-rule-editor-mode-label = Organização
ui-rule-editor-apply-existing = Aplicar também a essas janelas agora
ui-rule-editor-apply-hint = Sem marcar, a regra vale só para as janelas que abrirem.
ui-rule-editor-needs-effect = Escolha o que a regra faz antes de salvá-la.
ui-rule-editor-save = Salvar regra
ui-rule-editor-cancel = Cancelar

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = Instalar a extensão do Tessera para o GNOME Shell em { $path }? Ela permite ao Tessera listar, focar, mover e redimensionar suas janelas no GNOME Wayland. O Tessera a ativa na lista de extensões do GNOME (enabled-extensions). Com a organização ativada, suas janelas são organizadas assim que ela funcionar. Nada mais muda. Continuar? [y/N]
cli-gnome-ext-consent-remove = Desabilitar a extensão do Tessera e apagar { $path }? O Tessera deixará de gerenciar janelas no GNOME Wayland. Continuar? [y/N]
cli-gnome-ext-declined = Nada foi alterado.
cli-gnome-ext-installed = Extensão do Tessera instalada em { $path }.
cli-gnome-ext-enabled = Instalada e ativa.
cli-gnome-ext-enable-pending = O GNOME não a ativou ({ $detail }). Ative nas configurações de extensões do GNOME ou execute: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Extensão do Tessera removida de { $path }. Saia da sessão e entre de novo para descarregá-la do GNOME Shell em execução.
cli-gnome-ext-not-installed = A extensão do Tessera não está instalada ({ $path }).
cli-gnome-ext-status-current = A extensão do Tessera está instalada e corresponde a esta versão do Tessera ({ $path }).
cli-gnome-ext-status-drifted = A extensão do Tessera instalada difere da cópia desta versão ({ $path }). Execute `tessera gnome-extension install` para atualizá-la.
cli-gnome-ext-status-unreadable = A extensão do Tessera instalada não pôde ser lida ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = Uma etapa de limpeza não pôde ser concluída ({ $detail }). Verifique as configurações de extensões do GNOME.
error-app-gnome-extension-needs-consent = alterar a extensão do GNOME Shell exige o seu consentimento e não há terminal para perguntar. Execute o comando de novo com --yes para concordar
error-app-gnome-extension-failed = a extensão do GNOME Shell não pôde ser alterada

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = Instalar o script do Tessera para o KWin em { $path }? Ele permite ao Tessera listar, focar, mover e redimensionar suas janelas no KDE Plasma Wayland. O Tessera o ativa nas configurações do KWin (kwinrc). Com a organização ativada, suas janelas são organizadas logo em seguida. Nada mais muda. Continuar? [y/N]
cli-kwin-script-consent-remove = Remover o script KWin do Tessera e excluir { $path }? O Tessera deixará de gerenciar suas janelas no KDE Plasma Wayland. Continuar? [y/N]
cli-kwin-script-declined = Nada foi alterado.
cli-kwin-script-installed = Script KWin do Tessera instalado em { $path }.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] largura medida
       *[estimated] largura estimada
    } { $mm } mm): { $outcome ->
        [suggest] sugere { $layout }
        [off] sem sugestão, as sugestões de layout estão desativadas
        [remembered] sem sugestão, a configuração lembra um layout para este monitor
        [chosen] sem sugestão, um layout foi escolhido para este monitor
        [dismissed] sem sugestão, ela foi dispensada para este formato
        [fits] sem sugestão, o layout atual serve para este formato
       *[seen] sem sugestão, uma só é oferecida quando o monitor se conecta ou muda de formato
    }
cli-layout-suggest-applied = { $layout } aplicado a { $output }
cli-kwin-script-enabled = Instalada e ativa.
cli-kwin-script-removed = Script KWin do Tessera removido de { $path }.
cli-kwin-script-not-installed = O script KWin do Tessera não está instalado ({ $path }).
cli-kwin-script-status-current = O script KWin do Tessera está instalado e corresponde a esta compilação do Tessera ({ $path }).
cli-kwin-script-status-drifted = O script KWin do Tessera instalado difere da cópia desta compilação ({ $path }). Execute `tessera kwin-script install` para atualizá-lo.
cli-kwin-script-status-unreadable = Não foi possível ler o script KWin do Tessera instalado ({ $path }): { $detail }
error-app-kwin-script-needs-consent = Alterar o script KWin do Tessera requer seu consentimento e não há terminal disponível. Execute o comando novamente com --yes para concordar
error-app-kwin-script-failed = Não foi possível alterar o script KWin do Tessera

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = Integração com o GNOME
ui-section-integration-script = Integração com o KDE Plasma
ui-integration-gnome-title = Extensão do GNOME Shell
ui-integration-gnome-description = Permite que o Tessera liste, foque, mova e redimensione janelas no GNOME Wayland. Ela só é instalada quando você pede.
ui-integration-state-absent = Não instalada.
ui-integration-state-installed = Integração desativada.
ui-integration-state-outdated = Instalada, mas de outra versão do Tessera. Atualize-a para ter todas as funções, como as janelas que voltam ao seu monitor em outra porta.
ui-integration-state-unreadable = A integração instalada não pôde ser lida ({ $detail }).
ui-integration-state-connected = Instalada e ativa.
ui-integration-action-install = Instalar…
ui-integration-action-update = Atualizar…
ui-integration-action-remove = Remover…
ui-integration-consent-install = Instalar a extensão do Tessera para o GNOME Shell em { $path }? Ela permite ao Tessera listar, focar, mover e redimensionar suas janelas no GNOME Wayland. O Tessera a ativa na lista de extensões do GNOME (enabled-extensions). Com a organização ativada, suas janelas são organizadas assim que ela funcionar. Nada mais muda.
ui-integration-consent-remove = Desativar a extensão do Tessera e apagar { $path }? O Tessera deixará de organizar janelas no GNOME Wayland.
ui-integration-confirm-install = Instalar
ui-integration-confirm-remove = Remover
ui-integration-cancel = Cancelar
ui-integration-working = Aplicando a alteração…
ui-control-unavailable-mouse-resize = Este sistema não permite ajustar a divisão ao arrastar uma borda.
ui-control-unavailable-unreachable = O Tessera não alcança o gerenciador de janelas nesta sessão.
ui-mouse-native-tiling-title = Organização nativa do macOS
ui-mouse-native-tiling-warning = Desligue a organização de janelas do próprio macOS (Ajustes do Sistema → Mesa e Dock → Janelas: organizar ao arrastar até a borda, ⌥-arrastar e Stage Manager). Senão o sistema redimensiona a janela solta e o Tessera a devolve ao seu espaço.
ui-integration-result-installed = Instalada. Saia da sessão e entre de novo para ativar.
ui-integration-result-installed-unenabled = Instalada, mas o GNOME não a ativou ({ $detail }). Ative nas configurações de extensões do GNOME.
ui-integration-result-all-off = Instalada, mas todas as extensões estão desativadas no GNOME. Ative-as nas configurações de extensões do GNOME.
ui-integration-script-result-unenabled = Instalada, mas o KWin não a ativou ({ $detail }). Ative em Configurações do Sistema, na página Scripts do KWin.
ui-integration-result-removed = Removida. Saia da sessão e entre de novo para tirá-la do GNOME Shell em execução.
ui-integration-script-result-removed = Removida. O KWin não usa mais o script.
ui-integration-result-removed-warning = Removida, mas uma etapa da limpeza não terminou ({ $detail }). Confira as configurações de extensões do GNOME.
ui-integration-script-result-removed-warning = Removida, mas uma etapa da limpeza não terminou ({ $detail }). Confira a página Scripts do KWin em Configurações do Sistema.
ui-integration-error-data-directory = Não foi possível alterar a integração: a pasta de dados não foi encontrada ({ $detail }).
ui-integration-error-files = Não foi possível alterar os arquivos da integração ({ $detail }).
ui-integration-error-interrupted = A alteração foi interrompida antes de terminar. Confira o estado mostrado aqui.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = Organização ativa
ui-header-tiling-off = Organização desativada
ui-header-tiling-paused = Organização pausada
ui-header-window-lists-unreadable = Janelas ilegíveis
ui-header-window-lists-unreadable-hint = O Tessera tem acesso a Acessibilidade, mas não conseguiu ler as janelas de nenhum outro app, então nada é organizado. Remova o Tessera em Ajustes do Sistema > Privacidade e Segurança > Acessibilidade, reabra o Tessera e conceda o acesso de novo.
ui-header-window-lists-unreadable-hint-override = O Tessera tem acesso a Acessibilidade, mas não conseguiu ler as janelas de nenhum outro app, então nada é organizado. Remova o Tessera em Ajustes do Sistema > Privacidade e Segurança > Ignorar Proteção do Sistema e dos Apps, reabra o Tessera e conceda o acesso de novo.
ui-header-tiling-switch = Organizar janelas
ui-header-tiling-switch-permission = Organizar janelas: falta a permissão de Acessibilidade

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = Área
ui-areas-layout-in-use = Layout em uso
ui-areas-layout-in-use-for = Layout em uso em { $area }
ui-areas-layout-in-use-for-on = Layout em uso em { $area } no monitor { $monitor }
ui-areas-no-area = Nenhuma área informada
ui-areas-unsupported = Este sistema de janelas não consegue listar as janelas abertas, então nenhuma pode ser movida daqui.
ui-areas-search = Buscar aplicativo ou título
ui-areas-search-placeholder = Filtrar por aplicativo ou título
ui-areas-filter-for = Filtrar janelas de { $name }
ui-areas-select-hint = Selecione uma ou mais janelas
ui-areas-selected = { $count ->
        [one] { $count } janela selecionada
       *[other] { $count } janelas selecionadas
    }
ui-areas-selected-hidden = { $count ->
        [one] { $count } janela selecionada
       *[other] { $count } janelas selecionadas
    } · { $hidden } fora do filtro
ui-areas-move = Mover
ui-areas-create-rule = Criar regra…
ui-areas-group = { $name } · { $count ->
        [0] { $count } janelas
        [one] { $count } janela
       *[other] { $count } janelas
    }
ui-areas-empty-area = Nenhuma janela aqui
ui-areas-empty-search = Nenhuma janela corresponde ao filtro
ui-areas-empty-search-hint = Apague o filtro para ver todas.
ui-areas-heading = Janelas em { $name }
ui-areas-window-label = { $app }, { $title }, área { $area }
ui-areas-window-label-untitled = { $app }, área { $area }
ui-areas-organized = Organizada
ui-areas-floating = Flutuante
ui-areas-full-screen = Tela cheia
ui-areas-moved = { $moved ->
       *[1] { $app } movido para { $area }.
        [other] { $moved } janelas movidas para { $area }.
    }
ui-areas-moved-partial = { $moved ->
        [one] { $moved } janela movida para { $area }.
       *[other] { $moved } janelas movidas para { $area }.
    } { $failed ->
        [one] { $failed } não pôde ser movida e continua selecionada.
       *[other] { $failed } não puderam ser movidas e continuam selecionadas.
    }
ui-areas-move-failed = { $failed ->
        [one] A janela não pôde ser movida para { $area } e continua selecionada.
       *[other] { $failed } janelas não puderam ser movidas para { $area } e continuam selecionadas.
    }
ui-areas-move-reason = { $result } Motivo: { $reason }
ui-areas-undo = Desfazer
ui-areas-move-undone = Movimento desfeito.
ui-areas-count = { $count ->
        [0] { $count } janelas
        [one] { $count } janela
       *[other] { $count } janelas
    }
ui-areas-card-label = { $name }, { $tiled } organizadas, { $floating } flutuantes, layout { $layout }
ui-areas-card-tiled = { $count ->
        [0] { $count } janelas organizadas em { $layout }
        [one] { $count } janela organizada em { $layout }
       *[other] { $count } janelas organizadas em { $layout }
    }
ui-areas-card-floating = { $count ->
        [0] { $count } flutuantes
        [one] { $count } flutuante
       *[other] { $count } flutuantes
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = Você está aqui
ui-areas-move-to = Mover para…
ui-areas-move-to-for = Mover { $app } para
ui-areas-clear-selection = Limpar seleção
ui-areas-empty-hint = As janelas que abrirem aqui aparecem nesta lista.
ui-section-areas-on-move = Ao mover
ui-session-main-ratio-label = Tamanho da área principal
log-warning-operation-trace-start-failed = não foi possível iniciar o rastro da operação
log-warning-operation-trace-ndjson-write-failed = o rastro da operação não conseguiu gravar o arquivo NDJSON
log-warning-operation-trace-csv-write-failed = o rastro da operação não conseguiu gravar o arquivo CSV
log-warning-open-windows-snapshot-failed = as janelas abertas não puderam ser posicionadas: o instantâneo do backend não pôde ser lido
ui-macos-menu-edit = Editar
ui-macos-menu-undo = Desfazer
ui-macos-menu-redo = Refazer
ui-macos-menu-cut = Recortar
ui-macos-menu-copy = Copiar
ui-macos-menu-paste = Colar
ui-macos-menu-select-all = Selecionar tudo
ui-macos-menu-window = Janela
ui-macos-menu-close-window = Fechar janela
ui-macos-menu-minimize = Minimizar
ui-macos-menu-hide = Ocultar Tessera
ui-macos-menu-hide-others = Ocultar Outros
ui-macos-menu-show-all = Mostrar Tudo
ui-macos-fatal-title = O Tessera não pôde iniciar
ui-windows-fatal-title = O Tessera não pôde iniciar
log-error-app-panic = erro interno: o Tessera encontrou uma falha inesperada. Informe-a junto com esta linha

# Notification permission, macOS
error-notification-permission-denied = As notificações do Tessera estão desativadas nos Ajustes do Sistema.
error-notification-permission-pending = A permissão de notificações ainda não foi respondida.
error-notification-no-app-bundle = As notificações exigem o Tessera instalado como aplicativo.
ui-label-open-notification-settings = Ajustes de notificações
ui-button-open-notification-settings = Abrir Ajustes do Sistema
ui-label-open-autostart-settings = Itens de login
ui-button-open-autostart-settings = Permitir nos Itens de login…
ui-notification-access-title = Acesso a notificações
ui-notification-access-not-determined = Ainda não perguntado
ui-notification-access-denied = Negadas nos Ajustes do Sistema
ui-notification-access-alerts-off = Permitidas, mas os alertas estão desligados
hud-permission-revoked = Organização pausada: a permissão de Acessibilidade foi removida
hud-shortcut-needs-accessibility = O Tessera precisa de Acessibilidade: { $path }
hud-permission-granted = Organização retomada: permissão de Acessibilidade concedida
hud-focus-follows-mouse-on = Foco pelo ponteiro: ligado
hud-focus-follows-mouse-off = Foco pelo ponteiro: desligado
hud-tiling-off = Organização pausada
hud-tiling-on = Organização retomada
hud-new-windows-to-main-on = Novas janelas na área principal: ligado
hud-new-windows-to-main-off = Novas janelas na área principal: desligado
hud-presentation-mode-on = Modo de apresentação: ligado
hud-presentation-mode-off = Modo de apresentação: desligado
hud-rule-saved = Regra salva para { $app }
hud-rule-not-saved = Nenhuma regra salva: esta janela não tem nome de aplicativo
hud-monitor-outside-scope = Nada mudou: o monitor está fora do escopo da organização
hud-scratchpad-empty = Nenhuma janela definida como rascunho
hud-window-maximum = { $count ->
    [0] Quantidade máxima de janelas: sem limite
   *[other] Quantidade máxima de janelas: { $count }
}
hud-scratchpad-assigned = Janela de rascunho: { $app }
error-ui-freedesktop-tray-stopped = o serviço StatusNotifierItem foi encerrado
ui-macos-translocated-title = Mova o Tessera para a pasta Aplicativos
ui-macos-translocated-message = O Tessera está em execução a partir de uma imagem de disco ou de um local em quarentena, somente leitura e temporário. Feche-o, arraste o Tessera.app para a pasta Aplicativos, abra-o de lá e permita-o em Privacidade e Segurança > Acessibilidade.
ui-macos-translocated-message-override = O Tessera está em execução a partir de uma imagem de disco ou de um local em quarentena, somente leitura e temporário. Feche-o, arraste o Tessera.app para a pasta Aplicativos, abra-o de lá e permita-o em Privacidade e Segurança > Ignorar Proteção do Sistema e dos Apps.
ui-layouts-folder-label = Pasta de layouts
ui-layouts-folder-hint = Scripts de layout ficam nesta pasta e aparecem em “Adicionar layout”.
ui-label-about-license-named = Licença { $license }
ui-about-hidden-title = O que este sistema não oferece
ui-about-hidden-hint = O que este sistema não permite não aparece nas outras telas. O motivo fica aqui e em { $command }.
ui-about-hidden-none = Tudo o que o Tessera oferece funciona neste sistema.
ui-about-hidden-reason-generic = Este sistema não tem como fazer isso.
ui-about-hidden-area-rules = { $count ->
    [one] { $count } regra de área inativa
   *[other] { $count } regras de área inativas
}. Estão no arquivo de configuração e continuam salvas, mas este sistema não deixa abrir janelas numa área escolhida.
ui-about-area-rules-title = { $count ->
    [one] { $count } regra de área inativa
   *[other] { $count } regras de área inativas
}
ui-about-area-rules-body = Estão no arquivo de configuração e continuam salvas, mas este sistema não deixa abrir janelas numa área escolhida.
ui-about-warning-save-failed-title = Falha ao salvar
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = Áreas de trabalho (listar e mover)
ui-about-cap-click-pick = Escolher janela com um clique
ui-about-cap-mcp-bridge = Ponte para agentes de IA
ui-about-window-manager-macos = WindowServer (Acessibilidade)
ui-about-fold-report-note = sem títulos de janela nem caminhos
ui-about-fold-recovery-note = restaurar layouts, reiniciar ou sair
ui-about-fold-log-note = para investigar problemas
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = expandido
ui-about-fold-collapsed = recolhido
ui-about-license-summary = Software livre sob a Licença Pública Geral GNU, versão 3 ou posterior. Os componentes de terceiros mantêm suas próprias licenças, listadas após o texto da licença. O software é fornecido “como está”, sem garantia de qualquer tipo.
ui-section-about-help = Ajuda
ui-debug-no-warnings = Nenhum aviso
ui-debug-recovery-hint = Restaurar layouts volta o ciclo e os layouts das áreas ao que o arquivo de configuração define. Regras e outras preferências ficam como estão.
ui-button-reset-layouts = Restaurar layouts…
ui-unavailable-workspaces = Este sistema não deixa um aplicativo listar as áreas de trabalho.
ui-unavailable-workspaces-windows = O Windows não deixa um aplicativo listar as áreas de trabalho virtuais nem mover para elas janelas de outros aplicativos.
ui-unavailable-workspaces-macos = O macOS não tem API pública para listar ou controlar os Spaces.
ui-unavailable-follow-space-thrown-windows-macos = Esta janela de ajustes do macOS não oferece o acompanhamento automático até a área de destino.
ui-unavailable-usable-area = O sistema mantém as janelas abaixo da barra de menus.
ui-unavailable-builtin-display = Este computador não tem tela integrada.
ui-unavailable-workspace-switches = Esta sessão não informa a troca de área de trabalho.
ui-unavailable-window-pick = Este gerenciador de janelas não escolhe uma janela com um clique.
ui-unavailable-autostart-flatpak = A inicialização no login não pode ser configurada de dentro do sandbox do Flatpak.

ui-rules-test-label = Testar com uma janela aberta
ui-rules-test-none = Nenhuma janela aberta
ui-rules-verdict-float = Fica flutuante
ui-rules-verdict-tile = Entra no layout
ui-rules-verdict-area-open = Abre em { $area }
ui-rules-verdict-area-current = Abre na área em que você estiver
ui-rules-cause-rule = — exceção “{ $rule }”
ui-rules-cause-small = — janelas menores que { $size } { $unit } flutuam
ui-rules-cause-default = — padrão para as outras janelas
ui-rules-cause-area-rule = — regra de área #{ $position }: “{ $rule }”
ui-rules-cause-monitor-rule = — { $position }ª regra de monitor: “{ $rule }”
ui-rules-cause-area-none = — nenhuma regra de área
ui-rules-effect-tile = Organizar
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = Aplicativo { $app}; condição: { $condition}; ação: { $effect}
ui-rules-regex-tag = expressão regular
ui-rules-row-condition = · { $condition }
ui-rules-area-title = Abrir numa área
ui-rules-area-hint = A primeira regra que corresponde decide a área.
ui-rules-monitor-title = Abrir num monitor
ui-rules-monitor-hint = A primeira regra que corresponde decide o monitor.
ui-rules-order-moved = { $rule } agora é a regra de área { $position }.
ui-rules-order-moved-monitor = { $rule } agora é a regra de monitor { $position }.
ui-rules-move-earlier = Mover a regra { $rule } para antes
ui-rules-move-later = Mover a regra { $rule } para depois
ui-rules-already-first = Já é a primeira regra.
ui-rules-already-last = Já é a última regra.
ui-rules-only-rule = Esta é a única regra.
ui-rules-order-keys = Para mudar a ordem, arraste, use os botões ou, com o foco na regra, pressione { $modifier } e a seta para cima ou para baixo.
ui-rules-order-hint = Para mudar a ordem, arraste, use os botões ou, com o foco na regra, pressione { $alt }+{ $up } ou { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = Exceções ao padrão
ui-rules-exceptions-hint = Janelas que fazem o contrário do padrão abaixo.
ui-rules-exceptions-today = Hoje, a exceção é “{ $effect }”.
ui-rules-exceptions-description = Janelas que fazem o contrário do padrão abaixo. Hoje, a exceção é “{ $effect }”.
ui-rules-others-title = Para todas as outras janelas
ui-rules-default-flips = { $count ->
        [one] Com esta escolha, { $count } exceção passa a dizer “{ $effect }”.
       *[other] Com esta escolha, { $count } exceções passam a dizer “{ $effect }”.
    }
ui-rule-editor-when = Quando
ui-rule-editor-then = Então
ui-rule-editor-effect-area = Abrir na área
ui-rule-editor-effect-monitor = Abrir no monitor
ui-rule-editor-monitor-any = Qualquer monitor
ui-rule-editor-monitor-missing = Monitor salvo não está conectado: { $monitor }
ui-rule-editor-monitor-ambiguous = Vários monitores conectados correspondem a { $monitor }
ui-rule-editor-current-workspace = Área atual
ui-rules-badge-monitor = No monitor { $monitor }
ui-rules-effect-on-monitor = { $effect } no { $monitor }
ui-rules-verdict-monitor-open = Abre no { $monitor }
ui-rule-editor-effect-float-help = A janela fica fora do layout.
ui-rule-editor-effect-tile-help = A janela entra no layout, ao contrário das outras.
ui-rule-editor-needs-app = Diga a qual aplicativo a regra se aplica.
ui-rule-editor-app-help = A classe da janela. Escolher uma janela aberta preenche por você.
ui-rule-editor-app-placeholder = Ex.: Firefox
ui-rule-editor-needs-title = Digite o título de janela que a regra procura.
ui-rule-editor-regex-note = Escrita à mão no arquivo. O Tessera mostra e preserva a expressão. Aqui você muda só o que a regra faz.
ui-rules-saved = Regra salva. As janelas abertas ficaram como estavam.
ui-rules-saved-applied = { $count ->
    [0] Regra salva e aplicada a { $count } janelas abertas.
    [one] Regra salva e aplicada a { $count } janela aberta.
   *[other] Regra salva e aplicada a { $count } janelas abertas.
}
ui-rule-editor-save-failed = Não foi possível salvar a regra. O que você preencheu continua aqui. Tente de novo.
ui-rule-editor-save-failed-reason = Não foi possível salvar a regra. O que você preencheu continua aqui. Tente de novo. { $reason }
ui-rule-editor-condition = Condição

ui-layouts-used-in = Em uso em { $places }
ui-layouts-where-title = Onde usar
ui-layouts-all-areas = Todas as áreas
ui-layouts-all-areas-inline = todas as áreas
ui-layouts-all-monitors = Todos os monitores
ui-layouts-use-in = Usar em { $place }
ui-layouts-used-notice = { $layout } em uso em { $place }. A ordem do ciclo não mudou.
ui-layouts-sample-windows = Janelas de exemplo
ui-layouts-no-main-pane = Este layout não tem área principal: a quantidade e o tamanho dela não mudam nada aqui.
ui-layouts-main-pane-not-in-use = Use este layout para mudar a área principal dele.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } foi para a posição { $position } de { $count }.
ui-layouts-change-refused = A alteração não foi aplicada. { $reason }
ui-layouts-count-no-room-on = { $count } não cabem: as janelas em { $output } precisam de mais espaço.
ui-layouts-count-no-room = { $count } não cabem: as janelas precisam de mais espaço.
ui-layouts-add-title = Adicionar ao ciclo
ui-layouts-gallery-count = { $available } de { $total } layouts disponíveis para adicionar.
ui-layouts-gallery-count-custom = { $available } de { $total } layouts disponíveis para adicionar, além dos personalizados.
ui-layouts-add-layout = Adicionar layout…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = Arraste um layout para mudar a posição dele, ou pressione { $alt } + ↑ ou ↓ com o foco nele.
ui-layouts-reorder-hint-before-alt = Arraste um layout para mudar a posição dele, ou pressione{ " " }
ui-layouts-reorder-hint-before-down = { " " }ou{ " " }
ui-layouts-reorder-hint-after-down = { " " }com o foco nele.
ui-layouts-main-area = Área principal
ui-layouts-row-label = Posição { $position }: { $name }
ui-layouts-all-in-cycle = Todos os layouts já estão no ciclo
ui-macos-menu-about = Sobre o Tessera
ui-shortcuts-filter-clear = Limpar busca
ui-shortcuts-recording-prompt = Pressione a combinação…
ui-shortcuts-recording-started = Gravando. Pressione a combinação; Esc cancela.
ui-shortcut-cancel = Cancelar
ui-shortcut-cancel-for = Cancelar a gravação do atalho de { $action }
ui-nav-result-opened = “{ $label }” fica em { $section }.
ui-test-notification-shown = Aviso de exemplo mostrado na tela.
ui-test-notification-sent = Aviso de exemplo enviado às notificações do sistema.

# N-01b
ui-nav-section = Seção
ui-rules-area-empty-title = Nenhuma regra de área
ui-rules-area-empty-hint = Crie uma regra e marque “Abrir na área”.
ui-rules-exceptions-empty-title = Nenhuma exceção
ui-rules-exceptions-empty-hint = Comece por uma janela aberta: escolha o aplicativo e diga o que fazer com ele.
ui-areas-create-rule-for = Criar regra para { $app }
ui-areas-move-selected-to = Mover as janelas selecionadas para
ui-shortcuts-conflict-system-uses = O sistema já usa a combinação.
ui-shortcuts-group-label = Mostrar
ui-shortcut-more-for = Mais opções para { $action }
ui-shortcut-needs-modifier = Inclua { $ctrl }, { $alt } ou { $super } na combinação.
ui-shortcuts-bases-saved = Salvo. { $count ->
       [0] { $count } atalhos mudaram.
       [one] { $count } atalho mudou.
       *[other] { $count } atalhos mudaram.
    }
ui-about-warning-shortcut = Conflito de atalho: { $action }. { $owner } já usa a combinação.
ui-about-warning-save-failed = O último salvamento falhou. { $detail }
ui-form-label = { $label }:

error-app-rule-floating-whitelist = Esta regra não pode deixar janelas flutuantes enquanto esse for o padrão. Mude o padrão para organizar janelas e salve a regra.
error-app-rule-unsupported = Esta regra está incompleta ou seu efeito não está disponível nesta sessão. Nada foi alterado.
log-debug-hud-background-requested-before-map = fundo do aviso na tela solicitado antes do mapeamento da janela

ui-shortcut-row-spoken = { $action }, atalho { $combination }
ui-shortcuts-base-key-for = { $base }, tecla { $key }
ui-shortcuts-count = { $count ->
    [one] { $count } atalho
   *[other] { $count } atalhos
}
ui-layouts-removed = Layout removido: { $layout }.
ui-shortcuts-empty-announcement = Nenhum atalho encontrado. Tente outro nome ou outra tecla.

ui-rules-shadowed-warning = Uma regra anterior já corresponde a este aplicativo.
ui-layouts-family-main-stack = Principal e pilha
ui-layouts-family-grid-columns = Grade e colunas
ui-layouts-family-focus-full = Foco e tela cheia
ui-layouts-family-spiral-flow = Espiral e fluxo
ui-shortcut-swap = Trocar atalho
ui-preferences-mcp-undo-last-action = Desfazer última ação do agente
hud-zoom-on = Zoom na janela focada ativado
hud-zoom-off = Zoom na janela focada desativado
hud-profile-switched = Perfil: { $profile }
hud-profile-default = Perfil: padrão
ui-rule-editor-effect-open-in-main = Abrir na área principal
ui-rule-editor-effect-sticky = Fixar em todas as áreas
ui-rule-editor-effect-open-fullscreen = Abrir em tela cheia

ui-command-toggle-zoom-focused = Alternar zoom da janela em foco
ui-command-assign-scratchpad = Definir janela em foco como rascunho
ui-command-toggle-scratchpad = Mostrar ou ocultar janela de rascunho
ui-command-focus-left = Focar janela à esquerda
ui-command-focus-right = Focar janela à direita
ui-command-focus-up = Focar janela acima
ui-command-focus-down = Focar janela abaixo
ui-command-swap-left = Trocar janela em foco para a esquerda
ui-command-swap-right = Trocar janela em foco para a direita
ui-command-swap-up = Trocar janela em foco para cima
ui-command-swap-down = Trocar janela em foco para baixo
ui-command-focus-previous-window = Focar janela anterior
ui-command-select-previous-workspace = Alternar para a área de trabalho anterior
ui-command-toggle-presentation-mode = Alternar modo de apresentação
ui-command-equalize-splits = Equalizar divisões
ui-command-flip-bsp-split = Inverter divisão BSP
ui-command-focus-mru-back = Focar janela recente anterior
ui-command-focus-next-same-app = Focar próxima janela do mesmo app
ui-command-focus-prev-same-app = Focar janela anterior do mesmo app
ui-command-save-focused-window-rule = Salvar regra para a janela em foco
ui-label-smart-gaps = Espaçamento externo inteligente
ui-tooltip-smart-gaps = Recolher o espaçamento externo quando houver apenas uma janela organizada visível ou uma janela em zoom.
ui-smart-gaps-off = Desativado
ui-smart-gaps-single-tiled = Janela organizada única
ui-smart-gaps-single-or-zoomed = Janela única ou em zoom



ui-areas-monitor-topology = Topologia dos monitores
ui-areas-monitor-scope = Áreas de trabalho em { $monitor }
ui-areas-main-pane = Painel principal
ui-areas-sticky = Fixada
ui-areas-scratchpad = Scratchpad
ui-areas-zoomed = Em zoom
ui-mouse-drag-modifier = Modificador de arrasto
ui-mouse-shortcuts-link = Editar em Atalhos
ui-about-health-title = Saúde da sessão
ui-about-health-compositor = Compositor de janelas
ui-about-health-shortcuts = Atalhos globais
ui-about-health-reconciliation = Reconciliação
ui-about-health-autostart = Início automático
ui-about-health-ok = Saudável
ui-about-health-compositor-attention = Requer integração
ui-about-health-compositor-unavailable = Indisponível
ui-about-health-shortcuts-collision = Conflito de atalhos
ui-about-health-shortcuts-unregistered = Não registrado
ui-about-health-shortcuts-disconnected = Integração desconectada
ui-about-health-reconciliation-warn = Divergências detectadas
ui-about-health-reconciliation-unknown = Não verificado
ui-about-health-autostart-on = Ativado
ui-about-health-autostart-off = Desativado
ui-about-health-autostart-unavailable = Indisponível


ui-shell-tiling-paused = A organização de janelas está pausada.
ui-shell-tiling-resume = Retomar
ui-nav-search-showing-of = Mostrando { $shown } de { $total }
ui-permission-polling = Verificando automaticamente a cada segundo…
ui-permission-step-1 = 1. Clique em “Abrir Ajustes do Sistema” ou “Solicitar Acesso” abaixo.
ui-permission-step-2 = 2. Ative o Tessera em Privacidade e Segurança → Acessibilidade.
ui-permission-step-2-override = 2. Ative o Tessera em Privacidade e Segurança → Ignorar Proteção do Sistema e dos Apps.
ui-permission-step-3 = 3. Volte aqui — o Tessera detecta a permissão automaticamente.
ui-layouts-custom-fold-summary = Scripts personalizados: { $count }
ui-layouts-custom-status-valid = Válido
ui-layouts-custom-status-error = Erro
ui-layouts-cli-new = Novo
ui-layouts-cli-check = Verificar
ui-layouts-cli-watch = Observar
ui-layouts-cli-copy = Copiar comando
ui-layouts-cli-title = Estúdio JS
ui-layouts-cli-description = Crie, valide e observe scripts de layout pelo terminal.
ui-layouts-cli-copied = Comando copiado para a área de transferência.
ui-shortcuts-cheat-sheet = Guia rápido
ui-shortcuts-cheat-sheet-copy = Copiar Markdown
ui-shortcuts-cheat-sheet-copied = Atalhos copiados para a área de transferência.



ui-label-workspace-auto-back-and-forth = Alternância automática entre áreas de trabalho
ui-workspace-auto-back-and-forth-description = Selecionar novamente a área de trabalho atual alterna para a área de trabalho anterior.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = Este recurso requer o Tessera Pro. Ative uma chave de licença para usá-lo.
error-access-platform-unavailable = O Tessera Pro não está disponível nesta plataforma.
ui-pro-ended = O Tessera Pro não está mais ativo.
ui-custom-layout-not-restored = Layout personalizado não restaurado, o script não existe ou não pode ser lido: { $names }
ui-custom-layout-not-restored-without-pro = Layout personalizado não restaurado, ele requer o Tessera Pro: { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = Experimente { $layout } no { $output }
ui-layouts-suggestion-apply = Usar
ui-layouts-reason-portrait = O monitor está em pé.
ui-layouts-reason-ultrawide = O monitor é ultralargo.
ui-layouts-reason-super-ultrawide = O monitor é superultralargo.
ui-layouts-reason-large = O monitor é grande ({ $width } mm).
ui-layouts-reason-estimated = O monitor é grande (cerca de { $width } mm).
ui-layouts-suggestion-dismiss = Dispensar
ui-layouts-suggestions-switch = Sugerir um layout para cada monitor
ui-layouts-suggestions-switch-help = Quando um monitor é conectado ou muda de formato, oferece um layout adequado. Nada muda até você aplicá-lo.
ui-layouts-suggestion-class-portrait = Retrato
ui-layouts-suggestion-class-ultrawide = Ultralarga
ui-layouts-suggestion-class-super-ultrawide = Superultralarga
ui-layouts-suggestion-class-large = Grande
ui-layouts-width-measured = { $mm } mm de largura
ui-layouts-width-estimated = Cerca de { $mm } mm de largura (estimada)
ui-layouts-centered-max-width = Largura do layout Centralizado
ui-layouts-centered-max-width-help = Quanto da largura do monitor o layout Centralizado usa.
ui-layouts-adaptive-min-column = Largura mínima da coluna
ui-layouts-adaptive-min-column-help = A coluna mais estreita que o layout Colunas adaptáveis cria.
ui-unit-millimeters = mm
hud-layout-suggestion = Uma sugestão de layout para { $output } aguarda nas Preferências
error-layout-suggestion-none = Nenhuma sugestão de layout aguarda para este monitor.

ui-preferences-license-key-label = Já tem uma chave Pro?
ui-preferences-license-remove = Remover licença
error-profile-not-found = nenhum perfil chamado { $name } está definido na configuração
error-profile-invalid = um perfil não é válido e não foi usado
error-profile-overlay-key = O perfil { $name } define { $key }, que um perfil não pode mudar, então o perfil não foi usado.
error-profile-name-empty = O perfil não tem nome.
error-profile-name-long = name pode ter no máximo { $max } caracteres.
error-profile-name-character = name só pode ter a a z, 0 a 9 e “-”, não “{ $got }”.
error-profile-name-taken = Outro perfil antes deste tem o mesmo nome.
error-profile-range = { $key } precisa estar entre { $min } e { $max }, não { $got }.
error-profile-number = { $key } precisa ser um número inteiro a partir de 0, não { $got }.
error-profile-time = { $key } precisa ser um horário entre 00:00 e 23:59, não { $got }.
error-profile-day = days só pode ter mon, tue, wed, thu, fri, sat e sun, não { $got }.
error-profile-same-times = from e to precisam ser horários diferentes.
error-profile-no-condition = O perfil não tem nenhuma condição em “when”.
error-profile-empty = { $key } está vazio. Precisa de pelo menos um item.
error-profile-rule-twice = A regra { $rule } está em rules-enabled e em rules-disabled.
error-profile-malformed = O Tessera não consegue ler o valor de { $key }.
error-profile-unknown-field = O Tessera não conhece o campo { $key }.

ui-preferences-open-config-folder = Editar no arquivo de configuração


error-sync-off = a sincronização está desligada: escolha primeiro uma pasta de sincronização
error-sync-folder-invalid = a pasta de sincronização deve ser uma pasta existente indicada pelo caminho completo
error-sync-folder-inside-tessera = a pasta de sincronização não pode ficar dentro da pasta de configuração ou de estado do Tessera
error-sync-folder-unwritable = a pasta de sincronização não pode ser lida nem gravada
error-sync-symlink = a pasta de sincronização tem um link simbólico onde deveria haver um arquivo do snapshot; ele nunca é seguido
error-sync-file-too-large = um arquivo na pasta de sincronização é grande demais para ser lido, por isso aquele computador não é sincronizado
error-sync-session-invalid = um arquivo de sessão na pasta de sincronização não é uma sessão salva válida, por isso não foi usado
error-sync-snapshot-invalid = um computador na pasta de sincronização tem configurações que não podem ser lidas, por isso ele não é sincronizado
error-sync-file-unread = este arquivo ou esta pasta não pode ser lido, é grande demais ou não é texto, por isso não é sincronizado e os outros computadores mantêm a versão deles
error-sync-file-name-taken = outro arquivo aqui tem este nome com maiúsculas ou minúsculas diferentes, por isso este só existe nos outros computadores
error-sync-file-name-refused = o Windows não permite este nome de arquivo, por isso o arquivo só existe nos outros computadores até receber outro nome neles
error-sync-conflict-not-found = nenhum conflito está registrado para essa chave

ui-folder-chooser-title = Escolher pasta…
ui-folder-chooser-failed = Não foi possível escolher uma pasta de sincronização.


ui-window-sessions-save = Salvar
ui-window-sessions-restore = Restaurar
ui-window-sessions-launch-missing = Abrir aplicativos que faltam
ui-window-sessions-rename = Renomear
ui-window-sessions-delete = Excluir
ui-window-sessions-restored = Sessão restaurada: { $name }
error-session-not-found = não há sessão salva com o nome { $name }
error-session-exists = já existe uma sessão salva com o nome { $name }
error-session-corrupt = o arquivo de sessão { $path } não pode ser lido, por isso ficou como estava
error-session-version = o arquivo de sessão { $path } foi salvo por uma versão mais nova do Tessera
error-session-too-large = o arquivo de sessão { $path } é grande demais para ser lido
error-session-busy = outra sessão está sendo restaurada; aguarde o fim
error-session-selection = Escolha pelo menos uma janela.
error-session-name = o nome da sessão usa letras minúsculas, dígitos e hifens, com até 64 caracteres
error-session-write = o arquivo de sessão { $path } não pôde ser salvo; o arquivo anterior foi mantido
error-session-partial = a sessão { $name } foi restaurada só em parte

error-access-store-unavailable = A credencial do assento não pode ser lida nem salva neste computador.
ui-preferences-license-deactivate = Desativar este computador

ui-setting-on = ligado
ui-setting-off = desligado
ui-setting-changed = Alteração · { $label }: { $old } → { $value }
ui-setting-undone = Desfeito{ $page }: { $label } voltou para { $value }.
ui-setting-empty = Nada para desfazer. As Preferências estão como quando esta janela abriu.
ui-restore-page = Restaurar esta página…
ui-restore-confirm = Restaurar ({ $count })
ui-restore-standard = Tudo nesta página já está no padrão.
ui-restore-count = Ajustes fora do padrão: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = Só estes ajustes mudam:
ui-restore-rules = As suas regras não têm padrão e não entram na restauração.
ui-restore-done = { $page } — Valores padrão restaurados ({ $count }).
ui-setting-undo-in-area = Volte para “{ $area }” para desfazer esta mudança.
ui-setting-stale = Uma mudança posterior foi mantida.
ui-restore-unreadable = Confira os atalhos ilegíveis no arquivo de ajustes.
ui-setting-unbound = Sem atalho
ui-setting-cycle = Seu ciclo
ui-restore-safe = Nenhuma regra, layout próprio, sessão ou perfil será apagado.
ui-setting-cycle-removed = “{ $name }” saiu do ciclo.
ui-setting-cycle-added = “{ $name }” entrou no ciclo.
ui-setting-cycle-moved = “{ $name }” foi para a posição { $position } do ciclo.


ui-command-restore-window-positions = Parar de organizar e devolver as janelas
hud-windows-restored =
    Janelas devolvidas ao lugar
    O Tessera parou de organizar as janelas.
hud-windows-already =
    As janelas já estão no lugar
    O Tessera parou de organizar as janelas.
hud-windows-empty =
    Não há janela para devolver
    O Tessera parou de organizar as janelas.
hud-windows-unavailable =
    As janelas ainda não voltaram ao lugar
    O Tessera parou de organizar as janelas, mas não consegue lê-las agora. Tente de novo em instantes.
ui-arrange-again = Organizar de novo
hud-arrange-tray = Na bandeja, escolha “{ $entry }”.

ui-working-progress = { $name } — { $placed } de { $total } no lugar
ui-working-moving = Movendo { $app }
ui-working-opening = Abrindo { $app }
ui-working-checking = Verificando o que falta
ui-working-cancel = Cancelar
ui-working-done = Tudo no lugar.
ui-working-stopped = Cancelado. As janelas já movidas ficam onde estão.
ui-working-monitor = Monitor desligado. Usando o principal.
ui-working-closed = Está fechado e “Abrir aplicativos que faltam” está desativado.
ui-working-missing = O aplicativo não está instalado.
ui-working-timeout = Nenhuma janela apareceu a tempo.
ui-working-workspace = Área de trabalho indisponível.
ui-working-failed = Não foi possível abrir ou mover a janela.
ui-working-canceled = Cancelado antes de chegar a esta janela.
ui-working-moved-by-user = Você moveu esta janela, então ela fica onde você a deixou.
ui-working-retry = Tentar de novo
ui-working-license = Abrir uma sessão requer o Tessera Pro. Nenhuma janela mudou. Sua sessão continua salva.
ui-working-close = Fechar



ui-section-application-updates = Atualizações
ui-label-notify-new-version = Avisar quando houver versão nova
ui-help-notify-new-version = Uma vez por dia, o Tessera lê a lista pública de versões. Nenhum identificador é enviado; o servidor vê o seu endereço de internet, como em qualquer site.
ui-label-running-version = Versão { $version }
ui-button-check-new-version = Verificar agora
ui-new-version-never = Ainda não verificada.
ui-new-version-reading = Verificando…
ui-new-version-none = Você já tem a versão mais recente.
ui-new-version-failed = Não foi possível ler a lista de versões. Confira a conexão com a internet e tente de novo.
ui-new-version-available = Tessera { $version } está disponível
ui-new-version-card = Você usa a { $version }. A página de novidades abre no navegador.
ui-button-new-version-notes = Ver novidades
hud-new-version = Você usa a { $version }. O Tessera não baixa nem instala nada. Veja em Sobre e diagnóstico.
ui-unavailable-new-version-flatpak = O Flatpak do Tessera não tem acesso à rede, então não procura versões novas.

error-config-paused = Corrija o arquivo para mudar ajustes
error-window-stopped = O Tessera parou de organizar: perdeu contato com o sistema de janelas
ui-config-back = Configuração lida: a organização voltou. O Tessera leu o arquivo corrigido, sem reiniciar.
ui-config-off = Configuração lida. A organização continua desativada: o arquivo pede “tiling-enabled: false”.
ui-config-paused = Organização pausada
ui-config-line = O arquivo de configuração tem um erro na linha { $line }
ui-config-setting = O arquivo de configuração tem um valor inválido em { $setting }
ui-config-read = O Tessera não consegue ler o arquivo de configuração
ui-config-paused-detail = A organização está pausada.
ui-config-unchanged = O Tessera não alterou o arquivo.
ui-config-open = Abrir o arquivo
ui-config-preferences = Abrir as Preferências
ui-config-unmoved = Nenhuma janela foi movida. O Tessera não alterou o arquivo.
ui-config-tray = Organização pausada: erro na linha { $line }
ui-config-resumed = O Tessera voltou a organizar
ui-config-restarted = O Tessera reiniciou
ui-config-still = As janelas ficam onde estão.
ui-config-retry = O arquivo foi lido de novo e ainda tem um erro.
ui-config-retry-line = O arquivo foi lido de novo. O erro da linha { $line } continua.
ui-config-detail = O Tessera não entende esta linha: { $detail }
ui-config-lost = Sem contato com o sistema de janelas: a organização está parada. Reinicie o Tessera.
ui-config-no-contact = Sem contato
ui-config-state-paused = Pausada
ui-config-stopped = Organização parada
ui-config-tray-stopped = Organização parada: sem contato com o sistema de janelas
ui-config-login-read = Organização pausada: o Tessera não consegue ler a configuração
ui-config-login-setting = Organização pausada: valor inválido em { $setting }
ui-config-login-line = Organização pausada: erro na linha { $line } da configuração


hud-problem-sizes = Não foi possível guardar os tamanhos das janelas.
hud-problem-disk = O disco está cheio ou a pasta não aceita gravação.
hud-problem-keys = { $count ->
    [one] O sistema recusou um atalho.
   *[other] O sistema recusou { $count } atalhos.
    }
hud-problem-held = Outro programa pode já usar as mesmas teclas.
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera, aviso: { $text }
hud-spoken-error = Tessera, erro: { $text }
hud-notified-error = Erro: { $text }
hud-problem-settings = { $count ->
    [one] Um ajuste do arquivo não foi usado
   *[other] { $count } ajustes do arquivo não foram usados
    }
hud-problem-first = A primeira organização das janelas falhou.
hud-problem-start = { $count } avisos ao iniciar
hud-problem-held-count = { $count } avisos durante a apresentação
hud-problem-count = { $count } avisos
hud-problem-see = Veja em Sobre e diagnóstico.
ui-problem-view = Ver problemas
ui-problem-unknown = O Tessera não conhece “{ $setting }”.
ui-problem-unknown-title = Ajuste desconhecido no arquivo de configuração
ui-problem-value = O Tessera não consegue usar o valor de “{ $setting }”.
ui-problem-value-title = Valor inválido no arquivo de configuração
ui-problem-rest = { $text } Os outros ajustes valem.
ui-problem-retry = Tentar de novo
ui-problem-file = Ver no arquivo
ui-problem-arrange = Organizar de novo
ui-problem-log = Registro do Tessera
ui-problem-open = Abrir a pasta do log
ui-problem-register = Registrar de novo
ui-problem-reread = Já corrigi, ler de novo
ui-problem-saved = Tamanhos e layouts guardados.
ui-problem-failed = Ainda não foi possível guardar.
ui-problem-registered = Atalhos registrados.
ui-problem-read = Arquivo lido de novo, sem erros.
ui-problem-arranged = Janelas organizadas.
ui-problem-no-answer = Uma janela não respondeu a tempo. As janelas ficaram onde estavam.

ui-integration-action-enable = Ativar…
ui-integration-retry = Tentar de novo…
ui-integration-result-on = Instalada e ativa.
ui-integration-script-title = Script do KWin (KDE Plasma)
ui-integration-script-description = Permite que o Tessera liste, foque, mova e redimensione janelas no KDE Plasma Wayland. Ele só é instalado quando você pede.
ui-integration-script-missing = Falta a integração com o KDE Plasma
ui-integration-script-question-enable = Ativar a integração com o KDE Plasma?
ui-integration-script-question-install = Instalar a integração com o KDE Plasma?
ui-integration-script-question-remove = Remover a integração com o KDE Plasma?
ui-integration-script-question-update = Atualizar a integração com o KDE Plasma?
ui-integration-script-old = A integração com o KDE Plasma não corresponde a esta versão do Tessera
ui-integration-script-off = A integração com o KDE Plasma está desligada
ui-integration-script-waiting = Esperando a resposta do KWin.
ui-integration-script-consent-install = Instalar o script do Tessera para o KWin em { $path }? Ele permite ao Tessera listar, focar, mover e redimensionar suas janelas no KDE Plasma Wayland. O Tessera o ativa nas configurações do KWin (kwinrc). Com a organização ativada, suas janelas são organizadas logo em seguida. Nada mais muda.
ui-integration-shell-missing = Falta a integração com o GNOME
ui-integration-shell-question-enable = Ativar a integração com o GNOME?
ui-integration-shell-question-install = Instalar a integração com o GNOME?
ui-integration-shell-question-remove = Remover a integração com o GNOME?
ui-integration-shell-question-update = Atualizar a integração com o GNOME?
ui-integration-shell-old = A integração com o GNOME não corresponde a esta versão do Tessera
ui-integration-shell-off = A integração com o GNOME está desligada
ui-integration-shell-waiting = Esperando a resposta do GNOME Shell.
ui-integration-script-consent-remove = Desativar o script do Tessera para o KWin e apagar { $path }? O Tessera deixará de organizar janelas no KDE Plasma Wayland.
cli-kwin-script-enable-failed = O KWin não o ativou ({ $detail }). Ative em Configurações do Sistema, na página Scripts do KWin.
cli-kwin-script-cleanup-warning = Uma etapa de limpeza não pôde ser concluída ({ $detail }). Confira a página Scripts do KWin em Configurações do Sistema.
cli-gnome-ext-next-login = Saia da sessão e entre de novo para ativar.
ui-control-unavailable-integration = O Tessera ainda não alcança o gerenciador de janelas. Veja o que falta na página "Áreas e janelas".
ui-integration-paused = Organização pausada
cli-kwin-script-next-login = Saia da sessão e entre de novo para ativar.
ui-integration-missing-detail = Sem ela, o Tessera não consegue mover janelas nesta sessão.
ui-integration-old-detail = Com a versão instalada, o Tessera não consegue mover janelas nesta sessão.
ui-integration-off-detail = Enquanto ela estiver desligada, o Tessera não consegue mover janelas nesta sessão.
ui-integration-installing = Instalando a integração…
ui-integration-updating = Atualizando a integração…
ui-integration-enabling = Ativando a integração…
ui-integration-install-failed = Não foi possível instalar a integração
ui-integration-update-failed = Não foi possível atualizar a integração
ui-integration-enable-failed = Não foi possível ativar a integração
ui-integration-tray-install = Instalar a integração…
ui-integration-tray-update = Atualizar a integração…
ui-integration-tray-enable = Ativar a integração…
ui-integration-confirm-update = Atualizar
ui-integration-confirm-enable = Ativar

ui-command-show-shortcuts = Mostrar os atalhos na tela
ui-tray-shortcuts = Atalhos na tela
ui-panel-hold = Segure e aperte
ui-panel-toggle = abre e fecha
ui-panel-close = fecha
ui-panel-change = Mudar atalhos…
ui-panel-active = em uso
ui-panel-title = Atalhos
ui-panel-layouts = Disposições
ui-panel-windows = Janelas
ui-panel-monitors = Monitores
ui-panel-areas = Monitores e áreas
ui-panel-line-size = Área principal: menor · maior
ui-panel-line-count = Principais: mais · menos
ui-panel-line-focus = Focar: anterior · próxima
ui-panel-line-swap = Trocar: anterior · próxima
ui-panel-line-focus-main = Focar a principal
ui-panel-line-swap-main = Trocar com a principal
ui-panel-line-float = Flutuar ou organizar
ui-panel-line-tiling = Ligar ou pausar o Tessera
ui-panel-line-focus-side = Focar: anterior · próximo
ui-panel-line-focus-number = { $count ->
        [2] Focar o monitor { $first } ou { $last }
       *[other] Focar o monitor { $first } a { $last }
    }
ui-panel-line-move-side = Mover: anterior · próximo
ui-panel-line-move-number = { $count ->
        [2] Mover ao monitor { $first } ou { $last }
       *[other] Mover ao monitor { $first } a { $last }
    }
ui-panel-line-area-side = Mover à área ao lado
ui-panel-line-area-number = { $count ->
        [2] Mover à área { $first } ou { $last }
       *[other] Mover à área { $first } a { $last }
    }



ui-welcome-title = Bem-vindo ao Tessera
ui-welcome-intro = O Tessera organiza as janelas abertas para que nenhuma cubra a outra.
ui-welcome-before = Antes
ui-welcome-after = Depois: { $layout }
ui-welcome-five = Cinco atalhos para começar
ui-welcome-all = Todos os atalhos
ui-welcome-login = Abrir o Tessera ao entrar na sessão
ui-welcome-arrange = Organizar minhas janelas
ui-welcome-later = Agora não
ui-welcome-permission = Dar permissão…
ui-welcome-missing = Falta a permissão de Acessibilidade
ui-welcome-missing-detail = Sem ela, o Tessera não consegue mover janelas.
ui-welcome-missing-asked = Nos Ajustes do Sistema, ative o Tessera em Privacidade e Segurança → Acessibilidade.
ui-welcome-missing-asked-override = Nos Ajustes do Sistema, ative o Tessera em Privacidade e Segurança → Ignorar Proteção do Sistema e dos Apps.
ui-welcome-connecting = Aguardando resposta do gerenciador de janelas.
ui-welcome-wait = À espera da sua resposta
ui-welcome-granted = Nenhuma janela se moveu ainda. O Tessera espera a sua resposta.
hud-tiling-left-off = O Tessera está aberto, com a organização desativada
hud-first-arrangement = Suas janelas estão organizadas
ui-welcome-tray = Menu do Tessera na bandeja
ui-welcome-menu = Menu do Tessera na barra de menus
ui-welcome-tooltip = Tessera: à espera da sua resposta para organizar as janelas
ui-welcome-unavailable = O início automático não está disponível.
ui-welcome-installed = Integração instalada
ui-welcome-relogin = Saia da sessão e entre de novo para ativar. Depois, abra o Tessera para organizar as janelas.
ui-welcome-open = Abrir as boas-vindas
ui-swap-offer-title = Esta troca não cabe aqui
ui-swap-conflict-column = { $first } e { $second } não cabem na mesma coluna.
ui-swap-conflict-row = { $first } e { $second } não cabem na mesma linha.
ui-swap-conflict-one-column = As janelas de { $app } não cabem na mesma coluna.
ui-swap-conflict-one-row = As janelas de { $app } não cabem na mesma linha.
ui-swap-conflict-anonymous = Um aplicativo
ui-swap-conflict-single = { $app } não cabe no espaço atribuído.
ui-swap-conflict-unknown = Estas janelas não cabem juntas aqui.
ui-swap-offer-fits = Neste outro layout, cabem.
ui-swap-offer-outside = Este layout não está no seu ciclo.
ui-swap-offer-incomplete = O Tessera não conseguiu terminar de verificar os outros layouts.
ui-swap-offer-no-fit = { $count ->
    [one] Nenhum outro layout tem espaço para a janela.
   *[other] Nenhum outro layout tem espaço para as { $count } janelas.
    }
ui-swap-offer-apply = Usar este layout e trocar
ui-swap-offer-dismiss = Dispensar
ui-swap-offer-undo = Desfazer
ui-swap-offer-receipt = { $first } e { $second } trocaram de lugar.
ui-swap-offer-receipt-one = As janelas de { $app } trocaram de lugar.
ui-swap-offer-now = Agora
ui-swap-offer-suggested = Sugerido
ui-swap-offer-description-now = Layout atual: { $layout }.
ui-swap-offer-description-suggested = Layout sugerido: { $layout }.
ui-swap-offer-open-layouts = Abra Layouts para responder.

error-profile-time-missing = O horário não tem { $key }.
