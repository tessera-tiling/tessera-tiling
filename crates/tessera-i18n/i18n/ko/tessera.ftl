# Machine-assisted translation; pending native-speaker review.
#
# Korean messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = 한국어
language-direction = ltr

ui-tray-state-on = 창 정리 켜짐
ui-tray-state-off = 창 정리 꺼짐
ui-tray-organize = 창 정리
ui-tray-give-permission = 권한 허용…
ui-tray-layout = 레이아웃: { $layout }
ui-tray-layout-in = { $where }의 레이아웃
ui-tray-profile = 프로필
ui-tray-profile-automatic = 자동
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = 창 정리 일시 중지됨: 손쉬운 사용 권한 없음
ui-feedback-open-permissions = 권한 허용…
ui-tray-preferences = 설정…
ui-tray-quit = Tessera 종료
ui-verbatim = { $value }
ui-tray-help = 도움말
ui-tray-about = 정보 및 진단
ui-tray-copy-report = 보고서 복사
ui-tray-reset-layouts = 설정에서 레이아웃 복원…
ui-tray-relaunch = Tessera 다시 시작
error-ui-clipboard-failed = 보고서를 클립보드에 복사하지 못했습니다 ({ $reason })
error-ui-license-open-failed = 라이선스 페이지를 열지 못했습니다 ({ $reason })
error-ui-clipboard-no-display = 보고서를 클립보드에 복사하지 못했습니다: 디스플레이가 없습니다
error-ui-clipboard-not-kept = 보고서를 클립보드에 복사하지 못했습니다: 컴포지터가 복사한 텍스트를 유지하지 않았습니다
ui-tray-tooltip = Tessera: { $state }, 레이아웃 { $layout }
ui-tray-tooltip-permission = Tessera: 창 정리 일시 중지됨, 손쉬운 사용 권한 없음
ui-tray-attention-name = { $label }. { $reason }
error-tray-unsupported = 이 플랫폼에서는 트레이를 지원하지 않음: { $platform }
error-tray-service-unavailable = 트레이 서비스를 사용할 수 없음: { $reason }
error-tray-spawn-failed = 트레이 서비스를 시작하지 못함: { $reason }

error-layout-empty-area = 바깥 여백을 적용한 후 영역이 비어 있음
error-layout-invalid-main-pane-count = 주 영역 창 개수는 1 이상이어야 함
error-layout-invalid-main-pane-ratio = 주 영역 비율은 0과 1 사이의 유한한 값이어야 함
error-layout-degenerate-geometry = 요청한 레이아웃에 비해 영역이 너무 작음
error-layout-floors-exceed-area = 창을 최소 크기로도 영역에 배치할 수 없음
error-control-stored-no-room = 값은 저장되었지만 움직인 창이 없음: 디스플레이의 창이 모두 들어가지 않음


ui-workspace-name = 작업 공간 { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = 설정 파일이 올바른 YAML이 아님
error-config-unknown-layout = 설정에 이 빌드에서 제공하지 않는 레이아웃이 지정되어 있음
error-config-unsupported-key = Tessera에 없는 설정입니다
error-config-missing-file = 예상 위치에서 설정 파일을 찾지 못함
error-config-read-failed = 설정 파일을 읽을 수 없음
error-config-save-failed = 설정 파일을 저장할 수 없음
error-config-serialize-failed = 설정을 다시 파일로 변환할 수 없음
error-config-save-not-editable = 설정 파일을 제자리에서 편집할 수 없어 변경하지 않고 그대로 둠
error-config-saved-unsynced = 설정 파일은 기록되었지만 디스크 영구 저장을 확인하지 못함; 기록된 설정이 적용됨
error-config-changed-during-save = 설정 파일이 저장하는 동안 변경되어 아무것도 기록하지 않음
error-config-invalid-regex = 창 제목 정규 표현식 패턴이 올바르지 않음
error-config-invalid-workspace-assignment = 작업 공간 지정 형식이 올바르지 않아 적용되지 않음
error-config-invalid-workspace-layout = 작업 공간 레이아웃 옵션이 범위를 벗어났거나 형식이 올바르지 않아 적용되지 않음
error-config-layout-workspace-index = 저장된 작업 공간 레이아웃의 키가 작업 공간 번호가 아님
error-config-layout-unknown = 저장된 작업 공간 레이아웃이 이 빌드에 없는 레이아웃 { $layout }을(를) 지정함
error-config-layout-missing = 저장된 작업 공간 레이아웃 항목에 올바른 레이아웃이 없음
error-config-layout-ratio = 저장된 작업 공간 레이아웃의 메인 창 비율이 범위를 벗어남: { $got }
error-config-layout-count = 저장된 작업 공간 레이아웃의 메인 창 개수가 1 미만임: { $got }
error-config-layout-shape = 저장된 작업 공간 레이아웃 항목은 레이아웃 이름이나 매핑이어야 함 (발견: { $got })
error-config-layout-outputs-shape = 작업 공간의 디스플레이별 레이아웃은 디스플레이 이름을 레이아웃에 대응시키는 매핑이어야 함 (발견: { $got })
error-config-layout-splits-shape = 작업 공간의 분할 위치는 디스플레이 이름을 목록에 대응시키는 매핑이어야 함 (발견: { $got })
error-config-layout-splits-range = 분할 위치는 { $low }부터 { $high }까지의 정수여야 함 (발견: { $got })
error-config-layout-flips-shape = 작업 공간의 뒤집힌 분할은 디스플레이 이름을 true와 false 목록에 대응시키는 매핑이어야 함 (발견: { $got })
error-config-legacy-glob-window-title = 창 제목 패턴에는 정규 표현식이 필요합니다. 레거시 glob 패턴은 직접 업데이트하세요
error-config-unknown-language = 설정에 이 빌드에 포함되지 않은 언어가 지정되어 있음. 시스템 언어를 따릅니다
error-config-unknown-preference-value = 설정에 이 빌드가 알지 못하는 값이 지정되어 있음. 기본값을 사용합니다
error-config-unknown-layout-shortcut = 단축키 { $field }에는 기본 제공 레이아웃이 필요합니다.
error-config-invalid-shortcut = 단축키 설정이 올바르지 않음
error-config-invalid-chord-empty = { $field }의 단축키에 비어 있는 조합 키, 키 또는 조합 키 그룹이 있음
error-config-invalid-chord-unknown-group = { $field }의 단축키가 정의되지 않은 조합 키 그룹 { $group }을(를) 사용함
error-config-invalid-chord-duplicate-group = { $field }의 단축키가 조합 키 그룹 { $group }을(를) 두 번 사용함
error-config-invalid-chord-unknown-key = { $field }의 단축키가 정의되지 않은 키 { $key }를 사용함
error-config-invalid-expected-mod-and-key = { $field }의 단축키에는 조합 키 그룹과 키가 필요하며 둘 다 문자열이어야 함
error-config-invalid-expected-binding-value = { $field }의 단축키는 false이거나 조합 키 그룹과 키를 가진 매핑이어야 함
error-config-invalid-extension-shadows-chord = { $field }의 추가 필드는 mod 또는 key 이름을 사용할 수 없음
error-config-invalid-expected-modifier-list = 조합 키 그룹 { $field }은(는) 목록이어야 함
error-config-invalid-expected-modifier-strings = 조합 키 그룹 { $field }에는 문자열만 넣을 수 있음
error-config-invalid-default-binding-removed = 단축키 { $field }이(가) 삭제됨. 대신 비활성화하세요
error-config-invalid-unknown-command = { $field }은(는) 이 빌드에 없는 명령임
error-config-invalid-duplicate-chord = { $field }의 단축키를 다른 명령이 이미 사용 중임
error-config-invalid-expected-sequence = { $field }은(는) 목록이어야 함
error-config-invalid-expected-identity-or-mapping = { $field }의 각 항목은 식별자이거나 매핑이어야 함
error-config-invalid-expected-window-title-strings = { $field }의 창 제목은 문자열이어야 함
error-config-invalid-expected-window-title-sequence = { $field }의 창 제목은 목록이어야 함
error-config-invalid-expected-identity = { $field }의 각 항목에는 ID 또는 비어 있지 않은 식별 정보가 필요함
error-config-invalid-unrecognized-identity-keys = { $field }의 항목에 알 수 없는 식별 키({ $found })가 있음. 사용할 수 있는 키: { $accepted }
error-config-invalid-unmatched-extension-template = { $field }의 규칙에 추가 필드가 있어 사라지게 됨. 먼저 명시적으로 삭제하세요
error-config-invalid-preference-type = 설정 { $field }의 값 형식이 올바르지 않음
error-config-invalid-preferences-unreadable = { $field } 설정을 읽을 수 없음: { $detail }
error-config-invalid-percentage-out-of-range = 설정 { $field }은(는) { $min }에서 { $max } 사이의 백분율이어야 함
error-config-invalid-null-value = 설정 { $field }은(는) null일 수 없음
error-config-invalid-resize-step-refused = 설정 { $field }은(는) 크기 조절 단계를 허용하지 않음
error-config-invalid-layouts-refused = 설정 { $field }은(는) 레이아웃을 허용하지 않음
# --- Application startup and runtime diagnostics ---

error-app-config-path = 설정 파일 경로를 확인할 수 없음
error-app-config-migration = 구성을 새 폴더로 옮기지 못했습니다
error-app-config-load = 설정 파일을 불러올 수 없음
error-app-config-save = 설정 파일을 저장할 수 없음
error-app-config-save-open = 저장할 수 없습니다. 변경 사항은 지금 적용되며 Tessera가 다시 시도합니다. 그 전에 설정을 다시 불러오면 변경 사항이 사라집니다.
log-info-app-config-defaults = 설정 파일을 찾지 못함. 내장 기본값을 사용합니다
log-info-app-config-migrated = 구성을 { $from }에서 { $to }(으)로 옮겼습니다
log-info-app-config-linked = 구성을 { $from }에서 { $to }(으)로 연결했습니다
log-warning-app-config-duplicate = 구성이 { $former }와(과) { $current }에 모두 있습니다. { $current }의 구성을 유지합니다
log-warning-app-language-override = 요청한 언어를 지원하지 않음. 영어를 사용합니다
error-app-backend = 창 관리 백엔드를 초기화할 수 없음
error-app-backend-runtime = 창 관리 백엔드가 작업을 완료할 수 없음
error-app-backend-unsupported = 창 관리 백엔드가 이 작업을 지원하지 않음
error-app-output-without-window = 그 모니터에는 포커스할 창이 없습니다
error-app-backend-unsupported-picker = 창 선택기
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = 이 작업에 필요한 기능을 이번 세션에서 사용할 수 없음
error-app-backend-missing-operation = 창 관리 백엔드가 창 정리에 필요한 작업을 제공하지 않음
error-app-tiling-needs-permission = 창 정리에는 손쉬운 사용 권한이 필요하지만 아직 허용되지 않았습니다.
error-app-kwin-service-name-taken = 다른 프로세스가 세션 버스의 app.tesseratiling.Tessera.KWin을 이미 소유하고 있어 KWin 스크립트가 Tessera 대신 그 프로세스와 통신하게 됨. 해당 프로세스를 중지하고 Tessera를 다시 시작하세요
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = X11 디스플레이에 연결할 수 없음
error-app-unavailable-x11-screen = X11 설정에 화면이 없음
error-app-unavailable-ewmh-atoms = EWMH 아톰을 읽을 수 없음
error-app-unavailable-wm-check-absent = EWMH 창 관리자가 실행 중이지 않음
error-app-unavailable-wrong-wm = 창 관리자가 { $expected }이(가) 아니라 { $found }임
error-app-unavailable-wm-query-failed = 창 관리자 이름을 읽을 수 없음: { $detail }
error-app-unavailable-gnome-extension = GNOME 연동 기능이 없습니다. `tessera gnome-extension install`(으)로 설치하세요. 그런 다음 로그아웃했다가 다시 로그인하세요
error-app-unavailable-gnome-extension-incompatible = GNOME Shell Wayland 통합 확장 프로그램과 호환되지 않음: { $detail }
error-app-unavailable-gnome-extension-unverified = GNOME Shell Wayland 통합 확장 프로그램을 확인할 수 없음: { $detail }
error-app-gnome-extension-drifted = 설치된 GNOME Shell 확장 프로그램이 Tessera에 포함된 사본과 다름: { $detail }
error-app-gnome-extension-missing = 설치된 GNOME Shell 확장 프로그램을 찾을 수 없어 포함된 사본과 비교할 수 없음: { $detail }
error-app-gnome-extension-unreadable = 설치된 GNOME Shell 확장 프로그램을 읽을 수 없음: { $detail }
error-app-unavailable-gnome-extension-refused-peer = GNOME Shell Wayland 통합 확장 프로그램이 이 프로세스를 컨트롤러로 거부함: { $detail }
error-app-unavailable-kwin-script = KDE Plasma 연동 기능이 없습니다. `tessera kwin-script install`(으)로 설치하세요
error-app-unavailable-kwin-script-incompatible = KWin Wayland 통합 스크립트와 호환되지 않음: { $detail }
error-app-unavailable-kwin-peer-unverified = KWin 통합 호출자가 KWin으로 확인되지 않음: { $detail }
error-app-unavailable-missing-operation = 세션에 창 정리에 필요한 { $operation } 작업이 없음
error-app-unavailable-inspection-failed = 검사 세션을 열 수 없음: { $detail }
error-app-unavailable-win32-client = Win32 클라이언트를 시작할 수 없음: { $detail }
error-app-degraded-physical-outputs = 물리 디스플레이만 사용할 수 있으며 논리 디스플레이 그룹화는 사용할 수 없습니다.
error-app-degraded-shortcut-inventory = xfconf-query가 없음: 이미 사용 중인 XFCE 단축키를 읽을 수 없음
error-app-degraded-accessibility-permission = macOS 손쉬운 사용 권한이 허용되지 않음: 창을 이동하거나 크기를 조절할 수 없음
error-app-degraded-drag-drop-polled = 이 디스플레이에서는 창 드래그 추적 효율이 낮음
error-app-degraded-kwin-script-drifted = 설치된 KWin 스크립트가 다른 Tessera 버전의 것임: 창 배치는 작동하며, 스크립트를 업데이트하면 다른 포트에 연결한 모니터로 창이 돌아가는 것과 같은 빠진 기능이 추가됨
error-app-degraded-gnome-extension-drifted = 설치된 GNOME Shell 확장 프로그램이 다른 Tessera 버전의 것임: 창 배치는 작동하며, 확장 프로그램을 업데이트하고 다시 로그인하면 다른 포트에 연결한 모니터로 창이 돌아가는 것과 같은 빠진 기능이 추가됨
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = 이 어댑터는 { $operation }을(를) 구현하지 않음
error-app-unsupported-inspection-read-only = 읽기 전용 검사 세션은 스냅샷을 만들지 않음
error-app-unsupported-output-not-connected = 디스플레이 { $output }이(가) 연결되어 있지 않음
error-app-unsupported-undocumented-com = 문서화되지 않은 COM 인터페이스로만 접근할 수 있으며 Tessera는 이를 사용하지 않음
error-app-unsupported-permission-required = 허용되지 않은 권한이 필요함
error-app-unsupported-no-public-workspace-api = 이 플랫폼에는 작업 공간용 공개 API가 없으며 Tessera는 비공개 API를 사용하지 않음
error-app-unsupported-no-public-maximize-api = 이 플랫폼에는 창을 최대화하는 공개 API가 없음
error-app-unsupported-attribute-not-settable = 이 창에서는 { $attribute }을(를) 설정할 수 없음
error-app-unsupported-attribute-unsupported = 이 창에서는 { $attribute }을(를) 지원하지 않음
error-app-unsupported-platform-call = { $call }을(를) 지원하지 않음(코드 { $code })
error-app-unsupported-not-applied = 작업이 적용되지 않음({ $reason })
error-app-operation-permission-required = 요청이 거부됨: 권한이 필요함
ui-autostart-approval-title = 로그인 항목에서 허용 필요
error-app-autostart-requires-approval = 시스템 설정 › 로그인 항목에서 Tessera를 허용하세요.
error-app-operation-request-failed = 요청을 전달할 수 없음
error-app-autostart-failed = 로그인 시 시작을 변경할 수 없음
error-app-operation-confirmation-timeout = 제한 시간 내에 요청이 확인되지 않음
error-app-operation-incomplete-observation = 요청이 일부만 적용됨
error-app-operation-superseded = 요청이 더 새로운 요청으로 대체됨
error-app-operation-external-change = 다른 변경 사항이 요청보다 우선 적용됨
error-app-operation-decorations-refused = 이 창의 제목 표시줄과 테두리를 변경할 수 없음
error-app-operation-window-fullscreen = 전체 화면 창은 이동하거나 크기를 바꿀 수 없음
error-app-operation-window-fixed = 창의 크기가 고정되어 있어 이동하거나 크기를 바꿀 수 없음
error-app-operation-extension-disabled = 요청이 대기 중일 때 창 관리자 연동이 비활성화됨
error-app-operation-stale-epoch = 요청이 창 관리자 연동의 이전 연결에 속해 있었음
error-app-operation-window-not-found = 창이 더 이상 존재하지 않음
error-app-operation-workspace-not-found = 작업 공간이 존재하지 않음
error-app-lifecycle = 애플리케이션 수명 주기를 완료할 수 없음
error-app-decorations-restore = 창의 제목 표시줄과 테두리를 복원할 수 없음
error-app-windows-not-back = 일부 창이 아직 원래 위치로 돌아가지 않음. 느린 앱의 창은 나중에 돌아올 수 있습니다
error-app-logging-init = 로그 출력을 시작할 수 없음
error-app-command = 요청한 창 정리 명령을 완료할 수 없음
error-command-unavailable = 이 Tessera 빌드에는 이 명령이 포함되어 있지 않음
error-app-application-id = 애플리케이션의 애플리케이션 ID가 예상과 다름
error-app-already-running = 이 세션에서 Tessera가 이미 실행 중임
error-app-service-not-running = 이 세션에서 Tessera가 실행 중이 아니므로 다시 불러올 대상이 없음
error-app-not-running = 이 세션에서 Tessera가 실행 중이 아님. 시작한 후 다시 시도하세요
error-app-starting = Tessera가 아직 시작 중이어서 명령을 실행할 수 없음. 몇 초 후 다시 시도하세요
error-app-awaiting-desktop = Tessera가 아직 데스크톱에 연결되지 않아 창을 배치할 수 없음. 연결은 자동으로 이루어지며, 비정상 종료 후에는 30초 정도 걸릴 수 있습니다. 연결되지 않으면 `tessera --debug-info`를 실행하여 이유를 확인하세요
ui-app-reopen-forwarded = Tessera가 이미 실행 중입니다. 실행 중인 인스턴스에서 환경설정을 엽니다
error-app-usage = 명령줄 인수가 올바르지 않음
error-app-platform-unsupported = 이 플랫폼은 요청한 기능을 지원하지 않음
error-app-tray = 트레이 아이콘을 표시할 수 없음
error-app-platform-unsupported-backend = 이 데스크톱 세션에 창 관리 백엔드가 없음
error-app-platform-unsupported-ui = 이 플랫폼에는 사용자 인터페이스 제공자가 없음
error-app-gui-exe-gui-only = 이 실행 파일은 Tessera 시작 전용입니다. 도움말 및 기타 명령에는 tessera 명령을 사용하세요
error-app-command-unknown-output = 요청한 창 정리 명령에 알 수 없는 디스플레이가 지정됨
error-app-command-no-window = 동작을 적용할 활성 창이 없음
error-app-command-no-tiled-window = 활성 디스플레이에 정리된 창이 없음
error-app-command-no-output = 요청과 일치하는 연결된 디스플레이가 없음
error-app-command-monitor-without-workspaces = 이 디스플레이는 모든 작업 공간에 같은 창을 표시하므로 창이 여기에 남음
error-app-command-unsupported = 이 플랫폼에서는 이 명령을 지원하지 않음
error-app-command-invalid-value = 명령에 Tessera가 사용할 수 없는 값이 전달됨
error-app-command-geometry-refused = 레이아웃이 사용 가능한 영역에 창을 배치할 수 없음
error-app-relaunch-current-exe = 실행 중인 실행 파일의 경로를 읽을 수 없음
error-app-relaunch-exec = Tessera가 스스로를 다시 시작할 수 없음
error-app-not-debug-mode = 이 명령은 진단 모드가 아님
error-service-unit-status = systemd가 예상하지 못한 서비스 상태를 보고함
error-service-timeout = 서비스 관리자가 제때 응답하지 않음
cli-debug-info-config-missing = 없음
cli-debug-info-config-loaded = 불러옴, { $diagnostics ->
        *[other] 진단 { $diagnostics }개
    }
cli-debug-info-config-invalid = 올바르지 않음: { $error }
cli-debug-info-ui-provider-none = 없음({ $error })
cli-debug-info-ui-override-unused = { $forced } 사용되지 않음
cli-debug-info-monitor-primary = (주)
cli-debug-info-desktops = { $count } (현재 { $current })
cli-debug-info-desktops-unavailable = 사용할 수 없음 (이 시스템에는 데스크톱 API가 없습니다)
cli-debug-info-hidden-controls-none = 없음
cli-debug-info-not-implemented = 이 어댑터에서 구현되지 않음
cli-debug-info-stage-manager = Stage Manager가 켜져 있습니다. 다른 스테이지에 숨겨진 창은 정리 대상에서 빠질 수 있습니다.
cli-debug-info-ui-provider = 사용자 인터페이스가 { $provider } 제공자를 사용함
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] 사용자 인터페이스가 { $provider } 제공자로 전환됨
       *[other] { $forced }을(를) 사용할 수 없어 사용자 인터페이스가 { $provider } 제공자로 전환됨
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    사용법: tessera [OPTIONS] [COMMAND]

    옵션:
      -h, --help       이 도움말 표시
      --version        버전 표시
      --preferences    설정 열기
      --autostart     백그라운드에서 실행
      --debug-info    진단 정보 표시
      --log, -v       자세한 로그 켜기

    명령:
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = 애플리케이션을 정상적으로 시작할 수 없음
error-service-command = 서비스 명령을 완료할 수 없음
error-service-entry-exec = 자동 시작 항목에 사용할 수 있는 Exec 줄이 없음
error-service-not-installed = Tessera LaunchAgent가 설치되어 있지 않습니다. 먼저 "tessera service install"을 실행하세요
cli-mcp-disabled = MCP 서버가 꺼져 있음. 설정에서 mcp-enabled: true 로 지정하세요
cli-mcp-daemon-not-running = Tessera 데몬이 실행 중이 아니거나 MCP 리스너가 시작되지 않아 연결할 대상이 없음
cli-mcp-daemon-closed = Tessera 데몬이 응답 없이 연결을 닫음. 이미 MCP 에이전트 최대 수를 처리 중일 수 있음
cli-mcp-daemon-untrusted = Tessera MCP 소켓을 신뢰할 수 없음. 폴더 또는 소켓이 현재 사용자 전용이 아니거나(소유자 또는 권한) 다른 사용자의 프로세스가 응답함. 아무것도 중계하지 않음
error-service-exit-status = 서비스 명령이 오류 상태로 종료됨
error-service-terminated = 서비스 명령이 완료되기 전에 종료됨
cli-service-status = Tessera LaunchAgent: { $plist ->
        [installed] 설치됨
       *[missing] 설치되지 않음
    }; { $state ->
        [running] launchd에 로드되어 실행 중 (PID { $pid })
        [loaded] launchd에 로드됨, 중지됨
       *[unloaded] launchd에 로드되지 않음, 중지됨
    }
