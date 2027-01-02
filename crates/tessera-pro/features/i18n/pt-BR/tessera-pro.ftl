error-custom-layout-invalid-request = a solicitação do layout personalizado é inválida
error-custom-layout-protocol-version = o processo auxiliar do layout personalizado usa uma versão de protocolo incompatível
error-custom-layout-js-exception = o script do layout personalizado falhou
error-custom-layout-invalid-geometry = o layout personalizado retornou uma geometria de janela inválida
error-custom-layout-timeout = o layout personalizado excedeu o limite de tempo de execução
error-custom-layout-unsupported-operation = a operação do layout personalizado não é suportada
error-custom-layout-internal = o processo auxiliar do layout personalizado falhou
error-custom-layout-sandbox-unavailable = o isolamento de sistema operacional do layout personalizado não está disponível
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = não foi possível carregar o script de um layout personalizado
log-warning-custom-layout-too-large = o script do layout personalizado ultrapassa o limite de tamanho
log-warning-mcp-allowed-tool-unknown = a ferramenta MCP permitida configurada é desconhecida nesta compilação
# A moldura de uma janela não pode ser avaliada por um layout personalizado.
error-layout-window-frame-empty = a moldura da janela está vazia
# Um script estende um layout nativo que esta versão não conhece.
error-layout-unknown-extension = extensão de layout nativo desconhecida { $extension }
# Um script nomeia uma janela que esta solicitação não carrega.
error-layout-invalid-window-id = identificador de janela inválido { $id }
# Um script chama um comando que seu layout não expõe.
error-layout-missing-command = o layout { $layout } não expõe { $command }
# A thread de avaliação de layout falhou.
error-layout-worker-panicked = a thread de avaliação de layout falhou
ui-tab-agents = Agentes de IA
ui-header-desc-agents = Deixe o Claude, o Codex ou outro agente trabalhar com suas janelas. Você decide o que ele vê e muda.
ui-search-entry-agents = Agentes de IA (MCP)
ui-preferences-mcp-enabled-help = Só programas que você abre neste computador podem se conectar.
ui-search-synonym-mcp = agentes IA MCP assistente
ui-mcp-permission-title = Permissão
ui-mcp-connect-title = Conectar um agente
ui-mcp-command-copied = Texto copiado.
ui-button-mcp-copy = Copiar
ui-mcp-activity-title = O que os agentes fizeram
ui-mcp-activity-undo-title = Última mudança de layout
ui-mcp-connect-format-cli = Comando CLI
ui-mcp-connect-format-json = JSON mcpServers
ui-mcp-connect-format-label = Formato de conexão
# Pro page
ui-tab-activate = Ativar
ui-header-desc-pro = Sua chave de licença e os recursos que ela desbloqueia.
error-license-malformed = Esta chave de licença não está em um formato válido.
error-license-unknown-key-id = Esta chave de licença foi assinada com uma chave que esta versão não conhece. Atualize o Tessera e tente de novo.
error-license-bad-signature = Esta chave de licença tem uma assinatura inválida.
error-license-unsupported-version = Esta chave de licença usa um formato que esta versão não suporta. Atualize o Tessera e tente de novo.
error-license-id-not-allowed = Esta chave de licença não é mais aceita.
error-license-no-pro-entitlement = Esta chave de licença não inclui o Tessera Pro.
error-license-too-large = Esta chave de licença é longa demais.
error-license-file-unreadable = O arquivo de licença { $path } não pode ser lido ou não contém uma chave válida. Ele não foi alterado.
error-license-file-write = Não foi possível gravar o arquivo de licença { $path }.
error-license-removed-meanwhile = A licença foi removida deste computador durante a ativação, por isso a chave não foi gravada. Para usar o Pro, ative a chave novamente.
error-license-backup-exists = Não foi possível guardar à parte o arquivo de licença { $path } porque a cópia de segurança dele já existe. Tente de novo em instantes.
cli-license-status = Tessera Pro: { $status ->
        [licensed] ativo
       *[free] inativo
    } (arquivo de licença { $path })
cli-license-mismatch = Aviso: este comando lê { $path } e encontra o Tessera Pro { $status ->
        [licensed] ativo
       *[free] inativo
    }, ao contrário do Tessera em execução. Os dois podem usar pastas de estado diferentes.
