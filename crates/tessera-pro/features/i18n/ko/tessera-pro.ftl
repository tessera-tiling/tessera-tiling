error-custom-layout-invalid-request = 사용자 지정 레이아웃 요청이 올바르지 않음
error-custom-layout-protocol-version = 사용자 지정 레이아웃 워커가 호환되지 않는 프로토콜 버전을 사용함
error-custom-layout-js-exception = 사용자 지정 레이아웃 스크립트가 실패함
error-custom-layout-invalid-geometry = 사용자 지정 레이아웃이 올바르지 않은 창 지오메트리를 반환함
error-custom-layout-timeout = 사용자 지정 레이아웃이 실행 시간 제한을 초과함
error-custom-layout-unsupported-operation = 사용자 지정 레이아웃 작업을 지원하지 않음
error-custom-layout-internal = 사용자 지정 레이아웃 워커가 실패함
error-custom-layout-sandbox-unavailable = 사용자 지정 레이아웃 운영체제 샌드박스를 사용할 수 없음
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = 사용자 지정 레이아웃 스크립트를 불러올 수 없습니다
log-warning-custom-layout-too-large = 사용자 지정 레이아웃 스크립트가 크기 제한을 초과했습니다
log-warning-mcp-allowed-tool-unknown = 구성된 허용 MCP 도구는 이 빌드에서 지원되지 않습니다
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = 창 프레임이 비어 있음
# A script extends a native layout this build does not know.
error-layout-unknown-extension = 알 수 없는 네이티브 레이아웃 확장 { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = 잘못된 창 ID { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = 레이아웃 { $layout }에서 { $command }을(를) 제공하지 않음
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = 레이아웃 평가 스레드가 패닉 상태가 됨
ui-tab-agents = AI 에이전트
ui-header-desc-agents = Claude, Codex 등의 에이전트가 창을 다룰 수 있습니다. 에이전트가 보고 변경할 항목을 직접 정하세요.
ui-search-entry-agents = AI 에이전트 (MCP)
ui-preferences-mcp-enabled-help = 이 컴퓨터에서 직접 여는 프로그램만 연결할 수 있습니다.
ui-search-synonym-mcp = AI 에이전트 MCP 어시스턴트
ui-mcp-permission-title = 권한
ui-mcp-connect-title = 에이전트 연결
ui-mcp-command-copied = 텍스트를 복사했습니다.
ui-button-mcp-copy = 복사
ui-mcp-activity-title = 에이전트 작업
ui-mcp-activity-undo-title = 마지막 레이아웃 변경
ui-mcp-connect-format-cli = CLI 명령
ui-mcp-connect-format-json = mcpServers JSON 형식
ui-mcp-connect-format-label = 연결 형식
# Pro page
ui-tab-activate = 활성화
ui-header-desc-pro = 라이선스 키와 그 키로 잠금 해제되는 기능입니다.
error-license-malformed = 이 라이선스 키의 형식이 올바르지 않습니다.
error-license-unknown-key-id = 이 라이선스 키는 이 버전이 모르는 키로 서명되었습니다. Tessera를 업데이트한 뒤 다시 시도하세요.
error-license-bad-signature = 이 라이선스 키의 서명이 유효하지 않습니다.
error-license-unsupported-version = 이 라이선스 키는 이 버전이 지원하지 않는 형식을 사용합니다. Tessera를 업데이트한 뒤 다시 시도하세요.
error-license-id-not-allowed = 이 라이선스 키는 더 이상 허용되지 않습니다.
error-license-no-pro-entitlement = 이 라이선스 키에는 Tessera Pro가 포함되어 있지 않습니다.
error-license-too-large = 이 라이선스 키가 너무 깁니다.
error-license-file-unreadable = 라이선스 파일 { $path }을(를) 읽을 수 없거나 유효한 키가 없습니다. 파일은 변경되지 않았습니다.
error-license-file-write = 라이선스 파일 { $path }을(를) 쓸 수 없습니다.
error-license-removed-meanwhile = 활성화하는 동안 이 컴퓨터에서 라이선스가 제거되어 키를 저장하지 않았습니다. Pro를 사용하려면 키를 다시 활성화하세요.
error-license-backup-exists = 라이선스 파일 { $path }의 백업이 이미 있어 따로 옮겨 둘 수 없습니다. 잠시 후 다시 시도하세요.
cli-license-status = Tessera Pro: { $status ->
        [licensed] 활성
       *[free] 비활성
    } (라이선스 파일 { $path })
cli-license-mismatch = 경고: 이 명령은 { $path }을(를) 읽었고 Tessera Pro가 { $status ->
        [licensed] 활성
       *[free] 비활성
    } 상태입니다. 실행 중인 Tessera와 다릅니다. 두 프로세스가 서로 다른 상태 폴더를 사용할 수 있습니다.
# Pro page.
ui-pro-about-license-summary = 이 프로그램에는 Tessera 최종 사용자 사용권 계약이 적용됩니다. 핵심 부분은 GNU 일반 공중 사용 허가서 버전 3 이상을 따르는 자유 소프트웨어입니다. 타사 구성 요소에는 각각의 라이선스가 유지됩니다. 이 소프트웨어는 어떠한 보증도 없이 “있는 그대로” 제공됩니다.
ui-pro-heading = Tessera Pro
ui-pro-description = 개인 라이선스. 한 번 결제하면 구독은 없습니다.
ui-pro-features-heading = Pro가 여는 기능
ui-pro-feature-custom-layouts = 사용자 지정 JavaScript 레이아웃
ui-pro-feature-mcp = AI 에이전트용 MCP 서버
ui-pro-feature-presets = 이름이 있는 레이아웃 프리셋
ui-pro-feature-custom-layouts-detail = 창을 배치하는 규칙을 직접 작성합니다.
ui-pro-feature-mcp-detail = 호환되는 에이전트와 도구로 Tessera를 제어합니다.
ui-pro-feature-presets-detail = 레이아웃 조합을 저장해 다시 사용합니다.
ui-pro-feature-context-profiles-detail = 작업 상황에 맞게 설정을 전환합니다.
ui-pro-feature-sync-detail = 내 폴더를 통해 모든 컴퓨터에서 같은 설정을 사용합니다.
ui-pro-feature-window-sessions-detail = 열려 있는 항목과 각 창의 위치를 저장해 두었다가 나중에 모두 다시 엽니다.
ui-pro-license-heading = 라이선스
ui-pro-status-free = 무료: Pro 기능이 잠겨 있습니다.
ui-pro-status-licensed = { $name }에게 라이선스됨
ui-pro-status-licensed-generic = 라이선스됨
ui-pro-key-activate = 활성화
ui-pro-remove-confirm = 이 컴퓨터에서 라이선스 제거
ui-pro-remove-effect = Pro 페이지가 사라지고 해당 기능이 중지됩니다. 삭제되는 데이터는 없습니다.
ui-pro-buy = Pro 구매
ui-pro-recover = 키 복구
cli-profile-list-empty = 구성에 정의된 프로필이 없습니다.
cli-profile-status-active = 활성 프로필: { $name }
cli-profile-status-none = 활성 프로필이 없습니다. 기본 구성이 적용됩니다.
cli-profile-status-manual = 직접 선택했습니다. 조건이 다시 선택하게 하려면 "tessera profile auto"를 실행하세요.
cli-profile-status-automatic = 프로필 조건에 따라 자동으로 선택했습니다.
cli-profile-used = "tessera profile auto"를 실행할 때까지 프로필 { $name }을(를) 사용합니다.
cli-profile-auto = 프로필 조건이 다시 활성 프로필을 선택합니다.
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = 프로필
ui-header-desc-profiles = 프로필은 조건이 맞는 동안 일부 설정을 바꿉니다. 조건이 맞지 않게 되면 기본 설정으로 돌아갑니다.
ui-profiles-heading = 상황 프로필
ui-profiles-order-hint = 자동에서는 모든 조건이 맞는 첫 번째 프로필이 활성화됩니다. 이동 버튼으로 순서를 바꿉니다.
ui-profiles-use-now = 지금 사용
ui-profiles-active = 활성 프로필: { $name }
ui-profiles-default = 활성 프로필이 없습니다: 기본 설정이 적용됩니다.
ui-profiles-invalid = 유효하지 않음: { $reason }
ui-profiles-in-use = 사용 중
ui-profiles-changes = { $changes } 변경
ui-profiles-set = { $name }: { $value }
ui-profiles-reason = { $reason ->
        [manual] 직접 선택했습니다. 자동으로 되돌릴 때까지 유지됩니다.
        [matched] 현재 모든 조건이 맞는 목록의 첫 번째 프로필입니다.
        [settling] 조건이 안정되면 다른 프로필이 적용됩니다.
        [held] 다른 프로필이 포커스된 앱이 안정되기를 기다립니다.
       *[none] 모든 조건을 만족하는 프로필이 없습니다.
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] 연결된 모니터
        [time] 현지 시간
        [focused-app] 포커스된 앱
       *[network] 네트워크
    } 을(를) 여기서 읽을 수 없어 이에 대한 조건은 맞지 않습니다.
ui-pro-feature-context-profiles = 상황 프로필
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = 동기화: 꺼짐
cli-sync-folder = 동기화: 켜짐, { $folder } 사용
cli-sync-machine = 이 컴퓨터: { $label } ({ $machine })
cli-sync-last-export = 마지막 내보내기: { $when }
cli-sync-last-import = 마지막 가져오기: { $when }
cli-sync-never = 없음
cli-sync-ago = { $seconds }초 전
cli-sync-machines = 확인된 컴퓨터: { $machines }
cli-sync-waiting = 동기화 클라이언트를 기다리는 중: { $machines }
cli-sync-conflict = { $key } 충돌: 이 컴퓨터는 { $local }, { $label }은(는) { $remote }
cli-sync-absent = (없음)
cli-sync-last-error = 마지막 오류: { $error }
ui-tab-sync = 동기화
ui-header-desc-sync = 공유 폴더를 통해 모든 컴퓨터의 설정을 똑같이 유지합니다.
ui-sync-heading = 컴퓨터 간 동기화
ui-sync-description = 내 폴더를 통해 macOS, Windows, Linux에서 같은 설정을 사용합니다.
ui-sync-folder-unset = 선택한 폴더 없음
ui-sync-disable = 끄기
ui-sync-status-idle = 최신 상태
ui-sync-status-waiting-client = 동기화 클라이언트의 전달을 기다리는 중: { $machines }
ui-sync-take-local = 이 값 유지
ui-sync-take-remote = { $label }의 값 사용
ui-sync-restored = 다음 파일이나 폴더가 없어져서 Tessera가 마지막으로 동기화한 내용을 되돌렸습니다.
ui-sync-conflict-notice = 사라진 변경 사항은 없습니다. 선택할 때까지 각 컴퓨터는 자체 값을 유지합니다. 두 컴퓨터의 나머지 변경 사항은 이미 적용되었습니다.
ui-sync-privacy-note = 폴더에는 설정이 암호화되지 않은 텍스트 파일로 저장됩니다. 저장된 세션에는 사용하는 애플리케이션 이름이 들어 있습니다.
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = 창 세션
ui-header-desc-window-sessions = 열려 있는 앱과 각 창의 위치를 저장해 두었다가 나중에 복원합니다.
ui-window-sessions-heading = 현재 세션 저장
ui-window-sessions-name = 이름
ui-window-sessions-name-help = 소문자, 숫자, 하이픈.
ui-window-sessions-launch-missing-help = 복원할 때 설치되어 있지만 실행 중이 아닌 앱을 실행합니다.
ui-window-sessions-saved-heading = 저장한 세션
ui-window-sessions-empty = 저장한 세션 없음
ui-window-sessions-misnamed = 목록에 없는 파일: { $files }. 세션 이름에는 소문자 a~z, 숫자, 하이픈만 사용할 수 있으며 최대 64자입니다.
ui-window-sessions-delete-confirm = 세션 “{ $name }”을(를) 삭제합니다. 앱과 창은 바뀌지 않습니다.
ui-window-sessions-entries = 창 { $count }개
ui-window-sessions-saved-at = { $entries } · { $date }에 저장됨
ui-window-sessions-report = 마지막 복원: { $name }
ui-window-sessions-outcome-placed = 배치됨
ui-window-sessions-outcome-already-placed = 이미 제자리에 있음
ui-window-sessions-outcome-launched = 실행 후 배치됨
ui-window-sessions-outcome-not-launchable = 실행할 앱을 찾지 못함
ui-window-sessions-outcome-not-running = 실행 중이 아님
ui-window-sessions-outcome-unmanaged = 애플리케이션 창이 아니어서 건너뜀
ui-window-sessions-outcome-timed-out = 제시간에 나타나지 않음
ui-window-sessions-outcome-output-missing = 모니터가 없어 기본 모니터에 배치함
ui-window-sessions-outcome-workspace-unsupported = 이 시스템 또는 디스플레이에서는 작업 공간을 지원하지 않음
ui-window-sessions-outcome-failed = 배치할 수 없음
ui-tray-restore-session = 세션 복원
cli-session-list-empty = 저장된 창 세션이 없습니다.
error-lease-pending = 이 라이선스 키는 이 컴퓨터에서 온라인 활성화가 필요합니다.
error-lease-too-large = 좌석 임대가 너무 깁니다.
error-lease-malformed = 좌석 임대의 형식이 올바르지 않습니다. 키를 다시 활성화하세요.
error-lease-unknown-key-id = 좌석 임대가 이 버전이 모르는 키로 서명되었습니다. Tessera를 업데이트하세요.
error-lease-bad-signature = 좌석 임대의 서명이 올바르지 않습니다. 키를 다시 활성화하세요.
error-lease-unsupported-version = 좌석 임대가 이 버전이 지원하지 않는 형식을 사용합니다. Tessera를 업데이트하세요.
error-lease-seat-mismatch = 좌석 임대가 다른 컴퓨터나 다른 좌석의 것입니다. 키를 다시 활성화하세요.
error-lease-lifetime-too-long = 좌석 임대의 유효 기간이 허용 범위를 넘습니다. 키를 다시 활성화하세요.
error-lease-future-issued = 좌석 임대의 발급 시각이 미래로 되어 있습니다. 시스템 시계를 확인하세요.
error-lease-expired = 좌석 임대가 만료되었습니다. Tessera가 갱신할 수 있도록 인터넷에 연결하세요.
error-lease-clock-rollback = 시스템 시계가 마지막으로 신뢰한 시각보다 늦습니다. 시계를 바로잡으세요. 시계가 이미 정확하다면 Tessera Pro를 사용하기 위해 인터넷에 연결하세요.
error-seat-damaged = 설치 기록이 손상되었습니다. 키를 다시 활성화하세요.
error-seat-confirm = 라이선스의 좌석 3개 중 하나를 더 사용할 수 있는데도 다시 활성화하시겠습니까?
ui-pro-install-yes = 예
error-seat-store-locked = 시스템 자격 증명 저장소가 잠겨 있습니다. 잠금을 해제한 뒤 다시 시도하세요.
error-seat-store-waiting = 시스템 자격 증명 저장소를 기다리는 중입니다. 접근 요청이 나타나면 응답하세요.
error-seat-store-denied = 시스템 자격 증명 저장소에 접근할 수 없습니다. 접근 설정을 확인하고 다시 시도하세요.
error-seat-issuer-unreachable = 활성화 서비스에 연결할 수 없습니다. 인터넷 연결을 확인하고 다시 시도하세요.
error-seat-issuer-uncertain = 활성화 서비스가 제때 응답하지 않았습니다. 다시 시도하세요. 같은 요청이 이어서 처리됩니다.
error-seat-issuer-unavailable = 활성화 서비스를 사용할 수 없습니다. 나중에 다시 시도하세요.
error-seat-invalid-key = 활성화 서비스가 이 라이선스 키를 알지 못합니다.
error-seat-update-required = 이 버전의 Tessera는 더 이상 좌석을 갱신할 수 없습니다. Tessera를 업데이트하세요.
error-seat-rate-limited = 활성화 요청이 너무 많습니다. 몇 분 뒤에 다시 시도하세요.
error-seat-license-inactive = 이 라이선스는 더 이상 유효하지 않습니다.
error-seat-exists = 이 컴퓨터는 이미 이 키의 좌석을 사용 중이지만 로컬 자격 증명이 없습니다. 좌석은 임대가 끝나면 해제됩니다. 그때 다시 시도하거나 복구 페이지를 사용하세요.
error-seat-limit-reached = 이 라이선스의 좌석 3개가 모두 사용 중입니다. 다른 컴퓨터에서 Tessera를 비활성화하고 그 임대가 끝난 뒤 다시 시도하세요. 가장 빠른 시점은 { $time }입니다.
error-seat-cloned = 이 좌석이 다른 컴퓨터로 복사되어 일시 중지되었습니다. 이 컴퓨터에서 키를 다시 활성화하세요.
error-seat-inactive = 이 컴퓨터의 좌석이 해제되었습니다. 여기서 Tessera Pro를 사용하려면 키를 다시 활성화하세요.
ui-pro-activation-note = 활성화는 온라인으로 진행되며 라이선스의 좌석 3개 중 하나를 사용합니다. Tessera는 7일마다 좌석을 갱신하며 오프라인에서도 작동합니다.
ui-pro-license-waiting = 시스템 자격 증명 저장소 또는 활성화 서비스의 응답을 기다리는 중입니다. 시스템에서 저장소의 잠금을 해제하라고 요청할 수 있습니다. 그동안에도 Tessera는 창을 계속 정렬합니다.
ui-pro-lease-until = 좌석 임대 유효 기간: { $time }까지
ui-pro-deactivate-confirm = 이 컴퓨터의 좌석 해제
ui-pro-data-retained = 이 컴퓨터에서 Pro를 사용한 적이 있나요? 세션, 프로필, 사용자 지정 레이아웃과 프리셋은 계속 저장되어 있으며 활성화하면 다시 사용할 수 있습니다.
ui-pro-remove-note = 키 제거는 오프라인에서도 되지만 좌석은 해제되지 않습니다. 다른 컴퓨터에서 쓰려면 먼저 비활성화하세요.
cli-license-lease = 좌석 임대 유효 기간: { $time }까지

ui-mcp-tool-description-get-tiling-state = 현재 레이아웃, 주 영역 비율과 개수, 창 정리 상태.
ui-mcp-tool-description-list-windows = 관리 중인 창과 위치. 창 제목은 공개하지 않습니다.
ui-mcp-tool-description-list-workspaces = 백엔드가 알고 있는 작업 공간.
ui-mcp-tool-description-list-outputs = 연결된 디스플레이의 ID와 기하 정보.
ui-mcp-tool-description-get-active-window = 포커스된 창. 없으면 null.
ui-mcp-tool-description-get-capabilities = 실행 중인 백엔드가 관찰하고 변경할 수 있는 항목.
ui-mcp-tool-description-get-reconciliation = 관찰된 창 프레임이 요청한 위치와 일치하는지 여부.
ui-mcp-tool-description-select-layout = 키로 레이아웃을 선택합니다.
ui-mcp-tool-description-select-custom-layout = 키로 사용자 지정 레이아웃을 선택합니다.
ui-mcp-tool-description-cycle-layout = 설정된 다음 또는 이전 레이아웃으로 전환합니다.
ui-mcp-tool-description-set-main-ratio = 주 패널 비율을 설정합니다.
ui-mcp-tool-description-adjust-main-pane = 설정된 단계만큼 주 패널을 늘리거나 줄입니다.
ui-mcp-tool-description-focus-direction = 지정한 방향의 인접 창에 포커스를 둡니다.
ui-mcp-tool-description-swap-direction = 지정한 방향의 인접 창과 포커스된 창을 바꿉니다.
ui-mcp-tool-description-focus-main = 주 패널에 포커스를 둡니다.
ui-mcp-tool-description-swap-main = 포커스된 창을 주 패널과 바꾸거나 되돌립니다.
ui-mcp-tool-description-swap-windows = ID로 두 창을 서로 바꿉니다. 서로 다른 디스플레이에 있는 두 배치 창은 디스플레이도 서로 바뀝니다.
ui-mcp-tool-description-move-window-to-output = 창을 다른 디스플레이로 이동합니다.
ui-mcp-tool-description-throw-focused-to-workspace = 포커스된 창을 작업 공간으로 이동합니다.
ui-mcp-tool-description-set-tiling = 창 정리를 켜거나 끕니다.
ui-mcp-tool-description-focus-window = ID로 창에 포커스를 둡니다.
ui-mcp-tool-description-set-window-floating = 창의 플로팅 상태를 설정합니다.
ui-mcp-tool-description-set-window-sticky = 모든 작업 공간에 창을 표시합니다.
ui-mcp-tool-description-move-window-to-workspace = 창을 작업 공간으로 이동합니다.
ui-mcp-tool-description-restore-last-arrangement = 에이전트의 이전 변경 전 배치를 복원합니다.
ui-mcp-tool-description-assign-scratchpad = 포커스된 창을 플로팅 스크래치패드로 지정합니다.
ui-mcp-tool-description-toggle-scratchpad = 지정된 스크래치패드를 표시하거나 숨깁니다.
ui-mcp-tool-description-toggle-zoom-focused = 포커스된 배치 창을 확대하거나 복원합니다.
ui-mcp-tool-description-focus-previous-window = 이전에 포커스된 창으로 전환합니다.
ui-mcp-tool-description-select-previous-workspace = 이전에 활성화된 작업 공간으로 돌아갑니다.
ui-mcp-tool-description-toggle-presentation-mode = 프레젠테이션 모드 전환: HUD 음소거, 스크래치패드 숨김, 스마트 간격 적용.
ui-mcp-tool-description-list-presets = 저장된 레이아웃 프리셋을 나열합니다.
ui-mcp-tool-description-save-preset = 현재 배치를 이름 있는 프리셋으로 저장합니다.
ui-mcp-tool-description-apply-preset = 저장된 프리셋을 활성 작업 공간에 적용합니다.
ui-mcp-tool-description-equalize-splits = 패널과 분할 비율을 균등한 기본값으로 초기화합니다.
ui-mcp-tool-description-flip-bsp-split = 포커스된 BSP 분할 방향을 뒤집습니다.
ui-mcp-tool-description-set-main-pane-count = 주 패널 창 개수를 설정합니다.
ui-mcp-tool-description-focus-same-app = 같은 앱의 다음 또는 이전 창에 포커스를 둡니다.
ui-mcp-tool-description-save-focused-window-rule = 포커스된 창의 플로팅 또는 배치 규칙을 저장합니다.
ui-mcp-tool-description-apply-batch = 상태 변경 명령을 최대 8개까지 원자적으로 적용합니다.
ui-mcp-tool-description-session-rules = 플로팅 및 작업 공간 규칙. 창 제목 패턴은 숨겨집니다.
ui-mcp-tool-description-config-current = 현재 적용 중인 환경설정.
ui-profiles-automatic = 프로필 자동 선택
ui-sync-folder = 폴더
ui-sync-now = 지금 동기화
ui-sync-conflicts = 두 컴퓨터 모두에서 변경됨
ui-pro-feature-window-sessions = 창 세션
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
ui-sync-change = 폴더 변경…
ui-sync-start = 클라우드 서비스에서 이미 복사하는 폴더를 선택하면 동기화가 시작됩니다.
ui-sync-saved = 마지막 저장일 { $date }
ui-sync-update-other = 상대 컴퓨터에서 Tessera를 업데이트하세요. 그때까지 데이터가 교환되거나 손실되지 않습니다.
ui-sync-retire = 더 이상 그 컴퓨터를 사용하지 않나요? { $path }에서 { $id }로 시작하는 폴더를 삭제하세요.
ui-sync-newer = 더 최신 버전의 Tessera 사용 중
ui-sync-received = { $minutes }분 전에 마지막 변경 사항 수신
ui-sync-unreachable = Tessera가 폴더를 찾을 수 없습니다
ui-sync-missing-detail = 설정은 유지되며 폴더가 복구되면 변경 사항이 동기화됩니다.
ui-sync-retry = 다시 찾기
ui-sync-out-of-reach = 접근할 수 없음
ui-sync-wait-folder = 폴더 대기 중
ui-sync-update-here = 이 컴퓨터에서 Tessera를 업데이트하세요. 그때까지 데이터가 교환되거나 손실되지 않습니다.
ui-sync-wait-update = 다른 컴퓨터의 업데이트 대기 중
ui-sync-computers = 컴퓨터
ui-sync-alone = 다른 컴퓨터의 Tessera Pro에서 같은 폴더를 선택하세요.
ui-sync-gap = 창 사이 간격
ui-sync-layouts = 레이아웃 및 순서
ui-sync-cycle = 내 레이아웃 순서
ui-sync-this = 이 컴퓨터 · { $status }
ui-sync-choice = 두 컴퓨터에서 모두 변경한 설정의 값을 선택하세요
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = 기본 조합 1은 각 시스템에 맞는 키를 사용합니다:
ui-sync-monitors-note = 사용하는 모니터와 각 모니터의 레이아웃
ui-sync-edges-note = 이 컴퓨터와 각 모니터의 거리
ui-sync-style-note = 시스템마다 고유한 스타일이 있습니다
ui-sync-tiling-note = 여기서 켜거나 꺼도 다른 컴퓨터에는 영향을 주지 않습니다
ui-sync-unknown = 알 수 없는 레이아웃
ui-sync-unknown-id = 알 수 없는 레이아웃({ $id })
ui-sync-empty-cycle = 레이아웃 없음
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = 아직 다른 컴퓨터가 없습니다
ui-sync-here = 여기: { $value }
ui-sync-there = { $label }: { $value }
ui-sync-removed = 표시할 수 없는 문자는 여기에서 생략되었습니다. 저장되는 값에는 그대로 남습니다.
ui-sync-shared = 모든 컴퓨터에 동기화
ui-sync-rules = 창 규칙
ui-sync-shortcuts = 단축키
ui-sync-sessions = 창 세션 및 상황별 프로필
ui-sync-local = 이 컴퓨터에만 유지
ui-sync-monitors = 모니터
ui-sync-edges = 화면 가장자리 여백
ui-sync-style = 환경설정 스타일
ui-sync-tiling = 창 정렬
ui-sync-paths = 폴더 및 파일 경로
ui-sync-permissions = 라이선스 키 및 에이전트 권한
ui-mcp-action-apply-batch = 변경 묶기
ui-mcp-action-list-windows = 제목 없이 창 보기
ui-mcp-action-get-active-window = 활성 창 보기
ui-mcp-action-focus-window = 창 선택
ui-mcp-action-focus-direction = 옆 창 선택
ui-mcp-action-focus-main = 주 영역 선택
ui-mcp-action-focus-previous-window = 이전 창으로 돌아가기
ui-mcp-action-focus-same-app = 같은 앱의 다른 창 선택
ui-mcp-action-swap-direction = 옆 창과 교환
ui-mcp-action-swap-main = 주 영역과 교환
ui-mcp-action-swap-windows = 두 창 교환
ui-mcp-action-set-window-floating = 창 띄우기 또는 정렬
ui-mcp-action-set-window-sticky = 모든 작업 공간에 고정
ui-mcp-action-toggle-zoom-focused = 활성 창 확대
ui-mcp-action-assign-scratchpad = 서랍에 넣기
ui-mcp-action-toggle-scratchpad = 서랍 표시 전환
ui-mcp-action-get-tiling-state = 현재 레이아웃 보기
ui-mcp-action-list-presets = 저장한 배치 보기
ui-mcp-action-get-reconciliation = 위치 확인
ui-mcp-action-select-layout = 레이아웃 선택
ui-mcp-action-select-custom-layout = 사용자 레이아웃 선택
ui-mcp-action-cycle-layout = 레이아웃 전환
ui-mcp-action-apply-preset = 저장한 배치 적용
ui-mcp-action-set-main-ratio = 주 영역 크기 설정
ui-mcp-action-adjust-main-pane = 주 영역 조절
ui-mcp-action-set-main-pane-count = 주 영역 창 수 설정
ui-mcp-action-equalize-splits = 크기 맞추기
ui-mcp-action-flip-bsp-split = 분할 회전
ui-mcp-action-restore-last-arrangement = 에이전트의 마지막 변경 취소
ui-mcp-action-list-workspaces = 작업 공간 보기
ui-mcp-action-list-outputs = 모니터 보기
ui-mcp-action-move-window-to-output = 다른 모니터로 이동
ui-mcp-action-move-window-to-workspace = 다른 작업 공간으로 이동
ui-mcp-action-throw-focused-to-workspace = 활성 창을 작업 공간으로 보내기
ui-mcp-action-select-previous-workspace = 이전 작업 공간으로 돌아가기
ui-mcp-action-session-rules = 규칙 보기
ui-mcp-action-config-current = 설정 보기
ui-mcp-action-get-capabilities = 시스템 기능 보기
ui-mcp-action-save-focused-window-rule = 창 규칙 만들기
ui-mcp-action-save-preset = 배치 저장
ui-mcp-action-set-tiling = 창 정렬 전환
ui-mcp-action-toggle-presentation-mode = 발표 모드
ui-mcp-subject-windows = 창
ui-mcp-subject-layouts = 레이아웃
ui-mcp-subject-places = 작업 공간 및 모니터
ui-mcp-subject-settings = Tessera 설정
ui-mcp-subject-monitors = 모니터
ui-mcp-level-none = 없음
ui-mcp-level-see = 보기
ui-mcp-level-change = 변경
ui-mcp-tools-title = 에이전트가 할 수 있는 일
ui-mcp-enabled-off = 꺼짐: 어떤 에이전트도 Tessera에 연결할 수 없습니다.
ui-mcp-all-see = 에이전트는 이 항목들을 볼 수만 있고 변경할 수 없습니다.
ui-mcp-all-see-off = 켜면 에이전트는 이 항목들을 볼 수만 있고 변경할 수 없습니다.
ui-mcp-change-subject = 에이전트가 보고 변경할 수 있는 항목: { $subject }.
ui-mcp-change-off = 켜면 에이전트가 보고 변경할 수 있는 항목: { $subject }.
ui-mcp-see-subject = 에이전트가 볼 수만 있는 항목: { $subject }.
ui-mcp-see-off = 켜면 에이전트가 볼 수만 있는 항목: { $subject }.
ui-mcp-only-see = 보기만 가능: { $subject }.
ui-mcp-no-subject = 접근 불가: { $subject }.
ui-mcp-exceptions = 예외 있음: { $subject }.
ui-mcp-partial = 일부만 허용: 작업 { $total }개 중 { $count }개.
ui-mcp-word-windows = 창
ui-mcp-windows-none = 창을 볼 수 없습니다.
ui-mcp-windows-see = 열린 창을 제목 없이 봅니다.
ui-mcp-windows-change = 창을 보고 초점을 맞추고 위치를 바꾸거나 확대하고 보관합니다.
ui-mcp-word-layouts = 레이아웃
ui-mcp-layouts-none = 현재 레이아웃을 볼 수 없습니다.
ui-mcp-layouts-see = 현재 레이아웃과 사전 설정을 봅니다.
ui-mcp-layouts-change = 레이아웃을 보고 전환하며 크기를 조절합니다.
ui-mcp-word-places = 작업 공간 및 모니터
ui-mcp-places-none = 작업 공간과 모니터를 볼 수 없습니다.
ui-mcp-places-see = 어떤 항목이 있는지 봅니다.
ui-mcp-places-change = 목록을 보고 창을 다른 곳으로 옮깁니다.
ui-mcp-word-settings = 설정
ui-mcp-settings-none = 설정을 볼 수 없습니다.
ui-mcp-settings-see = 규칙과 환경 설정을 봅니다.
ui-mcp-settings-change = 규칙과 설정을 보고 영구 저장되는 규칙과 사전 설정을 만들며 타일 배치를 일시 중지합니다.
ui-mcp-word-monitors = 모니터
ui-mcp-monitors-none = 모니터를 볼 수 없습니다.
ui-mcp-monitors-change = 모니터를 보고 모니터 간에 창을 옮깁니다.
ui-mcp-keep-one = 권한 하나를 남겨 두세요. 모두 차단하려면 위 스위치를 끄세요.
ui-mcp-batch-help = 허용한 변경 최대 8개. 사용자 레이아웃과 실행 취소는 제외합니다.
ui-mcp-unknown-title = 알 수 없는 이름
ui-mcp-no-access = 권한 없음
ui-mcp-remove = 삭제
ui-mcp-undo = 실행 취소
ui-mcp-undone = 취소됨
ui-mcp-retry = 다시 시도
ui-mcp-choose = 에이전트를 선택하고 텍스트를 복사하세요.
ui-mcp-connect-button = 에이전트 연결…
ui-mcp-which = 어떤 에이전트를 사용하시나요?
ui-mcp-other = 다른 에이전트
ui-mcp-terminal = 터미널에서 실행하세요.
ui-mcp-open-claude = 새 Claude Code 세션을 여세요.
ui-mcp-open-codex = 새 Codex 세션을 여세요.
ui-mcp-file = Claude 설정에서 개발자, 구성 편집을 열고 파일에 추가하세요.
ui-mcp-open-desktop = Claude를 완전히 종료하고 다시 여세요.
ui-mcp-server = 에이전트의 MCP 서버 설정에 붙여 넣으세요.
ui-mcp-restart = 에이전트를 다시 시작하세요.
ui-mcp-keep-others = mcpServers가 있으면 다른 항목은 그대로 두고 “tessera”만 추가하세요.
ui-mcp-path-refused = Tessera가 있는 폴더의 경로에 다음 기호 중 하나가 있습니다: $ ` % “ ” „. Windows 터미널이 이 기호를 바꾸므로 복사할 명령이 없습니다. 이 기호가 없는 폴더로 Tessera를 옮기세요.
ui-mcp-check = 연결 확인 명령
ui-mcp-active = 활성

ui-mcp-none-connected = 연결된 에이전트 없음
ui-mcp-connected = 연결됨: { $names }
ui-mcp-away = { $name } 연결 끊김. 마지막 통신은 { $time }. 사용하면 다시 연결됩니다.
ui-mcp-reported = 각 에이전트가 직접 이름을 알립니다.
ui-mcp-another = 다른 에이전트 연결…
ui-mcp-unnamed = 이름 없는 에이전트
ui-mcp-now = 방금
ui-mcp-minutes = { $count }분 전
ui-mcp-wait = 연결을 기다리는 중입니다. 연결되면 여기에 표시됩니다.
ui-mcp-arrived = { $name } 연결됨. 창을 닫아도 됩니다.

ui-mcp-recent = 최근 작업 { $count }개
ui-mcp-see-all = 모두 보기…
ui-mcp-done = 완료
ui-mcp-no-change = 변경 없음
ui-mcp-refused = 거부됨
ui-mcp-unconfirmed = 미확인
ui-mcp-history = 에이전트 활동
ui-mcp-history-note = Tessera 시작 후 최근 작업 50개입니다. 창 제목은 저장하지 않습니다.
ui-mcp-kept = 이후 변경 사항은 유지됩니다.
ui-mcp-refused-count = { $count }개 거부됨

ui-working-open = 열기
ui-working-set = 단축키 설정
ui-working-change = 변경
ui-working-remove = 제거
ui-working-choose = 열린 창 저장…
ui-working-windows = 열린 창
ui-working-windows-help = 세션에 포함할 창을 선택하세요.
ui-working-none = 저장할 수 있는 열린 창이 없습니다.
ui-working-set-for = { $name } 세션의 단축키 설정
ui-working-change-for = { $name } 세션의 단축키 변경
ui-working-remove-for = { $name } 세션의 단축키 삭제
ui-working-pick = 창 선택
ui-working-one = 창 1개 저장
ui-working-save = 창 { $count } 개 저장
ui-working-replace = 창을 교체하고 단축키는 유지합니다.
ui-working-space = 현재 작업 공간을 사용합니다.
ui-working-refused = 시스템이 단축키를 거부했습니다.



ui-pe-new = 새 프로필…
ui-pe-edit = 프로필 편집
ui-pe-fix = 수정…
ui-pe-up = 위로
ui-pe-down = 아래로
ui-pe-file = 설정 파일에서 보기
ui-pe-empty = 프로필이 없습니다. 현재 모니터, 배치, 간격으로 시작하세요.
ui-pe-name = 이름
ui-pe-slug = 파일 이름 · { $value }
ui-pe-when = 모두 충족할 때
ui-pe-connected = 모니터 { $value } 연결됨
ui-pe-missing = 모니터 { $value } 연결 끊김
ui-pe-monitors = 연결된 모니터
ui-pe-net = 네트워크
ui-pe-network = 네트워크 · { $value }
ui-pe-mac = macOS는 Wi-Fi 이름을 숨깁니다. 이 인터페이스의 모든 네트워크가 해당됩니다.
ui-pe-windows = Windows에서는 네트워크를 읽을 수 없습니다.
ui-pe-offline = 네트워크 없음
ui-pe-app = 포커스된 앱
ui-pe-time = 시간대
ui-pe-from = 시작 (hh:mm)
ui-pe-to = 종료 (hh:mm)
ui-pe-mon = 월
ui-pe-tue = 화
ui-pe-wed = 수
ui-pe-thu = 목
ui-pe-fri = 금
ui-pe-sat = 토
ui-pe-sun = 일
ui-pe-changes = 변경 사항
ui-pe-layout = { $value } 배치
ui-pe-gap = 창 간격 (px)
ui-pe-pad = 화면 여백 (px)
ui-pe-kept = 파일에 직접 작성한 내용
ui-pe-unknown = Tessera가 알 수 없는 항목입니다. 저장하면 파일에서 주석으로 바뀝니다:
ui-pe-preview = 파일에 저장할 내용
ui-pe-save = 프로필 저장
ui-pe-delete = 프로필 삭제
ui-pe-confirm = “{ $value }” 삭제할까요?
ui-pe-warning = 수동 설정도 삭제됩니다.
ui-pe-failed = 변경되지 않았습니다. { $value }
ui-pe-now = 적용 중
ui-pe-true = 조건 충족
ui-pe-false = 조건 미충족
ui-pe-manual = 조건과 무관하게 수동 선택됨
ui-pe-first = “{ $value }” 우선
ui-pe-because = { $verdict }: { $reasons }.
ui-pe-and = { $first }, { $next }
ui-pe-comma = { $first }, { $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } 연결됨
       *[other] { $names } 연결됨
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } 연결 안 됨
       *[other] { $names } 연결 안 됨
    }
ui-pe-none-connected = { $names } 모두 연결 안 됨
ui-pe-at-least = 연결된 모니터 { $count }대, 최소 { $limit }대 필요
ui-pe-at-most = 연결된 모니터 { $count }대, 최대 { $limit }대 허용
ui-pe-in-time = { $now }: { $range } 범위 안
ui-pe-out-of-time = { $now }: { $range } 범위 밖
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }, { $days }
ui-pe-every-day = 매일
ui-pe-weekdays = 월~금
ui-pe-in-focus = { $name } 포커스됨
ui-pe-not-in-focus = { $name } 포커스 안 됨
ui-pe-on-network = 네트워크 { $name }
ui-pe-other-network = 네트워크가 { $name } 아님
ui-pe-on-interface = { $name } 경유 네트워크
ui-pe-other-interface = 네트워크가 { $name } 경유 아님
ui-pe-no-network = 네트워크 없음
ui-pe-name-hidden = macOS가 Wi-Fi 이름을 알려 주지 않음({ $name })
ui-pe-name-unread = 이 시스템에서는 Wi-Fi 이름을 읽을 수 없음({ $name })
ui-pe-unread = { $fact }({ $reason })
ui-pe-known = 확인됨
ui-pe-pending = 아직 확인되지 않음
ui-pe-permission = 권한 필요
ui-pe-service = 서비스 사용 불가
ui-pe-unsupported = 이 시스템에서 사용할 수 없음
ui-pe-need-name = 이름을 입력하세요.
ui-pe-long = 64자 이내로 입력하세요.
ui-pe-duplicate = 이미 사용 중인 이름입니다.
ui-pe-bad-time = 시작과 종료 시간을 다르게 지정하세요.
ui-pe-need-day = 요일을 선택하세요.
ui-pe-need-when = 조건을 선택하세요.
ui-pe-need-set = 변경 사항을 선택하세요.
ui-pe-bad-px = 0~100 px를 입력하세요.
ui-pe-invalid = 수동 설정을 확인하세요.

ui-pe-range-overnight = { $days }에 시작하여 { $from }부터 다음 날 { $to }까지

ui-pe-in-range = 현재 시간은 { $range } 범위 안

ui-pe-out-of-range = 현재 시간은 { $range } 범위 밖