cli-service-status-systemd = Tessera 사용자 서비스: { $unit ->
        [installed] 설치됨
       *[missing] 설치되지 않음
    }; { $enabled ->
        [enabled] 활성화됨
       *[disabled] 활성화되지 않음
    }; { $state ->
        [running] 실행 중
        [failed] 실패함
        [starting] 시작 중
        [stopping] 중지 중
       *[stopped] 중지됨
    }
error-app-preferences-change = 설정 변경 사항을 적용할 수 없음
error-app-preferences-partial = 설정이 일부만 적용됨. 실행 중인 상태 또는 저장된 설정이 변경되었을 수 있음
error-app-preferences-config = 설정을 구성에 적용할 수 없음

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Tessera 설정
ui-section-layout = 레이아웃
ui-section-scope = 창 정리 범위
ui-section-arrangement = 배치 방식
ui-section-shortcuts = 키보드 단축키
ui-section-actions = 동작
ui-label-layout = 기본 레이아웃
ui-label-scope = 범위
ui-label-output = 디스플레이
ui-label-independent-per-output = 디스플레이마다 레이아웃 하나
ui-label-padding = 화면 가장자리와의 거리
ui-label-padding-slider = 화면 가장자리와의 거리 (슬라이더)
ui-tooltip-padding = 네 면에 같은 값.
ui-disabled-padding-uneven = 네 면의 값이 서로 다릅니다. “{ ui-label-padding-sides }”에서 하나씩 바꾸세요.
ui-label-padding-sides = 각 면 따로 조정
ui-tooltip-padding-sides = 막대나 패널을 위해 한쪽에만 공간을 남기려면 사용합니다.
ui-label-padding-each-side = 각 면의 거리
ui-label-padding-top = 위
ui-label-padding-right = 오른쪽
ui-label-padding-bottom = 아래
ui-label-padding-left = 왼쪽
ui-label-hud-duration = 표시 시간
ui-label-hud-duration-slider = 표시 시간 (슬라이더)
ui-tooltip-hud-duration = 600~5000밀리초.
ui-label-main-pane-count = 주 영역 창 개수
ui-label-main-pane-ratio = 주 영역 크기
ui-section-main-pane = 주 영역
ui-label-small-window-threshold = 너비와 높이가 다음보다 작음
ui-tooltip-small-window-threshold = 너비와 높이가 모두 이 값보다 작아야 합니다.
ui-disabled-small-window-threshold = 이 한도를 설정하려면 “{ ui-label-float-small-windows }” 옵션을 켜세요.
ui-limit-minimum = 최솟값은 { $value }입니다.
ui-limit-maximum = 최댓값은 { $value }입니다.
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = 창
ui-unit-milliseconds = 밀리초
ui-unit-percent = %
ui-caption-with-unit = { $label }（{ $unit }）
ui-help-number-commit = Enter 키를 누르거나 입력란을 벗어나면 적용됩니다.
ui-button-close = 닫기
ui-window-minimize = 최소화
ui-window-maximize = 최대화
ui-label-rule-app = 애플리케이션
ui-action-scope-all-outputs = 모든 디스플레이
ui-action-scope-output = 디스플레이 하나
ui-action-scope-output-named = 디스플레이 { $name }
ui-monitor-fallback-name = 디스플레이 { $number }
ui-action-arrangement-shared = 디스플레이 간 공유 레이아웃
ui-action-arrangement-independent = 디스플레이별 독립 레이아웃
error-ui-margin-invalid = 바깥 여백은 0에서 4294967295 사이의 정수만 사용할 수 있습니다.
error-ui-padding-invalid = 화면 가장자리와의 거리는 0에서 4294967295 사이의 정수만 허용합니다.
error-ui-main-pane-count-invalid = 주 영역에는 창을 1개에서 32개까지 둘 수 있습니다.
error-ui-main-pane-ratio-invalid = 주 영역 크기는 { $min }에서 { $max } 사이의 정수만 사용할 수 있습니다.
error-ui-small-window-threshold-invalid = 작은 창 기준값은 { $min }에서 { $max } 사이의 정수만 사용할 수 있습니다.
error-ui-shortcut-accelerator-invalid = 단축키에는 조합 키와 일반 키가 필요합니다. 예: <Alt>space
error-ui-window-rule-invalid = 창 규칙은 쉼표로 구분한, 비어 있지 않은 패턴이어야 합니다.
error-ui-accent-color-invalid = 색상은 #336699처럼 #과 16진수 여섯 자리로 입력합니다.

ui-layout-tall = 주 영역 왼쪽
ui-layout-tall-right = 주 영역 오른쪽
ui-layout-wide = 주 영역 위
ui-layout-two-pane = 2분할
ui-layout-two-pane-right = 2분할 오른쪽
ui-layout-three-column-left = 3열 왼쪽
ui-layout-middle-wide = 주 영역 가운데
ui-layout-three-column-right = 3열 오른쪽
ui-layout-four-column-left = 4열 왼쪽
ui-layout-four-column-right = 4열 오른쪽
ui-layout-maximized = 최대화
ui-layout-column = 열
ui-layout-row = 행
ui-layout-floating = 플로팅
ui-layout-widescreen-tall = 와이드 화면 주 영역 왼쪽
ui-layout-widescreen-tall-right = 와이드 화면 주 영역 오른쪽
ui-layout-bsp = 이진 분할
ui-layout-grid = 격자
ui-layout-centered = 가운데 정렬
ui-layout-adaptive-columns = 적응형 열

hud-layout-changed = 레이아웃: { $name }
hud-layout-changed-in = 레이아웃: { $name }({ $detail })
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = 레이아웃
hud-scope-changed = 범위: { $name }
hud-arrangement-changed = 배치 방식: { $name }
hud-geometry-adjusted = 창 관리자가 { $requested }을(를) { $effective }(으)로 조정했습니다
hud-geometry-rejected = 창 관리자가 { $layout }의 지오메트리를 거부했습니다
hud-window-count = 창 { $count }개
hud-window-not-placed = { $app }을(를) 배치하지 못했습니다
hud-mcp-agent-changed = 연결된 AI 에이전트: { $count }

hud-window-title = Tessera HUD
ui-no-output = 감지된 디스플레이 없음

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = 애플리케이션
ui-header-desc-application = Tessera가 보이는 방식: 언어, 시작, 아이콘, 알림.
ui-tab-session = 작업 공간과 창
ui-header-desc-session = Tessera가 지금 정리하고 있는 것입니다. 작업 공간의 레이아웃을 바꾸거나 여기서 바로 창을 옮기세요.
ui-header-desc-session-monitors = Tessera가 각 모니터에서 정리하는 것입니다. 레이아웃을 바꾸거나 여기서 바로 창을 옮기세요.
ui-tab-layouts = 레이아웃
ui-tab-shortcuts = 단축키
ui-tab-mouse = 마우스

# General preferences pane
ui-label-window-margins = 창 사이에 여백 사용
ui-tooltip-window-margins = 꺼도 선택한 크기는 지워지지 않습니다.
ui-label-window-margin-size = 여백 크기
ui-label-window-margin-size-slider = 여백 크기 (슬라이더)
ui-tooltip-window-margin-size = 창 사이의 여백 크기입니다.
ui-label-smart-window-margins = 창이 하나일 때 여백 제거
ui-tooltip-smart-window-margins = 창이 하나뿐이면 공간 전체를 씁니다.
ui-disabled-smart-window-margins = 이 옵션을 쓰려면 “{ ui-label-window-margins }” 옵션을 켜세요.
ui-label-window-minimum-width = 최소 너비
ui-tooltip-window-minimum-width = 정리된 창의 제한입니다. 작은 창을 띄우려면 { ui-tab-rules } → { ui-label-float-small-windows }을(를) 참조하세요.
ui-label-window-minimum-height = 최소 높이
ui-tooltip-window-minimum-height = 정리된 창의 제한입니다.
ui-label-window-max-count = 최대 창 개수
ui-tooltip-window-max-count = 한 번에 정리되는 창의 최대 개수입니다.
ui-label-new-windows-to-main = 새 창을 주 영역에서 열기
ui-tooltip-new-windows-to-main = 새 창은 레이아웃의 주 영역에 들어갑니다.
ui-section-return-monitors = 모니터
ui-label-return-monitor = 모니터를 다시 연결할 때 창 복원
ui-return-monitor-workspace = 열려 있는 각 창이 원래 모니터, 작업 공간 및 위치로 돌아갑니다.
ui-return-monitor-place = 열려 있는 각 창이 원래 모니터와 위치로 돌아갑니다.
ui-label-follow-space-thrown-windows = 창과 함께 대상 작업 공간으로 전환
ui-tooltip-follow-space-thrown-windows = 꺼 두면 지금 있는 곳에 머물고 창만 이동합니다.
ui-tooltip-independent-per-output = 꺼 두면 모든 디스플레이가 같은 레이아웃을 사용합니다.
ui-tooltip-independent-per-output-on = 켜 두면 디스플레이마다 자체 레이아웃을 사용합니다.
ui-label-disable-padding-on-builtin-display = 내장 디스플레이에서 테두리 제거
ui-tooltip-disable-padding-on-builtin-display = 외부 디스플레이에서는 간격을 유지합니다.
ui-label-restore-layouts-on-launch = 시작 시 레이아웃 복원
ui-tooltip-restore-layouts-on-launch = 지난 세션의 정리 상태를 복원합니다.
ui-label-show-tray-icon = 트레이에 아이콘 표시
ui-label-autostart = 로그인 시 시작
ui-tooltip-show-tray-icon = 아이콘이 없으면 애플리케이션 메뉴에서 Tessera를 여세요.
ui-label-show-menubar-icon = 메뉴 막대에 아이콘 표시
ui-tooltip-show-menubar-icon = 아이콘이 없으면 Finder나 Spotlight에서 Tessera를 여세요.
ui-tooltip-autostart = 데스크톱에 로그인할 때 Tessera를 자동으로 엽니다.
ui-label-ignore-menu-bar = 패널이 예약한 영역 사용
ui-label-ignore-menu-bar-gnome = GNOME 패널이 예약한 영역 사용
ui-label-ignore-menu-bar-plasma = Plasma 패널이 예약한 영역 사용
ui-label-ignore-menu-bar-xfce = XFCE 패널이 예약한 영역 사용
ui-label-ignore-menu-bar-windows = Windows 패널이 예약한 영역 사용
ui-tooltip-ignore-menu-bar = 창이 시스템 패널과 막대 아래에 놓일 수 있습니다.
ui-tooltip-ignore-menu-bar-macos = 창을 메뉴 막대와 Dock 아래에 배치할 수 있습니다.
ui-label-enables-layout-hud = 레이아웃을 바꿀 때
ui-tooltip-enables-layout-hud = 선택한 레이아웃의 이름과 그림을 보여 줍니다.
ui-label-enables-layout-hud-on-space-change = 작업 공간을 바꿀 때
ui-tooltip-enables-layout-hud-on-space-change = 활성 작업 공간의 이름을 표시합니다.
ui-label-enables-window-count-hud = 창 개수 포함
ui-tooltip-enables-window-count-hud = 알림에 창 개수를 덧붙입니다.
ui-label-notification-style = 알림 표시 위치
ui-notification-style-system-help = 알림 센터에 남습니다.
ui-notification-style-system = 시스템 알림
ui-notification-style-system-macos = macOS 알림
ui-notification-style-system-windows = Windows 알림
ui-notification-style-system-gnome = GNOME 알림
ui-notification-style-system-plasma = Plasma 알림
ui-notification-style-system-xfce = XFCE 알림
ui-notification-style-overlay-help = 모니터 중앙에 레이아웃 그림이 담긴 짧은 카드가 표시됩니다.
ui-notification-style-hud = 화면 표시(HUD)
ui-label-language = 언어
ui-tooltip-language = 자동은 시스템 언어를 따릅니다.
ui-language-auto = 자동(시스템 따라가기)
ui-label-theme = 테마
ui-description-theme = 시스템 따라가기는 시스템 모양을 따릅니다.
ui-choice-theme-auto = 시스템 따라가기
ui-choice-theme-light = 밝게
ui-choice-theme-dark = 어둡게
ui-label-accent-follow = 시스템 색상 따르기
ui-description-accent-follow = 운영 체제의 강조 색상을 사용합니다. 끄면 색상을 선택할 수 있습니다.
ui-label-accent-color = 강조 색상
ui-description-accent-color-locked = 색상을 선택하려면 ‘시스템 색상 따르기’를 끄세요.
ui-description-accent-color = 강조 표시와 미리 보기에 사용하는 색상입니다.
ui-label-window-decorations = 제목 표시줄과 테두리
ui-window-decorations-keep = 모든 창에서 유지
ui-window-decorations-hide-tiled = 정리된 창에서 숨기기
ui-window-decorations-hide-tiled-help = 정리된 창이 영역 전체를 사용합니다. 플로팅 창은 자기 장식을 그대로 유지합니다.
ui-unavailable-workspace-move = 이 시스템에는 창을 다른 작업 공간으로 옮기는 방법이 없어 사용할 수 없습니다.
ui-workspace-assignments-unsupported = 창 시스템이 Tessera가 창을 작업 공간으로 보내는 것을 허용하지 않으므로 작업 공간 지정은 제공되지 않습니다.
ui-decorations-refused-client-side = { $count ->
   *[other] 정리된 창 { $count }개가 제목 표시줄을 유지합니다. 자체 제목 표시줄을 그리는 창입니다.
}
ui-decorations-refused-fullscreen = { $count ->
   *[other] 정리된 창 { $count }개가 전체 화면인 동안 창 장식을 유지하며, 나중에 숨겨집니다.
}
ui-decorations-refused-shaped = { $count ->
   *[other] 정리된 창 { $count }개가 창 장식을 유지합니다. 비정형 창이라서 창 관리자가 이러한 창의 장식을 변경하지 않습니다.
}
ui-decorations-refused-window-type = { $count ->
   *[other] 정리된 창 { $count }개는 창 관리자가 장식을 적용하지 않는 유형입니다(데스크톱, 독 또는 스플래시).
}

# Layouts preferences pane
ui-label-add-layout = 레이아웃 추가
ui-button-add-layout = 레이아웃 추가…
ui-layouts-added = { $name }을(를) 순환의 끝에 추가했습니다.
ui-label-remove-layout = { $name }을(를) 순환에서 제거
ui-label-move-layout = { $name } 이동
ui-layouts-move = 이동…
ui-layouts-move-start = 처음으로 이동
ui-layouts-move-earlier = 앞으로 이동
ui-layouts-move-later = 뒤로 이동
ui-layouts-move-end = 끝으로 이동
ui-label-open-custom-layouts-folder = 레이아웃 폴더
ui-layouts-custom-error-title = 사용자 지정 레이아웃 오류
ui-button-open-custom-layouts-folder = 폴더 열기
ui-button-relaunch-now = 지금 다시 시작
ui-label-test-notification = 알림 테스트
ui-help-test-notification = 고른 위치에 지금 샘플 알림을 표시합니다.
ui-button-test-notification = 알림 테스트
ui-test-notification-message = Tessera 알림은 이렇게 표시됩니다.
ui-label-window-resize-interval = 크기 조절 단계
ui-tooltip-window-resize-interval = 단축키가 주 영역을 확대하거나 축소하는 크기입니다.
error-ui-window-resize-interval = 1에서 100 사이의 백분율을 입력하세요.

# Floating preferences pane
ui-label-floating-is-blacklist = 규칙이 없는 창
ui-label-float-small-windows = 작은 창 플로팅으로 전환
ui-tooltip-float-small-windows = 모든 애플리케이션에 적용됩니다. 너비와 높이가 모두 값보다 작아야 합니다. 배치 최솟값은 { ui-tab-layouts } → { ui-label-window-minimum-width }에 있습니다.

# Mouse preferences pane
ui-label-mouse-follows-focus = 포인터를 활성화된 창으로 이동
ui-tooltip-mouse-follows-focus = 키보드로 창을 바꾸면 포인터가 그 창의 가운데로 이동합니다.
ui-label-focus-follows-mouse = 포인터 아래의 창 활성화
ui-tooltip-focus-follows-mouse = 창 위에 포인터를 올리면 입력할 곳이 바뀝니다.
ui-label-mouse-swaps-windows = 창을 끌 때 위치 교환
ui-tooltip-mouse-swaps-windows = 다른 창 위에 놓으면 두 창의 자리가 바뀝니다.
ui-label-mouse-resizes-windows = 가장자리를 끌 때 분할 조정
ui-button-open-shortcuts = 단축키 열기
ui-tooltip-mouse-resizes-windows = 창 사이의 경계가 끌기를 따라 움직입니다.
ui-diagram-mouse-follows-focus = 포인터가 활성화된 창의 가운데로 이동합니다.
ui-diagram-focus-follows-mouse = 포인터 아래의 창이 클릭 없이 활성 창이 됩니다.
ui-diagram-mouse-swaps-windows = 두 창이 서로 자리를 바꿉니다.
ui-diagram-mouse-resizes-windows = 두 창 사이의 분할선이 움직입니다.