# Pro page.
ui-pro-about-license-summary = Este programa é regido pelo Contrato de Licença de Usuário Final do Tessera. Seu núcleo é software livre sob a Licença Pública Geral GNU, versão 3 ou posterior. Os componentes de terceiros mantêm suas próprias licenças. O software é fornecido “no estado em que se encontra”, sem garantia de qualquer tipo.
ui-pro-heading = Tessera Pro
ui-pro-description = Licença individual. Pague uma vez, sem assinatura.
ui-pro-features-heading = O que o Pro libera
ui-pro-feature-custom-layouts = Scripts de layout personalizados
ui-pro-feature-mcp = Automação via MCP
ui-pro-feature-presets = Predefinições de layout salvas
ui-pro-feature-custom-layouts-detail = Escreva suas próprias regras para posicionar janelas.
ui-pro-feature-mcp-detail = Controle o Tessera com agentes e ferramentas compatíveis.
ui-pro-feature-presets-detail = Guarde combinações de layouts para usar de novo.
ui-pro-feature-context-profiles-detail = Alterne as configurações conforme o contexto de trabalho.
ui-pro-feature-sync-detail = Use os mesmos ajustes em todos os seus computadores, por uma pasta sua.
ui-pro-feature-window-sessions-detail = Salve o que está aberto e o lugar de cada janela, e abra tudo de novo depois.
ui-pro-license-heading = Sua licença
ui-pro-status-free = Gratuito: os recursos Pro estão bloqueados.
ui-pro-status-licensed = Licenciado para { $name }
ui-pro-status-licensed-generic = Licenciado
ui-pro-key-activate = Ativar
ui-pro-remove-confirm = Remover a licença deste computador
ui-pro-remove-effect = As páginas do Pro somem e os recursos delas param. Nada é apagado.
ui-pro-buy = Comprar o Pro
ui-pro-recover = Recuperar uma chave
cli-profile-list-empty = Nenhum perfil está definido na configuração.
cli-profile-status-active = Perfil ativo: { $name }
cli-profile-status-none = Nenhum perfil está ativo: vale a configuração base.
cli-profile-status-manual = Escolhido manualmente. Execute "tessera profile auto" para que as condições voltem a escolher.
cli-profile-status-automatic = Escolhido automaticamente pelas condições dos perfis.
cli-profile-used = O perfil { $name } fica em uso até você executar "tessera profile auto".
cli-profile-auto = As condições dos perfis voltam a escolher o perfil ativo.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = Perfis de contexto
ui-header-desc-profiles = Um perfil muda algumas configurações enquanto as condições dele valem. Quando deixam de valer, volta a configuração base.
ui-profiles-heading = Perfis
ui-profiles-order-hint = No automático, o primeiro em que tudo vale fica ativo. Os botões de mover mudam a ordem.
ui-profiles-use-now = Usar agora
ui-profiles-active = Perfil ativo: { $name }
ui-profiles-default = Nenhum perfil ativo: vale a configuração base.
ui-profiles-invalid = Ignorado, com erro no arquivo: { $reason }
ui-profiles-in-use = Em uso
ui-profiles-changes = Muda { $changes }
ui-profiles-set = { $name }: { $value }
ui-profiles-reason = { $reason ->
        [manual] Escolhido por você. Fica até você voltar ao automático.
        [matched] É o primeiro da lista em que tudo vale agora.
        [settling] Outro perfil entra quando as condições ficarem estáveis.
        [held] Outro perfil espera o aplicativo em foco se firmar.
       *[none] Nenhum perfil tem todas as condições atendidas.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] Os monitores conectados
        [time] O horário local
        [focused-app] O aplicativo em foco
       *[network] A rede
    } não pode ser lido aqui, então condições sobre isso não valem.