# Debug preferences pane
ui-label-show-debug-info = 디버그 정보 표시
ui-tooltip-show-debug-info = 로그에 추가 기술 정보를 남깁니다.
ui-button-copy-debug-info = 보고서 복사
ui-tooltip-copy-debug-info = 시스템, 디스플레이, 레이아웃 진단 데이터를 클립보드에 복사합니다
ui-preferences-unconnected = 이 설정은 아직 현재 세션에 연결되지 않았습니다. 변경 사항을 저장할 수 없습니다.
error-ui-preference-number = 0에서 4294967295 사이의 정수를 입력하세요.
error-ui-adwaita-init-failed = libadwaita를 초기화하지 못했습니다: { $reason }
error-notification-unsupported-platform = 이 플랫폼에서는 시스템 알림이 지원되지 않습니다
error-notification-hud-unavailable = HUD 알림 오버레이를 사용할 수 없습니다
error-notification-delivery-failed = 알림을 전달하지 못했습니다 ({ $reason })
error-notification-server-silent = 알림 서버가 마지막 전달에 응답하지 않았습니다
ui-hint-screen-padding-asymmetric = 화면 여백이 방향마다 달라 설정된 값 그대로 표시되며 여기에서 편집할 수 없습니다. 변경하려면 설정 파일을 편집하세요.
ui-label-floating-applications = 애플리케이션 클래스 패턴
error-ui-rule-empty = 제목을 추가하기 전에 비어 있지 않은 패턴을 입력하고 애플리케이션을 선택하세요.
ui-debug-no-snapshot = 이번 세션에서 제공한 진단 스냅샷이 없습니다.
ui-feedback-retry = 다시 시도
ui-feedback-retry-saved = 저장했습니다.
ui-change-no-answer = 세션이 제때 응답하지 않아 변경 사항이 적용되지 않았습니다.
ui-toast-tiling-on = 창 정리를 켰습니다.
ui-toast-tiling-off = 창 정리를 껐습니다.
ui-feedback-retry-failed = 아직 저장되지 않았습니다.
ui-feedback-not-saved = 저장할 수 없습니다
ui-feedback-not-saved-detail-hint = 변경 사항은 화면에 남아 있지만 아직 저장되지 않았습니다. 이유는 정보 및 진단에 있습니다.
ui-feedback-not-saved-toast = 저장할 수 없습니다. 변경 사항은 지금 적용되지만 아직 기록되지 않았습니다.
ui-feedback-rule-not-saved-toast = 저장할 수 없습니다. 규칙은 이전과 같습니다.
ui-preference-draft-not-saved = 저장되거나 확정되지 않았습니다. 이 컨트롤에 표시된 값은 적용되지 않은 초안입니다.
ui-preference-pending = { $control }: { ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = <Control><Alt>Return과 같은 GTK 키 조합을 사용하세요. 명령을 끄려면 필드를 비우세요.
ui-shortcut-disabled = 사용 안 함
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = 시프트
ui-key-super = Super
ui-key-win = Win
ui-key-space = 스페이스
ui-key-return = 엔터
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = 백스페이스
ui-key-delete = 삭제
ui-key-insert = 삽입
ui-key-home = 홈
ui-key-end = 엔드
ui-key-page-up = 페이지 업
ui-key-page-down = 페이지 다운
ui-shortcut-change = 변경
ui-shortcut-disable = 사용 안 함
ui-shortcut-dialog-restore = 기본값 복원
ui-shortcuts-filter = 단축키 검색
ui-shortcuts-filter-placeholder = 예: 레이아웃 또는 스페이스
ui-shortcuts-group-layouts = 레이아웃
ui-shortcuts-group-windows = 창
ui-shortcuts-group-monitors = 디스플레이
ui-shortcuts-group-areas = 작업 공간
ui-shortcuts-group-session = 세션
ui-shortcuts-group-conflicts = 충돌
ui-shortcuts-not-registered-title = 단축키가 등록되지 않음
ui-shortcuts-not-registered = 단축키가 데스크톱에 등록되지 않아 충돌을 확인할 수 없으며 조합이 작동하지 않을 수 있습니다.
ui-shortcuts-integration-disconnected = 창 관리자 통합이 연결 해제되었습니다. 변경 사항은 저장되었으며 다시 연결되면 단축키가 다시 등록됩니다.
ui-shortcuts-filter-all = 모두
ui-shortcuts-filter-primary = 주요
ui-shortcuts-filter-conflicts = 충돌 ({ $count })
ui-shortcuts-more = 더 보기…
ui-shortcuts-bases-title = 기본 조합
ui-shortcuts-bases-summary = 단축키가 공유하는 보조 키
ui-shortcuts-bases-hint = 각 단축키는 기본 조합에 키 하나를 더한 것입니다. 기본 조합을 바꾸면 그것을 쓰는 모든 단축키가 한꺼번에 바뀝니다.
ui-shortcuts-base = 기본 조합 { $number }
ui-shortcuts-base-uses = { $count ->
       *[other] 단축키 { $count }개에서 사용 중.
    }
ui-shortcuts-base-unset = 설정되지 않았습니다. 키를 선택해 만드세요.
error-ui-modifier-group-empty = 기본 조합 { $number }에는 키가 하나 이상 필요합니다.
error-ui-modifier-group-in-use = 기본 조합 { $number }은(는) 아직 단축키에서 사용 중입니다: { $count }개.
error-ui-modifier-group-shift-only = 기본 조합에는 Ctrl, Alt 또는 Super가 필요합니다.
ui-shortcuts-empty-title = 단축키를 찾을 수 없음
ui-shortcuts-empty-hint = 다른 이름이나 키를 시도하세요.
ui-shortcuts-bases-note = 단축키가 공유하는 보조 키
ui-shortcut-change-for = { $action } 단축키 변경
ui-shortcut-disable-for = { $action } 단축키 사용 안 함
ui-shortcut-restore-default-for = { $action }의 기본 단축키로 복원
ui-shortcut-default-again = 다른 동작이 키를 사용하고 있어 기본 단축키로 되돌렸습니다: { $names }
ui-shortcut-announce-set = { $action } 단축키: { $combination }
ui-shortcut-announce-disabled = { $action } 단축키가 사용 안 함으로 설정되었습니다
ui-shortcut-collision-occupied = 이미 { $owner }에서 사용 중입니다.
ui-shortcut-collision-occupied-unknown = 이미 다른 애플리케이션에서 사용 중입니다.
ui-shortcut-collision-duplicate = 다른 Tessera 동작이 같은 조합을 사용하고 있습니다.
ui-shortcut-holder-other-app = 다른 애플리케이션
ui-shortcut-holder-tessera = 다른 Tessera 동작
ui-shortcut-collision-grabbed = 다른 애플리케이션이 이미 이 조합을 점유하고 있어 작동하지 않습니다.
ui-shortcut-collision-system = macOS가 이 조합을 시스템 단축키용으로 예약하고 있어 작동하지 않습니다.
ui-shortcut-collision-unmapped = 시스템이 이 키를 인식하지 못해 단축키가 작동하지 않습니다.
ui-shortcut-collision-absent = 현재 키보드 레이아웃에 이 키가 없어 단축키가 작동하지 않습니다.
ui-shortcut-collision-unmodified = 이 키는 문자를 입력하므로 GNOME에서는 Ctrl, Alt, Super 없이 전역 단축키로 쓸 수 없습니다. 설정 항목은 그대로 유지됩니다.
error-ui-shortcut-in-use = 이 조합은 이미 { $owner }에서 사용 중입니다.
error-ui-page-control-untitled = 페이지를 다시 만들 수 없습니다. 컨트롤 { $control }에 제목이 없습니다.
ui-command-cycle-layout = 다음 레이아웃으로 순환
ui-command-cycle-layout-backward = 이전 레이아웃으로 순환
ui-command-shrink-main = 주 영역 줄이기
ui-command-expand-main = 주 영역 넓히기
ui-command-increase-main = 주 영역의 창 늘리기
ui-command-decrease-main = 주 영역의 창 줄이기
ui-command-increase-window-max-count = 최대 창 개수 늘리기
ui-command-decrease-window-max-count = 최대 창 개수 줄이기
ui-command-custom = 사용자 지정 레이아웃 명령 { $number }
ui-command-focus-ccw = 이전 창으로 포커스 이동
ui-command-focus-cw = 다음 창으로 포커스 이동
ui-command-focus-main = 주 창으로 포커스 이동
ui-command-focus-screen-ccw = 이전 디스플레이로 포커스 이동
ui-command-focus-screen-cw = 다음 디스플레이로 포커스 이동
ui-command-swap-screen-ccw = 창을 이전 디스플레이로 이동
ui-command-swap-screen-cw = 창을 다음 디스플레이로 이동
ui-command-swap-ccw = 이전 창과 교환
ui-command-swap-cw = 다음 창과 교환
ui-command-swap-main = 주 창과 교환
ui-command-reevaluate-windows = 지금 창 다시 정리
ui-command-throw-space-left = 창을 왼쪽 작업 공간으로 이동
ui-command-throw-space-right = 창을 오른쪽 작업 공간으로 이동
ui-command-throw-space = 창을 작업 공간 { $number }(으)로 이동
ui-command-focus-screen = 디스플레이 { $number }(으)로 포커스 이동
ui-command-throw-screen = 창을 디스플레이 { $number }(으)로 이동
ui-command-toggle-float = 창을 플로팅하거나 정리
ui-command-toggle-sticky = 포커스된 창의 고정 전환
ui-command-display-current-layout = 현재 레이아웃 표시
ui-command-toggle-focus-follows-mouse = “포인터 아래의 창 활성화” 전환
ui-command-toggle-tiling = 창 정리 전환
ui-command-enable-tiling = 창 정리 켜기
ui-command-disable-tiling = 창 정리 끄기
ui-command-select-layout = { $layout } 레이아웃 선택
ui-command-select-tall-layout = 주 영역 왼쪽 사용
ui-command-select-wide-layout = 주 영역 위 사용
ui-command-select-maximized-layout = 최대화 사용
ui-command-select-column-layout = 여러 열 사용
ui-command-relaunch = Tessera 다시 시작

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = 일반
ui-nav-label-organization = 정리
ui-nav-label-input = 입력
ui-nav-search-placeholder = 설정 검색
ui-nav-search-label = 설정 검색
ui-nav-sections-label = 섹션
ui-nav-section-label = 섹션
ui-nav-back = 뒤로
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = 실행 취소
ui-nav-search-no-results = 찾은 항목이 없습니다.
ui-nav-search-no-results-hint = 다른 단어를 입력하거나 정보 및 진단에서 이 시스템이 허용하는 내용을 확인하세요.
ui-nav-search-nothing-found = 찾은 항목이 없습니다. 다른 단어를 입력하거나 정보 및 진단에서 이 시스템이 허용하는 내용을 확인하세요.
ui-nav-search-clear = 검색 지우기
ui-nav-result-in-section = 위치: { $section }
ui-nav-search-result-count = { $count ->
   *[other] 결과 { $count }개
}
ui-footer-autosave-notice = 유효한 변경 사항은 자동으로 저장됩니다

# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = 레이아웃 순환 순서와 각 레이아웃을 쓰는 곳.
ui-header-desc-shortcuts = Tessera의 모든 명령에 단축키를 지정할 수 있습니다. 동작이나 키로 검색하고, 기록은 해당 줄에서 바로 합니다.
ui-header-desc-mouse = 각 옵션은 어떤 일이 일어나는지 알려 줍니다. 모든 동작은 키보드로도 할 수 있습니다.

# Where an adjustment ends up
ui-destination-saved = 저장됨
ui-destination-session = 이번 세션
ui-destination-unavailable = 사용할 수 없음
ui-destination-saved-hint = 이 변경 사항은 설정 파일에 기록되며 다시 시작한 후에도 유지됩니다.
ui-destination-session-hint = 이 변경 사항은 실행 중인 세션에만 적용되며 다음에 시작할 때는 사라집니다.
ui-destination-unavailable-hint = 이 옵션은 아직 변경할 수 없으므로 현재 상태로 유지됩니다.

# macOS 손쉬운 사용 권한
ui-permissions-title = 권한
ui-permission-accessibility-title = 손쉬운 사용
ui-permission-accessibility-purpose = Tessera가 다른 앱의 창을 이동하고 크기를 조절하려면 손쉬운 사용 접근 권한이 필요합니다. 권한이 없으면 어떤 창도 건드리지 않습니다.
ui-permission-status = 상태: { $state }
ui-permission-state-granted = 허용됨
ui-permission-state-denied = 허용되지 않음
ui-permission-state-revoked = 취소됨
ui-permission-state-unknown = 알 수 없음
ui-permission-granted = 권한이 허용됨
ui-permission-granted-tiling-on = Tessera가 창을 정리하고 있습니다.
ui-permission-granted-tiling-off = 창 정리가 꺼져 있습니다. 켜려면 제목 막대의 스위치를 사용하세요.
ui-permission-revoked-hint = 시스템 설정에서 접근 권한이 취소되었습니다. 다시 허용될 때까지 창 관리가 일시 중지됩니다.
ui-permission-denied-hint = 이미 Tessera를 허용했는데도 계속 허용되지 않음으로 표시되면 개인정보 보호 및 보안 > 손쉬운 사용에서 Tessera를 제거한 뒤 다시 추가하세요.
ui-permission-denied-hint-override = 이미 Tessera를 허용했는데도 계속 허용되지 않음으로 표시되면 개인정보 보호 및 보안 > 시스템 및 앱 보호 기능 오버라이드에서 Tessera를 제거한 뒤 다시 추가하세요.
ui-permission-request = 접근 요청
ui-permission-open-settings = 시스템 설정 열기
ui-permission-benefit-arrange = 레이아웃에 맞춰 창을 이동하고 크기를 조절합니다
ui-permission-benefit-no-recording = 화면을 녹화하지 않습니다
ui-permission-benefit-local = 창 정보는 Mac 안에만 보관됩니다

# Section groups and states
ui-section-mouse-focus = 포커스와 포인터
ui-section-mouse-movement = 끌기
ui-section-destination-group = { $title }({ $destination })
ui-section-general-monitors = 디스플레이
ui-section-application-notifications = 안내
ui-section-application-language-look = 언어 및 모양
ui-section-application-startup-tray = 시작과 트레이
ui-section-spacing-between-windows = 창 사이
ui-section-spacing-screen-edges = 화면 가장자리
ui-section-spacing-usable-area = 사용 가능한 영역
ui-section-spacing-title-bars = 제목 표시줄
ui-fold-more-options = 추가 옵션
ui-fold-spacing-more-summary = 스마트 간격, 내장 디스플레이
ui-spacing-preview-description = 간격 예시 미리보기
ui-spacing-preview-alt = 미리보기: { $layout }, 여백 { $gap } { $unit }, 화면 가장자리 간격 { $edge } { $unit }
ui-hint-window-margin-stored = { $px } { $unit }로 저장되어 있습니다. 여백을 켜면 다시 적용됩니다.
ui-debug-report-settings = 설정
ui-section-debug-summary = 세션
ui-section-debug-details = 보고서
ui-section-layouts-cycle = 내 순환
ui-section-layouts-initial = 시작할 때
ui-section-layouts-new-windows = 새 창과 조정
ui-section-layouts-capacity = 창이 들어가지 않을 때
ui-section-layouts-monitors = 디스플레이
ui-section-layouts-custom = 사용자 지정 레이아웃
ui-layouts-fold-new-windows = 열리는 위치와 단축키 이동 단위
ui-layouts-fold-capacity = 한도와 처리 방법
ui-layouts-fold-custom = 스크립트 폴더
ui-label-initial-layout = 처음 레이아웃
ui-tooltip-initial-layout = 기억된 레이아웃이 없을 때 사용합니다.
ui-layouts-in-use = 사용 중
ui-layouts-cycle-order = { $keys } 순서
ui-layouts-add-row = + 레이아웃 추가…
ui-section-layouts-available = 사용 가능한 레이아웃
ui-layout-in-cycle = 이미 레이아웃 순환에 포함됨
ui-layout-mark-default = 기본값
ui-layout-preview-description = 레이아웃의 개략도입니다. 실제로 적용되는 창 배치가 아닙니다.
ui-section-layouts-preview = 미리 보기
ui-layouts-in-use-in = { $areas }에서 사용 중
ui-layout-tall-description = 메인 창은 왼쪽, 나머지는 오른쪽에 쌓습니다.
ui-layout-tall-right-description = 메인 창은 오른쪽, 나머지는 왼쪽에 쌓습니다.
ui-layout-wide-description = 메인 창은 위쪽, 나머지는 아래 한 줄에 놓습니다.
ui-layout-two-pane-description = 창 두 개를 나란히 놓고, 나머지는 두 번째 창 뒤에 둡니다.
ui-layout-two-pane-right-description = 메인 창은 오른쪽, 나머지 모두는 왼쪽을 나눠 씁니다.
ui-layout-three-column-left-description = 메인 창은 왼쪽 열, 나머지는 두 열로 나눕니다.
ui-layout-middle-wide-description = 메인 창은 가운데에, 나머지는 양쪽 열에 배치합니다.
ui-layout-three-column-right-description = 메인 창은 오른쪽 열, 나머지는 두 열로 나눕니다.
ui-layout-four-column-left-description = 4열이며 메인 창은 왼쪽에서 두 번째 열입니다.
ui-layout-four-column-right-description = 4열이며 메인 창은 왼쪽에서 세 번째 열입니다.
ui-layout-maximized-description = 한 번에 창 하나가 화면 전체를 차지합니다.
ui-layout-column-description = 창을 나란히 놓습니다. 주 영역이 앞쪽 창의 너비를 정합니다.
ui-layout-row-description = 창을 위아래로 쌓습니다. 주 영역이 앞쪽 창의 높이를 정합니다.
ui-layout-floating-description = 이 레이아웃에서는 Tessera가 창을 배치하지 않습니다.
ui-layout-widescreen-tall-description = 메인 창을 전체 높이의 열로 왼쪽에, 나머지는 오른쪽에 쌓습니다.
ui-layout-widescreen-tall-right-description = 메인 창을 전체 높이의 열로 오른쪽에, 나머지는 왼쪽에 쌓습니다.
ui-layout-bsp-description = 새 창마다 이전 창의 공간을 둘로 나눕니다.
ui-layout-grid-description = 모든 창이 화면을 똑같이 나눈 몫을 받습니다.
ui-layout-centered-description = 창이 하나면 가운데에, 여러 개면 메인 창을 가운데에 둡니다.
ui-layout-adaptive-columns-description = 열 수는 모니터의 실제 너비에 따라 정해집니다.
ui-section-empty-shortcuts = 이 명령에 지정된 단축키가 없습니다.

# Diagnostics
ui-debug-refresh = 진단 새로 고침
ui-debug-refreshed = 스냅샷을 새로 고쳤습니다.
ui-debug-copy-confirmed = 보고서를 클립보드에 복사했습니다.
ui-debug-privacy-warning = 이 보고서는 실행 중인 세션을 설명합니다: 버전, 환경, 세션 상태, 창 클래스, 지오메트리. 창 제목과 절대 경로는 절대 포함되지 않습니다.
ui-debug-snapshot-missing = 이 세션은 아직 스냅샷을 제공하지 않았습니다.
ui-debug-snapshot-collected = 실행 중인 세션에서 스냅샷을 수집했습니다.
ui-debug-snapshot-failed = 스냅샷을 수집할 수 없습니다. 아래 세부 정보는 대신 인터페이스를 설명합니다.
ui-section-debug-problems = 문제
ui-section-debug-recovery = 복구
ui-section-debug-advanced = 고급 로그
ui-debug-recovery-relaunch-keeps = 설정과 저장된 레이아웃은 유지되며, 창은 제자리로 돌아가고 Tessera가 다시 정리합니다.
ui-debug-recovery-reset-layouts-keeps = 레이아웃을 설정 파일에 정의된 대로 되돌리고 창을 다시 정리합니다. 설정과 파일은 그대로 유지됩니다.
ui-reset-layouts-confirm-title = 레이아웃을 복원할까요?
ui-reset-layouts-confirm-body = 순환 목록과 작업 공간의 레이아웃이 설정 파일에 정의된 대로 돌아갑니다. 규칙과 기타 환경설정은 그대로 유지됩니다.
ui-reset-layouts-confirm = 복원
ui-reset-layouts-cancel = 취소
ui-reset-layouts-done = 레이아웃을 복원했습니다. 규칙과 기타 환경설정은 유지되었습니다.
ui-debug-session-windows = 이 세션의 창: { $count }
ui-debug-session-row-layout = 레이아웃
ui-debug-session-row-windows = 정리된 창
ui-button-debug-open-shortcuts = 단축키에서 보기
ui-debug-conflicts-count = { $count ->
   *[other] 단축키 충돌 { $count }건
}
ui-debug-divergence-frame-mismatch = 창 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }: { $requested } 대신 { $observed }에 있습니다. { $exhausted ->
        [true] Tessera가 { $attempts ->
            *[other] { $attempts }번
        } 시도한 후 포기했습니다.
       *[other] 시도 { $attempts }.
    }