ui-pro-feature-context-profiles = Perfis de contexto
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = Sincronização: desligada
cli-sync-folder = Sincronização: ligada, pela pasta { $folder }
cli-sync-machine = Esta máquina: { $label } ({ $machine })
cli-sync-last-export = Última exportação: { $when }
cli-sync-last-import = Última importação: { $when }
cli-sync-never = nunca
cli-sync-ago = há { $seconds } s
cli-sync-machines = Máquinas vistas: { $machines }
cli-sync-waiting = Aguardando o cliente de sincronização: { $machines }
cli-sync-conflict = Conflito em { $key }: esta máquina tem { $local }, { $label } tem { $remote }
cli-sync-absent = (ausente)
cli-sync-last-error = Último erro: { $error }
ui-tab-sync = Sincronização
ui-header-desc-sync = Mantenha suas configurações iguais em todas as máquinas por meio de uma pasta compartilhada.
ui-sync-heading = Sincronizar entre computadores
ui-sync-description = Use os mesmos ajustes no macOS, no Windows e no Linux por uma pasta sua.
ui-sync-folder-unset = Nenhuma pasta escolhida
ui-sync-disable = Desligar
ui-sync-status-idle = Em dia
ui-sync-status-waiting-client = Aguardando o cliente de sincronização entregar: { $machines }
ui-sync-take-local = Manter o daqui
ui-sync-take-remote = Usar o de { $label }
ui-sync-restored = Estes arquivos ou pastas não existiam mais, por isso o Tessera trouxe de volta o que sincronizou por último.
ui-sync-conflict-notice = Nada se perdeu: até você escolher, cada computador fica com o seu valor. As outras mudanças dos dois já entraram.
ui-sync-privacy-note = A pasta guarda os ajustes em arquivos de texto, sem criptografia. Sessões salvas citam os aplicativos que você usa.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = Sessões de janelas
ui-header-desc-window-sessions = Salve os aplicativos abertos e onde está cada janela, e restaure tudo depois.
ui-window-sessions-heading = Salvar sessão atual
ui-window-sessions-name = Nome
ui-window-sessions-name-help = Letras minúsculas, números e hífen.
ui-window-sessions-launch-missing-help = Ao restaurar, abre os aplicativos instalados que não estão abertos.
ui-window-sessions-saved-heading = Sessões salvas
ui-window-sessions-empty = Nenhuma sessão salva
ui-window-sessions-misnamed = Arquivos fora da lista: { $files }. O nome de uma sessão só pode ter letras minúsculas de a a z, números e hífen, com no máximo 64 caracteres.
ui-window-sessions-delete-confirm = A sessão “{ $name }” será excluída. Os aplicativos e as janelas não mudam.
ui-window-sessions-entries = { $count ->
    [0] { $count } janelas
    [one] { $count } janela
   *[other] { $count } janelas
}
ui-window-sessions-saved-at = { $entries } · salva em { $date }
ui-window-sessions-report = Última restauração: { $name }
ui-window-sessions-outcome-placed = Posicionada
ui-window-sessions-outcome-already-placed = Já estava no lugar
ui-window-sessions-outcome-launched = Aberta e posicionada
ui-window-sessions-outcome-not-launchable = Não encontrada para abrir
ui-window-sessions-outcome-not-running = Não está aberta
ui-window-sessions-outcome-unmanaged = Não é uma janela de aplicativo; ignorada
ui-window-sessions-outcome-timed-out = Não apareceu a tempo
ui-window-sessions-outcome-output-missing = Monitor ausente; posicionada no monitor principal
ui-window-sessions-outcome-workspace-unsupported = Área de trabalho sem suporte neste sistema ou monitor
ui-window-sessions-outcome-failed = Não foi possível posicionar
ui-tray-restore-session = Restaurar sessão
cli-session-list-empty = Nenhuma sessão de janelas foi salva.
error-lease-pending = Esta chave de licença precisa de ativação online neste computador.
error-lease-too-large = A concessão do assento é longa demais.
error-lease-malformed = A concessão do assento não está em um formato válido. Ative a chave novamente.
error-lease-unknown-key-id = A concessão do assento foi assinada com uma chave que esta versão não conhece. Atualize o Tessera.
error-lease-bad-signature = A concessão do assento tem uma assinatura inválida. Ative a chave novamente.
error-lease-unsupported-version = A concessão do assento usa um formato que esta versão não suporta. Atualize o Tessera.
error-lease-seat-mismatch = A concessão do assento pertence a outro computador ou assento. Ative a chave novamente.
error-lease-lifetime-too-long = A concessão do assento dura mais do que o permitido. Ative a chave novamente.
error-lease-future-issued = A concessão do assento foi emitida no futuro. Verifique o relógio do sistema.
error-lease-expired = A concessão do assento expirou. Conecte-se à internet para que o Tessera possa renová-la.
error-lease-clock-rollback = O relógio do sistema está atrás do último horário confiável. Corrija o relógio. Se ele já estiver certo, conecte-se à internet para usar o Tessera Pro.
error-seat-damaged = O registro da instalação está danificado. Ative a chave novamente.
error-seat-confirm = Deseja ativar novamente mesmo que isso possa usar mais um dos seus 3 assentos?
ui-pro-install-yes = Sim
error-seat-store-locked = O armazenamento de credenciais do sistema está bloqueado. Desbloqueie-o e tente novamente.
error-seat-store-waiting = Aguardando o armazenamento de credenciais do sistema. Responda à solicitação de acesso, se houver.
error-seat-store-denied = Não foi possível acessar o armazenamento de credenciais do sistema. Confira as configurações de acesso e tente novamente.
error-seat-issuer-unreachable = Não foi possível acessar o serviço de ativação. Verifique a conexão com a internet e tente novamente.
error-seat-issuer-uncertain = O serviço de ativação não respondeu a tempo. Tente novamente: a mesma solicitação será retomada.
error-seat-issuer-unavailable = O serviço de ativação está indisponível. Tente novamente mais tarde.
error-seat-invalid-key = O serviço de ativação não reconhece esta chave de licença.
error-seat-update-required = Esta versão do Tessera não consegue mais renovar o assento. Atualize o Tessera.
error-seat-rate-limited = Solicitações de ativação demais. Tente novamente em alguns minutos.
error-seat-license-inactive = Esta licença não está mais ativa.
error-seat-exists = Este computador já ocupa um assento para esta chave, mas a credencial local está faltando. O assento é liberado quando a concessão termina; tente novamente depois, ou use a página de recuperação.
error-seat-limit-reached = Os 3 assentos desta licença estão em uso. Desative o Tessera em outro computador e tente novamente quando a concessão dele terminar, não antes de { $time }.
error-seat-cloned = Este assento foi copiado para outro computador e por isso foi suspenso. Ative a chave novamente neste computador.
error-seat-inactive = O assento deste computador foi liberado. Ative a chave novamente para usar o Tessera Pro aqui.
ui-pro-activation-note = A ativação é feita online e usa um dos 3 assentos da licença. O Tessera renova o assento a cada 7 dias e funciona offline.
ui-pro-license-waiting = Aguardando o armazenamento de credenciais do sistema ou o serviço de ativação. O sistema pode pedir que você desbloqueie o armazenamento. O Tessera continua organizando suas janelas.
ui-pro-lease-until = Concessão do assento válida até { $time }
ui-pro-deactivate-confirm = Liberar o assento deste computador
ui-pro-data-retained = Já usou o Pro neste computador? Suas sessões, perfis, layouts personalizados e predefinições continuam guardados e voltam quando você ativar.
ui-pro-remove-note = Remover a chave funciona offline e não libera o assento; desative primeiro para liberá-lo para outro computador.
cli-license-lease = Concessão do assento válida até { $time }

ui-mcp-tool-description-get-tiling-state = Layout atual, proporção e quantidade de janelas principais e estado da organização.
ui-mcp-tool-description-list-windows = Janelas gerenciadas e localização; títulos não são expostos.
ui-mcp-tool-description-list-workspaces = Áreas de trabalho conhecidas pelo backend.
ui-mcp-tool-description-list-outputs = Monitores conectados com IDs e geometria.
ui-mcp-tool-description-get-active-window = Janela em foco, se houver.
ui-mcp-tool-description-get-capabilities = O que o backend em execução pode observar e alterar.
ui-mcp-tool-description-get-reconciliation = Se os quadros observados correspondem às posições solicitadas.
ui-mcp-tool-description-select-layout = Seleciona um layout pela chave.
ui-mcp-tool-description-select-custom-layout = Seleciona um layout personalizado pela chave.
ui-mcp-tool-description-cycle-layout = Alterna para o próximo ou anterior layout configurado.
ui-mcp-tool-description-set-main-ratio = Define a proporção da área principal.
ui-mcp-tool-description-adjust-main-pane = Aumenta ou reduz a área principal pelo passo configurado.
ui-mcp-tool-description-focus-direction = Foca a janela vizinha em uma direção.
ui-mcp-tool-description-swap-direction = Troca a janela em foco pela vizinha em uma direção.
ui-mcp-tool-description-focus-main = Foca a área principal.
ui-mcp-tool-description-swap-main = Troca a janela em foco pela área principal, ou retorna.
ui-mcp-tool-description-swap-windows = Troca duas janelas pelos IDs. Duas janelas organizadas em monitores diferentes também trocam de monitor.
ui-mcp-tool-description-move-window-to-output = Move uma janela para outro monitor.
ui-mcp-tool-description-throw-focused-to-workspace = Move a janela em foco para uma área de trabalho.
ui-mcp-tool-description-set-tiling = Ativa ou desativa a organização de janelas.
ui-mcp-tool-description-focus-window = Foca uma janela pelo ID.
ui-mcp-tool-description-set-window-floating = Define o estado flutuante de uma janela.
ui-mcp-tool-description-set-window-sticky = Mostra uma janela em todas as áreas de trabalho.
ui-mcp-tool-description-move-window-to-workspace = Move uma janela para uma área de trabalho.
ui-mcp-tool-description-restore-last-arrangement = Restaura o arranjo anterior à última alteração do agente.
ui-mcp-tool-description-assign-scratchpad = Atribui a janela em foco à gaveta flutuante.
ui-mcp-tool-description-toggle-scratchpad = Mostra ou oculta a gaveta atribuída.
ui-mcp-tool-description-toggle-zoom-focused = Expande ou restaura a janela organizada em foco.
ui-mcp-tool-description-focus-previous-window = Foca a janela que estava em foco antes.
ui-mcp-tool-description-select-previous-workspace = Retorna à área de trabalho ativa anteriormente.
ui-mcp-tool-description-toggle-presentation-mode = Alterna modo apresentação: silencia a sobreposição na tela, oculta a gaveta e aplica espaços inteligentes.
ui-mcp-tool-description-list-presets = Lista os presets de layout salvos.
ui-mcp-tool-description-save-preset = Salva o arranjo atual como preset nomeado.
ui-mcp-tool-description-apply-preset = Aplica um preset salvo à área de trabalho ativa.
ui-mcp-tool-description-equalize-splits = Redefine as proporções de áreas e divisões para valores iguais.
ui-mcp-tool-description-flip-bsp-split = Inverte a orientação da divisão BSP em foco.
ui-mcp-tool-description-set-main-pane-count = Define a quantidade de janelas na área principal.
ui-mcp-tool-description-focus-same-app = Foca a próxima ou anterior janela do mesmo aplicativo.
ui-mcp-tool-description-save-focused-window-rule = Salva uma regra flutuante ou de organização para a janela em foco.
ui-mcp-tool-description-apply-batch = Aplica atomicamente até 8 comandos que alteram o estado.
ui-mcp-tool-description-session-rules = Regras de flutuação e de áreas de trabalho; os padrões de título de janela ficam ocultos.
ui-mcp-tool-description-config-current = As preferências em vigor.
ui-profiles-automatic = Escolher o perfil automaticamente
ui-sync-folder = Pasta
ui-sync-now = Sincronizar agora
ui-sync-conflicts = Mudou nos dois computadores
ui-pro-feature-window-sessions = Sessões de janelas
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
ui-sync-change = Trocar pasta…
ui-sync-start = A sincronização começa quando você escolhe uma pasta que o seu serviço de nuvem já copia, como Syncthing, iCloud Drive ou OneDrive.
ui-sync-saved = Gravou em { $date }
ui-sync-update-other = Atualize o Tessera nesse computador. Até lá, nada é trocado com ele e nada se perde.
ui-sync-retire = Não usa mais esse computador? Apague a pasta que começa com { $id } em { $path }.
ui-sync-newer = Usa uma versão mais nova do Tessera
ui-sync-received = Última mudança recebida há { $minutes } min
ui-sync-unreachable = O Tessera não encontra a pasta
ui-sync-missing-detail = Seus ajustes continuam valendo aqui. O que você mudar vai para a pasta quando ela voltar.
ui-sync-retry = Procurar de novo
ui-sync-out-of-reach = Fora de alcance
ui-sync-wait-folder = Esperando a pasta
ui-sync-update-here = Atualize o Tessera neste computador. Até lá, nada é trocado com o computador mais novo e nada se perde.
ui-sync-wait-update = Esperando a atualização dos outros computadores
ui-sync-computers = Computadores
ui-sync-alone = No outro computador, também com o Tessera Pro, escolha esta mesma pasta.
ui-sync-gap = Espaço entre janelas
ui-sync-layouts = Layouts e ciclo
ui-sync-cycle = Seu ciclo de layouts
ui-sync-this = Este computador · { $status }
ui-sync-choice = Falta a sua escolha em ajustes que mudaram nos dois
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = A combinação base 1 vira a tecla certa em cada sistema:
ui-sync-monitors-note = Quais são e o layout de cada um
ui-sync-edges-note = A deste computador e a de cada monitor
ui-sync-style-note = Cada sistema tem os seus
ui-sync-tiling-note = Ligar ou desligar aqui não muda os outros computadores
ui-sync-unknown = Layout desconhecido
ui-sync-unknown-id = Layout desconhecido ({ $id })
ui-sync-empty-cycle = Nenhum layout
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = Nenhum outro computador ainda
ui-sync-here = Aqui: { $value }
ui-sync-there = { $label }: { $value }
ui-sync-removed = Caracteres que não podem ser mostrados foram omitidos aqui. O valor salvo continua com eles.
ui-sync-shared = Vai para todos os computadores
ui-sync-rules = Regras de janelas
ui-sync-shortcuts = Atalhos
ui-sync-sessions = Sessões de janelas e perfis de contexto
ui-sync-local = Fica neste computador
ui-sync-monitors = Monitores
ui-sync-edges = Distância das bordas da tela
ui-sync-style = Visual das Preferências
ui-sync-tiling = Organizar janelas
ui-sync-paths = Caminhos de pastas e arquivos
ui-sync-permissions = Chave da licença e permissões dos agentes
ui-mcp-action-apply-batch = Juntar mudanças
ui-mcp-action-list-windows = Ver as janelas, sem títulos
ui-mcp-action-get-active-window = Ver a janela em foco
ui-mcp-action-focus-window = Focar uma janela
ui-mcp-action-focus-direction = Focar a janela ao lado
ui-mcp-action-focus-main = Focar a área principal
ui-mcp-action-focus-previous-window = Voltar à janela anterior
ui-mcp-action-focus-same-app = Focar outra janela do mesmo aplicativo
ui-mcp-action-swap-direction = Trocar com a janela ao lado
ui-mcp-action-swap-main = Trocar com a área principal
ui-mcp-action-swap-windows = Trocar duas janelas
ui-mcp-action-set-window-floating = Deixar flutuante ou organizada
ui-mcp-action-set-window-sticky = Fixar em todas as áreas
ui-mcp-action-toggle-zoom-focused = Ampliar a janela em foco
ui-mcp-action-assign-scratchpad = Guardar a janela na gaveta
ui-mcp-action-toggle-scratchpad = Mostrar ou ocultar a gaveta
ui-mcp-action-get-tiling-state = Ver o layout em uso
ui-mcp-action-list-presets = Ver as predefinições
ui-mcp-action-get-reconciliation = Conferir se as janelas estão no lugar
ui-mcp-action-select-layout = Escolher um layout
ui-mcp-action-select-custom-layout = Escolher um layout personalizado
ui-mcp-action-cycle-layout = Ir para o próximo layout
ui-mcp-action-apply-preset = Usar um arranjo salvo
ui-mcp-action-set-main-ratio = Definir o tamanho da área principal
ui-mcp-action-adjust-main-pane = Aumentar ou reduzir a área principal
ui-mcp-action-set-main-pane-count = Definir quantas janelas ficam na área principal
ui-mcp-action-equalize-splits = Igualar os tamanhos
ui-mcp-action-flip-bsp-split = Girar a divisão
ui-mcp-action-restore-last-arrangement = Desfazer a última mudança do agente
ui-mcp-action-list-workspaces = Ver as áreas de trabalho
ui-mcp-action-list-outputs = Ver os monitores
ui-mcp-action-move-window-to-output = Mover para outro monitor
ui-mcp-action-move-window-to-workspace = Mover uma janela para uma área
ui-mcp-action-throw-focused-to-workspace = Enviar a janela em foco para uma área
ui-mcp-action-select-previous-workspace = Voltar à área anterior
ui-mcp-action-session-rules = Ver as regras
ui-mcp-action-config-current = Ver as preferências
ui-mcp-action-get-capabilities = Ver o que este sistema permite
ui-mcp-action-save-focused-window-rule = Criar uma regra para a janela
ui-mcp-action-save-preset = Salvar o arranjo
ui-mcp-action-set-tiling = Ligar ou desligar a organização
ui-mcp-action-toggle-presentation-mode = Modo de apresentação
ui-mcp-subject-windows = Janelas
ui-mcp-subject-layouts = Layouts de janelas
ui-mcp-subject-places = Áreas de trabalho e monitores
ui-mcp-subject-settings = Ajustes do Tessera
ui-mcp-subject-monitors = Monitores
ui-mcp-level-none = Nada
ui-mcp-level-see = Ver
ui-mcp-level-change = Mudar
ui-mcp-tools-title = O que um agente pode fazer
ui-mcp-enabled-off = Desligado: nenhum agente alcança o Tessera.
ui-mcp-all-see = Um agente vê estes assuntos e não muda nada.
ui-mcp-all-see-off = Ao ligar, um agente vê estes assuntos e não muda nada.
ui-mcp-change-subject = Um agente vê e muda: { $subject }.
ui-mcp-change-off = Ao ligar, um agente vê e muda: { $subject }.
ui-mcp-see-subject = Um agente só vê: { $subject }.
ui-mcp-see-off = Ao ligar, um agente só vê: { $subject }.
ui-mcp-only-see = Só vê: { $subject }.
ui-mcp-no-subject = Sem acesso: { $subject }.
ui-mcp-exceptions = Com exceções: { $subject }.
ui-mcp-partial = Só uma parte: { $count } de { $total } ações.
ui-mcp-word-windows = janelas
ui-mcp-windows-none = Não vê suas janelas.
ui-mcp-windows-see = Vê quais estão abertas, sem os títulos.
ui-mcp-windows-change = Vê, foca, troca de lugar, amplia e guarda janelas.
ui-mcp-word-layouts = layouts de janelas
ui-mcp-layouts-none = Não vê o layout em uso.
ui-mcp-layouts-see = Vê o layout em uso e as predefinições.
ui-mcp-layouts-change = Vê e troca o layout, e muda os tamanhos.
ui-mcp-word-places = áreas de trabalho e monitores
ui-mcp-places-none = Não vê suas áreas nem seus monitores.
ui-mcp-places-see = Vê quais existem.
ui-mcp-places-change = Vê, e leva janelas de um lugar para outro.
ui-mcp-word-settings = ajustes
ui-mcp-settings-none = Não vê seus ajustes.
ui-mcp-settings-see = Vê suas regras e preferências.
ui-mcp-settings-change = Vê, cria regras e predefinições que ficam salvas, e pausa a organização.
ui-mcp-word-monitors = monitores
ui-mcp-monitors-none = Não vê seus monitores.
ui-mcp-monitors-change = Vê, e leva janelas de um para outro.
ui-mcp-keep-one = Mantenha uma permissão. Para bloquear todo o acesso, desligue a opção acima.
ui-mcp-batch-help = Até 8 mudanças permitidas. Layout personalizado e desfazer ficam de fora.
ui-mcp-unknown-title = Nomes que o Tessera não conhece
ui-mcp-no-access = Não dá acesso
ui-mcp-remove = Remover
ui-mcp-undo = Desfazer
ui-mcp-undone = Desfeita
ui-mcp-retry = Tentar de novo
ui-mcp-choose = Escolha o seu e copie um texto para ele.
ui-mcp-connect-button = Conectar um agente…
ui-mcp-which = Qual agente você usa?
ui-mcp-other = Outro agente
ui-mcp-terminal = Rode isto no terminal.
ui-mcp-open-claude = Abra uma nova sessão do Claude Code.
ui-mcp-open-codex = Abra uma nova sessão do Codex.
ui-mcp-file = No Claude, abra Configurações, Desenvolvedor, Editar configuração. Junte isto ao arquivo.
ui-mcp-open-desktop = Feche o Claude por completo e abra de novo.
ui-mcp-server = Cole isto na configuração de servidores MCP do agente.
ui-mcp-restart = Reinicie o agente.
ui-mcp-keep-others = Se já houver mcpServers, acrescente só a parte “tessera” e deixe as outras.
ui-mcp-path-refused = O Tessera está em uma pasta cujo caminho tem um destes sinais: $ ` % “ ” „. Os terminais do Windows mudam esses sinais, por isso não há comando para copiar. Mova o Tessera para uma pasta sem esses sinais.
ui-mcp-check = Para conferir a conexão, rode
ui-mcp-active = Ativo

ui-mcp-none-connected = Nenhum agente conectado
ui-mcp-connected = Conexão: { $names }
ui-mcp-away = { $name } está sem conexão. Último contato { $time }. Volta quando usado.
ui-mcp-reported = Cada agente informa o próprio nome.
ui-mcp-another = Conectar outro…
ui-mcp-unnamed = Agente sem nome
ui-mcp-now = agora
ui-mcp-minutes = { $count ->
    [one] há { $count } minuto
   *[other] há { $count } minutos
    }
ui-mcp-wait = Esperando a conexão. Ela aparece aqui sozinha.
ui-mcp-arrived = { $name } se conectou. Já pode fechar esta janela.

ui-mcp-recent = { $count ->
    [one] { $count } ação recente
   *[other] { $count } ações recentes
    }
ui-mcp-see-all = Ver todas…
ui-mcp-done = Feito
ui-mcp-no-change = Já estava assim
ui-mcp-refused = Recusado
ui-mcp-unconfirmed = Sem confirmação
ui-mcp-history = Atividade dos agentes
ui-mcp-history-note = As últimas 50 ações desde que o Tessera abriu. Títulos de janelas não são guardados.
ui-mcp-kept = Suas alterações posteriores são mantidas.
ui-mcp-refused-count = { $count ->
    [one] { $count } recusada
   *[other] { $count } recusadas
}

ui-working-open = Abrir
ui-working-set = Definir atalho
ui-working-change = Alterar
ui-working-remove = Remover
ui-working-choose = Salvar o que está aberto agora…
ui-working-windows = Janelas abertas
ui-working-windows-help = Escolha quais janelas entram na sessão.
ui-working-none = Não há janela aberta para salvar.
ui-working-set-for = Definir atalho de { $name }
ui-working-change-for = Alterar o atalho de { $name }
ui-working-remove-for = Remover o atalho de { $name }
ui-working-pick = Escolha uma janela
ui-working-one = Salvar 1 janela
ui-working-save = Salvar { $count } janelas
ui-working-replace = Salvar troca as janelas desta sessão e mantém o atalho.
ui-working-space = As sessões usam a área de trabalho atual neste sistema.
ui-working-refused = O sistema recusou este atalho.



ui-pe-new = Novo perfil…
ui-pe-edit = Editar perfil
ui-pe-fix = Corrigir…
ui-pe-up = Mover para cima
ui-pe-down = Mover para baixo
ui-pe-file = Ver no arquivo de configuração
ui-pe-empty = Nenhum perfil ainda. Comece com os monitores, layouts e espaçamento de agora.
ui-pe-name = Nome
ui-pe-slug = No arquivo · { $value }
ui-pe-when = Quando tudo isto for verdade
ui-pe-connected = Monitor { $value } conectado
ui-pe-missing = Monitor { $value } desconectado
ui-pe-monitors = Monitores conectados
ui-pe-net = Rede
ui-pe-network = Rede · { $value }
ui-pe-mac = O macOS oculta o nome do Wi-Fi. Vale qualquer rede desta interface.
ui-pe-windows = O Tessera não lê a rede no Windows.
ui-pe-offline = Nenhuma rede disponível
ui-pe-app = Aplicativo em foco
ui-pe-time = Horário
ui-pe-from = Início (hh:mm)
ui-pe-to = Fim (hh:mm)
ui-pe-mon = Seg
ui-pe-tue = Ter
ui-pe-wed = Qua
ui-pe-thu = Qui
ui-pe-fri = Sex
ui-pe-sat = Sáb
ui-pe-sun = Dom
ui-pe-changes = O que muda
ui-pe-layout = Layout em { $value }
ui-pe-gap = Espaço entre janelas (px)
ui-pe-pad = Margem da tela (px)
ui-pe-kept = Escrito à mão no arquivo
ui-pe-unknown = O Tessera não conhece estes campos. Ao salvar, eles viram comentários no arquivo:
ui-pe-preview = O que vai para o arquivo
ui-pe-save = Salvar perfil
ui-pe-delete = Apagar perfil
ui-pe-confirm = Apagar “{ $value }”?
ui-pe-warning = Isto também apaga os ajustes manuais.
ui-pe-failed = Nada mudou. { $value }
ui-pe-now = Vale agora
ui-pe-true = As condições valem agora
ui-pe-false = Não vale agora
ui-pe-manual = Escolhido por você, mas as condições não valem agora
ui-pe-first = As condições valem, mas “{ $value }” vem antes.
ui-pe-because = { $verdict }: { $reasons }.
ui-pe-and = { $first } e { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } está conectado
       *[other] { $names } estão conectados
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } não está conectado
       *[other] { $names } não estão conectados
    }
ui-pe-none-connected = nenhum destes está conectado: { $names }
ui-pe-at-least = monitores conectados: { $count }, no mínimo { $limit }
ui-pe-at-most = monitores conectados: { $count }, no máximo { $limit }
ui-pe-in-time = { $now } está em { $range }
ui-pe-out-of-time = { $now } está fora de { $range }
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = todos os dias
ui-pe-weekdays = de seg a sex
ui-pe-in-focus = { $name } em foco
ui-pe-not-in-focus = { $name } não está em foco
ui-pe-on-network = rede { $name }
ui-pe-other-network = a rede não é { $name }
ui-pe-on-interface = rede por { $name }
ui-pe-other-interface = a rede não passa por { $name }
ui-pe-no-network = sem rede
ui-pe-name-hidden = o macOS não informa o nome da rede Wi-Fi ({ $name })
ui-pe-name-unread = o Tessera não consegue ler o nome do Wi-Fi neste sistema ({ $name })
ui-pe-unread = { $fact } ({ $reason })
ui-pe-known = Conhecido
ui-pe-pending = Ainda não observado
ui-pe-permission = Falta permissão
ui-pe-service = Serviço indisponível
ui-pe-unsupported = Indisponível neste sistema
ui-pe-need-name = Dê um nome ao perfil.
ui-pe-long = Use até 64 caracteres.
ui-pe-duplicate = Este nome já está em uso.
ui-pe-bad-time = Escolha horários diferentes de início e fim.
ui-pe-need-day = Marque pelo menos um dia.
ui-pe-need-when = Marque pelo menos uma condição.
ui-pe-need-set = Marque pelo menos uma mudança.
ui-pe-bad-px = Use de 0 a 100 px.
ui-pe-invalid = Confira os campos manuais.

ui-pe-range-overnight = das { $from } às { $to } do dia seguinte, com início em { $days }

ui-pe-in-range = o horário está em { $range }

ui-pe-out-of-range = o horário está fora de { $range }