ui-debug-divergence-still-mapped = 창 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }: Tessera가 최소화했지만 아직 화면에 표시되어 있습니다. { $exhausted ->
        [true] Tessera가 { $attempts ->
            *[other] { $attempts }번
        } 시도한 후 포기했습니다.
       *[other] 시도 { $attempts }.
    }
ui-debug-divergence-wrong-workspace = 창 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }: { $expected } 대신 { $observed }에 있습니다. { $exhausted ->
        [true] Tessera가 { $attempts ->
            *[other] { $attempts }번
        } 시도한 후 포기했습니다.
       *[other] 시도 { $attempts }.
    }
ui-debug-divergence-missing = 창 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }에 대기 중인 요청이 있지만 더 이상 창 목록에 없습니다.
ui-debug-observation-stage-snapshot = 창 목록을 읽지 못했습니다: { $detail }
ui-debug-observation-stage-event-drain = 창 관리자 이벤트를 읽지 못했습니다: { $detail }
ui-debug-observation-stage-workspace-data = 작업 공간을 읽지 못했습니다: { $detail }
ui-debug-observation-stage-active-window = 활성 창을 읽지 못했습니다: { $detail }
ui-debug-observation-stage-lock-modifier-masks = 잠금 조합 키(Caps Lock, Num Lock)를 읽지 못했습니다: { $detail }
ui-debug-observation-stage-window-metadata = 창의 클래스와 유형을 읽지 못했습니다: { $detail }
ui-debug-observation-stage-work-area = 디스플레이의 작업 영역을 읽지 못했습니다: { $detail }
ui-debug-observation-stage-settle = 지오메트리 요청에 대한 응답을 읽지 못했습니다: { $detail }
ui-debug-observation-stage-integration = 창 관리자 연동에 연결할 수 없어 다시 응답할 때까지 창 정리를 중단했습니다: { $detail }
ui-debug-observation-stage-window-list = Tessera에 손쉬운 사용 권한이 있지만 다른 어떤 앱의 창도 읽지 못했습니다. 시스템 설정의 개인정보 보호 및 보안 > 손쉬운 사용에서 Tessera를 제거하고 Tessera를 다시 연 다음 권한을 다시 허용하세요.
ui-debug-observation-stage-window-list-override = Tessera에 손쉬운 사용 권한이 있지만 다른 어떤 앱의 창도 읽지 못했습니다. 시스템 설정의 개인정보 보호 및 보안 > 시스템 및 앱 보호 기능 오버라이드에서 Tessera를 제거하고 Tessera를 다시 연 다음 권한을 다시 허용하세요.
ui-debug-observation-stage-window-read = Tessera가 계속 실패하는 창({ $detail })을 읽을 수 없어 기다리기를 멈추고, 마지막으로 알려진 위치와 크기로 처리합니다. 창을 닫았다가 다시 열면 대개 해결됩니다.
ui-debug-operation-absent = 창 정리가 꺼져 있습니다. “{ $operation }” 기능을 이 세션에서 사용할 수 없습니다.
ui-operation-window-enumerate = 창 목록 조회
ui-operation-window-observe = 창 관찰
ui-operation-window-geometry-read = 창 위치 읽기
ui-operation-window-move = 창 이동
ui-operation-window-resize = 창 크기 조절
ui-operation-window-focus-read = 포커스된 창 읽기
ui-operation-output-enumerate = 디스플레이 목록 조회
ui-operation-output-geometry-read = 디스플레이 위치 읽기
ui-operation-output-observe = 디스플레이 관찰
ui-debug-config-preferences-undecodable = 저장된 환경설정을 읽을 수 없어 기본값을 표시합니다. 저장된 값은 그대로 유지됩니다.
ui-debug-config-bindings-undecodable = 저장된 단축키를 읽을 수 없어 아무것도 표시하지 않습니다. 저장된 값은 그대로 유지됩니다.
ui-debug-workspace-index-out-of-range = 저장된 레이아웃이 이 데스크톱에 없는 작업 공간 인덱스 { $index }을(를) 지정하고 있어 무시됩니다.
ui-debug-workspace-assignment-out-of-range = 창 { $window }의 작업 공간 인덱스 { $index }이 이 데스크톱에 없습니다.
ui-debug-workspace-assignment-without-workspaces = 창 { $window }의 모니터는 모든 작업 공간에 같은 창을 표시합니다.
ui-debug-rule-monitor-unavailable = 규칙에서 창 { $window }을 지정한 모니터로 옮기지 못했습니다.
ui-debug-rule-workspace-unavailable = 규칙에서 창 { $window }을 지정한 작업 공간으로 옮기지 못했습니다.
ui-debug-rule-monitor-ambiguous = 창 { $window }의 규칙과 일치하는 연결된 모니터가 여러 개입니다.

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = 간격 여백
ui-search-synonym-panels = 막대 패널 독 겹침 가림
ui-search-synonym-margins = 바깥여백 여백 마진
ui-search-synonym-monitors = 모니터 디스플레이 화면 출력
ui-search-synonym-layouts = 레이아웃 배치
ui-search-synonym-shortcuts = 단축키 키보드
ui-search-synonym-floating = 플로팅 떠있는
ui-search-synonym-mouse = 마우스
ui-search-synonym-debug = 디버그 진단
ui-search-synonym-padding = 여백 패딩
ui-search-synonym-padding-sides = 위 오른쪽 아래 왼쪽 화면 여백 위쪽 아래쪽 왼쪽
ui-search-synonym-cycle = 순환
ui-search-synonym-language = 언어 로캘 번역
ui-search-synonym-notifications = 알림 hud
ui-search-synonym-overflow = 초과 처리방식 정책
ui-search-synonym-overflow-warning = 초과 경고 알림 안내
ui-search-synonym-tiling = 타일 타일링 바둑판
ui-search-synonym-main-area = 주 영역 메인 영역 메인 패널 마스터
ui-search-synonym-workspaces = 작업 공간 워크스페이스 가상 데스크톱

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = 영역 간 창 이동
ui-search-entry-move-between-monitors = 디스플레이 간 창 이동
ui-search-entry-follow-to-area = 대상 영역으로 함께 이동
ui-search-entry-layouts-cycle = 레이아웃 순환
ui-search-entry-test-rule = 열린 창으로 규칙 테스트
ui-search-entry-area-rules-order = 영역 규칙 순서
ui-search-entry-window-margins = 창 사이 여백
ui-search-entry-reserved-area = 패널이 예약한 영역
ui-search-entry-swap-on-drag = 끌 때 위치 교환
ui-search-entry-tray-icon = 트레이 아이콘
ui-search-entry-notices = 알림 및 화면 표시
ui-search-entry-notice-duration = 화면 알림 표시 시간
ui-search-entry-version-environment = 버전 및 환경
ui-search-entry-restore-layouts = 레이아웃 복원

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = 다른 디스플레이로 이동
ui-overflow-policy-float = 플로팅으로 두기
ui-overflow-policy-shrink-neighbors = 이웃 창 줄이기
ui-overflow-policy-minimize = 최소화
ui-overflow-policy-label = 제한 초과 시
ui-overflow-hud-warning-label = 제한에 도달하면 경고
ui-overflow-policy-help = 남는 창을 어떻게 할지.
ui-overflow-hud-warning-help = 이 동작이 적용될 때 알림을 표시합니다.
hud-overflow-applied = 창 개수 제한에 도달했습니다: { $window }에 { $policy } 적용됨
hud-size-limit-floated = { $window } 창이 크기 제한에 맞지 않아 플로팅 상태가 되었습니다
hud-windows-do-not-fit = 디스플레이 { $output }의 창이 모두 들어가지 않습니다
hud-minimum-size-does-not-fit = 환경설정의 최소 창 크기가 디스플레이 { $output }에 맞지 않습니다
hud-resize-clamped = { $window } 창이 크기 제한에 도달했습니다
hud-reorganized = 창 { $count }개가 제자리에 있습니다
hud-reorganized-nothing = 창이 이미 제자리에 있습니다
hud-reorganized-returned = 레이아웃으로 돌아옴: { $windows }
hud-reorganized-waiting = 레이아웃에 공간 없음: { $windows }
hud-reorganized-blocked = 디스플레이 { $output } 정리 안 됨: { $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = 열려 있는 창을 찾을 수 없습니다.
ui-window-picker-unsupported = 이 창 시스템은 열려 있는 창을 나열할 수 없습니다. 애플리케이션(클래스, 번들 ID 또는 이름)을 직접 입력하세요.
ui-window-picker-failed = 열려 있는 창을 읽을 수 없습니다. { $detail }
ui-window-list-error-window-gone = 읽는 동안 창이 닫혔습니다. 다시 시도하세요.
ui-window-list-error-protocol = 창 시스템이 { $operation } 요청에 응답하지 않았습니다: { $detail }
ui-window-list-error-malformed = 창이 잘못된 { $property } 속성을 게시했습니다: { $detail }
ui-window-list-error-other = 창 시스템에서 오류가 보고되었습니다: { $detail }
ui-window-picker-no-title = (표시된 제목 없음)
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = 창 클릭
ui-tooltip-pick-by-click = 아무 창이나 클릭하면 해당 애플리케이션 클래스가 입력됩니다. Esc를 누르면 취소되며, { $seconds ->
        *[other] { $seconds }초
    } 후에는 선택이 중단됩니다.
ui-click-pick-waiting = 선택할 창을 클릭하세요… Esc를 누르면 취소됩니다.
ui-click-pick-cancelled = 선택된 창이 없습니다.
ui-click-pick-failed = 창을 선택할 수 없습니다. { $detail }
ui-click-pick-unnamed = 이 창은 애플리케이션 이름을 알리지 않습니다.
ui-click-pick-picked = 클릭으로 창을 선택했습니다: { $app }. Esc를 눌렀다면 선택이 취소되었을 것입니다.

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = 단축키 충돌: { $chord }은(는) 이미 { $command }에 지정되어 있습니다
log-warning-events-session-invalidated = 세션이 무효화되었습니다. 검증된 스냅샷이 도착할 때까지 창 정리가 중단됩니다
log-warning-effects-dropped-session-resync = 지금은 창이 정리되지 않습니다. 세션이 바뀐 뒤 Tessera가 창을 다시 읽기를 기다리고 있습니다. 저절로 다시 시작됩니다.
log-warning-events-permission-revoked = 손쉬운 사용 권한이 취소되었습니다. 다시 허용될 때까지 창 관리가 일시 중지됩니다
log-info-events-permission-granted = 손쉬운 사용 권한이 허용되었습니다. 창 관리를 다시 시작합니다
log-warning-events-backend-reopen-failed = 권한 변경 후 창 관리 백엔드를 다시 열 수 없었습니다
log-info-backend-experimental = 이 창 관리 백엔드는 실험적이며 아직 지원되지 않습니다
log-warning-shortcut-collision-duplicate = 단축키 충돌: { $chord }이(가) 둘 이상의 Tessera 동작에 지정되어 있습니다
log-warning-shortcut-collision-grabbed = 단축키 충돌: { $chord }은(는) 이미 다른 애플리케이션에서 사용 중입니다
log-warning-shortcut-collision-system = 단축키 충돌: { $chord }은(는) 시스템 단축키용으로 예약되어 있습니다
log-warning-shortcut-collision-unresolved = 단축키 충돌: { $chord }을(를) 등록할 수 없습니다: { $reason }
log-warning-shortcut-unresolved-unmapped = 키에 알려진 keysym이 없습니다
log-warning-shortcut-unresolved-absent = 현재 키보드 맵에 해당 키가 없습니다
log-warning-shortcut-unresolved-unmodified = 이 키는 문자를 입력하며 Ctrl, Alt, Super가 없습니다(GNOME에서 지원되지 않음)

ui-label-per-workspace-layouts = 작업 공간마다 레이아웃 기억
ui-label-workspace-assignments = 창 작업 공간 지정
ui-label-assignment-id = 애플리케이션

ui-help-workspace-layouts = 각 작업 공간은 자체 선택을 이어서 사용합니다.
ui-disabled-per-workspace-layouts = 이 작업 공간의 레이아웃을 고르려면 “{ ui-label-per-workspace-layouts }” 옵션을 켜세요.
error-ui-provider-no-display = 디스플레이 없음: DISPLAY 및 WAYLAND_DISPLAY가 설정되지 않았습니다
error-ui-provider-winui-runtime-files-missing = WinUI 3 런타임 파일이 실행 파일 옆에 없습니다
error-ui-provider-winui-framework-not-installed = WinUI 3 런타임이 설치되어 있지 않습니다
error-ui-provider-not-compiled = 이 플랫폼의 제공자가 이 빌드에 컴파일되어 있지 않습니다
error-ui-provider-iced-renderers-failed = GPU 및 소프트웨어 렌더러를 모두 시작할 수 없습니다
error-ui-provider-adwaita-cannot-load = { $path }을(를) 불러올 수 없습니다: { $error }
error-ui-provider-adwaita-no-version = { $path }에 버전 정보가 없습니다: { $error }
error-ui-provider-adwaita-too-old = libadwaita { $found }이(가) 최소 버전 { $minimum }보다 오래되었습니다
error-ui-provider-adwaita-lacks = libadwaita { $version }에 { $name }이(가) 없습니다
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname }이(가) 시스템 라이브러리 디렉터리에 없습니다. 권한이 상승된 프로세스는 그곳만 검색합니다
error-ui-provider-adwaita-unsafe = libadwaita 위치 { $path }은(는) { $fault ->
    [writable] 그룹 또는 모든 사용자가 쓸 수 있어서
    [owner] 다른 사용자의 소유라서
   *[kind] 필요한 종류의 파일 시스템 개체가 아니어서
} 열지 않았습니다
error-ui-provider-plugin-missing = UI 플러그인 { $path }이(가) 설치되어 있지 않습니다
error-ui-provider-plugin-cannot-load = UI 플러그인 { $path }을(를) 불러올 수 없습니다: { $error }
error-ui-provider-plugin-entry-no-header = UI 플러그인 진입 함수가 헤더를 반환하지 않았습니다
error-ui-provider-plugin-entry-unaligned-header = UI 플러그인 진입 함수가 정렬되지 않은 헤더를 반환했습니다
error-ui-provider-plugin-entry-invalid-factories = UI 플러그인 진입 함수가 유효하지 않은 팩토리를 반환했습니다
error-ui-provider-plugin-mismatch = UI 플러그인 { $path }은(는) { $found }이지만 이 빌드에는 { $expected }이(가) 필요합니다
error-ui-provider-plugin-unsafe = UI 플러그인 위치 { $path }을(를) 열지 않았습니다. 이유: { $fault ->
        [writable] 그룹 또는 모든 사용자가 쓸 수 있습니다
        [owner] 다른 사용자의 소유입니다
       *[kind] 필요한 종류의 파일 시스템 개체가 아닙니다
    }
error-ui-provider-not-desktop-toolkit = { $desktop } 데스크톱의 툴킷이 아닙니다
error-ui-provider-not-desktop-toolkit-unnamed = 이 세션의 툴킷이 아닙니다 (세션이 데스크톱을 알려 주지 않습니다)
error-ui-macos-preferences-open = 환경설정 창을 열 수 없습니다: { $reason }
log-ui-windows-tray-menu-build-failed = 트레이 메뉴를 만들 수 없습니다: { $detail }
error-ui-macos-preferences-main-thread = 환경설정 창에는 메인 스레드가 필요합니다
error-ui-macos-preview-main-thread = 미리보기에는 메인 스레드가 필요합니다
error-ui-macos-preview-bitmap = 미리보기 비트맵을 할당할 수 없습니다
error-ui-macos-preview-png = 미리보기 PNG를 인코딩할 수 없습니다
error-ui-macos-preview-write = 미리보기 PNG를 쓸 수 없습니다 ({ $reason })
error-ui-adwaita-no-color-scheme = AdwStyleManager에 color-scheme 속성이 없습니다
error-ui-adwaita-no-color-scheme-value = AdwColorScheme에 값 {$nick}이(가) 없습니다
error-ui-adwaita-missing-symbol = libadwaita에 심볼 {$symbol}이(가) 없습니다
error-ui-win32-runtime-window-create = 런타임 창을 만들 수 없습니다
error-ui-win32-no-runtime-window = 인터페이스를 깨울 런타임 창이 없습니다
error-ui-macos-pasteboard-refused = 클립보드가 텍스트를 거부했습니다
error-ui-macos-pasteboard-unavailable = 클립보드에는 macOS 호스트가 필요합니다
error-ui-macos-preferences-unavailable = AppKit 환경설정 창은 macOS에서만 사용할 수 있습니다
error-ui-macos-run-loop-descriptor = 실행 루프가 디스크립터를 감시할 수 없습니다(CFFileDescriptorCreate 실패)
error-ui-macos-run-loop-source = 실행 루프가 디스크립터를 감시할 수 없습니다(CFFileDescriptorCreateRunLoopSource 실패)
error-ui-macos-no-run-loop = 현재 실행 루프가 없습니다
error-ui-macos-status-item-main-thread = 상태 항목은 메인 스레드에서 만들어야 합니다
error-ui-macos-status-symbol-missing = 메뉴 막대 아이콘 이미지 `{ $name }`을(를) 읽을 수 없습니다
error-ui-macos-status-item-no-button = 상태 항목에 버튼이 없습니다
error-ui-win32-clipboard-lock = 클립보드 블록을 잠글 수 없습니다
error-ui-qt-watch-refused = Qt가 디스크립터를 감시할 수 없습니다
error-ui-adwaita-gtk-not-initialized = 이 스레드에서 GTK가 초기화되지 않았습니다
error-ui-adwaita-style-manager-null = adw_style_manager_get_default가 null을 반환했습니다
log-ui-provider-adwaita-left-out = libadwaita 모양을 제외합니다: { $reason }
log-ui-provider-portal-unavailable = 데스크톱 모양 포털을 사용할 수 없습니다. GTK 테마를 사용합니다
log-warning-app-descriptor-duplicate = 백엔드 디스크립터를 복제할 수 없습니다. 대신 폴링합니다
log-warning-app-descriptor-watch = 백엔드 디스크립터를 감시할 수 없습니다. 대신 폴링합니다
log-warning-app-wake-channel-duplicate = 깨우기 채널을 복제할 수 없습니다. 스레드 간 입력은 하트비트를 기다립니다
log-warning-app-wake-channel-watch = 깨우기 채널을 감시할 수 없습니다. 스레드 간 입력은 하트비트를 기다립니다
log-warning-app-backend-retry = 백엔드 조정에 실패했습니다. 다시 시도합니다
log-warning-app-tray-unavailable = 트레이를 사용할 수 없습니다. 트레이 없이 계속합니다
log-warning-app-autostart-state-unreadable = 자동 시작 상태를 읽을 수 없습니다
log-warning-decorations-change-failed = 창 장식 변경에 실패했습니다
log-warning-decorations-restore-forgotten-failed = 잊힌 창의 창 장식 복원에 실패했습니다
log-warning-decorations-release-failed = 창 장식 해제에 실패했습니다
log-warning-decorations-hold-frames-snapshot-failed = 창 장식을 복원한 후 프레임이 유지되지 않았습니다
log-warning-decorations-hold-frames-reconcile-failed = 창 장식을 복원한 후 프레임이 유지되지 않았습니다
log-warning-decorations-fullscreen-unfinished-at-exit = 종료 시 전체 화면 창의 창 장식 처리가 끝나지 않았습니다
log-warning-decorations-restore-failed = 창의 창 장식을 복원할 수 없습니다
log-warning-decorations-restore-no-frame = 창의 프레임이 제때 나타나지 않았습니다. 저장된 힌트는 이후 복원을 위해 남습니다
log-warning-preferences-create-dir-failed = 레이아웃 폴더를 만들 수 없습니다
log-warning-preferences-open-folder-failed = 파일 관리자에서 폴더를 열 수 없습니다
log-warning-diagnostics-observation-failed = 관찰에 실패했습니다
log-warning-effects-transient-tiling-failed = 일시적 창 정리 효과에 실패했습니다
log-warning-events-shortcut-names-no-command = 단축키에 명령이 지정되어 있지 않습니다
log-warning-events-shortcut-reregister-failed = 단축키 재등록에 실패했습니다
log-warning-events-shortcut-needs-accessibility = 단축키를 무시했습니다: 손쉬운 사용 권한이 없습니다(시스템 설정 > 개인정보 보호 및 보안 > 손쉬운 사용)
log-warning-events-shortcut-needs-accessibility-override = 단축키를 무시했습니다: 손쉬운 사용 권한이 없습니다(시스템 설정 > 개인정보 보호 및 보안 > 시스템 및 앱 보호 기능 오버라이드)
log-warning-events-mouse-swap-failed = 마우스 교환에 실패했습니다
log-warning-events-mouse-resize-failed = 마우스 크기 조정에 실패했습니다
log-debug-events-ignored-stale-shortcut-event = 오래된 단축키 이벤트를 무시했습니다
log-debug-events-ignored-stale-geometry-outcome = 오래된 지오메트리 결과를 무시했습니다
log-debug-events-ignored-focus-for-vanished-window = 사라진 창에 대한 포커스를 무시했습니다
log-debug-events-pointer-resize-received = 포인터 크기 조절을 받았습니다
log-debug-events-pointer-resize-ignored = 포인터 크기 조절을 무시했습니다: 같은 묶음에 더 나중의 크기 조절이 있습니다
log-debug-events-pointer-resize-applied = 포인터 크기 조절을 분할에 적용했습니다
log-debug-events-pointer-resize-ratio = 포인터 크기 조절이 메인 창 비율을 권장합니다
log-debug-events-pointer-resize-kept = 크기 조절된 프레임을 재현하는 비율이 없어 레이아웃을 유지했습니다
log-debug-hud-pointer-unreadable = 포인터 위치를 읽을 수 없어 화면 알림은 이를 쓰지 않고 화면을 고릅니다
log-debug-overflow-learned-window-minimum-size = 창의 최소 크기를 확인했습니다
log-debug-overflow-learned-window-size-ceiling = 창 크기의 상한을 확인했습니다
log-debug-overflow-dropped-window-size-ceiling = 확인한 창 크기 상한을 해제했습니다
log-warning-overflow-ignored-move = 초과 이동을 무시했습니다
log-warning-pick-cancel-failed = 클릭하여 선택을 취소할 수 없습니다
log-warning-kwin-origin-uid-unreadable = KWin 출처 확인이 이 프로세스의 uid를 읽을 수 없어 KWin 통합을 계속 사용할 수 없습니다
log-warning-shortcuts-action-unsupported = 알 수 없는 단축키 동작입니다
log-warning-startup-no-wake-channel = 깨우기 채널 없음. 트레이와 시그널은 다음 틱을 기다립니다
log-warning-hud-placement-unsupported = 이 세션에서는 화면 알림의 위치를 지정할 수 없습니다. 컴포지터가 놓는 위치에 표시됩니다
log-warning-hud-above-unsupported = 이 세션에서는 화면 알림을 다른 창 위에 유지할 수 없습니다. 다른 창과 같은 방식으로 쌓입니다
log-warning-startup-first-layout-pass-failed = 첫 레이아웃 처리에 실패했습니다. 준비 완료는 이후 시도를 기다립니다
log-warning-kwin-hello-unverified = { $peer }에서 온 KWin 스크립트의 Hello를 거부했습니다. 호출자가 KWin임이 확인되지 않았습니다: { $detail }
log-warning-kwin-hello-incompatible = { $peer }에서 온 KWin 스크립트의 Hello를 거부했습니다. 호환되지 않는 상대입니다: { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = 명령줄을 구문 분석함
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = 사라진 창에 대한 보정을 건너뜀
log-debug-effects-divergence = 조정 불일치 관찰됨
log-debug-effects-correction-sent = 창 관리자에 보정 전송됨
log-debug-effects-give-up = 창 명령에 대한 조정 포기함
log-debug-effects-pending-confirmation = 프레임 명령 전달됨, 확인 대기 중
log-debug-effects-clamp-explained = 창 관리자에 의해 제한된 프레임 설명됨
log-debug-effects-settle-outcome = 창 관리자에 의해 지오메트리 요청 확정됨
log-debug-effects-relayout = 관찰된 틱이 남긴 재배치, 모든 디스플레이 재정리
log-debug-effects-output-plan = 디스플레이에 할당된 프레임 계획
log-debug-feedback-relayout-rate = 최근 1초 동안의 재배치 원인
log-debug-feedback-output-change = 프레임 지시가 충족되지 않은 상태에서 창의 디스플레이가 바뀜
log-debug-feedback-short-lived = 정리된 창이 수락 직후 사라짐
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = 지오메트리 요청이 사용할 수 있는 관찰 결과를 반환하지 않음
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = 코어 디스플레이 식별자 공간이 소진됨
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = 단축키 설정에 정의되지 않은 조합 키 그룹 { $modifier }이(가) 지정됨
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = 단축키 설정에 알 수 없는 단축키 조합 키 { $modifier }이(가) 사용됨
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = 단축키 { $operation }이(가) 확인 대기 중 ({ $id })
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = 단축키 { $operation }이(가) 거부됨 ({ $reason })
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = 단축키 { $operation }은(는) 지원되지 않음 ({ $reason })
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = 단축키 { $operation }이(가) 일부만 적용됨 ({ $detail })
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = 잘못되었거나 지원되지 않는 단축키 가속기 키
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = 다른 지정을 변경하지 않고는 이 단축키를 나타낼 수 있는 미사용 조합 키 그룹이 없음
error-config-shortcut-update-failed = 단축키 업데이트 실패: { $registration }, 설정 되돌리기: { $config }, 활성 단축키 되돌리기: { $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = 이 창 관리자는 단축키를 등록할 수 없어 단축키가 저장되지 않았습니다.
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = 되돌리기 성공
# An observation record naming the output whose geometry failed.
error-observation-output-failed = 디스플레이 { $id }: { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = 창 { $id }: { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = 백엔드가 창 메타데이터를 제공하지 않아 창 규칙과 작업 공간 할당이 일치할 수 없음
# A folder path does not name an existing directory.
error-ui-folder-not-directory = 디렉터리가 아님
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = 전달 실패로 보고됨
error-app-ui-no-provider-available = 이 세션을 처리할 수 있는 사용자 인터페이스 제공자가 없음
error-ui-winui-run = WinUI 3 인터페이스를 시작할 수 없습니다 ({ $reason })
error-ui-winui-callback-panicked = WinUI 3 콜백이 예기치 않게 실패했습니다 ({ $reason })
error-ui-win32-hud-open = HUD 창을 열 수 없음 ({ $reason })
error-ui-qt-preferences-open = 설정 창을 열 수 없음 ({ $reason })
error-ui-qt-hud-open = HUD 창을 열 수 없음 ({ $reason })
error-ui-qt-qml-engine-not-running = QML 엔진이 실행 중이 아닙니다

# About section
ui-tab-about-diagnostics = 정보 및 진단
ui-header-desc-about = 버전, 이 시스템에서 할 수 있는 것, 문제가 생겼을 때 할 일.
ui-search-synonym-about = 정보 버전 라이선스
ui-search-synonym-environment = 환경 데스크톱 wayland x11 컴포지터
ui-tab-spacing = 간격
ui-header-desc-spacing = 창 사이 간격, 화면 가장자리, 제목 표시줄.
ui-header-desc-spacing-no-title-bars = 창 사이 간격과 화면 가장자리.
ui-search-synonym-appearance = 모양 스타일 테마 인터페이스
ui-label-ui-style = 환경 설정 스타일
ui-tooltip-ui-style = 이 창에서 사용하는 컨트롤 세트입니다.
ui-style-next-start = 다음에 Tessera를 시작할 때 적용됩니다.
ui-ui-style-auto = 자동(이 데스크톱에 가장 적합)
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = 버전
ui-label-about-license = 라이선스
ui-label-about-interface = 인터페이스
ui-label-about-session = 환경
ui-label-about-window-manager = 창 관리자
ui-label-about-language = 언어
ui-section-about-system = 이 시스템
ui-button-about-view-license = 라이선스 보기
ui-button-about-third-party-licenses = 서드파티 라이선스
ui-button-about-copy = 버전 및 환경 복사
ui-about-copy-confirmed = 버전 및 환경을 클립보드에 복사했습니다.
ui-about-unknown = 보고되지 않음
ui-about-gnome-shell-extension = GNOME Shell (Tessera 확장 프로그램)
ui-about-kwin-script = KWin (Tessera 스크립트)
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — 보고서
ui-report-interface = 인터페이스: { $value }
ui-report-session = 세션: { $value }
ui-report-tiling-on = 창 정리: 켜짐
ui-report-tiling-off = 창 정리: 꺼짐
ui-report-monitors = 디스플레이: { $count }
ui-report-windows = 창: { $count }
ui-report-rules = 규칙: { $count }
ui-report-cycle = 순환: { $layouts }
ui-report-capability-available = { $capability }: 사용 가능
ui-report-capability-unavailable = { $capability }: 사용할 수 없음
ui-report-capability-workspaces = 작업 공간 (목록 및 이동)
ui-report-capability-click-picker = 한 번 클릭으로 창 선택
ui-report-capability-tray = 트레이 아이콘
ui-report-capability-agents = AI 에이전트 브리지
ui-report-privacy = 창 제목과 경로는 포함하지 않습니다.
error-mcp-listen-failed = MCP 리스너를 시작할 수 없음
ui-preferences-mcp-enabled = 에이전트 연결 허용
ui-preferences-mcp-off-hint = Tessera는 에이전트용 연결을 열지 않습니다.
ui-preferences-mcp-mode = 에이전트가 할 수 있는 일
ui-preferences-mcp-mode-read-only = 읽기 전용
ui-preferences-mcp-mode-control = 제어
ui-preferences-mcp-tools-title = 허용된 도구
ui-preferences-mcp-tools-read = 읽기
ui-preferences-mcp-tools-control = 제어
ui-preferences-mcp-tools-count = { $total }개 중 { $chosen }개 도구 허용
error-ui-preferences-mcp-tools-empty = 도구를 하나 이상 선택해 두세요. 모두 끄려면 위의 스위치를 사용하세요.
error-mcp-socket-unsafe = MCP 소켓 폴더가 다른 사용자에게 열려 있어 MCP 서버를 시작하지 않았습니다
ui-preferences-mcp-status-on = 연결 수락 중
ui-preferences-mcp-status-off = 꺼짐
ui-preferences-mcp-status-read-only = 읽기 전용 모드: 에이전트는 창만 봅니다.
ui-preferences-mcp-status-control = 제어 모드: 에이전트가 창을 이동, 포커스, 띄울 수 있습니다.
ui-preferences-mcp-status-running = MCP 서버가 실행 중입니다
ui-preferences-mcp-status-failed = MCP 서버를 시작할 수 없습니다
ui-preferences-mcp-status-unsupported = MCP 서버는 Linux, macOS, Windows에서만 사용할 수 있습니다
ui-preferences-mcp-status-not-in-build = 이 빌드에는 MCP 서버가 포함되어 있지 않습니다. MCP 서버는 Tessera Pro에 포함되어 있습니다
error-config-invalid-output-layout = 디스플레이별 레이아웃 형식이 올바르지 않아 적용되지 않음
error-app-layout-malformed = 구성에 올바르지 않은 값이 있어 레이아웃을 저장하지 않음
error-config-rule-selector-unsupported = 규칙 선택자 { $field }은(는) { $backend } 백엔드에서 채워지지 않으므로 이 규칙은 어떤 창과도 일치하지 않음

# 규칙 페이지
ui-tab-rules = 규칙
ui-header-desc-rules = 열리는 창을 어떻게 할지 정합니다. 요청하지 않으면 지금 아무것도 움직이지 않습니다.
ui-search-synonym-rules = 규칙 할당
ui-label-rules-list = 창 규칙
ui-rules-mode-tile-unlisted = 정리
ui-rules-mode-tile-unlisted-hint = 예외를 제외하고 레이아웃에 들어갑니다.
ui-rules-mode-float-unlisted = 플로팅 유지
ui-rules-mode-float-unlisted-hint = 예외를 제외하고 자유롭게 둡니다.
ui-rules-condition-app = 모든 창
ui-rules-condition-title-contains = 제목에 “{ $title }” 포함
ui-rules-condition-title-exact = 제목이 “{ $title }”
ui-rules-condition-regex = 제목이 { $pattern }에 일치
ui-rules-effect-float = 플로팅으로 두기
ui-rules-effect-workspace = { $workspace }에서 열기
ui-rules-effect-both = { $workspace }에서 플로팅
ui-rules-row-detail = { $condition } · { $effect }
ui-rules-undo = 실행 취소
ui-rules-removed = 규칙을 삭제했습니다.
ui-rules-picked-by-click = 클릭으로 창을 선택했습니다: { $app }.
ui-rules-restored = 규칙을 모든 필드와 원래 위치 그대로 복원했습니다.
ui-rule-disabled-kept = 규칙을 껐습니다. 저장은 유지됩니다.
ui-rules-empty-action = 창 선택…
ui-rules-card-all = { $app }의 모든 창
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = 영역: { $area }
ui-rules-badge-float = 플로팅
ui-rules-dialog-new = 새 규칙
ui-rules-dialog-pick = 열린 창 선택…
ui-rules-edit = 규칙 편집
ui-rules-verdict-edit = 편집
ui-rules-edit-title = 제목 텍스트
ui-rules-edit-for = { $app } 규칙 편집
ui-rules-remove-for = { $app } 규칙 삭제
ui-rules-remove = 규칙 삭제
ui-rules-card-disabled = 사용 안 함
ui-rules-row-disabled = { $sentence } (사용 중지됨: { $disabled })
ui-rules-enabled-for = { $app } 규칙 사용 중
ui-rules-disabled-for = { $app } 규칙 사용 안 함
ui-rule-enabled = 다음 창에 적용하는 규칙.
ui-rules-new = 새 규칙
ui-rule-editor-match-app = 이 애플리케이션의 모든 창
ui-rule-editor-match-contains = 제목에 포함
ui-rule-editor-match-exact = 제목이 정확히 일치
ui-rule-editor-preview-count = { $count ->
        [0] 일치하는 열린 창이 없습니다
       *[other] 열린 창 { $count }개가 일치합니다
    }
ui-rule-editor-preview-pick-app = 규칙이 어떤 창에 적용되는지 보려면 애플리케이션을 선택하세요.
ui-rule-editor-preview-future = 규칙은 이 애플리케이션의 다음 창에 적용됩니다.
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = 대상 창
ui-rule-editor-title-hint = 문자 그대로: 점과 괄호는 표현식이 되지 않습니다.
ui-rule-editor-area-label = 보낼 작업 공간
ui-rule-editor-area-keep = 현재 작업 공간 유지
ui-rule-editor-mode-label = 정렬
ui-rule-editor-apply-existing = 이 창들에도 지금 적용
ui-rule-editor-apply-hint = 선택하지 않으면 규칙은 새로 열리는 창에만 적용됩니다.
ui-rule-editor-needs-effect = 저장하기 전에 규칙이 무엇을 할지 선택하세요.
ui-rule-editor-save = 규칙 저장
ui-rule-editor-cancel = 취소

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = GNOME Shell용 Tessera 확장 프로그램을 { $path }에 설치할까요? GNOME Wayland에서 Tessera가 창을 나열하고, 포커스를 주고, 이동하고, 크기를 바꿀 수 있게 됩니다. Tessera가 GNOME 확장 프로그램 목록(enabled-extensions)에서 이 확장 프로그램을 켭니다. 자동 배치가 켜져 있으면 작동하는 즉시 창이 정렬됩니다. 그 외에는 아무것도 바뀌지 않습니다. 계속할까요? [y/N]
cli-gnome-ext-consent-remove = Tessera 확장 기능을 비활성화하고 { $path }을(를) 삭제할까요? Tessera가 GNOME Wayland에서 창을 더 이상 관리하지 않습니다. 계속할까요? [y/N]
cli-gnome-ext-declined = 아무것도 변경되지 않았습니다.
cli-gnome-ext-installed = Tessera 확장 기능을 { $path }에 설치했습니다.
cli-gnome-ext-enabled = 설치 및 활성화됨.
cli-gnome-ext-enable-pending = GNOME이 켜지 않았습니다({ $detail }). GNOME의 확장 프로그램 설정에서 켜거나 다음을 실행하세요: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = { $path }에서 Tessera 확장 기능을 제거했습니다. 실행 중인 GNOME Shell에서 내리려면 로그아웃 후 다시 로그인하세요.
cli-gnome-ext-not-installed = Tessera 확장 기능이 설치되어 있지 않습니다 ({ $path }).
cli-gnome-ext-status-current = Tessera 확장 기능이 설치되어 있으며 이 Tessera 빌드와 일치합니다 ({ $path }).
cli-gnome-ext-status-drifted = 설치된 Tessera 확장 기능이 이 빌드의 사본과 다릅니다 ({ $path }). `tessera gnome-extension install`을 실행하여 업데이트하세요.
cli-gnome-ext-status-unreadable = 설치된 Tessera 확장 기능을 읽을 수 없습니다 ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = 정리 단계를 완료하지 못했습니다 ({ $detail }). GNOME의 확장 기능 설정을 확인하세요.
error-app-gnome-extension-needs-consent = GNOME Shell 확장 기능을 변경하려면 동의가 필요하지만 물어볼 터미널이 없습니다. 동의하려면 --yes를 붙여 명령을 다시 실행하세요
error-app-gnome-extension-failed = GNOME Shell 확장 기능을 변경할 수 없습니다

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = KWin용 Tessera 스크립트를 { $path }에 설치할까요? KDE Plasma Wayland에서 Tessera가 창을 나열하고, 포커스를 주고, 이동하고, 크기를 바꿀 수 있게 됩니다. Tessera가 KWin 설정(kwinrc)에서 이 스크립트를 켭니다. 자동 배치가 켜져 있으면 바로 이어서 창이 정렬됩니다. 그 외에는 아무것도 바뀌지 않습니다. 계속할까요? [y/N]
cli-kwin-script-consent-remove = Tessera KWin 스크립트를 비활성화하고 { $path }를 삭제하시겠습니까? Tessera가 KDE Plasma Wayland에서 창을 관리하지 않게 됩니다. 계속하시겠습니까? [y/N]
cli-kwin-script-declined = 변경된 내용이 없습니다.
cli-kwin-script-installed = Tessera KWin 스크립트를 { $path }에 설치했습니다.
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] 측정한 너비
       *[estimated] 추정한 너비
    } { $mm } mm): { $outcome ->
        [suggest] { $layout } 제안
        [off] 제안 없음, 레이아웃 제안이 꺼져 있습니다
        [remembered] 제안 없음, 설정에 이 모니터의 레이아웃이 저장되어 있습니다
        [chosen] 제안 없음, 이 모니터의 레이아웃을 선택했습니다
        [dismissed] 제안 없음, 이 형태에 대해 무시했습니다
        [fits] 제안 없음, 현재 레이아웃이 이 형태에 맞습니다
       *[seen] 제안 없음, 모니터가 연결되거나 형태가 바뀔 때만 제안합니다
    }
cli-layout-suggest-applied = { $output }에 { $layout }을(를) 적용했습니다
cli-kwin-script-enabled = 설치 및 활성화됨.
cli-kwin-script-removed = Tessera KWin 스크립트를 { $path }에서 제거했습니다.
cli-kwin-script-not-installed = Tessera KWin 스크립트가 설치되어 있지 않습니다 ({ $path }).
cli-kwin-script-status-current = Tessera KWin 스크립트가 설치되어 있으며 이 Tessera 빌드와 일치합니다 ({ $path }).
cli-kwin-script-status-drifted = 설치된 Tessera KWin 스크립트가 이 빌드의 복사본과 다릅니다 ({ $path }). 업데이트하려면 `tessera kwin-script install`을 실행하십시오.
cli-kwin-script-status-unreadable = 설치된 Tessera KWin 스크립트를 읽을 수 없습니다 ({ $path }): { $detail }
error-app-kwin-script-needs-consent = Tessera KWin 스크립트를 변경하려면 동의가 필요하지만 사용할 수 있는 터미널이 없습니다. 동의하려면 --yes를 붙여 명령을 다시 실행하십시오
error-app-kwin-script-failed = Tessera KWin 스크립트를 변경할 수 없습니다

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = GNOME 연동
ui-section-integration-script = KDE Plasma 연동
ui-integration-gnome-title = GNOME Shell 확장 프로그램
ui-integration-gnome-description = GNOME Wayland에서 Tessera가 창을 나열하고, 포커스를 주고, 이동하고, 크기를 바꿀 수 있게 합니다. 요청할 때만 설치됩니다.
ui-integration-state-absent = 설치되지 않았습니다.
ui-integration-state-installed = 연동 기능이 꺼져 있습니다.
ui-integration-state-outdated = 설치되었지만 다른 Tessera 버전의 것입니다. 다른 포트에 연결한 모니터로 창이 돌아가는 것과 같은 모든 기능을 쓰려면 업데이트하세요.
ui-integration-state-unreadable = 설치된 연동 기능을 읽을 수 없습니다({ $detail }).
ui-integration-state-connected = 설치되었으며 켜져 있습니다.
ui-integration-action-install = 설치…
ui-integration-action-update = 업데이트…
ui-integration-action-remove = 제거…
ui-integration-consent-install = GNOME Shell용 Tessera 확장 프로그램을 { $path }에 설치할까요? GNOME Wayland에서 Tessera가 창을 나열하고, 포커스를 주고, 이동하고, 크기를 바꿀 수 있게 됩니다. Tessera가 GNOME 확장 프로그램 목록(enabled-extensions)에서 이 확장 프로그램을 켭니다. 자동 배치가 켜져 있으면 작동하는 즉시 창이 정렬됩니다. 그 외에는 아무것도 바뀌지 않습니다.
ui-integration-consent-remove = Tessera 확장 프로그램을 끄고 { $path }을(를) 삭제할까요? Tessera는 GNOME Wayland에서 창을 더 이상 정렬하지 않습니다.
ui-integration-confirm-install = 설치
ui-integration-confirm-remove = 제거
ui-integration-cancel = 취소
ui-integration-working = 변경을 적용하는 중…
ui-control-unavailable-mouse-resize = 이 시스템에서는 가장자리를 끌어 분할을 조정할 수 없습니다.
ui-control-unavailable-unreachable = 이 세션에서는 Tessera가 창 관리자에 연결할 수 없습니다.
ui-mouse-native-tiling-title = macOS 기본 창 정렬
ui-mouse-native-tiling-warning = macOS 자체 창 정렬(시스템 설정 → 데스크탑 및 Dock → 윈도우: 가장자리 정렬, Option 드래그 정렬, 스테이지 매니저)을 끄세요. 그렇지 않으면 놓은 창의 크기를 시스템이 바꾸고 Tessera가 다시 제자리로 돌려놓습니다.
ui-integration-result-installed = 설치했습니다. 켜려면 로그아웃했다가 다시 로그인하세요.
ui-integration-result-installed-unenabled = 설치했지만 GNOME이 켜지 않았습니다({ $detail }). GNOME의 확장 프로그램 설정에서 켜세요.
ui-integration-result-all-off = 설치했지만 GNOME에서 모든 확장 프로그램이 꺼져 있습니다. GNOME의 확장 프로그램 설정에서 켜세요.
ui-integration-script-result-unenabled = 설치했지만 KWin이 켜지 않았습니다({ $detail }). 시스템 설정의 ‘KWin 스크립트’ 페이지에서 켜세요.
ui-integration-result-removed = 제거했습니다. 실행 중인 GNOME Shell에서 해제하려면 로그아웃했다가 다시 로그인하세요.
ui-integration-script-result-removed = 제거했습니다. KWin이 더 이상 스크립트를 실행하지 않습니다.
ui-integration-result-removed-warning = 제거했지만 정리 단계 하나가 끝나지 않았습니다({ $detail }). GNOME의 확장 프로그램 설정을 확인하세요.
ui-integration-script-result-removed-warning = 제거했지만 정리 단계 하나가 끝나지 않았습니다({ $detail }). 시스템 설정의 ‘KWin 스크립트’ 페이지를 확인하세요.
ui-integration-error-data-directory = 연동 기능을 변경할 수 없습니다. 데이터 디렉터리를 찾을 수 없습니다({ $detail }).
ui-integration-error-files = 연동 기능 파일을 변경할 수 없습니다({ $detail }).
ui-integration-error-interrupted = 변경이 끝나기 전에 중단되었습니다. 여기에 표시된 상태를 확인하세요.

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = 창 정리 켜짐
ui-header-tiling-off = 창 정리 꺼짐
ui-header-tiling-paused = 창 정리 일시 중지됨
ui-header-window-lists-unreadable = 창을 읽을 수 없음
ui-header-window-lists-unreadable-hint = Tessera에 손쉬운 사용 권한이 있지만 다른 어떤 앱의 창도 읽지 못해 아무것도 정리되지 않았습니다. 시스템 설정의 개인정보 보호 및 보안 > 손쉬운 사용에서 Tessera를 제거하고 Tessera를 다시 연 다음 권한을 다시 허용하세요.
ui-header-window-lists-unreadable-hint-override = Tessera에 손쉬운 사용 권한이 있지만 다른 어떤 앱의 창도 읽지 못해 아무것도 정리되지 않았습니다. 시스템 설정의 개인정보 보호 및 보안 > 시스템 및 앱 보호 기능 오버라이드에서 Tessera를 제거하고 Tessera를 다시 연 다음 권한을 다시 허용하세요.
ui-header-tiling-switch = 창 정리
ui-header-tiling-switch-permission = 창 정리: 손쉬운 사용 권한 없음

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = 작업 공간
ui-areas-layout-in-use = 사용 중인 레이아웃
ui-areas-layout-in-use-for = { $area }의 사용 중인 레이아웃
ui-areas-layout-in-use-for-on = { $monitor }의 { $area }에서 사용 중인 레이아웃
ui-areas-no-area = 보고된 작업 공간이 없습니다
ui-areas-unsupported = 이 창 시스템은 열려 있는 창을 나열할 수 없으므로 여기에서 창을 이동할 수 없습니다.
ui-areas-search = 애플리케이션 또는 제목 검색
ui-areas-search-placeholder = 애플리케이션 또는 제목으로 필터
ui-areas-filter-for = { $name }의 창 필터
ui-areas-select-hint = 하나 이상의 창을 선택하세요
ui-areas-selected = { $count ->
       *[other] 창 { $count }개 선택됨
    }
ui-areas-selected-hidden = { $count ->
       *[other] 창 { $count }개 선택됨
    } · 필터 밖 { $hidden }개
ui-areas-move = 이동
ui-areas-create-rule = 규칙 만들기…
ui-areas-group = { $name } · { $count ->
       *[other] 창 { $count }개
    }
ui-areas-empty-area = 여기에 창이 없습니다
ui-areas-empty-search = 필터와 일치하는 창이 없습니다
ui-areas-empty-search-hint = 모든 창을 보려면 필터를 지우세요.
ui-areas-heading = { $name }의 창
ui-areas-window-label = { $app }, { $title }, 작업 공간 { $area }
ui-areas-window-label-untitled = { $app }, 작업 공간 { $area }
ui-areas-organized = 정리됨
ui-areas-floating = 떠 있음
ui-areas-full-screen = 전체 화면
ui-areas-moved = { $moved ->
       *[1] { $app } 창을 { $area }(으)로 이동했습니다.
        [other] 창 { $moved }개를 { $area }(으)로 이동했습니다.
    }
ui-areas-moved-partial = { $moved ->
       *[other] 창 { $moved }개를 { $area }(으)로 이동했습니다.
    } { $failed ->
       *[other] { $failed }개는 이동하지 못해 선택된 상태로 남아 있습니다.
    }
ui-areas-move-failed = { $failed ->
       *[other] 창 { $failed }개를 { $area }(으)로 이동하지 못해 선택된 상태로 남아 있습니다.
    }
ui-areas-move-reason = { $result } 이유: { $reason }
ui-areas-undo = 실행 취소
ui-areas-move-undone = 이동을 취소했습니다.
ui-areas-count = { $count ->
       *[other] 창 { $count }개
    }
ui-areas-card-label = { $name }, 정리 { $tiled }개, 플로팅 { $floating }개, 레이아웃 { $layout }
ui-areas-card-tiled = { $count ->
       *[other] { $layout }에 정리된 창 { $count }개
    }
ui-areas-card-floating = { $count ->
       *[other] 플로팅 창 { $count }개
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = 현재 위치
ui-areas-move-to = 이동 위치…
ui-areas-move-to-for = { $app } 이동 위치
ui-areas-clear-selection = 선택 해제
ui-areas-empty-hint = 여기서 열리는 창이 이 목록에 표시됩니다.
ui-section-areas-on-move = 이동할 때
ui-session-main-ratio-label = 주 영역 크기
log-warning-operation-trace-start-failed = 작업 추적을 시작할 수 없습니다
log-warning-operation-trace-ndjson-write-failed = 작업 추적이 NDJSON 파일에 쓰지 못했습니다
log-warning-operation-trace-csv-write-failed = 작업 추적이 CSV 파일에 쓰지 못했습니다
log-warning-open-windows-snapshot-failed = 열린 창의 위치를 확인하지 못했습니다: 백엔드 스냅샷을 읽지 못했습니다
ui-macos-menu-edit = 편집
ui-macos-menu-undo = 실행 취소
ui-macos-menu-redo = 다시 실행
ui-macos-menu-cut = 오려두기
ui-macos-menu-copy = 복사
ui-macos-menu-paste = 붙여넣기
ui-macos-menu-select-all = 모두 선택
ui-macos-menu-window = 윈도우
ui-macos-menu-close-window = 윈도우 닫기
ui-macos-menu-minimize = 최소화
ui-macos-menu-hide = Tessera 가리기
ui-macos-menu-hide-others = 기타 가리기
ui-macos-menu-show-all = 모두 보기
ui-macos-fatal-title = Tessera를 시작할 수 없습니다
ui-windows-fatal-title = Tessera를 시작할 수 없습니다
log-error-app-panic = 내부 오류: Tessera에서 예기치 않은 오류가 발생했습니다. 이 줄과 함께 보고해 주세요

# Notification permission, macOS
error-notification-permission-denied = 시스템 설정에서 Tessera 알림이 꺼져 있습니다.
error-notification-permission-pending = 알림 권한에 아직 응답하지 않았습니다.
error-notification-no-app-bundle = 알림을 사용하려면 Tessera를 앱으로 설치해야 합니다.
ui-label-open-notification-settings = 알림 설정
ui-button-open-notification-settings = 시스템 설정 열기
ui-label-open-autostart-settings = 로그인 항목
ui-button-open-autostart-settings = 로그인 항목에서 허용…
ui-notification-access-title = 알림 접근
ui-notification-access-not-determined = 아직 묻지 않음
ui-notification-access-denied = 시스템 설정에서 거부됨
ui-notification-access-alerts-off = 허용됨, 하지만 알림이 꺼져 있음
hud-permission-revoked = 창 정리 일시 중지: 손쉬운 사용 권한이 해제되었습니다
hud-shortcut-needs-accessibility = Tessera에 손쉬운 사용이 필요합니다: { $path }
hud-permission-granted = 창 정리 재개: 손쉬운 사용 권한이 허용되었습니다
hud-focus-follows-mouse-on = 포인터로 포커스: 켜짐
hud-focus-follows-mouse-off = 포인터로 포커스: 꺼짐
hud-tiling-off = 창 정리 일시 중지
hud-tiling-on = 창 정리 재개
hud-new-windows-to-main-on = 새 창을 주 영역에서 열기: 켜짐
hud-new-windows-to-main-off = 새 창을 주 영역에서 열기: 꺼짐
hud-presentation-mode-on = 프레젠테이션 모드: 켜짐
hud-presentation-mode-off = 프레젠테이션 모드: 꺼짐
hud-rule-saved = { $app } 규칙을 저장했습니다
hud-rule-not-saved = 규칙을 저장하지 않았습니다: 이 창에는 응용 프로그램 이름이 없습니다
hud-monitor-outside-scope = 변경 없음: 디스플레이가 창 정리 범위 밖에 있습니다
hud-scratchpad-empty = 스크래치패드에 창이 없습니다
hud-window-maximum = { $count ->
    [0] 최대 창 개수: 제한 없음
   *[other] 최대 창 개수: { $count }
}
hud-scratchpad-assigned = 스크래치패드 창: { $app }
error-ui-freedesktop-tray-stopped = StatusNotifierItem 서비스가 중지되었습니다
ui-macos-translocated-title = Tessera를 응용 프로그램 폴더로 옮기세요
ui-macos-translocated-message = Tessera가 읽기 전용이며 임시인 디스크 이미지 또는 격리된 위치에서 실행 중입니다. 종료한 뒤 Tessera.app을 응용 프로그램 폴더로 끌어다 놓고, 그곳에서 열어 개인정보 보호 및 보안 > 손쉬운 사용에서 허용하세요.
ui-macos-translocated-message-override = Tessera가 읽기 전용이며 임시인 디스크 이미지 또는 격리된 위치에서 실행 중입니다. 종료한 뒤 Tessera.app을 응용 프로그램 폴더로 끌어다 놓고, 그곳에서 열어 개인정보 보호 및 보안 > 시스템 및 앱 보호 기능 오버라이드에서 허용하세요.
ui-layouts-folder-label = 레이아웃 폴더
ui-layouts-folder-hint = 레이아웃 스크립트는 이 폴더에 있으며 “레이아웃 추가”에 표시됩니다.
ui-label-about-license-named = 라이선스 { $license }
ui-about-hidden-title = 이 시스템이 제공하지 않는 것
ui-about-hidden-hint = 이 시스템이 허용하지 않는 항목은 다른 페이지에 표시되지 않습니다. 이유는 여기와 { $command }에 있습니다.
ui-about-hidden-none = Tessera가 제공하는 모든 기능이 이 시스템에서 작동합니다.
ui-about-hidden-reason-generic = 이 시스템에는 그렇게 할 방법이 없습니다.
ui-about-hidden-area-rules = 비활성 작업 공간 규칙 { $count }개. 설정 파일에 저장된 채로 남아 있지만, 이 시스템에서는 선택한 작업 공간에 창을 열 수 없습니다.
ui-about-area-rules-title = 비활성 작업 공간 규칙 { $count }개
ui-about-area-rules-body = 설정 파일에 저장된 채로 남아 있지만, 이 시스템에서는 선택한 작업 공간에 창을 열 수 없습니다.
ui-about-warning-save-failed-title = 저장 실패
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = 작업 공간 (목록 및 이동)
ui-about-cap-click-pick = 클릭 한 번으로 창 선택
ui-about-cap-mcp-bridge = AI 에이전트용 브리지
ui-about-window-manager-macos = WindowServer (손쉬운 사용)
ui-about-fold-report-note = 창 제목과 경로 없음
ui-about-fold-recovery-note = 레이아웃 복원, 다시 시작 또는 종료
ui-about-fold-log-note = 문제 조사용
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = 펼쳐짐
ui-about-fold-collapsed = 접힘
ui-about-license-summary = GNU 일반 공중 사용 허가서 버전 3 이상에 따른 자유 소프트웨어입니다. 제3자 구성 요소는 각자의 라이선스를 유지하며 라이선스 본문 뒤에 나열됩니다. 이 소프트웨어는 “있는 그대로” 제공되며 어떠한 보증도 없습니다.
ui-section-about-help = 도움말
ui-debug-no-warnings = 경고 없음
ui-debug-recovery-hint = 레이아웃을 복원하면 순환 목록과 작업 공간의 레이아웃이 설정 파일에 정의된 대로 돌아갑니다. 규칙과 기타 환경설정은 그대로 유지됩니다.
ui-button-reset-layouts = 레이아웃 복원…
ui-unavailable-workspaces = 이 시스템은 애플리케이션이 작업 공간을 나열하도록 허용하지 않습니다.
ui-unavailable-workspaces-windows = Windows는 애플리케이션이 가상 데스크톱을 나열하거나 다른 애플리케이션의 창을 그곳으로 옮기는 것을 허용하지 않습니다.
ui-unavailable-workspaces-macos = macOS에는 Spaces를 나열하거나 제어하는 공개 API가 없습니다.
ui-unavailable-follow-space-thrown-windows-macos = 이 macOS 설정 창에서는 대상 영역으로 자동 따라가기를 제공하지 않습니다.
ui-unavailable-usable-area = 시스템이 창을 메뉴 막대 아래에 유지합니다.
ui-unavailable-builtin-display = 이 컴퓨터에는 내장 디스플레이가 없습니다.
ui-unavailable-workspace-switches = 이 세션은 작업 공간 전환을 알리지 않습니다.
ui-unavailable-window-pick = 이 창 관리자는 클릭으로 창을 선택할 수 없습니다.
ui-unavailable-autostart-flatpak = 로그인 시 자동 실행은 Flatpak 샌드박스 안에서 설정할 수 없습니다.

ui-rules-test-label = 열린 창으로 테스트
ui-rules-test-none = 열린 창 없음
ui-rules-verdict-float = 플로팅 유지
ui-rules-verdict-tile = 레이아웃에 포함
ui-rules-verdict-area-open = { $area }에서 열림
ui-rules-verdict-area-current = 현재 있는 영역에서 열림
ui-rules-cause-rule = — 예외 “{ $rule }”
ui-rules-cause-small = — { $size } { $unit }보다 작은 창은 플로팅
ui-rules-cause-default = — 나머지 창의 기본값
ui-rules-cause-area-rule = — 작업 공간 규칙 #{ $position }: “{ $rule }”
ui-rules-cause-monitor-rule = — { $position }번째 모니터 규칙: “{ $rule }”
ui-rules-cause-area-none = — 영역 규칙 없음
ui-rules-effect-tile = 정리
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = 앱 { $app}; 조건: { $condition}; 동작: { $effect}
ui-rules-regex-tag = 정규 표현식
ui-rules-row-condition = · { $condition }
ui-rules-area-title = 영역에서 열기
ui-rules-area-hint = 처음으로 일치하는 규칙이 영역을 정합니다.
ui-rules-monitor-title = 모니터에서 열기
ui-rules-monitor-hint = 처음으로 일치하는 규칙이 모니터를 정합니다.
ui-rules-order-moved = { $rule } 규칙이 이제 { $position }번째 영역 규칙입니다.
ui-rules-order-moved-monitor = { $rule } 규칙이 이제 { $position }번째 모니터 규칙입니다.
ui-rules-move-earlier = 규칙 { $rule }을(를) 앞으로 이동
ui-rules-move-later = 규칙 { $rule }을(를) 뒤로 이동
ui-rules-already-first = 이미 첫 번째 규칙입니다.
ui-rules-already-last = 이미 마지막 규칙입니다.
ui-rules-only-rule = 유일한 규칙입니다.
ui-rules-order-keys = 순서를 바꾸려면 끌어 놓거나, 버튼을 사용하거나, 규칙에 포커스를 두고 { $modifier }와 위쪽 또는 아래쪽 화살표를 누르세요.
ui-rules-order-hint = 순서를 바꾸려면 끌어 놓거나, 버튼을 사용하거나, 규칙에 포커스를 두고 { $alt }+{ $up } 또는 { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = 기본값의 예외
ui-rules-exceptions-hint = 아래 기본값과 반대로 동작하는 창입니다.
ui-rules-exceptions-today = 현재 예외는 “{ $effect }”입니다.
ui-rules-exceptions-description = 아래 기본값과 반대로 동작하는 창입니다. 현재 예외는 “{ $effect }”입니다.
ui-rules-others-title = 나머지 모든 창
ui-rules-default-flips = { $count ->
       *[other] 이 선택에서는 { $count }개의 예외가 “{ $effect }”(으)로 표시됩니다.
    }
ui-rule-editor-when = 조건
ui-rule-editor-then = 동작
ui-rule-editor-effect-area = 작업 공간에서 열기
ui-rule-editor-effect-monitor = 모니터에서 열기
ui-rule-editor-monitor-any = 모든 모니터
ui-rule-editor-monitor-missing = 저장된 모니터가 연결되지 않았습니다: { $monitor }
ui-rule-editor-monitor-ambiguous = { $monitor }과 일치하는 연결된 모니터가 여러 개입니다
ui-rule-editor-current-workspace = 현재 작업 공간
ui-rules-badge-monitor = 모니터: { $monitor }
ui-rules-effect-on-monitor = { $monitor }에서 { $effect }
ui-rules-verdict-monitor-open = { $monitor }에서 열림
ui-rule-editor-effect-float-help = 창은 레이아웃 밖에 남습니다.
ui-rule-editor-effect-tile-help = 다른 창들과 달리 이 창은 레이아웃에 들어갑니다.
ui-rule-editor-needs-app = 규칙이 적용될 애플리케이션을 지정하세요.
ui-rule-editor-app-help = 창의 클래스입니다. 열린 창을 선택하면 자동으로 채워집니다.
ui-rule-editor-app-placeholder = 예: Firefox
ui-rule-editor-needs-title = 규칙이 찾을 창 제목을 입력하세요.
ui-rule-editor-regex-note = 파일에 직접 작성되었습니다. Tessera는 식을 표시하고 그대로 보존하며, 여기서는 규칙의 동작만 바꿀 수 있습니다.
ui-rules-saved = 규칙을 저장했습니다. 열려 있는 창은 그대로입니다.
ui-rules-saved-applied = 규칙을 저장하고 열려 있는 창 { $count }개에 적용했습니다.
ui-rule-editor-save-failed = 규칙을 저장하지 못했습니다. 입력한 내용은 그대로 남아 있습니다. 다시 시도하세요.
ui-rule-editor-save-failed-reason = 규칙을 저장하지 못했습니다. 입력한 내용은 그대로 남아 있습니다. 다시 시도하세요. { $reason }
ui-rule-editor-condition = 조건

ui-layouts-used-in = { $places }에서 사용 중
ui-layouts-where-title = 사용할 위치
ui-layouts-all-areas = 모든 작업 공간
ui-layouts-all-areas-inline = 모든 작업 공간
ui-layouts-all-monitors = 모든 모니터
ui-layouts-use-in = { $place }에서 사용
ui-layouts-used-notice = { $layout }을(를) { $place }에서 사용 중입니다. 순환 순서는 바뀌지 않았습니다.
ui-layouts-sample-windows = 샘플 창
ui-layouts-no-main-pane = 이 레이아웃에는 주 영역이 없습니다. 여기서는 개수와 크기가 아무것도 바꾸지 않습니다.
ui-layouts-main-pane-not-in-use = 주 영역을 바꾸려면 이 레이아웃을 사용하세요.
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout }이(가) { $count }개 중 { $position }번째로 이동했습니다.
ui-layouts-change-refused = 변경 사항이 적용되지 않았습니다. { $reason }
ui-layouts-count-no-room-on = { $count }개는 들어가지 않습니다. { $output }의 창에 더 넓은 공간이 필요합니다.
ui-layouts-count-no-room = { $count }개는 들어가지 않습니다. 창에 더 넓은 공간이 필요합니다.
ui-layouts-add-title = 순환에 추가
ui-layouts-gallery-count = 전체 { $total }개 중 { $available }개의 레이아웃을 추가할 수 있습니다.
ui-layouts-gallery-count-custom = 전체 { $total }개 중 { $available }개의 레이아웃을 추가할 수 있으며 사용자 지정 레이아웃도 있습니다.
ui-layouts-add-layout = 레이아웃 추가…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = 레이아웃을 끌어서 위치를 바꾸거나, 포커스가 있을 때 { $alt } + ↑ 또는 ↓를 누릅니다.
ui-layouts-reorder-hint-before-alt = 레이아웃을 끌어서 위치를 바꾸거나, 포커스가 있을 때{ " " }
ui-layouts-reorder-hint-before-down = { " " }또는{ " " }
ui-layouts-reorder-hint-after-down = 를 누릅니다.
ui-layouts-main-area = 주 영역
ui-layouts-row-label = { $position }번째: { $name }
ui-layouts-all-in-cycle = 모든 레이아웃이 이미 순환에 있습니다
ui-macos-menu-about = Tessera 정보
ui-shortcuts-filter-clear = 검색 지우기
ui-shortcuts-recording-prompt = 조합을 누르세요…
ui-shortcuts-recording-started = 기록 중. 조합을 누르세요. Esc로 취소.
ui-shortcut-cancel = 취소
ui-shortcut-cancel-for = { $action } 단축키 기록 취소
ui-nav-result-opened = “{ $label }”은(는) { $section }에 있습니다.
ui-test-notification-shown = 예시 알림을 화면에 표시했습니다.
ui-test-notification-sent = 예시 알림을 시스템 알림으로 보냈습니다.

# N-01b
ui-nav-section = 섹션
ui-rules-area-empty-title = 영역 규칙 없음
ui-rules-area-empty-hint = 규칙을 만들고 “영역에서 열기”를 선택하세요.
ui-rules-exceptions-empty-title = 예외 없음
ui-rules-exceptions-empty-hint = 열려 있는 창에서 시작하세요. 앱을 고르고 어떻게 할지 정하세요.
ui-areas-create-rule-for = { $app }에 대한 규칙 만들기
ui-areas-move-selected-to = 선택한 창 이동 위치
ui-shortcuts-conflict-system-uses = 시스템에서 이미 이 조합을 사용 중입니다.
ui-shortcuts-group-label = 표시
ui-shortcut-more-for = { $action }의 추가 옵션
ui-shortcut-needs-modifier = 조합에 { $ctrl }, { $alt } 또는 { $super }를 포함하세요.
ui-shortcuts-bases-saved = 저장했습니다. 단축키 { $count }개가 변경되었습니다.
ui-about-warning-shortcut = 단축키 충돌: { $action }. { $owner }이(가) 이미 이 조합을 사용합니다.
ui-about-warning-save-failed = 마지막 저장에 실패했습니다. { $detail }
ui-form-label = { $label }:

error-app-rule-floating-whitelist = 기본 동작이 창을 떠 있게 두는 경우 이 규칙으로 창을 떠 있게 할 수 없습니다. 기본 동작을 창 정리로 바꾼 다음 규칙을 저장하세요.
error-app-rule-unsupported = 이 규칙이 불완전하거나 현재 세션에서 해당 효과를 사용할 수 없습니다. 변경된 내용이 없습니다.
log-debug-hud-background-requested-before-map = 창이 매핑되기 전에 HUD 배경을 요청했습니다

ui-shortcut-row-spoken = { $action }, 단축키 { $combination }
ui-shortcuts-base-key-for = { $base }, 키 { $key }
ui-shortcuts-count = { $count ->
   *[other] 단축키 { $count }개
}
ui-layouts-removed = 레이아웃 { $layout }을(를) 삭제했습니다.
ui-shortcuts-empty-announcement = 단축키를 찾을 수 없습니다. 다른 이름이나 키를 사용해 보세요.

ui-rules-shadowed-warning = 앞선 규칙이 이미 이 애플리케이션과 일치합니다.
ui-layouts-family-main-stack = 기본 및 스택
ui-layouts-family-grid-columns = 그리드 및 열
ui-layouts-family-focus-full = 포커스 및 전체 화면
ui-layouts-family-spiral-flow = 나선 및 흐름
ui-shortcut-swap = 단축키 바꾸기
ui-preferences-mcp-undo-last-action = 마지막 에이전트 작업 실행 취소
hud-zoom-on = 포커스 확대 활성화됨
hud-zoom-off = 포커스 확대 비활성화됨
hud-profile-switched = 프로필: { $profile }
hud-profile-default = 프로필: 기본값
ui-rule-editor-effect-open-in-main = 주 영역에서 열기
ui-rule-editor-effect-sticky = 모든 작업 공간에 고정
ui-rule-editor-effect-open-fullscreen = 전체 화면으로 열기

ui-command-toggle-zoom-focused = 포커스된 창 확대 전환
ui-command-assign-scratchpad = 포커스된 창을 스크래치패드로 지정
ui-command-toggle-scratchpad = 스크래치패드 창 표시 또는 숨기기
ui-command-focus-left = 왼쪽 창으로 포커스 이동
ui-command-focus-right = 오른쪽 창으로 포커스 이동
ui-command-focus-up = 위쪽 창으로 포커스 이동
ui-command-focus-down = 아래쪽 창으로 포커스 이동
ui-command-swap-left = 포커스된 창을 왼쪽과 교환
ui-command-swap-right = 포커스된 창을 오른쪽과 교환
ui-command-swap-up = 포커스된 창을 위쪽과 교환
ui-command-swap-down = 포커스된 창을 아래쪽과 교환
ui-command-focus-previous-window = 이전 창으로 포커스 이동
ui-command-select-previous-workspace = 이전 작업 공간으로 전환
ui-command-toggle-presentation-mode = 프레젠테이션 모드 전환
ui-command-equalize-splits = 분할 비율 균등화
ui-command-flip-bsp-split = BSP 분할 뒤집기
ui-command-focus-mru-back = 이전 최근 창으로 포커스
ui-command-focus-next-same-app = 같은 앱의 다음 창으로 포커스
ui-command-focus-prev-same-app = 같은 앱의 이전 창으로 포커스
ui-command-save-focused-window-rule = 포커스된 창 규칙 저장
ui-label-smart-gaps = 스마트 외부 여백
ui-tooltip-smart-gaps = 배치된 창이 하나만 보이거나 창이 확대된 경우 화면 외부 여백을 없앱니다.
ui-smart-gaps-off = 끔
ui-smart-gaps-single-tiled = 단일 배치 창
ui-smart-gaps-single-or-zoomed = 단일 또는 확대 창



ui-areas-monitor-topology = 모니터 배치
ui-areas-monitor-scope = { $monitor }의 작업 공간
ui-areas-main-pane = 기본 창
ui-areas-sticky = 고정됨
ui-areas-scratchpad = 스크래치패드
ui-areas-zoomed = 확대됨
ui-mouse-drag-modifier = 드래그 보조 키
ui-mouse-shortcuts-link = 단축키에서 편집
ui-about-health-title = 세션 상태
ui-about-health-compositor = 창 컴포지터
ui-about-health-shortcuts = 전역 단축키
ui-about-health-reconciliation = 창 동기화
ui-about-health-autostart = 자동 시작
ui-about-health-ok = 정상
ui-about-health-compositor-attention = 통합 필요
ui-about-health-compositor-unavailable = 사용 불가
ui-about-health-shortcuts-collision = 단축키 충돌
ui-about-health-shortcuts-unregistered = 등록되지 않음
ui-about-health-shortcuts-disconnected = 통합 연결 해제됨
ui-about-health-reconciliation-warn = 불일치 감지됨
ui-about-health-reconciliation-unknown = 확인되지 않음
ui-about-health-autostart-on = 사용
ui-about-health-autostart-off = 사용 안 함
ui-about-health-autostart-unavailable = 사용 불가


ui-shell-tiling-paused = 창 정리가 일시 중지되었습니다.
ui-shell-tiling-resume = 다시 시작
ui-nav-search-showing-of = 전체 { $total }개 중 { $shown }개 표시
ui-permission-polling = 매초 자동으로 확인하는 중…
ui-permission-step-1 = 1. 아래의 ‘시스템 설정 열기’ 또는 ‘접근 권한 요청’을 클릭하세요.
ui-permission-step-2 = 2. 개인정보 보호 및 보안 → 손쉬운 사용에서 Tessera를 활성화하세요.
ui-permission-step-2-override = 2. 개인정보 보호 및 보안 → 시스템 및 앱 보호 기능 오버라이드에서 Tessera를 활성화하세요.
ui-permission-step-3 = 3. 여기로 돌아오면 Tessera가 권한을 자동으로 감지합니다.
ui-layouts-custom-fold-summary = 사용자 지정 스크립트: { $count }
ui-layouts-custom-status-valid = 유효함
ui-layouts-custom-status-error = 오류
ui-layouts-cli-new = 새로 만들기
ui-layouts-cli-check = 검사
ui-layouts-cli-watch = 감시
ui-layouts-cli-copy = 명령 복사
ui-layouts-cli-title = JS 스튜디오
ui-layouts-cli-description = 터미널에서 레이아웃 스크립트를 만들고, 검증하고, 감시합니다.
ui-layouts-cli-copied = 명령을 클립보드에 복사했습니다.
ui-shortcuts-cheat-sheet = 단축키 안내
ui-shortcuts-cheat-sheet-copy = Markdown 복사
ui-shortcuts-cheat-sheet-copied = 단축키를 클립보드에 복사했습니다.



ui-label-workspace-auto-back-and-forth = 작업 공간 자동 왕복 전환
ui-workspace-auto-back-and-forth-description = 현재 작업 공간을 다시 선택하면 이전 작업 공간으로 돌아갑니다.
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = 이 기능을 사용하려면 Tessera Pro가 필요합니다. 라이선스 키를 활성화하세요.
error-access-platform-unavailable = 이 플랫폼에서는 Tessera Pro를 사용할 수 없습니다.
ui-pro-ended = Tessera Pro가 비활성화되었습니다.
ui-custom-layout-not-restored = 사용자 지정 레이아웃을 복원하지 못했습니다. 스크립트가 없거나 읽을 수 없습니다: { $names }
ui-custom-layout-not-restored-without-pro = 사용자 지정 레이아웃을 복원하지 못했습니다. Tessera Pro가 필요합니다: { $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = { $output }에서 { $layout } 사용해 보기
ui-layouts-suggestion-apply = 사용
ui-layouts-reason-portrait = 모니터가 세로 방향입니다.
ui-layouts-reason-ultrawide = 울트라와이드 모니터입니다.
ui-layouts-reason-super-ultrawide = 슈퍼 울트라와이드 모니터입니다.
ui-layouts-reason-large = 대형 모니터입니다({ $width } mm).
ui-layouts-reason-estimated = 대형 모니터입니다(약 { $width } mm).
ui-layouts-suggestion-dismiss = 닫기
ui-layouts-suggestions-switch = 모니터마다 레이아웃 제안
ui-layouts-suggestions-switch-help = 모니터가 연결되거나 모양이 바뀌면 알맞은 레이아웃을 제안합니다. 적용하기 전에는 아무것도 바뀌지 않습니다.
ui-layouts-suggestion-class-portrait = 세로
ui-layouts-suggestion-class-ultrawide = 울트라와이드
ui-layouts-suggestion-class-super-ultrawide = 슈퍼 울트라와이드
ui-layouts-suggestion-class-large = 대형
ui-layouts-width-measured = 너비 { $mm }mm
ui-layouts-width-estimated = 너비 약 { $mm }mm(추정)
ui-layouts-centered-max-width = 가운데 레이아웃 너비
ui-layouts-centered-max-width-help = 가운데 레이아웃이 사용하는 모니터 너비의 비율입니다.
ui-layouts-adaptive-min-column = 최소 열 너비
ui-layouts-adaptive-min-column-help = 적응형 열 레이아웃이 만드는 가장 좁은 열입니다.
ui-unit-millimeters = mm
hud-layout-suggestion = { $output }의 레이아웃 제안이 환경설정에서 기다리고 있습니다
error-layout-suggestion-none = 이 모니터에 대기 중인 레이아웃 제안이 없습니다.

ui-preferences-license-key-label = 이미 Pro 키가 있나요?
ui-preferences-license-remove = 라이선스 제거
error-profile-not-found = 구성에 { $name } 이름의 프로필이 정의되어 있지 않습니다
error-profile-invalid = 프로필이 올바르지 않아 사용하지 않았습니다
error-profile-overlay-key = 프로필 { $name }이(가) 프로필로 바꿀 수 없는 { $key }을(를) 설정하므로 이 프로필을 사용하지 않았습니다.
error-profile-name-empty = 프로필에 이름이 없습니다.
error-profile-name-long = name은 최대 { $max }자까지 쓸 수 있습니다.
error-profile-name-character = name에는 a~z, 0~9, “-”만 쓸 수 있으며 “{ $got }”은(는) 쓸 수 없습니다.
error-profile-name-taken = 앞에 있는 다른 프로필이 같은 이름을 사용합니다.
error-profile-range = { $key } 값은 { $min }에서 { $max } 사이여야 합니다. 현재 값: { $got }.
error-profile-number = { $key } 값은 0 이상의 정수여야 합니다. 현재 값: { $got }.
error-profile-time = { $key } 값은 00:00에서 23:59 사이의 시각이어야 합니다. 현재 값: { $got }.
error-profile-day = days에는 mon, tue, wed, thu, fri, sat, sun만 쓸 수 있으며 { $got }은(는) 쓸 수 없습니다.
error-profile-same-times = from과 to는 서로 다른 시각이어야 합니다.
error-profile-no-condition = 프로필의 “when”에 조건이 없습니다.
error-profile-empty = { $key } 항목이 비어 있습니다. 하나 이상 필요합니다.
error-profile-rule-twice = 규칙 { $rule }이(가) rules-enabled와 rules-disabled에 모두 있습니다.
error-profile-malformed = Tessera가 { $key } 값을 읽을 수 없습니다.
error-profile-unknown-field = Tessera가 { $key } 필드를 알지 못합니다.

ui-preferences-open-config-folder = 설정 파일에서 편집


error-sync-off = 동기화가 꺼져 있습니다. 먼저 동기화 폴더를 선택하세요
error-sync-folder-invalid = 동기화 폴더는 전체 경로로 지정한 기존 폴더여야 합니다
error-sync-folder-inside-tessera = 동기화 폴더는 Tessera의 설정 폴더나 상태 폴더 안에 둘 수 없습니다
error-sync-folder-unwritable = 동기화 폴더를 읽거나 쓸 수 없습니다
error-sync-symlink = 동기화 폴더에서 스냅샷 파일 자리에 심볼릭 링크가 있습니다. 링크는 따라가지 않습니다
error-sync-file-too-large = 동기화 폴더의 파일이 너무 커서 읽을 수 없으므로 해당 컴퓨터는 동기화되지 않습니다
error-sync-session-invalid = 동기화 폴더의 세션 파일이 저장된 세션으로 읽히지 않아 가져오지 않았습니다
error-sync-snapshot-invalid = 동기화 폴더에 있는 컴퓨터의 설정을 읽을 수 없으므로 해당 컴퓨터는 동기화되지 않습니다
error-sync-file-unread = 이 파일이나 폴더는 읽을 수 없거나 너무 크거나 텍스트가 아니므로 동기화되지 않으며, 다른 컴퓨터는 각자의 버전을 유지합니다
error-sync-file-name-taken = 여기에 대소문자만 다른 같은 이름의 파일이 있으므로 이 파일은 다른 컴퓨터에만 있습니다
error-sync-file-name-refused = Windows에서 이 파일 이름을 사용할 수 없으므로, 다른 컴퓨터에서 이름을 바꿀 때까지 이 파일은 다른 컴퓨터에만 있습니다
error-sync-conflict-not-found = 해당 키에 기록된 충돌이 없습니다

ui-folder-chooser-title = 폴더 선택…
ui-folder-chooser-failed = 동기화 폴더를 선택할 수 없습니다.


ui-window-sessions-save = 저장
ui-window-sessions-restore = 복원
ui-window-sessions-launch-missing = 없는 앱 실행
ui-window-sessions-rename = 이름 바꾸기
ui-window-sessions-delete = 삭제
ui-window-sessions-restored = 세션 복원됨: { $name }
error-session-not-found = { $name }(이)라는 저장된 세션이 없습니다
error-session-exists = { $name }(이)라는 저장된 세션이 이미 있습니다
error-session-corrupt = 세션 파일 { $path }을(를) 읽을 수 없어 그대로 두었습니다
error-session-version = 세션 파일 { $path }은(는) 더 새로운 버전의 Tessera로 저장되었습니다
error-session-too-large = 세션 파일 { $path }이(가) 너무 커서 읽을 수 없습니다
error-session-busy = 다른 세션을 복원하는 중입니다. 끝날 때까지 기다리세요
error-session-selection = 창을 하나 이상 선택하세요.
error-session-name = 세션 이름에는 소문자, 숫자, 하이픈을 최대 64자까지 쓸 수 있습니다
error-session-write = 세션 파일 { $path }을(를) 저장하지 못했습니다. 이전 파일은 유지되었습니다
error-session-partial = 세션 { $name }이(가) 일부만 복원되었습니다

error-access-store-unavailable = 이 컴퓨터에서 좌석 자격 증명을 읽거나 저장할 수 없습니다.
ui-preferences-license-deactivate = 이 컴퓨터 비활성화

ui-setting-on = 켬
ui-setting-off = 끔
ui-setting-changed = 변경 · { $label }: { $old } → { $value }
ui-setting-undone = 실행 취소{ $page }: { $label } → { $value }.
ui-setting-empty = 취소할 변경 사항이 없습니다.
ui-restore-page = 이 페이지 초기화…
ui-restore-confirm = 초기화 ({ $count })
ui-restore-standard = 모두 기본값입니다.
ui-restore-count = 변경된 설정: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = 이 설정만 변경됩니다:
ui-restore-rules = 규칙은 초기화하지 않습니다.
ui-restore-done = { $page } — 기본값으로 복원됨 ({ $count }).
ui-setting-undo-in-area = 이 변경 사항을 취소하려면 ‘{ $area }’(으)로 돌아가세요.
ui-setting-stale = 이후 변경 사항을 유지했습니다.
ui-restore-unreadable = 설정 파일의 단축키를 확인하세요.
ui-setting-unbound = 없음
ui-setting-cycle = 순환
ui-restore-safe = 규칙, 레이아웃, 세션 및 프로필은 삭제되지 않습니다.
ui-setting-cycle-removed = 순환 목록에서 ‘{ $name }’을 제거했습니다.
ui-setting-cycle-added = 순환 목록에 ‘{ $name }’을 추가했습니다.
ui-setting-cycle-moved = 순환 목록에서 ‘{ $name }’을 { $position }번째로 옮겼습니다.


ui-command-restore-window-positions = 정리를 중지하고 창을 원래 위치로 되돌리기
hud-windows-restored =
    창을 원래 위치로 되돌렸습니다
    Tessera가 창 정리를 중지했습니다.
hud-windows-already =
    창이 이미 원래 위치에 있습니다
    Tessera가 창 정리를 중지했습니다.
hud-windows-empty =
    되돌릴 창이 없습니다
    Tessera가 창 정리를 중지했습니다.
hud-windows-unavailable =
    창이 아직 원래 위치로 돌아가지 않았습니다
    Tessera가 창 정리를 중지했지만 지금 창을 읽을 수 없습니다. 잠시 후 다시 시도하세요.
ui-arrange-again = 다시 정렬
hud-arrange-tray = 트레이에서 ‘{ $entry }’을 선택하세요.

ui-working-progress = { $name } — { $total } 개 중 { $placed } 개 배치됨
ui-working-moving = { $app } 이동 중
ui-working-opening = { $app } 여는 중
ui-working-checking = 누락된 창 확인 중
ui-working-cancel = 취소
ui-working-done = 모두 배치했습니다.
ui-working-stopped = 취소했습니다. 이동한 창은 그대로 유지됩니다.
ui-working-monitor = 모니터 연결 끊김. 기본 모니터 사용.
ui-working-closed = 닫혀 있고 실행이 꺼져 있습니다.
ui-working-missing = 앱이 설치되지 않았습니다.
ui-working-timeout = 시간 내에 창이 나타나지 않았습니다.
ui-working-workspace = 작업 공간을 사용할 수 없습니다.
ui-working-failed = 창을 열거나 이동할 수 없습니다.
ui-working-canceled = 이 창 전에 취소했습니다.
ui-working-moved-by-user = 직접 옮긴 창이므로 그 자리에 그대로 둡니다.
ui-working-retry = 다시 시도
ui-working-license = 열려면 Tessera Pro가 필요합니다. 창이 변경되지 않았으며 세션은 저장되어 있습니다.
ui-working-close = 닫기



ui-section-application-updates = 업데이트
ui-label-notify-new-version = 새 버전 알림 받기
ui-help-notify-new-version = Tessera는 매일 한 번 공개 버전 목록을 읽습니다. 식별자는 보내지 않습니다. 다른 웹사이트처럼 서버에 인터넷 주소가 표시됩니다.
ui-label-running-version = 버전 { $version }
ui-button-check-new-version = 지금 확인
ui-new-version-never = 아직 확인하지 않았습니다.
ui-new-version-reading = 확인 중…
ui-new-version-none = 최신 버전을 사용하고 있습니다.
ui-new-version-failed = 버전 목록을 읽지 못했습니다. 인터넷 연결을 확인하고 다시 시도하세요.
ui-new-version-available = Tessera { $version } 버전을 사용할 수 있습니다
ui-new-version-card = 현재 버전은 { $version }입니다. 브라우저에서 변경 사항 페이지가 열립니다.
ui-button-new-version-notes = 변경 사항 보기
hud-new-version = 현재 버전은 { $version }입니다. Tessera는 아무것도 다운로드하거나 설치하지 않습니다. 정보 및 진단을 참조하세요.
ui-unavailable-new-version-flatpak = Tessera Flatpak은 네트워크에 접근할 수 없어 새 버전을 확인하지 않습니다.

error-config-paused = 설정을 변경하려면 파일을 수정하세요
error-window-stopped = Tessera가 배치를 중지했습니다: 창 시스템과의 연결이 끊겼습니다
ui-config-back = 설정을 읽고 배치를 다시 시작했습니다. Tessera가 다시 시작하지 않고 수정된 파일을 읽었습니다.
ui-config-off = 설정을 읽었습니다. 배치는 꺼져 있습니다. 파일에 “tiling-enabled: false”가 있습니다.
ui-config-paused = 배치 일시 중지
ui-config-line = 설정 파일 { $line }번째 줄에 오류가 있습니다
ui-config-setting = 설정 파일의 { $setting } 값이 올바르지 않습니다
ui-config-read = 설정 파일을 읽을 수 없습니다
ui-config-paused-detail = 배치를 일시 중지했습니다.
ui-config-unchanged = 파일을 변경하지 않았습니다.
ui-config-open = 파일 열기
ui-config-preferences = 설정 열기
ui-config-unmoved = 창을 이동하거나 파일을 변경하지 않았습니다.
ui-config-tray = 배치 일시 중지: { $line }번째 줄 오류
ui-config-resumed = 창을 다시 배치합니다
ui-config-restarted = Tessera가 다시 시작되었습니다
ui-config-still = 창은 현재 위치에 유지됩니다.
ui-config-retry = 파일을 다시 읽었지만 여전히 오류가 있습니다.
ui-config-retry-line = 파일을 다시 읽었습니다. { $line }번째 줄의 오류가 남아 있습니다.
ui-config-detail = Tessera가 이 줄을 이해하지 못합니다: { $detail }
ui-config-lost = 창 시스템과 연결되지 않아 배치가 중지되었습니다. Tessera를 다시 시작하세요.
ui-config-no-contact = 연결 없음
ui-config-state-paused = 일시 중지됨
ui-config-stopped = 배치 중지됨
ui-config-tray-stopped = 배치 중지됨: 창 시스템과 연결되지 않음
ui-config-login-read = 배치 일시 중지: Tessera가 설정 파일을 읽을 수 없습니다
ui-config-login-setting = 배치 일시 중지: { $setting } 값이 올바르지 않습니다
ui-config-login-line = 배치 일시 중지: 설정 파일 { $line }번째 줄에 오류가 있습니다


hud-problem-sizes = 창 크기를 저장할 수 없습니다.
hud-problem-disk = 디스크가 가득 찼거나 폴더에 쓸 수 없습니다.
hud-problem-keys = 시스템이 단축키 { $count }개를 거부했습니다.
hud-problem-held = 다른 프로그램에서 같은 키를 사용 중일 수 있습니다.
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera, 경고: { $text }
hud-spoken-error = Tessera, 오류: { $text }
hud-notified-error = 오류: { $text }
hud-problem-settings = 설정 파일의 설정 { $count }개를 사용하지 않았습니다
hud-problem-first = 첫 창 배치에 실패했습니다.
hud-problem-start = 시작 시 알림 { $count }개
hud-problem-held-count = 발표 중 알림 { $count }개
hud-problem-count = 알림 { $count }개
hud-problem-see = 정보 및 진단을 확인하세요.
ui-problem-view = 문제 보기
ui-problem-unknown = “{ $setting }”은(는) Tessera에 없는 설정입니다.
ui-problem-unknown-title = 설정 파일에 알 수 없는 설정이 있습니다
ui-problem-value = “{ $setting }” 값을 사용할 수 없습니다.
ui-problem-value-title = 설정 파일에 잘못된 값이 있습니다
ui-problem-rest = { $text } 다른 설정은 적용됩니다.
ui-problem-retry = 다시 시도
ui-problem-file = 파일에서 보기
ui-problem-arrange = 다시 배치
ui-problem-log = Tessera 로그
ui-problem-open = 로그 폴더 열기
ui-problem-register = 다시 등록
ui-problem-reread = 수정 완료, 다시 읽기
ui-problem-saved = 크기와 레이아웃을 저장했습니다.
ui-problem-failed = 여전히 저장할 수 없습니다.
ui-problem-registered = 단축키를 등록했습니다.
ui-problem-read = 오류 없이 파일을 다시 읽었습니다.
ui-problem-arranged = 창을 배치했습니다.
ui-problem-no-answer = 창 하나가 제때 응답하지 않았습니다. 창은 원래 위치에 있습니다.

ui-integration-action-enable = 켜기…
ui-integration-retry = 다시 시도…
ui-integration-result-on = 설치 및 활성화됨.
ui-integration-script-title = KWin 스크립트 (KDE Plasma)
ui-integration-script-description = KDE Plasma Wayland에서 Tessera가 창을 나열하고, 포커스를 주고, 이동하고, 크기를 바꿀 수 있게 합니다. 요청할 때만 설치됩니다.
ui-integration-script-missing = KDE Plasma 연동 기능이 없습니다
ui-integration-script-question-enable = KDE Plasma 연동 기능을 켤까요?
ui-integration-script-question-install = KDE Plasma 연동 기능을 설치할까요?
ui-integration-script-question-remove = KDE Plasma 연동 기능을 제거할까요?
ui-integration-script-question-update = KDE Plasma 연동 기능을 업데이트할까요?
ui-integration-script-old = KDE Plasma 연동 기능이 이 Tessera 버전과 맞지 않습니다
ui-integration-script-off = KDE Plasma 연동 기능이 꺼져 있습니다
ui-integration-script-waiting = KWin 응답 대기 중입니다.
ui-integration-script-consent-install = KWin용 Tessera 스크립트를 { $path }에 설치할까요? KDE Plasma Wayland에서 Tessera가 창을 나열하고, 포커스를 주고, 이동하고, 크기를 바꿀 수 있게 됩니다. Tessera가 KWin 설정(kwinrc)에서 이 스크립트를 켭니다. 자동 배치가 켜져 있으면 바로 이어서 창이 정렬됩니다. 그 외에는 아무것도 바뀌지 않습니다.
ui-integration-shell-missing = GNOME 연동 기능이 없습니다
ui-integration-shell-question-enable = GNOME 연동 기능을 켤까요?
ui-integration-shell-question-install = GNOME 연동 기능을 설치할까요?
ui-integration-shell-question-remove = GNOME 연동 기능을 제거할까요?
ui-integration-shell-question-update = GNOME 연동 기능을 업데이트할까요?
ui-integration-shell-old = GNOME 연동 기능이 이 Tessera 버전과 맞지 않습니다
ui-integration-shell-off = GNOME 연동 기능이 꺼져 있습니다
ui-integration-shell-waiting = GNOME Shell 응답 대기 중입니다.
ui-integration-script-consent-remove = KWin용 Tessera 스크립트를 끄고 { $path }을(를) 삭제할까요? Tessera는 KDE Plasma Wayland에서 창을 더 이상 정렬하지 않습니다.
cli-kwin-script-enable-failed = KWin이 켜지 않았습니다({ $detail }). 시스템 설정의 ‘KWin 스크립트’ 페이지에서 켜세요.
cli-kwin-script-cleanup-warning = 정리 단계를 완료하지 못했습니다({ $detail }). 시스템 설정의 ‘KWin 스크립트’ 페이지를 확인하세요.
cli-gnome-ext-next-login = 켜려면 로그아웃했다가 다시 로그인하세요.
ui-control-unavailable-integration = Tessera가 아직 창 관리자에 연결할 수 없습니다. 무엇이 빠졌는지 ‘작업 공간과 창’ 페이지에서 확인하세요.
ui-integration-paused = 창 정리가 일시 중지되었습니다.
cli-kwin-script-next-login = 켜려면 로그아웃했다가 다시 로그인하세요.
ui-integration-missing-detail = 연동 기능이 없으면 Tessera에서 창을 이동할 수 없습니다.
ui-integration-old-detail = 설치된 버전에서는 Tessera에서 창을 이동할 수 없습니다.
ui-integration-off-detail = 연동 기능이 꺼져 있어 Tessera에서 창을 이동할 수 없습니다.
ui-integration-installing = 연동 기능 설치 중…
ui-integration-updating = 연동 기능 업데이트 중…
ui-integration-enabling = 연동 기능 켜는 중…
ui-integration-install-failed = 연동 기능을 설치할 수 없습니다
ui-integration-update-failed = 연동 기능을 업데이트할 수 없습니다
ui-integration-enable-failed = 연동 기능을 켤 수 없습니다
ui-integration-tray-install = 연동 기능 설치…
ui-integration-tray-update = 연동 기능 업데이트…
ui-integration-tray-enable = 연동 기능 켜기…
ui-integration-confirm-update = 업데이트
ui-integration-confirm-enable = 켜기

ui-command-show-shortcuts = 화면에 단축키 표시
ui-tray-shortcuts = 화면 단축키
ui-panel-hold = 누른 채 입력
ui-panel-toggle = 열기 및 닫기
ui-panel-close = 닫기
ui-panel-change = 단축키 변경…
ui-panel-active = 사용 중
ui-panel-title = 단축키
ui-panel-layouts = 레이아웃
ui-panel-windows = 창
ui-panel-monitors = 모니터
ui-panel-areas = 모니터 및 작업 공간
ui-panel-line-size = 주 영역: 줄이기 · 넓히기
ui-panel-line-count = 주 영역의 창: 늘리기 · 줄이기
ui-panel-line-focus = 포커스: 이전 · 다음
ui-panel-line-swap = 교환: 이전 · 다음
ui-panel-line-focus-main = 주 창으로 포커스
ui-panel-line-swap-main = 주 창과 교환
ui-panel-line-float = 플로팅 또는 정리
ui-panel-line-tiling = 자동 배치 켜기/끄기
ui-panel-line-focus-side = 포커스: 이전 · 다음
ui-panel-line-focus-number = { $count ->
        [2] 모니터 { $first } 또는 { $last }(으)로 포커스
       *[other] 모니터 { $first }~{ $last }(으)로 포커스
    }
ui-panel-line-move-side = 이동: 이전 · 다음
ui-panel-line-move-number = { $count ->
        [2] 모니터 { $first } 또는 { $last }(으)로 이동
       *[other] 모니터 { $first }~{ $last }(으)로 이동
    }
ui-panel-line-area-side = 옆 작업 공간으로 이동
ui-panel-line-area-number = { $count ->
        [2] 작업 공간 { $first } 또는 { $last }(으)로 이동
       *[other] 작업 공간 { $first }~{ $last }(으)로 이동
    }



ui-welcome-title = Tessera에 오신 것을 환영합니다
ui-welcome-intro = Tessera는 열린 창이 서로 겹치지 않도록 정렬합니다.
ui-welcome-before = 이전
ui-welcome-after = 이후: { $layout }
ui-welcome-five = 시작을 위한 단축키 다섯 가지
ui-welcome-all = 모든 단축키
ui-welcome-login = 로그인할 때 Tessera 열기
ui-welcome-arrange = 내 창 정렬
ui-welcome-later = 나중에
ui-welcome-permission = 권한 부여…
ui-welcome-missing = 손쉬운 사용 권한이 없습니다
ui-welcome-missing-detail = 이 권한이 없으면 Tessera에서 창을 이동할 수 없습니다.
ui-welcome-missing-asked = 시스템 설정의 개인정보 보호 및 보안 → 손쉬운 사용에서 Tessera를 활성화하세요.
ui-welcome-missing-asked-override = 시스템 설정의 개인정보 보호 및 보안 → 시스템 및 앱 보호 기능 오버라이드에서 Tessera를 활성화하세요.
ui-welcome-connecting = 창 관리자의 응답을 기다리는 중입니다.
ui-welcome-wait = 응답 대기 중
ui-welcome-granted = 아직 이동한 창이 없습니다. Tessera가 응답을 기다리고 있습니다.
hud-tiling-left-off = Tessera가 열려 있으며 창 정렬은 꺼져 있습니다
hud-first-arrangement = 창을 정렬했습니다
ui-welcome-tray = 트레이의 Tessera 메뉴
ui-welcome-menu = 메뉴 막대의 Tessera 메뉴
ui-welcome-tooltip = Tessera가 창을 정리하기 전에 응답을 기다리고 있습니다
ui-welcome-unavailable = 로그인 시 시작을 사용할 수 없습니다.
ui-welcome-installed = 연동 기능을 설치했습니다
ui-welcome-relogin = 로그아웃한 후 다시 로그인하여 활성화하세요. 그런 다음 Tessera를 열어 창을 정리하세요.
ui-welcome-open = 시작 화면 열기
ui-swap-offer-title = 여기서는 이 창을 바꿀 수 없습니다
ui-swap-conflict-column = { $first } 및 { $second } 창은 같은 열에 들어가지 않습니다.
ui-swap-conflict-row = { $first } 및 { $second } 창은 같은 행에 들어가지 않습니다.
ui-swap-conflict-one-column = { $app } 창은 같은 열에 들어가지 않습니다.
ui-swap-conflict-one-row = { $app } 창은 같은 행에 들어가지 않습니다.
ui-swap-conflict-anonymous = 앱
ui-swap-conflict-single = { $app } 창이 할당된 공간에 들어가지 않습니다.
ui-swap-conflict-unknown = 이 창들은 여기에 함께 들어가지 않습니다.
ui-swap-offer-fits = 이 다른 배치에는 들어갑니다.
ui-swap-offer-outside = 이 배치는 전환 순서에 없습니다.
ui-swap-offer-incomplete = Tessera가 다른 배치 확인을 마치지 못했습니다.
ui-swap-offer-no-fit = 다른 배치에도 창 { $count }개를 놓을 공간이 없습니다.
ui-swap-offer-apply = 이 배치를 사용하고 창 바꾸기
ui-swap-offer-dismiss = 닫기
ui-swap-offer-undo = 실행 취소
ui-swap-offer-receipt = { $first } 및 { $second } 창의 위치를 바꿨습니다.
ui-swap-offer-receipt-one = { $app } 창의 위치를 바꿨습니다.
ui-swap-offer-now = 현재
ui-swap-offer-suggested = 제안
ui-swap-offer-description-now = 현재 배치: { $layout }.
ui-swap-offer-description-suggested = 제안된 배치: { $layout }.
ui-swap-offer-open-layouts = 응답하려면 배치를 여세요.

error-profile-time-missing = 시간 조건에 { $key }이(가) 없습니다.
