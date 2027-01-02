# Machine-assisted translation; pending native-speaker review.
#
# Japanese messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = 日本語
language-direction = ltr

ui-tray-state-on = ウィンドウの整理: オン
ui-tray-state-off = ウィンドウの整理: オフ
ui-tray-organize = ウィンドウを整理
ui-tray-give-permission = アクセスを許可…
ui-tray-layout = レイアウト: { $layout }
ui-tray-layout-in = { $where } のレイアウト
ui-tray-profile = プロファイル
ui-tray-profile-automatic = 自動
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = 整理を一時停止中：アクセシビリティの許可がありません
ui-feedback-open-permissions = アクセスを許可…
ui-tray-preferences = 設定…
ui-tray-quit = Tessera を終了
ui-verbatim = { $value }
ui-tray-help = ヘルプ
ui-tray-about = 情報と診断
ui-tray-copy-report = レポートをコピー
ui-tray-reset-layouts = 設定からレイアウトを復元…
ui-tray-relaunch = Tessera を再起動
error-ui-clipboard-failed = レポートをクリップボードにコピーできませんでした ({ $reason })
error-ui-license-open-failed = ライセンスのページを開けませんでした ({ $reason })
error-ui-clipboard-no-display = レポートをクリップボードにコピーできませんでした: ディスプレイがありません
error-ui-clipboard-not-kept = レポートをクリップボードにコピーできませんでした: コンポジターがコピーしたテキストを保持しませんでした
ui-tray-tooltip = Tessera：{ $state }、レイアウト { $layout }
ui-tray-tooltip-permission = Tessera：整理を一時停止中、アクセシビリティの許可がありません
ui-tray-attention-name = { $label }。{ $reason }
error-tray-unsupported = このプラットフォームではトレイはサポートされていません: { $platform }
error-tray-service-unavailable = トレイサービスを利用できません: { $reason }
error-tray-spawn-failed = トレイサービスを起動できませんでした: { $reason }

error-layout-empty-area = マージンを適用すると領域が空になります
error-layout-invalid-main-pane-count = メインペインのウィンドウ数は 1 以上にしてください
error-layout-invalid-main-pane-ratio = メインペインの比率は 0 から 1 の間の有限の値にしてください
error-layout-degenerate-geometry = 領域が小さすぎて、要求されたレイアウトを適用できません
error-layout-floors-exceed-area = ウィンドウを最小サイズにしても領域に収まりません
error-control-stored-no-room = 値は保存されましたが、ウィンドウは動いていません: ディスプレイのウィンドウが収まりません


ui-workspace-name = ワークスペース { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = 設定ファイルが有効な YAML ではありません
error-config-unknown-layout = このビルドが提供していないレイアウトが設定に含まれています
error-config-unsupported-key = Tessera にない設定です
error-config-missing-file = 想定された場所に設定ファイルが見つかりませんでした
error-config-read-failed = 設定ファイルを読み込めませんでした
error-config-save-failed = 設定ファイルを保存できませんでした
error-config-serialize-failed = 設定をファイルに書き戻せませんでした
error-config-save-not-editable = 設定ファイルをそのまま編集できないため、変更せずに残しました
error-config-saved-unsynced = 設定ファイルは書き込まれましたが、ディスクへの永続化を確認できませんでした。書き込まれた設定が有効です
error-config-changed-during-save = 設定ファイルが保存中に変更されたため、何も書き込まれませんでした
error-config-invalid-regex = ウィンドウタイトルの正規表現パターンが無効です
error-config-invalid-workspace-assignment = ワークスペースへの割り当ての形式が正しくないため、適用されませんでした
error-config-invalid-workspace-layout = ワークスペースのレイアウトオプションが範囲外または形式が正しくないため、適用されませんでした
error-config-layout-workspace-index = 保存されたワークスペースのレイアウトのキーがワークスペース番号ではありません
error-config-layout-unknown = 保存されたワークスペースのレイアウトが、このビルドにないレイアウト { $layout } を指定しています
error-config-layout-missing = 保存されたワークスペースのレイアウト項目に有効なレイアウトがありません
error-config-layout-ratio = 保存されたワークスペースのレイアウトでメインペインの比率が範囲外です: { $got }
error-config-layout-count = 保存されたワークスペースのレイアウトでメインペインの数が 1 未満です: { $got }
error-config-layout-shape = 保存されたワークスペースのレイアウト項目はレイアウト名またはマッピングである必要があります (検出: { $got })
error-config-layout-outputs-shape = ワークスペースのディスプレイごとのレイアウトは、ディスプレイ名をレイアウトに対応付けるマッピングである必要があります (検出: { $got })
error-config-layout-splits-shape = ワークスペースの分割位置は、ディスプレイ名をリストに対応付けるマッピングである必要があります (検出: { $got })
error-config-layout-splits-range = 分割位置は { $low } から { $high } までの整数である必要があります (検出: { $got })
error-config-layout-flips-shape = ワークスペースの反転した分割は、ディスプレイ名を true と false のリストに対応付けるマッピングである必要があります (検出: { $got })
error-config-legacy-glob-window-title = ウィンドウタイトルのパターンには正規表現が必要です。旧形式の glob パターンは手動で更新してください
error-config-unknown-language = このビルドに含まれていない言語が設定で指定されています。システムの言語に従います
error-config-unknown-preference-value = このビルドが認識できない値が設定項目に指定されています。デフォルトを使用します
error-config-unknown-layout-shortcut = ショートカット { $field } には組み込みのレイアウトが必要です。
error-config-invalid-shortcut = ショートカットの設定が無効です
error-config-invalid-chord-empty = { $field } のショートカットに、空の修飾キー、キー、または修飾キーグループがあります
error-config-invalid-chord-unknown-group = { $field } のショートカットが、未定義の修飾キーグループ { $group } を使っています
error-config-invalid-chord-duplicate-group = { $field } のショートカットが、修飾キーグループ { $group } を 2 回使っています
error-config-invalid-chord-unknown-key = { $field } のショートカットが、未定義のキー { $key } を使っています
error-config-invalid-expected-mod-and-key = { $field } のショートカットには、修飾キーグループとキーが必要です。どちらも文字列で指定してください
error-config-invalid-expected-binding-value = { $field } のショートカットは、false か、修飾キーグループとキーを持つマッピングにしてください
error-config-invalid-extension-shadows-chord = { $field } の追加フィールドに mod と key の名前は使えません
error-config-invalid-expected-modifier-list = 修飾キーグループ { $field } はリストにしてください
error-config-invalid-expected-modifier-strings = 修飾キーグループ { $field } には文字列だけを指定してください
error-config-invalid-default-binding-removed = ショートカット { $field } が削除されています。代わりに無効にしてください
error-config-invalid-unknown-command = { $field } は、このビルドにないコマンドです
error-config-invalid-duplicate-chord = { $field } のショートカットは、すでに別のコマンドが使っています
error-config-invalid-expected-sequence = { $field } はリストにしてください
error-config-invalid-expected-identity-or-mapping = { $field } の各項目は、識別子かマッピングにしてください
error-config-invalid-expected-window-title-strings = { $field } のウィンドウタイトルは文字列にしてください
error-config-invalid-expected-window-title-sequence = { $field } のウィンドウタイトルはリストにしてください
error-config-invalid-expected-identity = { $field } の各項目には、ID か空でない識別情報が必要です
error-config-invalid-unrecognized-identity-keys = { $field } の項目に、不明な識別キー（{ $found }）があります。使えるキー: { $accepted }
error-config-invalid-unmatched-extension-template = { $field } のルールには追加フィールドがあり、失われます。先に明示的に削除してください
error-config-invalid-preference-type = 設定項目 { $field } の値の型が正しくありません
error-config-invalid-preferences-unreadable = { $field } の設定を読み取れません: { $detail }
error-config-invalid-percentage-out-of-range = 設定項目 { $field } は { $min } から { $max } までのパーセント値にしてください
error-config-invalid-null-value = 設定項目 { $field } は null にできません
error-config-invalid-resize-step-refused = 設定項目 { $field } はリサイズ幅を受け付けません
error-config-invalid-layouts-refused = 設定項目 { $field } はレイアウトを受け付けません
# --- Application startup and runtime diagnostics ---

error-app-config-path = 設定ファイルのパスを特定できませんでした
error-app-config-migration = 設定を新しいフォルダーへ移動できませんでした
error-app-config-load = 設定ファイルを読み込めませんでした
error-app-config-save = 設定ファイルを保存できませんでした
error-app-config-save-open = 保存できませんでした。変更は今は有効で、Tessera が再試行します。その前に設定を再読み込みすると、変更は失われます。
log-info-app-config-defaults = 設定ファイルが見つかりませんでした。組み込みのデフォルトを使用します
log-info-app-config-migrated = 設定を { $from } から { $to } へ移動しました
log-info-app-config-linked = 設定を { $from } から { $to } にリンクしました
log-warning-app-config-duplicate = 設定が { $former } と { $current } の両方にあります。{ $current } のものを使います
log-warning-app-language-override = 要求された言語はサポートされていません。英語を使用します
error-app-backend = ウィンドウ管理のバックエンドを初期化できませんでした
error-app-backend-runtime = ウィンドウ管理のバックエンドが操作を完了できませんでした
error-app-backend-unsupported = ウィンドウ管理のバックエンドはこの操作をサポートしていません
error-app-output-without-window = そのモニターにはフォーカスできるウィンドウがありません
error-app-backend-unsupported-picker = ウィンドウ選択
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = この操作に必要な機能は、このセッションでは利用できません
error-app-backend-missing-operation = ウィンドウ管理のバックエンドに、ウィンドウの整理に必要な操作がありません
error-app-tiling-needs-permission = ウィンドウの整理にはアクセシビリティの許可が必要ですが、まだ許可されていません。
error-app-kwin-service-name-taken = 別のプロセスがセッションバス上の app.tesseratiling.Tessera.KWin をすでに所有しているため、KWin スクリプトは Tessera ではなくそのプロセスと通信してしまいます。そのプロセスを停止して Tessera を再起動してください
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = X11 ディスプレイに接続できません
error-app-unavailable-x11-screen = X11 の設定にスクリーンが一つもありません
error-app-unavailable-ewmh-atoms = EWMH アトムを読み取れませんでした
error-app-unavailable-wm-check-absent = EWMH 対応のウィンドウマネージャーが動作していません
error-app-unavailable-wrong-wm = ウィンドウマネージャーは { $found } です。{ $expected } ではありません
error-app-unavailable-wm-query-failed = ウィンドウマネージャーの名前を読み取れませんでした: { $detail }
error-app-unavailable-gnome-extension = GNOME との連携機能がありません。`tessera gnome-extension install` でインストールしてください。その後、ログアウトして再度ログインしてください
error-app-unavailable-gnome-extension-incompatible = GNOME Shell の Wayland 連携拡張機能に互換性がありません: { $detail }
error-app-unavailable-gnome-extension-unverified = GNOME Shell の Wayland 連携拡張機能を検証できません: { $detail }
error-app-gnome-extension-drifted = インストール済みの GNOME Shell 拡張機能が Tessera に同梱のコピーと異なります: { $detail }
error-app-gnome-extension-missing = インストール済みの GNOME Shell 拡張機能が見つからないため、同梱のコピーと比較できません: { $detail }
error-app-gnome-extension-unreadable = インストール済みの GNOME Shell 拡張機能を読み取れません: { $detail }
error-app-unavailable-gnome-extension-refused-peer = GNOME Shell の Wayland 連携拡張機能がこのプロセスをコントローラーとして拒否しました: { $detail }
error-app-unavailable-kwin-script = KDE Plasma との連携機能がありません。`tessera kwin-script install` でインストールしてください
error-app-unavailable-kwin-script-incompatible = KWin の Wayland 連携スクリプトに互換性がありません: { $detail }
error-app-unavailable-kwin-peer-unverified = KWin 連携の呼び出し元が KWin であると確認できません: { $detail }
error-app-unavailable-missing-operation = ウィンドウの整理に必要な { $operation } 操作がセッションにありません
error-app-unavailable-inspection-failed = 検査セッションを開けませんでした: { $detail }
error-app-unavailable-win32-client = Win32 クライアントを起動できませんでした: { $detail }
error-app-degraded-physical-outputs = 物理ディスプレイのみ利用でき、論理ディスプレイのグループ化は利用できません。
error-app-degraded-shortcut-inventory = xfconf-query が見つかりません: 使用済みの XFCE ショートカットを読み取れません
error-app-degraded-accessibility-permission = macOS のアクセシビリティ権限が許可されていません: ウィンドウの移動やサイズ変更はできません
error-app-degraded-drag-drop-polled = このディスプレイではウィンドウのドラッグ追跡の効率が低下しています
error-app-degraded-kwin-script-drifted = インストール済みの KWin スクリプトは別のバージョンの Tessera のものです: ウィンドウの配置は動作します。スクリプトを更新すると、別のポートに接続したモニターへウィンドウが戻るなど、不足している機能が使えます
error-app-degraded-gnome-extension-drifted = インストール済みの GNOME Shell 拡張機能は別のバージョンの Tessera のものです: ウィンドウの配置は動作します。拡張機能を更新して再度ログインすると、別のポートに接続したモニターへウィンドウが戻るなど、不足している機能が使えます
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = { $operation } はこのアダプターでは実装されていません
error-app-unsupported-inspection-read-only = 読み取り専用の検査セッションではスナップショットを取得できません
error-app-unsupported-output-not-connected = ディスプレイ { $output } は接続されていません
error-app-unsupported-undocumented-com = これは文書化されていない COM インターフェースからのみ到達できますが、Tessera はそれを使用しません
error-app-unsupported-permission-required = 付与されていない権限が必要です
error-app-unsupported-no-public-workspace-api = このプラットフォームにはワークスペース用の公開 API がなく、Tessera は非公開 API を使用しません
error-app-unsupported-no-public-maximize-api = このプラットフォームにはウィンドウを最大化する公開 API がありません
error-app-unsupported-attribute-not-settable = このウィンドウでは { $attribute } を設定できません
error-app-unsupported-attribute-unsupported = このウィンドウでは { $attribute } はサポートされていません
error-app-unsupported-platform-call = { $call } はサポートされていません（コード { $code }）
error-app-unsupported-not-applied = 操作は適用されませんでした（{ $reason }）
error-app-operation-permission-required = リクエストが拒否されました: 権限が必要です
ui-autostart-approval-title = ログイン項目での許可が必要です
error-app-autostart-requires-approval = システム設定 › ログイン項目で Tessera を許可してください。
error-app-operation-request-failed = リクエストを送信できませんでした
error-app-autostart-failed = ログイン時の起動を変更できませんでした
error-app-operation-confirmation-timeout = 期限までにリクエストが確認されませんでした
error-app-operation-incomplete-observation = リクエストは一部しか適用されませんでした
error-app-operation-superseded = リクエストはより新しいものに置き換えられました
error-app-operation-external-change = リクエストは別の変更によって上書きされました
error-app-operation-decorations-refused = このウィンドウのタイトルバーと枠は変更できません
error-app-operation-window-fullscreen = 全画面表示のウィンドウは移動やサイズ変更ができません
error-app-operation-window-fixed = ウィンドウのサイズが固定されているため、移動やサイズ変更はできません
error-app-operation-extension-disabled = リクエストの保留中にウィンドウマネージャー連携が無効になりました
error-app-operation-stale-epoch = このリクエストはウィンドウマネージャー連携への以前の接続に属していました
error-app-operation-window-not-found = ウィンドウはすでに存在しません
error-app-operation-workspace-not-found = ワークスペースが存在しません
error-app-lifecycle = アプリケーションのライフサイクルを完了できませんでした
error-app-decorations-restore = ウィンドウのタイトルバーと枠を元に戻せませんでした
error-app-windows-not-back = 一部のウィンドウがまだ元の位置に戻っていません。動作の遅いアプリのウィンドウは、このあと戻ることがあります
error-app-logging-init = ログ出力を開始できませんでした
error-app-command = 要求された整理コマンドを完了できませんでした
error-command-unavailable = この Tessera のビルドにはこのコマンドが含まれていません
error-app-application-id = アプリケーションのアプリケーション ID が想定外です
error-app-already-running = このセッションでは Tessera がすでに実行されています
error-app-service-not-running = このセッションでは Tessera が実行されていないため、再読み込みする対象がありません
error-app-not-running = このセッションでは Tessera が実行されていません。起動してからもう一度お試しください
error-app-starting = Tessera はまだ起動中のため、コマンドを実行できませんでした。数秒後にもう一度お試しください
error-app-awaiting-desktop = Tessera はまだデスクトップに接続されていないため、ウィンドウを配置できません。接続は自動的に行われます。異常終了の後は 30 秒ほどかかることがあります。接続されない場合は、`tessera --debug-info` を実行して理由を確認してください
ui-app-reopen-forwarded = Tessera はすでに実行中です。実行中のインスタンスで設定を開きます
error-app-usage = コマンドライン引数が無効です
error-app-platform-unsupported = このプラットフォームは要求された機能をサポートしていません
error-app-tray = トレイアイコンを表示できませんでした
error-app-platform-unsupported-backend = このデスクトップセッションにはウィンドウ管理のバックエンドがありません
error-app-platform-unsupported-ui = このプラットフォームにはユーザーインターフェースのプロバイダーがありません
error-app-gui-exe-gui-only = この実行ファイルは Tessera の起動専用です。ヘルプなどのコマンドには tessera コマンドを使用してください
error-app-command-unknown-output = 要求された整理コマンドが不明なディスプレイを指定しています
error-app-command-no-window = 操作対象のアクティブなウィンドウがありません
error-app-command-no-tiled-window = アクティブなディスプレイに整理されたウィンドウがありません
error-app-command-no-output = リクエストに一致する接続済みのディスプレイがありません
error-app-command-monitor-without-workspaces = このディスプレイはどのワークスペースでも同じウインドウを表示するため、ウインドウはここに残ります
error-app-command-unsupported = このコマンドはこのプラットフォームではサポートされていません
error-app-command-invalid-value = Tessera が使用できない値がコマンドに指定されました
error-app-command-geometry-refused = レイアウトが利用可能な領域にウィンドウを収められません
error-app-relaunch-current-exe = 実行中の実行ファイルのパスを読み取れませんでした
error-app-relaunch-exec = Tessera が自身を再起動できませんでした
error-app-not-debug-mode = このコマンドは診断モードではありません
error-service-unit-status = systemd が想定外のサービス状態を報告しました
error-service-timeout = サービスマネージャーが時間内に応答しませんでした
cli-debug-info-config-missing = 見つかりません
cli-debug-info-config-loaded = 読み込み済み、{ $diagnostics ->
        *[other] { $diagnostics } 件の診断
    }
cli-debug-info-config-invalid = 無効: { $error }
cli-debug-info-ui-provider-none = なし（{ $error }）
cli-debug-info-ui-override-unused = { $forced } は未使用
cli-debug-info-monitor-primary = （プライマリ）
cli-debug-info-desktops = { $count }（現在 { $current }）
cli-debug-info-desktops-unavailable = 利用不可（このシステムにはデスクトップ API がありません）
cli-debug-info-hidden-controls-none = なし
cli-debug-info-not-implemented = このアダプターでは実装されていません
cli-debug-info-stage-manager = Stage Manager がオンです。他のステージに隠れたウィンドウは、整理の対象から外れる場合があります。
cli-debug-info-ui-provider = ユーザーインターフェースは { $provider } プロバイダーを使用しています
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] ユーザーインターフェースは { $provider } プロバイダーにフォールバックしました
       *[other] { $forced } を使用できなかったため、ユーザーインターフェースは { $provider } プロバイダーにフォールバックしました
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    使用法: tessera [OPTIONS] [COMMAND]

    オプション:
      -h, --help       このヘルプを表示
      --version        バージョンを表示
      --preferences    設定を開く
      --autostart     バックグラウンドで実行
      --debug-info    診断情報を表示
      --log, -v       詳細なログを有効にする

    コマンド:
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = アプリケーションを正常に起動できませんでした
error-service-command = サービスコマンドを完了できませんでした
error-service-entry-exec = 自動起動エントリに使用可能な Exec 行がありません
error-service-not-installed = Tessera の LaunchAgent がインストールされていません。先に "tessera service install" を実行してください
cli-mcp-disabled = MCP サーバーは無効です。設定で mcp-enabled: true にしてください
cli-mcp-daemon-not-running = Tessera デーモンが実行されていないか、MCP リスナーが起動しなかったため、接続先がありません
cli-mcp-daemon-closed = Tessera デーモンが応答せずに接続を閉じました。MCP エージェントの最大数にすでに達している可能性があります
cli-mcp-daemon-untrusted = Tessera の MCP ソケットは信頼できません。フォルダーまたはソケットがあなたのユーザー専用ではないか（所有者またはアクセス権）、別のユーザーのプロセスが応答しました。何も中継していません
error-service-exit-status = サービスコマンドがエラーステータスで終了しました
error-service-terminated = サービスコマンドが完了前に終了されました
cli-service-status = Tessera の LaunchAgent: { $plist ->
        [installed] インストール済み
       *[missing] 未インストール
    }、{ $state ->
        [running] launchd に読み込まれ実行中 (PID { $pid })
        [loaded] launchd に読み込まれているが停止中
       *[unloaded] launchd に読み込まれておらず停止中
    }
cli-service-status-systemd = Tessera のユーザーサービス: { $unit ->
        [installed] インストール済み
       *[missing] 未インストール
    }、{ $enabled ->
        [enabled] 有効
       *[disabled] 無効
    }、{ $state ->
        [running] 実行中
        [failed] 失敗
        [starting] 起動中
        [stopping] 停止処理中
       *[stopped] 停止中
    }
error-app-preferences-change = 設定の変更を適用できませんでした
error-app-preferences-partial = 設定は一部のみ適用されました。実行中の状態または保存済みの設定が変更されている可能性があります
error-app-preferences-config = 設定を構成に適用できませんでした

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Tessera の設定
ui-section-layout = レイアウト
ui-section-scope = 整理の適用範囲
ui-section-arrangement = レイアウトの適用方式
ui-section-shortcuts = キーボードショートカット
ui-section-actions = アクション
ui-label-layout = デフォルトのレイアウト
ui-label-scope = 適用範囲
ui-label-output = ディスプレイ
ui-label-independent-per-output = ディスプレイごとに 1 つのレイアウト
ui-label-padding = 画面の端からの距離
ui-label-padding-slider = 画面の端からの距離（スライダー）
ui-tooltip-padding = 四辺に同じ値。
ui-disabled-padding-uneven = 四辺の値が異なります。「{ ui-label-padding-sides }」で 1 辺ずつ変更してください。
ui-label-padding-sides = 各辺を個別に調整
ui-tooltip-padding-sides = バーやパネルのために、片側だけ余白を空けたいときに使います。
ui-label-padding-each-side = 各辺の距離
ui-label-padding-top = 上
ui-label-padding-right = 右
ui-label-padding-bottom = 下
ui-label-padding-left = 左
ui-label-hud-duration = 表示時間
ui-label-hud-duration-slider = 表示時間（スライダー）
ui-tooltip-hud-duration = 600〜5000 ミリ秒。
ui-label-main-pane-count = メインペインのウィンドウ数
ui-label-main-pane-ratio = メインペインの比率
ui-section-main-pane = メインペイン
ui-label-small-window-threshold = 幅と高さが次より小さい
ui-tooltip-small-window-threshold = 幅と高さの両方がこの値より小さい必要があります。
ui-disabled-small-window-threshold = 「{ ui-label-float-small-windows }」をオンにすると、この上限を設定できます。
ui-limit-minimum = 最小値は { $value } です。
ui-limit-maximum = 最大値は { $value } です。
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = ウィンドウ
ui-unit-milliseconds = ミリ秒
ui-unit-percent = %
ui-caption-with-unit = { $label }（{ $unit }）
ui-help-number-commit = Enter キーを押すか、フィールドから移動すると反映されます。
ui-button-close = 閉じる
ui-window-minimize = 最小化
ui-window-maximize = 最大化
ui-label-rule-app = アプリケーション
ui-action-scope-all-outputs = すべてのディスプレイ
ui-action-scope-output = 1 つのディスプレイ
ui-action-scope-output-named = ディスプレイ { $name }
ui-monitor-fallback-name = ディスプレイ { $number }
ui-action-arrangement-shared = ディスプレイ間で共通レイアウト
ui-action-arrangement-independent = ディスプレイごとに個別レイアウト
error-ui-margin-invalid = マージンには 0 から 4294967295 までの整数を指定できます。
error-ui-padding-invalid = 画面の端からの距離には 0 から 4294967295 までの整数を指定できます。
error-ui-main-pane-count-invalid = メインペインには 1 から 32 までのウィンドウを指定できます。
error-ui-main-pane-ratio-invalid = メインペインの比率には { $min } から { $max } までの整数を指定できます。
error-ui-small-window-threshold-invalid = 小さいウィンドウのしきい値には { $min } から { $max } までの整数を指定できます。
error-ui-shortcut-accelerator-invalid = ショートカットには、<Alt>space のように修飾キーとキーが必要です。
error-ui-window-rule-invalid = ウィンドウルールは、空でないパターンをコンマ区切りで指定します。
error-ui-accent-color-invalid = 色は #336699 のように、# と 6 桁の 16 進数で指定します。

ui-layout-tall = メイン左
ui-layout-tall-right = メイン右
ui-layout-wide = メイン上
ui-layout-two-pane = 2 ペイン
ui-layout-two-pane-right = 2 ペイン（右）
ui-layout-three-column-left = 3 列（左）
ui-layout-middle-wide = メイン中央
ui-layout-three-column-right = 3 列（右）
ui-layout-four-column-left = 4 列（左）
ui-layout-four-column-right = 4 列（右）
ui-layout-maximized = 最大化
ui-layout-column = 列
ui-layout-row = 行
ui-layout-floating = フローティング
ui-layout-widescreen-tall = ワイド画面用メイン左
ui-layout-widescreen-tall-right = ワイド画面用メイン右
ui-layout-bsp = 二分割
ui-layout-grid = グリッド
ui-layout-centered = 中央
ui-layout-adaptive-columns = アダプティブ列

hud-layout-changed = レイアウト：{ $name }
hud-layout-changed-in = レイアウト：{ $name }（{ $detail }）
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = レイアウト
hud-scope-changed = 適用範囲：{ $name }
hud-arrangement-changed = レイアウトの適用方式：{ $name }
hud-geometry-adjusted = ウィンドウマネージャーが { $requested } を { $effective } に調整しました
hud-geometry-rejected = ウィンドウマネージャーが { $layout } のジオメトリを拒否しました
hud-window-count = ウィンドウ { $count } 個
hud-window-not-placed = { $app } を配置できませんでした
hud-mcp-agent-changed = 接続中の AI エージェント：{ $count }

hud-window-title = Tessera HUD
ui-no-output = ディスプレイが検出されません

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = アプリケーション
ui-header-desc-application = Tessera の表示方法: 言語、起動、アイコン、通知。
ui-tab-session = エリアとウィンドウ
ui-header-desc-session = Tessera が今整理しているもの。ワークスペースのレイアウトを変えたり、ここからウィンドウを移動したりできます。
ui-header-desc-session-monitors = Tessera が各モニターで整理しているもの。レイアウトを変えたり、ここからウィンドウを移動したりできます。
ui-tab-layouts = レイアウト
ui-tab-shortcuts = ショートカット
ui-tab-mouse = マウス

# General preferences pane
ui-label-window-margins = ウィンドウ間にマージンを使う
ui-tooltip-window-margins = オフにしても選んだサイズは消えません。
ui-label-window-margin-size = マージンのサイズ
ui-label-window-margin-size-slider = マージンのサイズ（スライダー）
ui-tooltip-window-margin-size = ウィンドウ間のマージンのサイズです。
ui-label-smart-window-margins = ウィンドウが1つのときはマージンを外す
ui-tooltip-smart-window-margins = ウィンドウが 1 つだけのときは全体を使います。
ui-disabled-smart-window-margins = 「{ ui-label-window-margins }」をオンにすると、このオプションを使えます。
ui-label-window-minimum-width = 最小幅
ui-tooltip-window-minimum-width = 整理されたウィンドウの制限です。 小さいウィンドウをフロートさせるには { ui-tab-rules } → { ui-label-float-small-windows } を参照してください。
ui-label-window-minimum-height = 最小の高さ
ui-tooltip-window-minimum-height = 整理されたウィンドウの制限です。
ui-label-window-max-count = 最大ウィンドウ数
ui-tooltip-window-max-count = 同時に整理できるウィンドウの最大数です。
ui-label-new-windows-to-main = 新しいウィンドウをメインペインで開く
ui-tooltip-new-windows-to-main = 新しいウィンドウはレイアウトのメインペインに入ります。
ui-section-return-monitors = モニター
ui-label-return-monitor = モニターの再接続時にウィンドウを元に戻す
ui-return-monitor-workspace = 開いている各ウィンドウが元のモニター、ワークスペース、位置に戻ります。
ui-return-monitor-place = 開いている各ウィンドウが元のモニターと位置に戻ります。
ui-label-follow-space-thrown-windows = ウィンドウと一緒に移動先のワークスペースへ切り替える
ui-tooltip-follow-space-thrown-windows = オフの場合、今の場所にとどまり、ウィンドウだけが移動します。
ui-tooltip-independent-per-output = オフの場合、すべてのディスプレイで同じレイアウトを使います。
ui-tooltip-independent-per-output-on = オンの場合、ディスプレイごとに別のレイアウトを使います。
ui-label-disable-padding-on-builtin-display = 内蔵ディスプレイでは縁を外す
ui-tooltip-disable-padding-on-builtin-display = 外部ディスプレイでは余白を保ちます。
ui-label-restore-layouts-on-launch = 起動時にレイアウトを復元
ui-tooltip-restore-layouts-on-launch = 前回のセッションの整理を復元します。
ui-label-show-tray-icon = トレイにアイコンを表示
ui-label-autostart = ログイン時に起動
ui-tooltip-show-tray-icon = アイコンがない場合は、アプリケーションメニューから Tessera を開いてください。
ui-label-show-menubar-icon = メニューバーにアイコンを表示
ui-tooltip-show-menubar-icon = アイコンがない場合は、Finder または Spotlight から Tessera を開いてください。
ui-tooltip-autostart = デスクトップへのログイン時に Tessera を自動で開きます。
ui-label-ignore-menu-bar = パネルが確保する領域を使う
ui-label-ignore-menu-bar-gnome = GNOME のパネルが確保する領域を使う
ui-label-ignore-menu-bar-plasma = Plasma のパネルが確保する領域を使う
ui-label-ignore-menu-bar-xfce = XFCE のパネルが確保する領域を使う
ui-label-ignore-menu-bar-windows = Windows のパネルが確保する領域を使う
ui-tooltip-ignore-menu-bar = ウィンドウがシステムのパネルやバーの下に入ることがあります。
ui-tooltip-ignore-menu-bar-macos = ウィンドウをメニューバーや Dock の下に配置できます。
ui-label-enables-layout-hud = レイアウト切り替え時
ui-tooltip-enables-layout-hud = 選んだレイアウトの名前と図を表示します。
ui-label-enables-layout-hud-on-space-change = ワークスペース切り替え時
ui-tooltip-enables-layout-hud-on-space-change = アクティブなワークスペースの名前を表示します。
ui-label-enables-window-count-hud = ウィンドウ数を含める
ui-tooltip-enables-window-count-hud = 通知にウィンドウ数を加えます。
ui-label-notification-style = 通知の表示先
ui-notification-style-system-help = 通知センターに残ります。
ui-notification-style-system = システム通知
ui-notification-style-system-macos = macOS の通知
ui-notification-style-system-windows = Windows の通知
ui-notification-style-system-gnome = GNOME の通知
ui-notification-style-system-plasma = Plasma の通知
ui-notification-style-system-xfce = XFCE の通知
ui-notification-style-overlay-help = モニター中央に、レイアウトの図を添えた短いカードが表示されます。
ui-notification-style-hud = 画面上表示（HUD）
ui-label-language = 言語
ui-tooltip-language = 「自動」はシステムの言語に従います。
ui-language-auto = 自動（システムに従う）
ui-label-theme = テーマ
ui-description-theme = システムに従うは、システムの外観に合わせます。
ui-choice-theme-auto = システムに従う
ui-choice-theme-light = ライト
ui-choice-theme-dark = ダーク
ui-label-accent-follow = システムの色に従う
ui-description-accent-follow = OS のアクセントカラーを使います。オフにすると色を選べます。
ui-label-accent-color = アクセントカラー
ui-description-accent-color-locked = 色を選ぶには「システムの色に従う」をオフにしてください。
ui-description-accent-color = 強調表示とプレビューに使う色です。
ui-label-window-decorations = タイトルバーと枠
ui-window-decorations-keep = すべてのウィンドウで維持
ui-window-decorations-hide-tiled = 整理されたウィンドウで隠す
ui-window-decorations-hide-tiled-help = 整理されたウィンドウは領域全体を使用できます。フローティングウィンドウはタイトルバーと枠を維持します。
ui-unavailable-workspace-move = このシステムにはウィンドウを別のワークスペースへ移動する手段がないため、利用できません。
ui-workspace-assignments-unsupported = ウィンドウシステムが Tessera によるワークスペースへのウィンドウの送信を許可していないため、ワークスペースの割り当ては提供されません。
ui-decorations-refused-client-side = { $count ->
   *[other] { $count } 個の整理されたウィンドウはタイトルバーを維持します。これらは独自のタイトルバーを描画します。
}
ui-decorations-refused-fullscreen = { $count ->
   *[other] { $count } 個の整理されたウィンドウは、全画面の間はウィンドウ装飾を維持します。装飾は後で隠されます。
}
ui-decorations-refused-shaped = { $count ->
   *[other] { $count } 個の整理されたウィンドウはウィンドウ装飾を維持します。これらは独自の形状を持ち、ウィンドウマネージャーはこのようなウィンドウの装飾を変更しません。
}
ui-decorations-refused-window-type = { $count ->
   *[other] { $count } 個の整理されたウィンドウは、ウィンドウマネージャーが装飾しないタイプです（デスクトップ、ドック、スプラッシュ）。
}

# Layouts preferences pane
ui-label-add-layout = レイアウトを追加
ui-button-add-layout = レイアウトを追加…
ui-layouts-added = { $name } をサイクルの末尾に追加しました。
ui-label-remove-layout = { $name } をサイクルから外す
ui-label-move-layout = { $name } を移動
ui-layouts-move = 移動…
ui-layouts-move-start = 先頭へ移動
ui-layouts-move-earlier = 前へ移動
ui-layouts-move-later = 後ろへ移動
ui-layouts-move-end = 末尾へ移動
ui-label-open-custom-layouts-folder = レイアウトのフォルダー
ui-layouts-custom-error-title = カスタムレイアウトのエラー
ui-button-open-custom-layouts-folder = フォルダーを開く
ui-button-relaunch-now = 今すぐ再起動
ui-label-test-notification = 通知をテスト
ui-help-test-notification = 選んだ場所に、今すぐサンプル通知を表示します。
ui-button-test-notification = 通知をテスト
ui-test-notification-message = Tessera の通知はこのように表示されます。
ui-label-window-resize-interval = サイズ変更の刻み幅
ui-tooltip-window-resize-interval = ショートカットがメインペインを拡大または縮小する幅。
error-ui-window-resize-interval = 1 から 100 までのパーセンテージを入力してください。

# Floating preferences pane
ui-label-floating-is-blacklist = ルールのないウィンドウ
ui-label-float-small-windows = 小さいウィンドウをフローティングにする
ui-tooltip-float-small-windows = どのアプリケーションにも適用されます。幅と高さの両方が値より小さい必要があります。 配置の最小値は { ui-tab-layouts } → { ui-label-window-minimum-width } にあります。

# Mouse preferences pane
ui-label-mouse-follows-focus = ポインターをアクティブになったウィンドウへ移動
ui-tooltip-mouse-follows-focus = キーボードでウィンドウを切り替えると、ポインターがその中央に移動します。
ui-label-focus-follows-mouse = ポインターの下のウィンドウをアクティブにする
ui-tooltip-focus-follows-mouse = ウィンドウにポインターを重ねると、入力先が変わります。
ui-label-mouse-swaps-windows = ウィンドウをドラッグして位置を入れ替える
ui-tooltip-mouse-swaps-windows = 別のウィンドウの上で離すと、2 つの位置が入れ替わります。
ui-label-mouse-resizes-windows = 境界をドラッグして分割を調整する
ui-button-open-shortcuts = ショートカットを開く
ui-tooltip-mouse-resizes-windows = ウィンドウ間の境界がドラッグに合わせて動きます。
ui-diagram-mouse-follows-focus = ポインターがアクティブになったウィンドウの中央に移動します。
ui-diagram-focus-follows-mouse = ポインターの下のウィンドウが、クリックなしでアクティブになります。
ui-diagram-mouse-swaps-windows = 2つのウィンドウが場所を入れ替えます。
ui-diagram-mouse-resizes-windows = 2つのウィンドウの間の境界が動きます。

# Debug preferences pane
ui-label-show-debug-info = デバッグ情報を表示
ui-tooltip-show-debug-info = ログに技術的な詳細を追加で記録します。
ui-button-copy-debug-info = レポートをコピー
ui-tooltip-copy-debug-info = システム、ディスプレイ、レイアウトの診断データをクリップボードにコピーします
ui-preferences-unconnected = これらの設定はまだこのセッションに接続されていません。変更は保存できません。
error-ui-preference-number = 0 から 4294967295 までの整数を入力してください。
error-ui-adwaita-init-failed = libadwaita を初期化できませんでした: { $reason }
error-notification-unsupported-platform = このプラットフォームではシステム通知がサポートされていません
error-notification-hud-unavailable = HUD の通知オーバーレイは利用できません
error-notification-delivery-failed = 通知を配信できませんでした（{ $reason }）
error-notification-server-silent = 通知サーバーが前回の配信に応答しませんでした
ui-hint-screen-padding-asymmetric = 画面端の余白が辺ごとに異なるため、設定されたとおりに表示しており、ここでは編集できません。変更するには設定ファイルを編集してください。
ui-label-floating-applications = アプリケーションクラスのパターン
error-ui-rule-empty = タイトルを追加する前に、空でないパターンを入力し、アプリケーションを選択してください。
ui-debug-no-snapshot = このセッションから診断スナップショットは提供されていません。
ui-feedback-retry = もう一度試す
ui-feedback-retry-saved = 保存しました。
ui-change-no-answer = セッションが時間内に応答しなかったため、変更は適用されませんでした。
ui-toast-tiling-on = ウィンドウの整理をオンにしました。
ui-toast-tiling-off = ウィンドウの整理をオフにしました。
ui-feedback-retry-failed = まだ保存されていません。
ui-feedback-not-saved = 保存できませんでした
ui-feedback-not-saved-detail-hint = 変更は画面に残っていますが、まだ保存されていません。理由は「情報と診断」にあります。
ui-feedback-not-saved-toast = 保存できませんでした。変更は今は有効ですが、まだ書き込まれていません。
ui-feedback-rule-not-saved-toast = 保存できませんでした。ルールは変更前のままです。
ui-preference-draft-not-saved = 保存も確定もされていません。このコントロールに表示されている値は未適用の下書きです。
ui-preference-pending = { $control }：{ ui-preference-draft-not-saved }{ $reason }
ui-shortcuts-hint = <Control><Alt>Return のような GTK のキーの組み合わせを使用します。コマンドを無効にするには、フィールドを空にしてください。
ui-shortcut-disabled = 無効
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = シフト
ui-key-super = Super
ui-key-win = Win
ui-key-space = スペース
ui-key-return = エンター
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = バックスペース
ui-key-delete = デリート
ui-key-insert = インサート
ui-key-home = ホーム
ui-key-end = エンド
ui-key-page-up = ページアップ
ui-key-page-down = ページダウン
ui-shortcut-change = 変更
ui-shortcut-disable = 無効にする
ui-shortcut-dialog-restore = 既定に戻す
ui-shortcuts-filter = ショートカットを検索
ui-shortcuts-filter-placeholder = 例: レイアウト、スペース
ui-shortcuts-group-layouts = レイアウト
ui-shortcuts-group-windows = ウィンドウ
ui-shortcuts-group-monitors = ディスプレイ
ui-shortcuts-group-areas = ワークスペース
ui-shortcuts-group-session = セッション
ui-shortcuts-group-conflicts = 競合
ui-shortcuts-not-registered-title = ショートカットが登録されていません
ui-shortcuts-not-registered = ショートカットがデスクトップに登録されていないため、競合を確認できず、組み合わせが動作しない可能性があります。
ui-shortcuts-integration-disconnected = ウィンドウマネージャーとの連携が切断されています。変更は保存されており、再接続するとショートカットが再登録されます。
ui-shortcuts-filter-all = すべて
ui-shortcuts-filter-primary = 主要
ui-shortcuts-filter-conflicts = 競合 ({ $count })
ui-shortcuts-more = その他…
ui-shortcuts-bases-title = 基本の組み合わせ
ui-shortcuts-bases-summary = ショートカットが共有する修飾キー
ui-shortcuts-bases-hint = 各ショートカットは、基本の組み合わせにキーを 1 つ加えたものです。基本の組み合わせを変えると、それを使うすべてのショートカットが変わります。
ui-shortcuts-base = 基本の組み合わせ { $number }
ui-shortcuts-base-uses = { $count ->
       *[other] { $count } 件のショートカットで使用中。
    }
ui-shortcuts-base-unset = 未設定です。キーにチェックを入れて作成します。
error-ui-modifier-group-empty = 基本の組み合わせ { $number } には、キーが 1 つ以上必要です。
error-ui-modifier-group-in-use = 基本の組み合わせ { $number } は、まだショートカットで使われています: { $count } 件。
error-ui-modifier-group-shift-only = 基本の組み合わせには Ctrl、Alt、Super のいずれかが必要です。
ui-shortcuts-empty-title = ショートカットが見つかりません
ui-shortcuts-empty-hint = 別の名前やキーをお試しください。
ui-shortcuts-bases-note = ショートカットが共有する修飾キー
ui-shortcut-change-for = 「{ $action }」のショートカットを変更
ui-shortcut-disable-for = 「{ $action }」のショートカットを無効にする
ui-shortcut-restore-default-for = 「{ $action }」のショートカットを既定に戻す
ui-shortcut-default-again = 別のアクションがキーを使用しているため、既定のショートカットに戻しました：{ $names }
ui-shortcut-announce-set = 「{ $action }」のショートカット：{ $combination }
ui-shortcut-announce-disabled = 「{ $action }」のショートカットを無効にしました
ui-shortcut-collision-occupied = 既に { $owner } が使用しています。
ui-shortcut-collision-occupied-unknown = 既に別のアプリケーションが使用しています。
ui-shortcut-collision-duplicate = 別の Tessera のアクションが同じ組み合わせを使用しています。
ui-shortcut-holder-other-app = 別のアプリケーション
ui-shortcut-holder-tessera = 別の Tessera のアクション
ui-shortcut-collision-grabbed = 別のアプリケーションが既にこの組み合わせを使用しているため、動作しません。
ui-shortcut-collision-system = macOS がこの組み合わせをシステムのショートカット用に予約しているため、動作しません。
ui-shortcut-collision-unmapped = システムがこのキーを認識しないため、ショートカットは動作しません。
ui-shortcut-collision-absent = 現在のキーボードレイアウトにこのキーがないため、ショートカットは動作しません。
ui-shortcut-collision-unmodified = このキーは文字を入力するため、GNOME では Ctrl・Alt・Super なしのグローバルショートカットにできません。設定の項目はそのまま残ります。
error-ui-shortcut-in-use = この組み合わせは既に { $owner } が使用しています。
error-ui-page-control-untitled = ページを再作成できませんでした。コントロール { $control } にタイトルがありません。
ui-command-cycle-layout = レイアウトを順に切り替え（次へ）
ui-command-cycle-layout-backward = レイアウトを順に切り替え（前へ）
ui-command-shrink-main = メインペインを縮小
ui-command-expand-main = メインペインを拡大
ui-command-increase-main = メインペインのウィンドウを増やす
ui-command-decrease-main = メインペインのウィンドウを減らす
ui-command-increase-window-max-count = 最大ウィンドウ数を増やす
ui-command-decrease-window-max-count = 最大ウィンドウ数を減らす
ui-command-custom = カスタムレイアウトコマンド { $number }
ui-command-focus-ccw = 前のウィンドウをフォーカス
ui-command-focus-cw = 次のウィンドウをフォーカス
ui-command-focus-main = メインウィンドウをフォーカス
ui-command-focus-screen-ccw = 前のディスプレイをフォーカス
ui-command-focus-screen-cw = 次のディスプレイをフォーカス
ui-command-swap-screen-ccw = ウィンドウを前のディスプレイへ移動
ui-command-swap-screen-cw = ウィンドウを次のディスプレイへ移動
ui-command-swap-ccw = 前のウィンドウと入れ替え
ui-command-swap-cw = 次のウィンドウと入れ替え
ui-command-swap-main = メインウィンドウと入れ替え
ui-command-reevaluate-windows = ウィンドウを今すぐ整理し直す
ui-command-throw-space-left = ウィンドウを左のワークスペースへ移動
ui-command-throw-space-right = ウィンドウを右のワークスペースへ移動
ui-command-throw-space = ウィンドウをワークスペース { $number } へ移動
ui-command-focus-screen = ディスプレイ { $number } をフォーカス
ui-command-throw-screen = ウィンドウをディスプレイ { $number } へ移動
ui-command-toggle-float = ウィンドウをフローティングにするか整理する
ui-command-toggle-sticky = フォーカスのあるウィンドウの固定を切り替え
ui-command-display-current-layout = 現在のレイアウトを表示
ui-command-toggle-focus-follows-mouse = 「ポインターの下のウィンドウをアクティブにする」を切り替え
ui-command-toggle-tiling = ウィンドウの整理を切り替え
ui-command-enable-tiling = ウィンドウの整理を有効にする
ui-command-disable-tiling = ウィンドウの整理を無効にする
ui-command-select-layout = { $layout } レイアウトを選択
ui-command-select-tall-layout = メイン左を使用
ui-command-select-wide-layout = メイン上を使用
ui-command-select-maximized-layout = 最大化を使用
ui-command-select-column-layout = 複数列を使用
ui-command-relaunch = Tessera を再起動

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = 一般
ui-nav-label-organization = 整理
ui-nav-label-input = 入力
ui-nav-search-placeholder = 設定を検索
ui-nav-search-label = 設定を検索
ui-nav-sections-label = セクション
ui-nav-section-label = セクション
ui-nav-back = 戻る
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = 元に戻す
ui-nav-search-no-results = 見つかりませんでした。
ui-nav-search-no-results-hint = 別の語句を試すか、「情報と診断」でこのシステムが許可する内容を確認してください。
ui-nav-search-nothing-found = 見つかりませんでした。別の語句を試すか、「情報と診断」でこのシステムが許可する内容を確認してください。
ui-nav-search-clear = 検索をクリア
ui-nav-result-in-section = { $section } 内
ui-nav-search-result-count = { $count ->
   *[other] { $count } 件の結果
}
ui-footer-autosave-notice = 有効な変更は自動的に保存されます

# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = レイアウトの切り替え順と、それぞれを使う場所。
ui-header-desc-shortcuts = Tessera のすべてのコマンドにショートカットを設定できます。操作名やキーで検索でき、記録はその行で行います。
ui-header-desc-mouse = 各オプションで何が起きるかを示します。どの操作にもキーボードの代わりがあります。

# Where an adjustment ends up
ui-destination-saved = 保存済み
ui-destination-session = このセッションのみ
ui-destination-unavailable = 利用不可
ui-destination-saved-hint = この変更は設定ファイルに書き込まれ、再起動後も維持されます。
ui-destination-session-hint = この変更は実行中のセッションにのみ適用され、次回の起動時には破棄されます。
ui-destination-unavailable-hint = このオプションはまだ変更できないため、現在の状態のままです。

# macOS のアクセシビリティ権限
ui-permissions-title = 権限
ui-permission-accessibility-title = アクセシビリティ
ui-permission-accessibility-purpose = Tessera が他のアプリのウィンドウを移動したりサイズ変更したりするには、アクセシビリティへのアクセスが必要です。許可がなければ、どのウィンドウにも触れません。
ui-permission-status = 状態：{ $state }
ui-permission-state-granted = 許可済み
ui-permission-state-denied = 未許可
ui-permission-state-revoked = 取り消し済み
ui-permission-state-unknown = 不明
ui-permission-granted = 許可されました
ui-permission-granted-tiling-on = Tessera がウィンドウを整理しています。
ui-permission-granted-tiling-off = ウィンドウの整理はオフです。オンにするには、タイトルバーのスイッチを使用してください。
ui-permission-revoked-hint = システム設定でアクセスが取り消されました。再び許可されるまで、ウィンドウの管理は一時停止されます。
ui-permission-denied-hint = すでに Tessera を許可しているのに未許可のままの場合は、「プライバシーとセキュリティ」>「アクセシビリティ」で Tessera を削除し、もう一度追加してください。
ui-permission-denied-hint-override = すでに Tessera を許可しているのに未許可のままの場合は、「プライバシーとセキュリティ」>「システムとアプリの保護の上書き」で Tessera を削除し、もう一度追加してください。
ui-permission-request = アクセスを要求
ui-permission-open-settings = システム設定を開く
ui-permission-benefit-arrange = レイアウトに合わせてウィンドウを移動・リサイズします
ui-permission-benefit-no-recording = 画面を録画することはありません
ui-permission-benefit-local = ウィンドウの情報は Mac の外に出ません

# Section groups and states
ui-section-mouse-focus = フォーカスとポインター
ui-section-mouse-movement = ドラッグ
ui-section-destination-group = { $title }（{ $destination }）
ui-section-general-monitors = ディスプレイ
ui-section-application-notifications = お知らせ
ui-section-application-language-look = 言語と外観
ui-section-application-startup-tray = 起動とトレイ
ui-section-spacing-between-windows = ウィンドウの間
ui-section-spacing-screen-edges = 画面の端
ui-section-spacing-usable-area = 使用可能な領域
ui-section-spacing-title-bars = タイトルバー
ui-fold-more-options = その他のオプション
ui-fold-spacing-more-summary = スマート間隔、内蔵ディスプレイ
ui-spacing-preview-description = 間隔のイメージ図
ui-spacing-preview-alt = プレビュー: { $layout }、マージン { $gap } { $unit }、画面端の余白 { $edge } { $unit }
ui-hint-window-margin-stored = { $px } { $unit } で保存されています。マージンをオンにすると再び適用されます。
ui-debug-report-settings = 設定
ui-section-debug-summary = セッション
ui-section-debug-details = レポート
ui-section-layouts-cycle = サイクル
ui-section-layouts-initial = 起動時
ui-section-layouts-new-windows = 新しいウィンドウと調整
ui-section-layouts-capacity = ウィンドウが収まらないとき
ui-section-layouts-monitors = ディスプレイ
ui-section-layouts-custom = カスタムレイアウト
ui-layouts-fold-new-windows = 開く場所とショートカットの刻み幅
ui-layouts-fold-capacity = 上限と対処
ui-layouts-fold-custom = スクリプトのフォルダー
ui-label-initial-layout = 最初のレイアウト
ui-tooltip-initial-layout = 記憶されたレイアウトがないときに使います。
ui-layouts-in-use = 使用中
ui-layouts-cycle-order = { $keys } の順序
ui-layouts-add-row = + レイアウトを追加…
ui-section-layouts-available = 利用可能なレイアウト
ui-layout-in-cycle = すでにレイアウトサイクルに含まれています
ui-layout-mark-default = 既定
ui-layout-preview-description = レイアウトの概略図です。実際に適用されるウィンドウの配置ではありません。
ui-section-layouts-preview = プレビュー
ui-layouts-in-use-in = { $areas } で使用中
ui-layout-tall-description = メインウィンドウを左に、残りを右に積み重ねます。
ui-layout-tall-right-description = メインウィンドウを右に、残りを左に積み重ねます。
ui-layout-wide-description = メインウィンドウを上に、残りを下の 1 行に並べます。
ui-layout-two-pane-description = 2 つのウィンドウを左右に並べ、残りは 2 つ目の後ろに置きます。
ui-layout-two-pane-right-description = メインウィンドウを右に、残りのすべてを左側で分け合います。
ui-layout-three-column-left-description = メインウィンドウを左の列に、残りを 2 列に分けます。
ui-layout-middle-wide-description = メインウィンドウを中央に、残りを両側の列に配置します。
ui-layout-three-column-right-description = メインウィンドウを右の列に、残りを 2 列に分けます。
ui-layout-four-column-left-description = 4 列で、メインウィンドウは左から 2 列目です。
ui-layout-four-column-right-description = 4 列で、メインウィンドウは左から 3 列目です。
ui-layout-maximized-description = 一度に 1 つのウィンドウが画面全体を占めます。
ui-layout-column-description = ウィンドウを横に並べます。先頭側の幅はメインペインで決まります。
ui-layout-row-description = ウィンドウを縦に積み重ねます。先頭側の高さはメインペインで決まります。
ui-layout-floating-description = このレイアウトでは Tessera はウィンドウを配置しません。
ui-layout-widescreen-tall-description = メインウィンドウを全高の列として左に、残りを右に積み重ねます。
ui-layout-widescreen-tall-right-description = メインウィンドウを全高の列として右に、残りを左に積み重ねます。
ui-layout-bsp-description = 新しいウィンドウごとに、直前のウィンドウの領域を 2 つに分けます。
ui-layout-grid-description = すべてのウィンドウに画面が等分で割り当てられます。
ui-layout-centered-description = ウィンドウが 1 つなら中央に、複数ならメインを中央に配置します。
ui-layout-adaptive-columns-description = 列の数はモニターの物理的な幅に合わせて決まります。
ui-section-empty-shortcuts = このコマンドにはショートカットが設定されていません。

# Diagnostics
ui-debug-refresh = 診断を更新
ui-debug-refreshed = スナップショットを更新しました。
ui-debug-copy-confirmed = レポートをクリップボードにコピーしました。
ui-debug-privacy-warning = このレポートには、実行中のセッションの情報（バージョン、環境、セッションの状態、ウィンドウクラス、ジオメトリ）が含まれます。ウィンドウタイトルや絶対パスは含まれません。
ui-debug-snapshot-missing = このセッションからスナップショットがまだ提供されていません。
ui-debug-snapshot-collected = 実行中のセッションからスナップショットを取得しました。
ui-debug-snapshot-failed = スナップショットを取得できませんでした。代わりに、以下の詳細はインターフェースについて説明しています。
ui-section-debug-problems = 問題
ui-section-debug-recovery = 復旧
ui-section-debug-advanced = 詳細ログ
ui-debug-recovery-relaunch-keeps = 設定と保存済みのレイアウトは保持されます。ウィンドウは元の位置に戻り、Tessera が整理し直します。
ui-debug-recovery-reset-layouts-keeps = レイアウトを設定ファイルの定義どおりに戻し、ウィンドウを整理し直します。設定とファイルは変わりません。
ui-reset-layouts-confirm-title = レイアウトを復元しますか？
ui-reset-layouts-confirm-body = サイクルと各ワークスペースのレイアウトが設定ファイルの定義に戻ります。ルールとその他の設定はそのままです。
ui-reset-layouts-confirm = 復元
ui-reset-layouts-cancel = キャンセル
ui-reset-layouts-done = レイアウトを復元しました。ルールとその他の設定は保持されています。
ui-debug-session-windows = このセッションのウィンドウ: { $count }
ui-debug-session-row-layout = レイアウト
ui-debug-session-row-windows = 整理されたウィンドウ
ui-button-debug-open-shortcuts = ショートカットで確認
ui-debug-conflicts-count = { $count ->
   *[other] { $count } 件のショートカットの競合
}
ui-debug-divergence-frame-mismatch = ウィンドウ { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } は { $requested } ではなく { $observed } にあります。{ $exhausted ->
        [true] Tessera は { $attempts ->
            *[other] { $attempts } 回
        }試行して断念しました。
       *[other] 試行 { $attempts } 回目。
    }
ui-debug-divergence-still-mapped = ウィンドウ { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } は Tessera が最小化したにもかかわらず、まだ画面上に表示されています。{ $exhausted ->
        [true] Tessera は { $attempts ->
            *[other] { $attempts } 回
        }試行して断念しました。
       *[other] 試行 { $attempts } 回目。
    }
ui-debug-divergence-wrong-workspace = ウィンドウ { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } は { $expected } ではなく { $observed } にあります。{ $exhausted ->
        [true] Tessera は { $attempts ->
            *[other] { $attempts } 回
        }試行して断念しました。
       *[other] 試行 { $attempts } 回目。
    }
ui-debug-divergence-missing = ウィンドウ { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    } には保留中の指示がありますが、ウィンドウの一覧にはもう存在しません。
ui-debug-observation-stage-snapshot = ウィンドウの一覧の読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-event-drain = ウィンドウマネージャーのイベントの読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-workspace-data = ワークスペースの読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-active-window = アクティブなウィンドウの読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-lock-modifier-masks = ロック修飾キー（Caps Lock、Num Lock）の読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-window-metadata = ウィンドウのクラスとタイプの読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-work-area = ディスプレイの作業領域の読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-settle = ジオメトリのリクエストに対する応答の読み取りに失敗しました：{ $detail }
ui-debug-observation-stage-integration = ウィンドウマネージャーとの連携に接続できず、再び応答するまでウィンドウの整理を一時停止しています：{ $detail }
ui-debug-observation-stage-window-list = Tessera にはアクセシビリティの権限がありますが、他のどのアプリのウィンドウも読み取れませんでした。システム設定の「プライバシーとセキュリティ」>「アクセシビリティ」で Tessera を削除し、Tessera を開き直して、もう一度許可してください。
ui-debug-observation-stage-window-list-override = Tessera にはアクセシビリティの権限がありますが、他のどのアプリのウィンドウも読み取れませんでした。システム設定の「プライバシーとセキュリティ」>「システムとアプリの保護の上書き」で Tessera を削除し、Tessera を開き直して、もう一度許可してください。
ui-debug-observation-stage-window-read = Tessera は読み取りに失敗し続けるウィンドウ（{ $detail }）の待機をやめ、最後に分かっている位置とサイズで扱います。ウィンドウを閉じて開き直すと直ることが多いです。
ui-debug-operation-absent = ウィンドウの整理はオフです。「{ $operation }」は本セッションでは利用できません。
ui-operation-window-enumerate = ウィンドウの一覧取得
ui-operation-window-observe = ウィンドウの監視
ui-operation-window-geometry-read = ウィンドウ位置の取得
ui-operation-window-move = ウィンドウの移動
ui-operation-window-resize = ウィンドウのサイズ変更
ui-operation-window-focus-read = フォーカス中のウィンドウの取得
ui-operation-output-enumerate = ディスプレイの一覧取得
ui-operation-output-geometry-read = ディスプレイ位置の取得
ui-operation-output-observe = ディスプレイの監視
ui-debug-config-preferences-undecodable = 保存済みの設定を読み取れなかったため、既定値を表示しています。保存済みの値はそのまま保持されます。
ui-debug-config-bindings-undecodable = 保存済みのショートカットを読み取れなかったため、何も表示していません。保存済みの値はそのまま保持されます。
ui-debug-workspace-index-out-of-range = 保存されたレイアウトが、このデスクトップに存在しないワークスペースのインデックス { $index } を指定しています。この指定は無視されます。
ui-debug-workspace-assignment-out-of-range = ウィンドウ { $window } は、このデスクトップに存在しないワークスペースのインデックス { $index } に割り当てられています。
ui-debug-workspace-assignment-without-workspaces = ウィンドウ { $window } はワークスペースに割り当てられていますが、そのディスプレイはどのワークスペースでも同じウィンドウを表示します。
ui-debug-rule-monitor-unavailable = ルールでウィンドウ { $window } を指定のモニターに移動できませんでした。
ui-debug-rule-workspace-unavailable = ルールでウィンドウ { $window } を指定のワークスペースに移動できませんでした。
ui-debug-rule-monitor-ambiguous = ウィンドウ { $window } のルールに一致する接続済みモニターが複数あります。

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = 間隔 スペース
ui-search-synonym-panels = バー パネル ドック 重なる 覆う
ui-search-synonym-margins = マージン 余白
ui-search-synonym-monitors = モニター ディスプレイ 出力
ui-search-synonym-layouts = レイアウト
ui-search-synonym-shortcuts = ショートカット キーボード
ui-search-synonym-floating = フローティング
ui-search-synonym-mouse = マウス
ui-search-synonym-debug = デバッグ 診断
ui-search-synonym-padding = 余白 パディング
ui-search-synonym-padding-sides = 上 右 下 左 画面 余白 上の画面端の余白 右の画面端の余白 下の画面端の余白 左の画面端の余白
ui-search-synonym-cycle = 切り替え 順に
ui-search-synonym-language = 言語 ロケール 翻訳
ui-search-synonym-notifications = 通知 hud
ui-search-synonym-overflow = 超過 動作 上限
ui-search-synonym-overflow-warning = 超過 警告 アラート 通知
ui-search-synonym-tiling = タイル タイリング 並べて表示
ui-search-synonym-main-area = メイン領域 メインペイン 主領域
ui-search-synonym-workspaces = ワークスペース 作業スペース 仮想デスクトップ

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = エリア間でウィンドウを移動
ui-search-entry-move-between-monitors = ディスプレイ間でウィンドウを移動
ui-search-entry-follow-to-area = 移動先のエリアへ一緒に移る
ui-search-entry-layouts-cycle = レイアウトの巡回
ui-search-entry-test-rule = 開いているウィンドウでルールをテスト
ui-search-entry-area-rules-order = エリアのルールの順序
ui-search-entry-window-margins = ウィンドウ間のマージン
ui-search-entry-reserved-area = パネルが確保する領域
ui-search-entry-swap-on-drag = ドラッグで位置を入れ替える
ui-search-entry-tray-icon = トレイのアイコン
ui-search-entry-notices = 通知と画面上表示
ui-search-entry-notice-duration = 画面上の通知の表示時間
ui-search-entry-version-environment = バージョンと環境
ui-search-entry-restore-layouts = レイアウトを復元

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = 別のディスプレイへ移動
ui-overflow-policy-float = フローティングのままにする
ui-overflow-policy-shrink-neighbors = 隣接を縮小
ui-overflow-policy-minimize = 最小化
ui-overflow-policy-label = 上限を超えたとき
ui-overflow-hud-warning-label = 上限に達したら警告
ui-overflow-policy-help = 余ったウィンドウの扱い。
ui-overflow-hud-warning-help = この動作の適用時に通知を表示します。
hud-overflow-applied = ウィンドウ数の上限に達しました：{ $window } に { $policy } を適用しました
hud-size-limit-floated = ウィンドウ { $window } はサイズ制限に収まらないためフローティングになりました
hud-windows-do-not-fit = ディスプレイ { $output } のウィンドウが収まりません
hud-minimum-size-does-not-fit = 環境設定の最小ウィンドウサイズがディスプレイ { $output } に収まりません
hud-resize-clamped = ウィンドウ { $window } がサイズ制限に達しました
hud-reorganized = ウィンドウ { $count } 個を配置しました
hud-reorganized-nothing = ウィンドウはすでに整理されています
hud-reorganized-returned = レイアウトに戻りました：{ $windows }
hud-reorganized-waiting = レイアウトに空きがありません：{ $windows }
hud-reorganized-blocked = ディスプレイ { $output } を整理できません：{ $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = 開いているウィンドウが見つかりませんでした。
ui-window-picker-unsupported = このウィンドウシステムでは、開いているウィンドウを一覧表示できません。アプリケーション(クラス、バンドルID、または名前)を手動で入力してください。
ui-window-picker-failed = 開いているウィンドウを読み取れませんでした。{ $detail }
ui-window-list-error-window-gone = 読み取り中にウィンドウが閉じられました。もう一度お試しください。
ui-window-list-error-protocol = ウィンドウシステムがリクエスト { $operation } に応答しませんでした：{ $detail }
ui-window-list-error-malformed = ウィンドウが無効な { $property } プロパティを公開しました：{ $detail }
ui-window-list-error-other = ウィンドウシステムがエラーを報告しました：{ $detail }
ui-window-picker-no-title = （タイトルなし）
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = ウィンドウをクリック
ui-tooltip-pick-by-click = 任意のウィンドウをクリックすると、そのアプリケーションクラスが入力されます。Esc キーでキャンセルできます。{ $seconds ->
        *[other] { $seconds } 秒
    }経過すると選択を中止します。
ui-click-pick-waiting = 選択するウィンドウをクリックしてください… Esc キーでキャンセルします。
ui-click-pick-cancelled = ウィンドウは選択されませんでした。
ui-click-pick-failed = ウィンドウを選択できませんでした。{ $detail }
ui-click-pick-unnamed = このウィンドウはアプリケーション名を通知していません。
ui-click-pick-picked = クリックでウィンドウを選択しました: { $app }。Esc を押していれば選択を取り消せました。

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = ショートカットの競合：{ $chord } は既に { $command } に割り当て済みです
log-warning-events-session-invalidated = セッションが無効になりました。検証済みのスナップショットが届くまで、ウィンドウの整理は一時停止されます
log-warning-effects-dropped-session-resync = 現在ウィンドウは整理されていません。セッションの変化の後、Tessera がウィンドウを再び読み取るのを待っています。自動的に再開します。
log-warning-events-permission-revoked = アクセシビリティの権限が取り消されました。再び許可されるまで、ウィンドウの管理は一時停止されます
log-info-events-permission-granted = アクセシビリティの権限が許可されました。ウィンドウの管理を再開します
log-warning-events-backend-reopen-failed = 権限の変更後にウィンドウ管理バックエンドを再び開けませんでした
log-info-backend-experimental = このウィンドウ管理バックエンドは実験的であり、まだサポートされていません
log-warning-shortcut-collision-duplicate = ショートカットの競合：{ $chord } が複数の Tessera のアクションに割り当てられています
log-warning-shortcut-collision-grabbed = ショートカットの競合：{ $chord } は既に別のアプリケーションが使用しています
log-warning-shortcut-collision-system = ショートカットの競合：{ $chord } はシステムのショートカット用に予約されています
log-warning-shortcut-collision-unresolved = ショートカットの競合：{ $chord } を登録できません：{ $reason }
log-warning-shortcut-unresolved-unmapped = このキーには既知の keysym がありません
log-warning-shortcut-unresolved-absent = このキーは現在のキーボードマップにありません
log-warning-shortcut-unresolved-unmodified = このキーは文字を入力し、Ctrl・Alt・Super がありません（GNOME では非対応）

ui-label-per-workspace-layouts = ワークスペースごとにレイアウトを記憶する
ui-label-workspace-assignments = ウィンドウのワークスペースへの割り当て
ui-label-assignment-id = アプリケーション

ui-help-workspace-layouts = 各ワークスペースで前回の選択が復元されます。
ui-disabled-per-workspace-layouts = 「{ ui-label-per-workspace-layouts }」をオンにすると、このワークスペースのレイアウトを選べます。
error-ui-provider-no-display = ディスプレイがありません：DISPLAY と WAYLAND_DISPLAY が設定されていません
error-ui-provider-winui-runtime-files-missing = WinUI 3 ランタイムのファイルが実行ファイルの隣にありません
error-ui-provider-winui-framework-not-installed = WinUI 3 ランタイムがインストールされていません
error-ui-provider-not-compiled = このプラットフォームのプロバイダーは、このビルドにコンパイルされていません
error-ui-provider-iced-renderers-failed = GPU とソフトウェアのいずれのレンダラーも起動できませんでした
error-ui-provider-adwaita-cannot-load = { $path } を読み込めません：{ $error }
error-ui-provider-adwaita-no-version = { $path } にバージョンがありません：{ $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } は最小バージョン { $minimum } より古いです
error-ui-provider-adwaita-lacks = libadwaita { $version } には { $name } がありません
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } はシステムのライブラリディレクトリにありません。権限のあるプロセスはそこだけを検索します
error-ui-provider-adwaita-unsafe = libadwaita の場所 { $path } は、{ $fault ->
    [writable] グループまたは全員が書き込めるため
    [owner] 別のユーザーが所有しているため
   *[kind] 必要な種類のファイルシステムオブジェクトではないため
} 開かれませんでした
error-ui-provider-plugin-missing = UI プラグイン { $path } がインストールされていません
error-ui-provider-plugin-cannot-load = UI プラグイン { $path } を読み込めません：{ $error }
error-ui-provider-plugin-entry-no-header = UI プラグインのエントリー関数がヘッダーを返しませんでした
error-ui-provider-plugin-entry-unaligned-header = UI プラグインのエントリー関数が配置の揃っていないヘッダーを返しました
error-ui-provider-plugin-entry-invalid-factories = UI プラグインのエントリー関数が無効なファクトリーを返しました
error-ui-provider-plugin-mismatch = UI プラグイン { $path } は { $found } ですが、このビルドには { $expected } が必要です
error-ui-provider-plugin-unsafe = UI プラグインの場所 { $path } は開きませんでした。理由：{ $fault ->
        [writable] グループまたは全員が書き込めます
        [owner] 別のユーザーが所有しています
       *[kind] 必要な種類のファイルシステムオブジェクトではありません
    }
error-ui-provider-not-desktop-toolkit = { $desktop } デスクトップのツールキットではありません
error-ui-provider-not-desktop-toolkit-unnamed = このセッションのツールキットではありません (セッションはデスクトップを示していません)
error-ui-macos-preferences-open = 設定ウィンドウを開けませんでした：{ $reason }
log-ui-windows-tray-menu-build-failed = トレイメニューを作成できませんでした：{ $detail }
error-ui-macos-preferences-main-thread = 設定ウィンドウにはメインスレッドが必要です
error-ui-macos-preview-main-thread = プレビューにはメインスレッドが必要です
error-ui-macos-preview-bitmap = プレビューのビットマップを確保できませんでした
error-ui-macos-preview-png = プレビューの PNG をエンコードできませんでした
error-ui-macos-preview-write = プレビューの PNG を書き込めませんでした ({ $reason })
error-ui-adwaita-no-color-scheme = AdwStyleManager に color-scheme プロパティがありません
error-ui-adwaita-no-color-scheme-value = AdwColorScheme に値 {$nick} がありません
error-ui-adwaita-missing-symbol = libadwaita にシンボル {$symbol} がありません
error-ui-win32-runtime-window-create = ランタイムウィンドウを作成できませんでした
error-ui-win32-no-runtime-window = インターフェースを起こすためのランタイムウィンドウがありません
error-ui-macos-pasteboard-refused = クリップボードがテキストを拒否しました
error-ui-macos-pasteboard-unavailable = クリップボードには macOS ホストが必要です
error-ui-macos-preferences-unavailable = AppKit の設定ウィンドウは macOS でのみ使用できます
error-ui-macos-run-loop-descriptor = 実行ループがディスクリプタを監視できませんでした（CFFileDescriptorCreate が失敗）
error-ui-macos-run-loop-source = 実行ループがディスクリプタを監視できませんでした（CFFileDescriptorCreateRunLoopSource が失敗）
error-ui-macos-no-run-loop = 現在の実行ループがありません
error-ui-macos-status-item-main-thread = ステータスアイテムはメインスレッドで作成する必要があります
error-ui-macos-status-symbol-missing = メニューバーのアイコン画像 `{ $name }` を読み込めませんでした
error-ui-macos-status-item-no-button = ステータスアイテムにボタンがありません
error-ui-win32-clipboard-lock = クリップボードのブロックをロックできませんでした
error-ui-qt-watch-refused = Qt がディスクリプタを監視できませんでした
error-ui-adwaita-gtk-not-initialized = GTK がこのスレッドで初期化されていません
error-ui-adwaita-style-manager-null = adw_style_manager_get_default が null を返しました
log-ui-provider-adwaita-left-out = libadwaita の外観は使用されません：{ $reason }
log-ui-provider-portal-unavailable = デスクトップの外観ポータルが利用できません。GTK テーマを使用します
log-warning-app-descriptor-duplicate = バックエンドのディスクリプターを複製できません。代わりにポーリングします
log-warning-app-descriptor-watch = バックエンドのディスクリプターを監視できません。代わりにポーリングします
log-warning-app-wake-channel-duplicate = ウェイクチャンネルを複製できません。スレッド間の入力はハートビートまで待機します
log-warning-app-wake-channel-watch = ウェイクチャンネルを監視できません。スレッド間の入力はハートビートまで待機します
log-warning-app-backend-retry = バックエンドの調整に失敗しました。再試行します
log-warning-app-tray-unavailable = トレイが利用できません。トレイなしで続行します
log-warning-app-autostart-state-unreadable = 自動起動の状態を読み取れませんでした
log-warning-decorations-change-failed = ウィンドウ装飾の変更に失敗しました
log-warning-decorations-restore-forgotten-failed = 管理対象外になったウィンドウのウィンドウ装飾の復元に失敗しました
log-warning-decorations-release-failed = ウィンドウ装飾の解放に失敗しました
log-warning-decorations-hold-frames-snapshot-failed = ウィンドウ装飾の復元後にフレームが保持されませんでした
log-warning-decorations-hold-frames-reconcile-failed = ウィンドウ装飾の復元後にフレームが保持されませんでした
log-warning-decorations-fullscreen-unfinished-at-exit = 全画面ウィンドウのウィンドウ装飾が終了時に完了しませんでした
log-warning-decorations-restore-failed = ウィンドウのウィンドウ装飾を復元できませんでした
log-warning-decorations-restore-no-frame = ウィンドウのフレームが時間内に表示されませんでした。保存したヒントは後の復元のために残ります
log-warning-preferences-create-dir-failed = レイアウトのフォルダーを作成できませんでした
log-warning-preferences-open-folder-failed = ファイルマネージャーでフォルダーを開けませんでした
log-warning-diagnostics-observation-failed = 観測に失敗しました
log-warning-effects-transient-tiling-failed = 一時的な整理処理の適用に失敗しました
log-warning-events-shortcut-names-no-command = ショートカットにコマンドが指定されていません
log-warning-events-shortcut-reregister-failed = ショートカットの再登録に失敗しました
log-warning-events-shortcut-needs-accessibility = ショートカットを無視しました：アクセシビリティの許可がありません（システム設定 > プライバシーとセキュリティ > アクセシビリティ）
log-warning-events-shortcut-needs-accessibility-override = ショートカットを無視しました：アクセシビリティの許可がありません（システム設定 > プライバシーとセキュリティ > システムとアプリの保護の上書き）
log-warning-events-mouse-swap-failed = マウスによる入れ替えに失敗しました
log-warning-events-mouse-resize-failed = マウスによるサイズ変更に失敗しました
log-debug-events-ignored-stale-shortcut-event = 古いショートカットイベントを無視しました
log-debug-events-ignored-stale-geometry-outcome = 古いジオメトリの結果を無視しました
log-debug-events-ignored-focus-for-vanished-window = 消えたウィンドウへのフォーカスを無視しました
log-debug-events-pointer-resize-received = ポインターによるサイズ変更を受信しました
log-debug-events-pointer-resize-ignored = ポインターによるサイズ変更を無視しました: 同じバッチに後のサイズ変更があります
log-debug-events-pointer-resize-applied = ポインターによるサイズ変更を分割に適用しました
log-debug-events-pointer-resize-ratio = ポインターによるサイズ変更がメインペイン比率を推奨しています
log-debug-events-pointer-resize-kept = サイズ変更後のフレームを再現できる比率がないため、レイアウトを維持しました
log-debug-hud-pointer-unreadable = ポインターの位置を読み取れなかったため、画面上の通知はそれを使わずに画面を選びます
log-debug-overflow-learned-window-minimum-size = ウィンドウの最小サイズを取得しました
log-debug-overflow-learned-window-size-ceiling = ウィンドウサイズの上限を取得しました
log-debug-overflow-dropped-window-size-ceiling = 取得したウィンドウサイズの上限を取り消しました
log-warning-overflow-ignored-move = 超過による移動を無視しました
log-warning-pick-cancel-failed = クリックによる選択をキャンセルできませんでした
log-warning-kwin-origin-uid-unreadable = KWin の送信元チェックがこのプロセスの uid を読み取れないため、KWin 連携は利用できないままです
log-warning-shortcuts-action-unsupported = 不明なショートカットのアクションです
log-warning-startup-no-wake-channel = ウェイクチャンネルがありません。トレイとシグナルは次のティックまで待機します
log-warning-hud-placement-unsupported = このセッションでは画面上の通知を配置できません。コンポジターが置いた場所に表示されます
log-warning-hud-above-unsupported = このセッションでは画面上の通知を他のウィンドウより前面に保てません。通常のウィンドウと同じ重なり順になります
log-warning-startup-first-layout-pass-failed = 最初のレイアウト処理に失敗しました。準備完了は後の試行まで待機します
log-warning-kwin-hello-unverified = { $peer } からの KWin スクリプトの Hello を拒否しました。呼び出し元が KWin であることが確認できません: { $detail }
log-warning-kwin-hello-incompatible = { $peer } からの KWin スクリプトの Hello を拒否しました。互換性のない相手です: { $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = コマンドラインを解析しました
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = 消えたウィンドウに対する補正をスキップしました
log-debug-effects-divergence = 調停の乖離が観測されました
log-debug-effects-correction-sent = ウィンドウマネージャに補正を送信しました
log-debug-effects-give-up = ウィンドウ指示に対する調停を断念しました
log-debug-effects-pending-confirmation = フレーム指示を送達、確認待ち
log-debug-effects-clamp-explained = ウィンドウマネージャによる枠の制限が説明されました
log-debug-effects-settle-outcome = ウィンドウマネージャによってジオメトリリクエストが確定しました
log-debug-effects-relayout = 保留中の再配置により全ディスプレイを再整理
log-debug-effects-output-plan = ディスプレイに与えられたフレーム計画
log-debug-feedback-relayout-rate = 直近 1 秒間の再レイアウトの原因
log-debug-feedback-output-change = フレーム指示が未達のままウィンドウのディスプレイが変わった
log-debug-feedback-short-lived = 整理されたウィンドウが受け入れ直後に消えた
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = ジオメトリのリクエストから使用可能な観測値が返されませんでした
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = コアのディスプレイ ID の空きがなくなりました
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = ショートカットの設定が未定義の修飾キーのグループ { $modifier } を指定しています
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = ショートカットの設定が不明なショートカット修飾キー { $modifier } を使用しています
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = ショートカットの { $operation } が確認待ちです（{ $id }）
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = ショートカットの { $operation } が拒否されました（{ $reason }）
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = ショートカットの { $operation } はサポートされていません（{ $reason }）
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = ショートカットの { $operation } は一部のみ適用されました（{ $detail }）
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = ショートカットが無効、またはサポートされていません
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = 他の割り当てを変更せずにこのショートカットを表現できる未使用の修飾キーのグループがありません
error-config-shortcut-update-failed = ショートカットの更新に失敗しました：{ $registration }、設定のロールバック：{ $config }、有効なショートカットのロールバック：{ $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = このウィンドウマネージャーはショートカットを登録できないため、ショートカットは保存されませんでした。
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = ロールバックに成功しました
# An observation record naming the output whose geometry failed.
error-observation-output-failed = ディスプレイ { $id }: { $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = ウィンドウ { $id }: { $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = バックエンドがウィンドウのメタデータを返さないため、ウィンドウルールとワークスペース割り当ては一致しません
# A folder path does not name an existing directory.
error-ui-folder-not-directory = ディレクトリではありません
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = 配信の失敗が報告されました
error-app-ui-no-provider-available = このセッションに対応できるユーザーインターフェースのプロバイダーがありません
error-ui-winui-run = WinUI 3 インターフェースを開始できませんでした（{ $reason }）
error-ui-winui-callback-panicked = WinUI 3 のコールバックが予期せず失敗しました（{ $reason }）
error-ui-win32-hud-open = HUD ウィンドウを開けませんでした（{ $reason }）
error-ui-qt-preferences-open = 設定ウィンドウを開けませんでした（{ $reason }）
error-ui-qt-hud-open = HUD ウィンドウを開けませんでした（{ $reason }）
error-ui-qt-qml-engine-not-running = QML エンジンが実行されていません

# About section
ui-tab-about-diagnostics = 情報と診断
ui-header-desc-about = バージョン、このシステムでできること、うまく動かないときの対処。
ui-search-synonym-about = 情報 バージョン ライセンス
ui-search-synonym-environment = 環境 デスクトップ wayland x11 コンポジター
ui-tab-spacing = 間隔
ui-header-desc-spacing = ウィンドウ間の間隔、画面の端、タイトルバー。
ui-header-desc-spacing-no-title-bars = ウィンドウ間の間隔と画面の端。
ui-search-synonym-appearance = 外観 スタイル テーマ インターフェース
ui-label-ui-style = 設定のスタイル
ui-tooltip-ui-style = このウィンドウで使うコントロールのセットです。
ui-style-next-start = 次回 Tessera を起動したときに反映されます。
ui-ui-style-auto = 自動（このデスクトップに最適）
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = バージョン
ui-label-about-license = ライセンス
ui-label-about-interface = インターフェース
ui-label-about-session = 環境
ui-label-about-window-manager = ウィンドウマネージャー
ui-label-about-language = 言語
ui-section-about-system = このシステム
ui-button-about-view-license = ライセンスを表示
ui-button-about-third-party-licenses = サードパーティライセンス
ui-button-about-copy = バージョンと環境をコピー
ui-about-copy-confirmed = バージョンと環境をクリップボードにコピーしました。
ui-about-unknown = 報告なし
ui-about-gnome-shell-extension = GNOME Shell（Tessera の拡張機能）
ui-about-kwin-script = KWin（Tessera スクリプト）
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — レポート
ui-report-interface = インターフェース: { $value }
ui-report-session = セッション: { $value }
ui-report-tiling-on = ウィンドウの整理: オン
ui-report-tiling-off = ウィンドウの整理: オフ
ui-report-monitors = ディスプレイ: { $count }
ui-report-windows = ウィンドウ: { $count }
ui-report-rules = ルール: { $count }
ui-report-cycle = サイクル: { $layouts }
ui-report-capability-available = { $capability }: 利用可能
ui-report-capability-unavailable = { $capability }: 利用不可
ui-report-capability-workspaces = ワークスペース (一覧と移動)
ui-report-capability-click-picker = クリックでウィンドウを選択
ui-report-capability-tray = トレイアイコン
ui-report-capability-agents = AI エージェントのブリッジ
ui-report-privacy = ウィンドウのタイトルとパスは含みません。
error-mcp-listen-failed = MCP リスナーを開始できませんでした
ui-preferences-mcp-enabled = エージェントの接続を許可
ui-preferences-mcp-off-hint = Tessera はエージェントへの接続を開きません。
ui-preferences-mcp-mode = エージェントができること
ui-preferences-mcp-mode-read-only = 読み取り専用
ui-preferences-mcp-mode-control = 制御
ui-preferences-mcp-tools-title = 許可するツール
ui-preferences-mcp-tools-read = 読み取り
ui-preferences-mcp-tools-control = 操作
ui-preferences-mcp-tools-count = { $total } 件中 { $chosen } 件のツールを許可
error-ui-preferences-mcp-tools-empty = ツールを少なくとも 1 つオンにしてください。すべて無効にするには、上のスイッチを使います。
error-mcp-socket-unsafe = MCP ソケットのフォルダーが他のユーザーに開放されているため、MCP サーバーを起動しませんでした
ui-preferences-mcp-status-on = 接続を受け付けています
ui-preferences-mcp-status-off = オフ
ui-preferences-mcp-status-read-only = 読み取り専用モード: エージェントはウィンドウを見るだけです。
ui-preferences-mcp-status-control = 制御モード: エージェントはウィンドウの移動、フォーカス、フロートができます。
ui-preferences-mcp-status-running = MCP サーバーは実行中です
ui-preferences-mcp-status-failed = MCP サーバーを起動できませんでした
ui-preferences-mcp-status-unsupported = MCP サーバーは Linux、macOS、Windows でのみ利用できます
ui-preferences-mcp-status-not-in-build = このビルドには MCP サーバーが含まれていません。MCP サーバーは Tessera Pro に含まれます
error-config-invalid-output-layout = ディスプレイごとのレイアウトの形式が正しくないため、適用されませんでした
error-app-layout-malformed = 設定に形式が正しくない値があるため、レイアウトを保存できませんでした
error-config-rule-selector-unsupported = ルールのセレクター { $field } は { $backend } バックエンドでは設定されないため、このルールはどのウィンドウにも一致しません

# ルールのページ
ui-tab-rules = ルール
ui-header-desc-rules = 開いたウィンドウをどう扱うかを決めます。指示しない限り、今あるウィンドウは動きません。
ui-search-synonym-rules = ルール 割り当て
ui-label-rules-list = ウィンドウのルール
ui-rules-mode-tile-unlisted = 整理する
ui-rules-mode-tile-unlisted-hint = 例外を除き、レイアウトに入ります。
ui-rules-mode-float-unlisted = フローティングのままにする
ui-rules-mode-float-unlisted-hint = 例外を除き、自由なままです。
ui-rules-condition-app = すべてのウィンドウ
ui-rules-condition-title-contains = タイトルに「{ $title }」を含む
ui-rules-condition-title-exact = タイトルが「{ $title }」
ui-rules-condition-regex = タイトルが { $pattern } に一致
ui-rules-effect-float = フローティングのままにする
ui-rules-effect-workspace = { $workspace } で開く
ui-rules-effect-both = { $workspace } でフローティング
ui-rules-row-detail = { $condition }、{ $effect }
ui-rules-undo = 元に戻す
ui-rules-removed = ルールを削除しました。
ui-rules-picked-by-click = クリックでウィンドウを選択しました: { $app }。
ui-rules-restored = ルールを全項目・同じ位置で復元しました。
ui-rule-disabled-kept = ルールを無効にしました。保存されたままです。
ui-rules-empty-action = ウィンドウを選ぶ…
ui-rules-card-all = { $app } のすべてのウィンドウ
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = エリア: { $area }
ui-rules-badge-float = フローティング
ui-rules-dialog-new = 新しいルール
ui-rules-dialog-pick = 開いているウィンドウを選択…
ui-rules-edit = ルールを編集
ui-rules-verdict-edit = 編集
ui-rules-edit-title = タイトルのテキスト
ui-rules-edit-for = { $app } のルールを編集
ui-rules-remove-for = { $app } のルールを削除
ui-rules-remove = ルールを削除
ui-rules-card-disabled = 無効
ui-rules-row-disabled = { $sentence }（無効: { $disabled }）
ui-rules-enabled-for = { $app } のルールが有効
ui-rules-disabled-for = { $app } のルールが無効
ui-rule-enabled = 次に開くウィンドウでルールが有効です。
ui-rules-new = 新しいルール
ui-rule-editor-match-app = このアプリケーションのすべて
ui-rule-editor-match-contains = タイトルに含む
ui-rule-editor-match-exact = タイトルが完全一致
ui-rule-editor-preview-count = { $count ->
        [0] 一致する開いているウィンドウはありません
       *[other] 開いているウィンドウ { $count } 個が一致します
    }
ui-rule-editor-preview-pick-app = ルールがどのウィンドウに適用されるかを見るには、アプリケーションを選んでください。
ui-rule-editor-preview-future = ルールは、このアプリケーションの次のウィンドウに適用されます。
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = 対象のウィンドウ
ui-rule-editor-title-hint = 文字列そのまま: ピリオドやかっこは式になりません。
ui-rule-editor-area-label = 送り先のワークスペース
ui-rule-editor-area-keep = 現在のワークスペースのまま
ui-rule-editor-mode-label = 配置
ui-rule-editor-apply-existing = これらのウィンドウにも今すぐ適用する
ui-rule-editor-apply-hint = チェックしない場合、ルールはこれから開くウィンドウにだけ適用されます。
ui-rule-editor-needs-effect = 保存する前に、ルールが何をするかを選んでください。
ui-rule-editor-save = ルールを保存
ui-rule-editor-cancel = キャンセル

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = GNOME Shell 用の Tessera 拡張機能を { $path } にインストールしますか？ GNOME Wayland 上で Tessera がウィンドウの一覧取得、フォーカス、移動、サイズ変更を行えるようになります。Tessera は GNOME の拡張機能の一覧 (enabled-extensions) でこの拡張機能を有効にします。自動配置が有効な場合は、動作を始めるとすぐにウィンドウが整列します。ほかには何も変更されません。続行しますか？ [y/N]
cli-gnome-ext-consent-remove = Tessera 拡張機能を無効にして { $path } を削除しますか？ Tessera は GNOME Wayland 上のウィンドウを管理しなくなります。続行しますか？ [y/N]
cli-gnome-ext-declined = 何も変更されませんでした。
cli-gnome-ext-installed = Tessera 拡張機能を { $path } にインストールしました。
cli-gnome-ext-enabled = インストールして有効にしました。
cli-gnome-ext-enable-pending = GNOME が有効にしませんでした ({ $detail })。GNOME の拡張機能の設定で有効にするか、次を実行してください: gnome-extensions enable { $uuid }
cli-gnome-ext-removed = Tessera 拡張機能を { $path } から削除しました。実行中の GNOME Shell から取り外すには、ログアウトして再ログインしてください。
cli-gnome-ext-not-installed = Tessera 拡張機能はインストールされていません ({ $path })。
cli-gnome-ext-status-current = Tessera 拡張機能はインストール済みで、この Tessera のビルドと一致しています ({ $path })。
cli-gnome-ext-status-drifted = インストール済みの Tessera 拡張機能は、このビルドのコピーと異なります ({ $path })。`tessera gnome-extension install` を実行して更新してください。
cli-gnome-ext-status-unreadable = インストール済みの Tessera 拡張機能を読み取れませんでした ({ $path }): { $detail }
cli-gnome-ext-cleanup-warning = 後片付けの手順を完了できませんでした ({ $detail })。GNOME の拡張機能の設定を確認してください。
error-app-gnome-extension-needs-consent = GNOME Shell 拡張機能の変更にはあなたの同意が必要ですが、確認できる端末がありません。同意するには --yes を付けてコマンドをもう一度実行してください
error-app-gnome-extension-failed = GNOME Shell 拡張機能を変更できませんでした

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = KWin 用の Tessera スクリプトを { $path } にインストールしますか？ KDE Plasma Wayland 上で Tessera がウィンドウの一覧取得、フォーカス、移動、サイズ変更を行えるようになります。Tessera は KWin の設定 (kwinrc) でこのスクリプトを有効にします。自動配置が有効な場合は、その直後にウィンドウが整列します。ほかには何も変更されません。続行しますか？ [y/N]
cli-kwin-script-consent-remove = Tessera KWin スクリプトを無効にして { $path } を削除しますか？ Tessera は KDE Plasma Wayland 上のウィンドウを管理しなくなります。続行しますか？ [y/N]
cli-kwin-script-declined = 何も変更されませんでした。
cli-kwin-script-installed = Tessera KWin スクリプトを { $path } にインストールしました。
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] 実測の幅
       *[estimated] 推定の幅
    } { $mm } mm): { $outcome ->
        [suggest] { $layout } を提案
        [off] 提案なし、レイアウトの提案はオフです
        [remembered] 提案なし、設定にこのモニターのレイアウトが記憶されています
        [chosen] 提案なし、このモニターのレイアウトが選択されています
        [dismissed] 提案なし、この形状では却下されました
        [fits] 提案なし、現在のレイアウトがこの形状に合っています
       *[seen] 提案なし、モニターの接続時または形状の変化時にのみ提案します
    }
cli-layout-suggest-applied = { $output } に { $layout } を適用しました
cli-kwin-script-enabled = インストールして有効にしました。
cli-kwin-script-removed = Tessera KWin スクリプトを { $path } から削除しました。
cli-kwin-script-not-installed = Tessera KWin スクリプトはインストールされていません ({ $path })。
cli-kwin-script-status-current = Tessera KWin スクリプトはインストール済みで、この Tessera ビルドと一致しています ({ $path })。
cli-kwin-script-status-drifted = インストール済みの Tessera KWin スクリプトは、このビルドのコピーと異なります ({ $path })。更新するには `tessera kwin-script install` を実行してください。
cli-kwin-script-status-unreadable = インストール済みの Tessera KWin スクリプトを読み取れませんでした ({ $path }): { $detail }
error-app-kwin-script-needs-consent = Tessera KWin スクリプトの変更にはあなたの同意が必要ですが、確認できる端末がありません。同意するには --yes を付けてコマンドをもう一度実行してください
error-app-kwin-script-failed = Tessera KWin スクリプトを変更できませんでした

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = GNOME との連携
ui-section-integration-script = KDE Plasma との連携
ui-integration-gnome-title = GNOME Shell 拡張機能
ui-integration-gnome-description = GNOME Wayland 上で Tessera がウィンドウの一覧取得、フォーカス、移動、サイズ変更を行えるようにします。ご依頼があったときだけインストールされます。
ui-integration-state-absent = インストールされていません。
ui-integration-state-installed = 連携機能が無効です。
ui-integration-state-outdated = インストール済みですが、別のバージョンの Tessera のものです。更新すると、別のポートに接続したモニターへウィンドウが戻るなど、すべての機能が使えます。
ui-integration-state-unreadable = インストールされている連携機能を読み取れませんでした ({ $detail })。
ui-integration-state-connected = インストール済みで、有効です。
ui-integration-action-install = インストール…
ui-integration-action-update = 更新…
ui-integration-action-remove = 削除…
ui-integration-consent-install = GNOME Shell 用の Tessera 拡張機能を { $path } にインストールしますか？ GNOME Wayland 上で Tessera がウィンドウの一覧取得、フォーカス、移動、サイズ変更を行えるようになります。Tessera は GNOME の拡張機能の一覧 (enabled-extensions) でこの拡張機能を有効にします。自動配置が有効な場合は、動作を始めるとすぐにウィンドウが整列します。ほかには何も変更されません。
ui-integration-consent-remove = Tessera 拡張機能を無効にして { $path } を削除しますか？ Tessera は GNOME Wayland 上でウィンドウを整列しなくなります。
ui-integration-confirm-install = インストール
ui-integration-confirm-remove = 削除
ui-integration-cancel = キャンセル
ui-integration-working = 変更を適用しています…
ui-control-unavailable-mouse-resize = このシステムでは、境界をドラッグして分割を調整することはできません。
ui-control-unavailable-unreachable = このセッションでは Tessera はウィンドウマネージャーに接続できません。
ui-mouse-native-tiling-title = macOS 標準のウィンドウ整列
ui-mouse-native-tiling-warning = macOS 標準のウィンドウ整列機能（システム設定 → デスクトップと Dock → ウィンドウ：画面の端への整列、Option キーを押しながらのドラッグ、ステージマネージャ）をオフにしてください。オンのままだと、離したウィンドウをシステムがリサイズし、Tessera が元のスロットへ戻します。
ui-integration-result-installed = インストールしました。有効にするには、ログアウトして再度ログインしてください。
ui-integration-result-installed-unenabled = インストールしましたが、GNOME が有効にしませんでした ({ $detail })。GNOME の拡張機能の設定で有効にしてください。
ui-integration-result-all-off = インストールしましたが、GNOME ではすべての拡張機能が無効になっています。GNOME の拡張機能の設定で有効にしてください。
ui-integration-script-result-unenabled = インストールしましたが、KWin が有効にしませんでした ({ $detail })。システム設定の「KWin スクリプト」ページで有効にしてください。
ui-integration-result-removed = 削除しました。実行中の GNOME Shell から外すには、ログアウトして再度ログインしてください。
ui-integration-script-result-removed = 削除しました。KWin はスクリプトを実行しなくなりました。
ui-integration-result-removed-warning = 削除しましたが、後片付けの手順が完了しませんでした ({ $detail })。GNOME の拡張機能の設定を確認してください。
ui-integration-script-result-removed-warning = 削除しましたが、後片付けの手順が完了しませんでした ({ $detail })。システム設定の「KWin スクリプト」ページを確認してください。
ui-integration-error-data-directory = 連携機能を変更できませんでした。データディレクトリが見つかりません ({ $detail })。
ui-integration-error-files = 連携機能のファイルを変更できませんでした ({ $detail })。
ui-integration-error-interrupted = 変更は完了前に中断されました。ここに表示される状態を確認してください。

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = ウィンドウを整理中
ui-header-tiling-off = ウィンドウは整理されていません
ui-header-tiling-paused = 整理を一時停止中
ui-header-window-lists-unreadable = ウィンドウを読み取れません
ui-header-window-lists-unreadable-hint = Tessera にはアクセシビリティの権限がありますが、他のどのアプリのウィンドウも読み取れなかったため、何も整理されていません。システム設定の「プライバシーとセキュリティ」>「アクセシビリティ」で Tessera を削除し、Tessera を開き直して、もう一度許可してください。
ui-header-window-lists-unreadable-hint-override = Tessera にはアクセシビリティの権限がありますが、他のどのアプリのウィンドウも読み取れなかったため、何も整理されていません。システム設定の「プライバシーとセキュリティ」>「システムとアプリの保護の上書き」で Tessera を削除し、Tessera を開き直して、もう一度許可してください。
ui-header-tiling-switch = ウィンドウを整理する
ui-header-tiling-switch-permission = ウィンドウを整理する：アクセシビリティの許可がありません

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = ワークスペース
ui-areas-layout-in-use = 使用中のレイアウト
ui-areas-layout-in-use-for = { $area }の使用中のレイアウト
ui-areas-layout-in-use-for-on = { $monitor }の{ $area }で使用中のレイアウト
ui-areas-no-area = ワークスペースが報告されていません
ui-areas-unsupported = このウィンドウシステムでは開いているウィンドウを一覧表示できないため、ここからは移動できません。
ui-areas-search = アプリケーションまたはタイトルを検索
ui-areas-search-placeholder = アプリケーションまたはタイトルで絞り込み
ui-areas-filter-for = { $name } のウィンドウを絞り込み
ui-areas-select-hint = ウィンドウを 1 つ以上選択してください
ui-areas-selected = { $count ->
       *[other] { $count } 個のウィンドウを選択
    }
ui-areas-selected-hidden = { $count ->
       *[other] { $count } 個のウィンドウを選択
    } · フィルター外 { $hidden } 件
ui-areas-move = 移動
ui-areas-create-rule = ルールを作成…
ui-areas-group = { $name } · { $count ->
       *[other] { $count } 個のウィンドウ
    }
ui-areas-empty-area = ここにウィンドウはありません
ui-areas-empty-search = フィルターに一致するウィンドウはありません
ui-areas-empty-search-hint = すべてのウィンドウを見るにはフィルターを消してください。
ui-areas-heading = { $name } のウィンドウ
ui-areas-window-label = { $app }、{ $title }、ワークスペース { $area }
ui-areas-window-label-untitled = { $app }、ワークスペース { $area }
ui-areas-organized = 整理中
ui-areas-floating = フローティング
ui-areas-full-screen = フルスクリーン
ui-areas-moved = { $moved ->
       *[1] { $app } を { $area } へ移動しました。
        [other] { $moved } 個のウィンドウを { $area } へ移動しました。
    }
ui-areas-moved-partial = { $moved ->
       *[other] { $moved } 個のウィンドウを { $area } へ移動しました。
    } { $failed ->
       *[other] { $failed } 個は移動できず、選択されたままです。
    }
ui-areas-move-failed = { $failed ->
       *[other] { $failed } 個のウィンドウを { $area } へ移動できず、選択されたままです。
    }
ui-areas-move-reason = { $result }理由：{ $reason }
ui-areas-undo = 元に戻す
ui-areas-move-undone = 移動を取り消しました。
ui-areas-count = { $count ->
       *[other] { $count } 個のウィンドウ
    }
ui-areas-card-label = { $name }、整理 { $tiled }、フローティング { $floating }、レイアウト { $layout }
ui-areas-card-tiled = { $count ->
       *[other] { $count } 個の整理されたウィンドウ（{ $layout }）
    }
ui-areas-card-floating = { $count ->
       *[other] { $count } 個のフローティング
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = 現在地
ui-areas-move-to = 移動先…
ui-areas-move-to-for = { $app } の移動先
ui-areas-clear-selection = 選択を解除
ui-areas-empty-hint = ここで開いたウィンドウはこの一覧に表示されます。
ui-section-areas-on-move = 移動するとき
ui-session-main-ratio-label = メインペインのサイズ
log-warning-operation-trace-start-failed = 操作トレースを開始できませんでした
log-warning-operation-trace-ndjson-write-failed = 操作トレースは NDJSON ファイルに書き込めませんでした
log-warning-operation-trace-csv-write-failed = 操作トレースは CSV ファイルに書き込めませんでした
log-warning-open-windows-snapshot-failed = 開いているウィンドウの配置を特定できませんでした: バックエンドのスナップショットを読み取れませんでした
ui-macos-menu-edit = 編集
ui-macos-menu-undo = 取り消す
ui-macos-menu-redo = やり直す
ui-macos-menu-cut = 切り取り
ui-macos-menu-copy = コピー
ui-macos-menu-paste = ペースト
ui-macos-menu-select-all = すべてを選択
ui-macos-menu-window = ウインドウ
ui-macos-menu-close-window = ウインドウを閉じる
ui-macos-menu-minimize = しまう
ui-macos-menu-hide = Tessera を非表示
ui-macos-menu-hide-others = ほかを非表示
ui-macos-menu-show-all = すべてを表示
ui-macos-fatal-title = Tessera を起動できませんでした
ui-windows-fatal-title = Tessera を起動できませんでした
log-error-app-panic = 内部エラー: Tessera で予期しない障害が発生しました。この行を添えて報告してください

# Notification permission, macOS
error-notification-permission-denied = システム設定で Tessera の通知がオフになっています。
error-notification-permission-pending = 通知の許可はまだ回答されていません。
error-notification-no-app-bundle = 通知には、Tessera をアプリとしてインストールする必要があります。
ui-label-open-notification-settings = 通知設定
ui-button-open-notification-settings = システム設定を開く
ui-label-open-autostart-settings = ログイン項目
ui-button-open-autostart-settings = ログイン項目で許可…
ui-notification-access-title = 通知へのアクセス
ui-notification-access-not-determined = 未確認
ui-notification-access-denied = システム設定で拒否されています
ui-notification-access-alerts-off = 許可済み（ただし通知はオフ）
hud-permission-revoked = ウィンドウの整理を一時停止：アクセシビリティの許可が取り消されました
hud-shortcut-needs-accessibility = Tessera にはアクセシビリティが必要です：{ $path }
hud-permission-granted = ウィンドウの整理を再開：アクセシビリティが許可されました
hud-focus-follows-mouse-on = ポインタでフォーカス：オン
hud-focus-follows-mouse-off = ポインタでフォーカス：オフ
hud-tiling-off = ウィンドウの整理を一時停止
hud-tiling-on = ウィンドウの整理を再開
hud-new-windows-to-main-on = 新しいウィンドウをメインペインで開く：オン
hud-new-windows-to-main-off = 新しいウィンドウをメインペインで開く：オフ
hud-presentation-mode-on = プレゼンテーションモード：オン
hud-presentation-mode-off = プレゼンテーションモード：オフ
hud-rule-saved = { $app } のルールを保存しました
hud-rule-not-saved = ルールは保存されませんでした：このウィンドウにはアプリケーション名がありません
hud-monitor-outside-scope = 変更はありません：ディスプレイが整理の適用範囲外です
hud-scratchpad-empty = スクラッチパッドにウィンドウがありません
hud-window-maximum = { $count ->
    [0] 最大ウィンドウ数：制限なし
   *[other] 最大ウィンドウ数：{ $count }
}
hud-scratchpad-assigned = スクラッチパッドウィンドウ：{ $app }
error-ui-freedesktop-tray-stopped = StatusNotifierItem サービスが停止しました
ui-macos-translocated-title = Tessera を「アプリケーション」フォルダに移動してください
ui-macos-translocated-message = Tessera はディスクイメージまたは隔離された場所から実行されており、読み取り専用で一時的です。終了してから Tessera.app を「アプリケーション」フォルダへドラッグし、そこから開いて、「プライバシーとセキュリティ」>「アクセシビリティ」で許可してください。
ui-macos-translocated-message-override = Tessera はディスクイメージまたは隔離された場所から実行されており、読み取り専用で一時的です。終了してから Tessera.app を「アプリケーション」フォルダへドラッグし、そこから開いて、「プライバシーとセキュリティ」>「システムとアプリの保護の上書き」で許可してください。
ui-layouts-folder-label = レイアウトのフォルダー
ui-layouts-folder-hint = レイアウトのスクリプトはこのフォルダーにあり、「レイアウトを追加」に表示されます。
ui-label-about-license-named = ライセンス { $license }
ui-about-hidden-title = このシステムが提供しないもの
ui-about-hidden-hint = このシステムが許可しないものは、他のページには表示されません。理由はここと { $command } に記載されます。
ui-about-hidden-none = Tessera が提供するすべての機能がこのシステムで動作します。
ui-about-hidden-reason-generic = このシステムにはそれを行う手段がありません。
ui-about-hidden-area-rules = 非アクティブなワークスペースルール：{ $count } 件。設定ファイルに保存されたままですが、このシステムでは選んだワークスペースでウィンドウを開けません。
ui-about-area-rules-title = 非アクティブなワークスペースルール：{ $count } 件
ui-about-area-rules-body = 設定ファイルに保存されたままですが、このシステムでは選んだワークスペースでウィンドウを開けません。
ui-about-warning-save-failed-title = 保存に失敗しました
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = ワークスペース（一覧と移動）
ui-about-cap-click-pick = クリックでウィンドウを選択
ui-about-cap-mcp-bridge = AI エージェント用ブリッジ
ui-about-window-manager-macos = WindowServer（アクセシビリティ）
ui-about-fold-report-note = ウィンドウタイトルやパスなし
ui-about-fold-recovery-note = レイアウトの復元、再起動、または終了
ui-about-fold-log-note = 問題の調査用
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = 展開済み
ui-about-fold-collapsed = 折りたたみ済み
ui-about-license-summary = GNU 一般公衆利用許諾書 バージョン 3 以降の下で提供されるフリーソフトウェアです。サードパーティ製コンポーネントはそれぞれのライセンスを保持し、ライセンス本文の後に一覧表示されます。本ソフトウェアは現状有姿で提供され、いかなる保証もありません。
ui-section-about-help = ヘルプ
ui-debug-no-warnings = 警告なし
ui-debug-recovery-hint = レイアウトを復元すると、サイクルと各ワークスペースのレイアウトが設定ファイルの定義に戻ります。ルールとその他の設定はそのままです。
ui-button-reset-layouts = レイアウトを復元…
ui-unavailable-workspaces = このシステムでは、アプリケーションがワークスペースを一覧できません。
ui-unavailable-workspaces-windows = Windows では、アプリケーションが仮想デスクトップを一覧したり、他のアプリケーションのウィンドウをそこへ移動したりできません。
ui-unavailable-workspaces-macos = macOS には、Spaces を一覧したり操作したりする公開 API がありません。
ui-unavailable-follow-space-thrown-windows-macos = この macOS 設定ウインドウでは、移動先の領域への自動追従は利用できません。
ui-unavailable-usable-area = システムはウィンドウをメニューバーの下に保ちます。
ui-unavailable-builtin-display = このコンピュータには内蔵ディスプレイがありません。
ui-unavailable-workspace-switches = このセッションはワークスペースの切り替えを通知しません。
ui-unavailable-window-pick = このウィンドウマネージャはクリックでウィンドウを選択できません。
ui-unavailable-autostart-flatpak = ログイン時の自動起動は、Flatpak のサンドボックス内からは設定できません。

ui-rules-test-label = 開いているウィンドウでテストする
ui-rules-test-none = 開いているウィンドウはありません
ui-rules-verdict-float = フローティングのまま
ui-rules-verdict-tile = レイアウトに入る
ui-rules-verdict-area-open = { $area } で開く
ui-rules-verdict-area-current = 現在のエリアで開く
ui-rules-cause-rule = — 例外「{ $rule }」
ui-rules-cause-small = — { $size } { $unit } より小さいウィンドウはフローティング
ui-rules-cause-default = — その他のウィンドウの既定
ui-rules-cause-area-rule = — ワークスペースルール #{ $position }：「{ $rule }」
ui-rules-cause-monitor-rule = — { $position } 番目のモニタールール：「{ $rule }」
ui-rules-cause-area-none = — エリアルールなし
ui-rules-effect-tile = 整理する
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = アプリケーション: { $app}。条件: { $condition}。動作: { $effect}
ui-rules-regex-tag = 正規表現
ui-rules-row-condition = · { $condition }
ui-rules-area-title = エリアで開く
ui-rules-area-hint = 最初に一致したルールがエリアを決めます。
ui-rules-monitor-title = モニターで開く
ui-rules-monitor-hint = 最初に一致したルールがモニターを決めます。
ui-rules-order-moved = { $rule } は現在 { $position } 番目のエリアルールです。
ui-rules-order-moved-monitor = { $rule } は現在 { $position } 番目のモニタールールです。
ui-rules-move-earlier = ルール { $rule } を前へ移動
ui-rules-move-later = ルール { $rule } を後ろへ移動
ui-rules-already-first = すでに最初のルールです。
ui-rules-already-last = すでに最後のルールです。
ui-rules-only-rule = これが唯一のルールです。
ui-rules-order-keys = 順序を変えるには、ドラッグするか、ボタンを使うか、ルールにフォーカスを置いて { $modifier } と上矢印または下矢印を押します。
ui-rules-order-hint = 順序を変えるには、ドラッグするか、ボタンを使うか、ルールにフォーカスを置いて { $alt }+{ $up } または { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = 既定の例外
ui-rules-exceptions-hint = 下の既定とは逆の動作をするウィンドウです。
ui-rules-exceptions-today = 現在の例外は「{ $effect }」です。
ui-rules-exceptions-description = 下の既定とは逆の動作をするウィンドウです。現在の例外は「{ $effect }」です。
ui-rules-others-title = その他すべてのウィンドウ
ui-rules-default-flips = { $count ->
       *[other] この選択にすると、{ $count } 件の例外が「{ $effect }」になります。
    }
ui-rule-editor-when = 条件
ui-rule-editor-then = 動作
ui-rule-editor-effect-area = ワークスペースで開く
ui-rule-editor-effect-monitor = モニターで開く
ui-rule-editor-monitor-any = どのモニターでも
ui-rule-editor-monitor-missing = 保存したモニターは未接続です: { $monitor }
ui-rule-editor-monitor-ambiguous = { $monitor } に一致する接続済みモニターが複数あります
ui-rule-editor-current-workspace = 現在のワークスペース
ui-rules-badge-monitor = モニター: { $monitor }
ui-rules-effect-on-monitor = { $monitor }で{ $effect }
ui-rules-verdict-monitor-open = { $monitor }で開く
ui-rule-editor-effect-float-help = ウィンドウはレイアウトの外に残ります。
ui-rule-editor-effect-tile-help = 他のウィンドウとは異なり、このウィンドウはレイアウトに入ります。
ui-rule-editor-needs-app = ルールの対象アプリを指定してください。
ui-rule-editor-app-help = ウィンドウのクラスです。開いているウィンドウを選ぶと自動で入ります。
ui-rule-editor-app-placeholder = 例: Firefox
ui-rule-editor-needs-title = ルールが一致させるウィンドウのタイトルを入力してください。
ui-rule-editor-regex-note = ファイルに手書きされています。Tessera は式を表示して保持します。ここで変更できるのはルールの動作だけです。
ui-rules-saved = ルールを保存しました。開いているウィンドウはそのままです。
ui-rules-saved-applied = ルールを保存し、開いているウィンドウ { $count } 個に適用しました。
ui-rule-editor-save-failed = ルールを保存できませんでした。入力内容はそのまま残っています。もう一度お試しください。
ui-rule-editor-save-failed-reason = ルールを保存できませんでした。入力内容はそのまま残っています。もう一度お試しください。{ $reason }
ui-rule-editor-condition = 条件

ui-layouts-used-in = { $places } で使用中
ui-layouts-where-title = 使用する場所
ui-layouts-all-areas = すべてのワークスペース
ui-layouts-all-areas-inline = すべてのワークスペース
ui-layouts-all-monitors = すべてのモニター
ui-layouts-use-in = { $place } で使用
ui-layouts-used-notice = { $layout } を { $place } で使用中です。サイクルの順序は変わっていません。
ui-layouts-sample-windows = サンプルウィンドウ
ui-layouts-no-main-pane = このレイアウトにはメインペインがありません。ここでは数とサイズは何も変えません。
ui-layouts-main-pane-not-in-use = メインペインを変更するには、このレイアウトを使用してください。
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } を { $count } 個中 { $position } 番目に移動しました。
ui-layouts-change-refused = 変更は適用されませんでした。{ $reason }
ui-layouts-count-no-room-on = { $count } は収まりません。{ $output } のウィンドウにはもっと広さが必要です。
ui-layouts-count-no-room = { $count } は収まりません。ウィンドウにはもっと広さが必要です。
ui-layouts-add-title = サイクルに追加
ui-layouts-gallery-count = { $total } 件中 { $available } 件のレイアウトを追加できます。
ui-layouts-gallery-count-custom = { $total } 件中 { $available } 件のレイアウトを追加できます。カスタムレイアウトもあります。
ui-layouts-add-layout = レイアウトを追加…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = レイアウトをドラッグして位置を変えるか、フォーカスがあるときに { $alt } + ↑ または ↓ を押します。
ui-layouts-reorder-hint-before-alt = レイアウトをドラッグして位置を変えるか、フォーカスがあるときに{ " " }
ui-layouts-reorder-hint-before-down = { " " }または{ " " }
ui-layouts-reorder-hint-after-down = { " " }を押します。
ui-layouts-main-area = メインエリア
ui-layouts-row-label = { $position }番目: { $name }
ui-layouts-all-in-cycle = すべてのレイアウトはすでにサイクルに入っています
ui-macos-menu-about = Tessera について
ui-shortcuts-filter-clear = 検索をクリア
ui-shortcuts-recording-prompt = 組み合わせを押してください…
ui-shortcuts-recording-started = 記録中。組み合わせを押してください。Esc で取り消し。
ui-shortcut-cancel = キャンセル
ui-shortcut-cancel-for = 「{ $action }」のショートカットの記録をキャンセル
ui-nav-result-opened = 「{ $label }」は { $section } にあります。
ui-test-notification-shown = サンプル通知を画面に表示しました。
ui-test-notification-sent = サンプル通知をシステム通知に送信しました。

# N-01b
ui-nav-section = セクション
ui-rules-area-empty-title = エリアのルールはありません
ui-rules-area-empty-hint = ルールを作成し、「エリアで開く」にチェックを入れてください。
ui-rules-exceptions-empty-title = 例外はありません
ui-rules-exceptions-empty-hint = 開いているウィンドウから始めます。アプリを選んで、どうするかを指定してください。
ui-areas-create-rule-for = { $app } のルールを作成
ui-areas-move-selected-to = 選択したウィンドウの移動先
ui-shortcuts-conflict-system-uses = システムがすでにこの組み合わせを使用しています。
ui-shortcuts-group-label = 表示
ui-shortcut-more-for = 「{ $action }」のその他のオプション
ui-shortcut-needs-modifier = 組み合わせに { $ctrl }、{ $alt }、{ $super } のいずれかを含めてください。
ui-shortcuts-bases-saved = 保存しました。{ $count } 個のショートカットが変更されました。
ui-about-warning-shortcut = ショートカットの競合：{ $action }。{ $owner } がすでにこの組み合わせを使っています。
ui-about-warning-save-failed = 直前の保存に失敗しました。{ $detail }
ui-form-label = { $label }：

error-app-rule-floating-whitelist = 既定の動作がウィンドウをフロート状態にする場合、このルールではウィンドウをフロート状態にできません。既定の動作をウィンドウの整理に変更してから、ルールを保存してください。
error-app-rule-unsupported = このルールは未完成か、このセッションでは効果を利用できません。何も変更されていません。
log-debug-hud-background-requested-before-map = ウィンドウのマップ前に HUD の背景を要求しました

ui-shortcut-row-spoken = { $action }、ショートカット { $combination }
ui-shortcuts-base-key-for = { $base }、キー { $key }
ui-shortcuts-count = { $count ->
   *[other] { $count } 件のショートカット
}
ui-layouts-removed = レイアウト「{ $layout }」を削除しました。
ui-shortcuts-empty-announcement = ショートカットが見つかりません。別の名前またはキーをお試しください。

ui-rules-shadowed-warning = 先のルールがすでにこのアプリケーションに一致しています。
ui-layouts-family-main-stack = メインとスタック
ui-layouts-family-grid-columns = グリッドと列
ui-layouts-family-focus-full = フォーカスと全画面
ui-layouts-family-spiral-flow = スパイラルとフロー
ui-shortcut-swap = ショートカットを入れ替える
ui-preferences-mcp-undo-last-action = エージェントの最後の操作を元に戻す
hud-zoom-on = フォーカスズームを有効化
hud-zoom-off = フォーカスズームを無効化
hud-profile-switched = プロファイル: { $profile }
hud-profile-default = プロファイル: デフォルト
ui-rule-editor-effect-open-in-main = メインエリアで開く
ui-rule-editor-effect-sticky = すべてのワークスペースに固定
ui-rule-editor-effect-open-fullscreen = 全画面で開く

ui-command-toggle-zoom-focused = フォーカス中のウィンドウの拡大を切り替え
ui-command-assign-scratchpad = フォーカス中のウィンドウをスクラッチパッドに設定
ui-command-toggle-scratchpad = スクラッチパッドウィンドウを表示または非表示
ui-command-focus-left = 左のウィンドウにフォーカス
ui-command-focus-right = 右のウィンドウにフォーカス
ui-command-focus-up = 上のウィンドウにフォーカス
ui-command-focus-down = 下のウィンドウにフォーカス
ui-command-swap-left = フォーカス中のウィンドウを左と入れ替え
ui-command-swap-right = フォーカス中のウィンドウを右と入れ替え
ui-command-swap-up = フォーカス中のウィンドウを上と入れ替え
ui-command-swap-down = フォーカス中のウィンドウを下と入れ替え
ui-command-focus-previous-window = 前のウィンドウにフォーカス
ui-command-select-previous-workspace = 前のワークスペースに切り替え
ui-command-toggle-presentation-mode = プレゼンテーションモードを切り替え
ui-command-equalize-splits = 分割比率を均等化
ui-command-flip-bsp-split = BSP 分割を反転
ui-command-focus-mru-back = 直前の最近使用ウィンドウにフォーカス
ui-command-focus-next-same-app = 同じアプリの次のウィンドウにフォーカス
ui-command-focus-prev-same-app = 同じアプリの前のウィンドウにフォーカス
ui-command-save-focused-window-rule = フォーカス中のウィンドウのルールを保存
ui-label-smart-gaps = スマート外側余白
ui-tooltip-smart-gaps = 配置されたウィンドウが1つだけの場合や拡大表示中に外側の余白をなくします。
ui-smart-gaps-off = オフ
ui-smart-gaps-single-tiled = 単一の配置ウィンドウ
ui-smart-gaps-single-or-zoomed = 単一または拡大ウィンドウ



ui-areas-monitor-topology = モニター配置
ui-areas-monitor-scope = { $monitor } のワークスペース
ui-areas-main-pane = メインペイン
ui-areas-sticky = ピン留め
ui-areas-scratchpad = スクラッチパッド
ui-areas-zoomed = 拡大
ui-mouse-drag-modifier = ドラッグ修飾キー
ui-mouse-shortcuts-link = ショートカットで編集
ui-about-health-title = セッションの状態
ui-about-health-compositor = ウィンドウコンポジター
ui-about-health-shortcuts = グローバルショートカット
ui-about-health-reconciliation = ウィンドウ整合性
ui-about-health-autostart = 自動起動
ui-about-health-ok = 正常
ui-about-health-compositor-attention = 連携が必要です
ui-about-health-compositor-unavailable = 利用不可
ui-about-health-shortcuts-collision = ショートカットの競合
ui-about-health-shortcuts-unregistered = 未登録
ui-about-health-shortcuts-disconnected = 連携が切断されています
ui-about-health-reconciliation-warn = 不整合を検出
ui-about-health-reconciliation-unknown = 未確認
ui-about-health-autostart-on = 有効
ui-about-health-autostart-off = 無効
ui-about-health-autostart-unavailable = 利用不可


ui-shell-tiling-paused = ウィンドウ整理は一時停止中です。
ui-shell-tiling-resume = 再開
ui-nav-search-showing-of = { $total } 件中 { $shown } 件を表示
ui-permission-polling = 1秒ごとに自動確認しています…
ui-permission-step-1 = 1. 下の「システム設定を開く」または「アクセスを要求」をクリックします。
ui-permission-step-2 = 2. 「プライバシーとセキュリティ」→「アクセシビリティ」で Tessera を有効にします。
ui-permission-step-2-override = 2. 「プライバシーとセキュリティ」→「システムとアプリの保護の上書き」で Tessera を有効にします。
ui-permission-step-3 = 3. ここに戻ると、Tessera が権限を自動的に検出します。
ui-layouts-custom-fold-summary = カスタムスクリプト: { $count }
ui-layouts-custom-status-valid = 有効
ui-layouts-custom-status-error = エラー
ui-layouts-cli-new = 新規
ui-layouts-cli-check = 検証
ui-layouts-cli-watch = 監視
ui-layouts-cli-copy = コマンドをコピー
ui-layouts-cli-title = JS スタジオ
ui-layouts-cli-description = ターミナルからレイアウトスクリプトを作成、検証、監視します。
ui-layouts-cli-copied = コマンドをクリップボードにコピーしました。
ui-shortcuts-cheat-sheet = チートシート
ui-shortcuts-cheat-sheet-copy = Markdown をコピー
ui-shortcuts-cheat-sheet-copied = ショートカットをクリップボードにコピーしました。



ui-label-workspace-auto-back-and-forth = ワークスペースの自動往復切り替え
ui-workspace-auto-back-and-forth-description = 現在のワークスペースを再度選択すると前のワークスペースに戻ります。
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = この機能には Tessera Pro が必要です。使用するにはライセンスキーを有効にしてください。
error-access-platform-unavailable = このプラットフォームでは Tessera Pro を利用できません。
ui-pro-ended = Tessera Pro は無効になりました。
ui-custom-layout-not-restored = カスタムレイアウトを復元できませんでした。スクリプトがないか、読み取れません：{ $names }
ui-custom-layout-not-restored-without-pro = カスタムレイアウトを復元できませんでした。Tessera Pro が必要です：{ $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = { $output } で { $layout } を試す
ui-layouts-suggestion-apply = 使う
ui-layouts-reason-portrait = モニターは縦向きです。
ui-layouts-reason-ultrawide = ウルトラワイドモニターです。
ui-layouts-reason-super-ultrawide = スーパーウルトラワイドモニターです。
ui-layouts-reason-large = 大型モニターです（{ $width } mm）。
ui-layouts-reason-estimated = 大型モニターです（約 { $width } mm）。
ui-layouts-suggestion-dismiss = 閉じる
ui-layouts-suggestions-switch = モニターごとにレイアウトを提案
ui-layouts-suggestions-switch-help = モニターが接続されるか形が変わったとき、合うレイアウトを提案します。適用するまで何も変わりません。
ui-layouts-suggestion-class-portrait = 縦向き
ui-layouts-suggestion-class-ultrawide = ウルトラワイド
ui-layouts-suggestion-class-super-ultrawide = スーパーウルトラワイド
ui-layouts-suggestion-class-large = 大型
ui-layouts-width-measured = 幅 { $mm } mm
ui-layouts-width-estimated = 幅 約 { $mm } mm（推定）
ui-layouts-centered-max-width = 中央レイアウトの幅
ui-layouts-centered-max-width-help = 中央レイアウトが使うモニター幅の割合。
ui-layouts-adaptive-min-column = 列の最小幅
ui-layouts-adaptive-min-column-help = アダプティブ列レイアウトが作る最も狭い列。
ui-unit-millimeters = mm
hud-layout-suggestion = { $output } のレイアウト提案が環境設定で待っています
error-layout-suggestion-none = このモニターに待機中のレイアウト提案はありません。

ui-preferences-license-key-label = Pro キーをお持ちですか？
ui-preferences-license-remove = ライセンスを削除
error-profile-not-found = { $name } という名前のプロファイルは設定に定義されていません
error-profile-invalid = プロファイルが無効なため使われませんでした
error-profile-overlay-key = プロファイル { $name } は { $key } を設定していますが、プロファイルでは変更できないため、このプロファイルは使われませんでした。
error-profile-name-empty = プロファイルに名前がありません。
error-profile-name-long = name は { $max } 文字以内にしてください。
error-profile-name-character = name に使えるのは a～z、0～9、「-」だけです。「{ $got }」は使えません。
error-profile-name-taken = 前にある別のプロファイルが同じ名前を使っています。
error-profile-range = { $key } は { $min } から { $max } の範囲で指定してください。現在の値は { $got } です。
error-profile-number = { $key } は 0 以上の整数で指定してください。現在の値は { $got } です。
error-profile-time = { $key } は 00:00 から 23:59 の時刻で指定してください。現在の値は { $got } です。
error-profile-day = days に使えるのは mon, tue, wed, thu, fri, sat, sun だけです。{ $got } は使えません。
error-profile-same-times = from と to には異なる時刻を指定してください。
error-profile-no-condition = プロファイルの「when」に条件がありません。
error-profile-empty = { $key } が空です。1 つ以上の項目が必要です。
error-profile-rule-twice = ルール { $rule } が rules-enabled と rules-disabled の両方にあります。
error-profile-malformed = Tessera は { $key } の値を読み取れません。
error-profile-unknown-field = Tessera は項目 { $key } を認識できません。

ui-preferences-open-config-folder = 設定ファイルで編集


error-sync-off = 同期はオフです。先に同期フォルダーを選んでください
error-sync-folder-invalid = 同期フォルダーはフルパスで指定した既存のフォルダーである必要があります
error-sync-folder-inside-tessera = 同期フォルダーを Tessera 自身の設定フォルダーや状態フォルダーの中に置くことはできません
error-sync-folder-unwritable = 同期フォルダーを読み書きできません
error-sync-symlink = 同期フォルダーのスナップショットファイルの位置にシンボリックリンクがあります。リンクはたどりません
error-sync-file-too-large = 同期フォルダーのファイルが大きすぎて読み取れないため、そのコンピューターは同期されません
error-sync-session-invalid = 同期フォルダーのセッションファイルは保存済みセッションとして読み取れないため、取り込みませんでした
error-sync-snapshot-invalid = 同期フォルダーにあるコンピューターの設定を読み取れないため、そのコンピューターは同期されません
error-sync-file-unread = このファイルまたはフォルダーは読み取れないか、大きすぎるか、テキストではないため同期されません。ほかのコンピューターは自分の版を保ちます
error-sync-file-name-taken = 大文字と小文字だけが異なる同じ名前のファイルがここにあるため、このファイルはほかのコンピューターにだけあります
error-sync-file-name-refused = Windows ではこのファイル名を使えないため、ほかのコンピューターで別の名前にするまで、このファイルはほかのコンピューターにだけあります
error-sync-conflict-not-found = そのキーには競合が記録されていません

ui-folder-chooser-title = フォルダーを選択…
ui-folder-chooser-failed = 同期フォルダーを選択できませんでした。


ui-window-sessions-save = 保存
ui-window-sessions-restore = 復元
ui-window-sessions-launch-missing = 足りないアプリを起動
ui-window-sessions-rename = 名前を変更
ui-window-sessions-delete = 削除
ui-window-sessions-restored = セッションを復元しました：{ $name }
error-session-not-found = { $name } という名前の保存済みセッションはありません
error-session-exists = { $name } という名前の保存済みセッションは既にあります
error-session-corrupt = セッションファイル { $path } を読み取れないため、変更していません
error-session-version = セッションファイル { $path } は新しいバージョンの Tessera で保存されています
error-session-too-large = セッションファイル { $path } は大きすぎて読み取れません
error-session-busy = 別のセッションを復元中です。終わるまでお待ちください
error-session-selection = ウィンドウを少なくとも1つ選択してください。
error-session-name = セッション名には小文字、数字、ハイフンを 64 文字まで使えます
error-session-write = セッションファイル { $path } を保存できませんでした。以前のファイルは残しています
error-session-partial = セッション { $name } は一部だけ復元されました

error-access-store-unavailable = このコンピューターではシートの資格情報を読み込むことも保存することもできません。
ui-preferences-license-deactivate = このコンピューターの認証を解除

ui-setting-on = オン
ui-setting-off = オフ
ui-setting-changed = 変更 · { $label }: { $old } → { $value }
ui-setting-undone = 元に戻しました{ $page }: { $label } → { $value }.
ui-setting-empty = 元に戻す変更はありません。
ui-restore-page = このページをリセット…
ui-restore-confirm = リセット ({ $count })
ui-restore-standard = すべて初期値です。
ui-restore-count = 変更された設定: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = 変更される設定:
ui-restore-rules = ルールは対象外です。
ui-restore-done = { $page } — 初期値に戻しました ({ $count }).
ui-setting-undo-in-area = この変更を元に戻すには「{ $area }」に戻ってください。
ui-setting-stale = 後の変更を保持しました。
ui-restore-unreadable = 設定ファイルのショートカットを確認してください。
ui-setting-unbound = なし
ui-setting-cycle = サイクル
ui-restore-safe = ルール、レイアウト、セッション、プロファイルは削除されません。
ui-setting-cycle-removed = 「{ $name }」をサイクルから削除しました。
ui-setting-cycle-added = 「{ $name }」をサイクルに追加しました。
ui-setting-cycle-moved = 「{ $name }」をサイクルの { $position } 番目に移動しました。


ui-command-restore-window-positions = 整理を停止してウィンドウを元の位置に戻す
hud-windows-restored =
    ウィンドウを元の位置に戻しました
    Tessera はウィンドウの整理を停止しました。
hud-windows-already =
    ウィンドウはすでに元の位置にあります
    Tessera はウィンドウの整理を停止しました。
hud-windows-empty =
    戻すウィンドウがありません
    Tessera はウィンドウの整理を停止しました。
hud-windows-unavailable =
    ウィンドウはまだ元の位置に戻っていません
    Tessera は整理を停止しましたが、ウィンドウを読み取れません。しばらくしてから再試行してください。
ui-arrange-again = もう一度整列
hud-arrange-tray = トレイで「{ $entry }」を選択してください。

ui-working-progress = { $name } — { $total } 個中 { $placed } 個を配置
ui-working-moving = { $app } を移動中
ui-working-opening = { $app } を起動中
ui-working-checking = 不足分を確認中
ui-working-cancel = キャンセル
ui-working-done = すべて配置しました。
ui-working-stopped = キャンセルしました。移動したウィンドウはそのままです。
ui-working-monitor = モニター未接続のためメインを使用。
ui-working-closed = 閉じており起動は無効です。
ui-working-missing = アプリが未インストールです。
ui-working-timeout = 時間内に表示されませんでした。
ui-working-workspace = ワークスペースが使えません。
ui-working-failed = 開くか移動できませんでした。
ui-working-canceled = この前にキャンセルされました。
ui-working-moved-by-user = ご自身で移動したため、その場所のままです。
ui-working-retry = 再試行
ui-working-license = 開くには Tessera Pro が必要です。ウィンドウは変更されず、セッションは保存されています。
ui-working-close = 閉じる



ui-section-application-updates = 更新
ui-label-notify-new-version = 新しいバージョンを通知する
ui-help-notify-new-version = Tessera は毎日一度、公開バージョン一覧を読み取ります。識別子は送信しません。通常のウェブサイトと同様に、サーバーにはインターネットアドレスが伝わります。
ui-label-running-version = バージョン { $version }
ui-button-check-new-version = 今すぐ確認
ui-new-version-never = まだ確認していません。
ui-new-version-reading = 確認中…
ui-new-version-none = 最新バージョンを使用しています。
ui-new-version-failed = バージョン一覧を読み取れませんでした。インターネット接続を確認してもう一度お試しください。
ui-new-version-available = Tessera { $version } が利用可能です
ui-new-version-card = 現在のバージョンは { $version } です。変更内容のページをブラウザーで開きます。
ui-button-new-version-notes = 変更内容を見る
hud-new-version = 現在のバージョンは { $version } です。Tessera はダウンロードもインストールも行いません。「情報と診断」をご覧ください。
ui-unavailable-new-version-flatpak = Flatpak 版の Tessera はネットワークにアクセスできないため、新しいバージョンを確認しません。

error-config-paused = 設定を変更するにはファイルを修正してください
error-window-stopped = Tessera は配置を停止しました: ウィンドウシステムとの接続が切れました
ui-config-back = 設定を読み込み、配置を再開しました。Tessera は再起動せずに修正後のファイルを読み込みました。
ui-config-off = 設定を読み込みました。配置はオフのままです。ファイルに「tiling-enabled: false」があります。
ui-config-paused = 配置を一時停止中
ui-config-line = 設定ファイルの { $line } 行目にエラーがあります
ui-config-setting = 設定ファイルの { $setting } の値が無効です
ui-config-read = 設定ファイルを読み込めません
ui-config-paused-detail = 配置を一時停止しました。
ui-config-unchanged = ファイルは変更していません。
ui-config-open = ファイルを開く
ui-config-preferences = 設定を開く
ui-config-unmoved = ウィンドウは移動していません。ファイルは変更していません。
ui-config-tray = 配置を一時停止中: { $line } 行目にエラーがあります
ui-config-resumed = 配置を再開しました
ui-config-restarted = Tessera を再起動しました
ui-config-still = ウィンドウの位置は変わりません。
ui-config-retry = ファイルを再度読み込みましたが、まだエラーがあります。
ui-config-retry-line = ファイルを再度読み込みました。{ $line } 行目のエラーが残っています。
ui-config-detail = Tessera はこの行を理解できません: { $detail }
ui-config-lost = ウィンドウシステムに接続できません: 配置は停止しています。Tessera を再起動してください。
ui-config-no-contact = 接続なし
ui-config-state-paused = 一時停止中
ui-config-stopped = 配置を停止しました
ui-config-tray-stopped = 配置を停止しました: ウィンドウシステムに接続できません
ui-config-login-read = 配置を一時停止中: Tessera は設定ファイルを読み込めません
ui-config-login-setting = 配置を一時停止中: { $setting } の値が無効です
ui-config-login-line = 配置を一時停止中: 設定ファイルの { $line } 行目にエラーがあります


hud-problem-sizes = ウィンドウサイズを保存できませんでした。
hud-problem-disk = ディスクがいっぱいか、フォルダーに書き込めません。
hud-problem-keys = システムが { $count } 件のショートカットを拒否しました。
hud-problem-held = 別のアプリが同じキーを使っている可能性があります。
hud-spoken = Tessera: { $text }
hud-spoken-warning = Tessera、警告: { $text }
hud-spoken-error = Tessera、エラー: { $text }
hud-notified-error = エラー: { $text }
hud-problem-settings = 設定ファイルの { $count } 件の設定を使用しませんでした
hud-problem-first = 最初のウィンドウ配置に失敗しました。
hud-problem-start = 起動時の通知 { $count } 件
hud-problem-held-count = プレゼンテーション中の通知 { $count } 件
hud-problem-count = 通知 { $count } 件
hud-problem-see = 「情報と診断」をご覧ください。
ui-problem-view = 問題を表示
ui-problem-unknown = 「{ $setting }」は Tessera にない設定です。
ui-problem-unknown-title = 設定ファイルに不明な設定があります
ui-problem-value = 「{ $setting }」の値は使用できません。
ui-problem-value-title = 設定ファイルに無効な値があります
ui-problem-rest = { $text }ほかの設定は有効です。
ui-problem-retry = 再試行
ui-problem-file = ファイルで表示
ui-problem-arrange = 再配置
ui-problem-log = Tessera のログ
ui-problem-open = ログフォルダーを開く
ui-problem-register = 再登録
ui-problem-reread = 修正したので再読み込み
ui-problem-saved = サイズと配置を保存しました。
ui-problem-failed = まだ保存できません。
ui-problem-registered = ショートカットを登録しました。
ui-problem-read = エラーなく再読み込みしました。
ui-problem-arranged = ウィンドウを配置しました。
ui-problem-no-answer = 応答が間に合わないウィンドウがありました。ウィンドウの位置は変わっていません。

ui-integration-action-enable = 有効にする…
ui-integration-retry = 再試行…
ui-integration-result-on = インストールして有効にしました。
ui-integration-script-title = KWin スクリプト (KDE Plasma)
ui-integration-script-description = KDE Plasma Wayland 上で Tessera がウィンドウの一覧取得、フォーカス、移動、サイズ変更を行えるようにします。ご依頼があったときだけインストールされます。
ui-integration-script-missing = KDE Plasma との連携機能がありません
ui-integration-script-question-enable = KDE Plasma との連携機能を有効にしますか？
ui-integration-script-question-install = KDE Plasma との連携機能をインストールしますか？
ui-integration-script-question-remove = KDE Plasma との連携機能を削除しますか？
ui-integration-script-question-update = KDE Plasma との連携機能を更新しますか？
ui-integration-script-old = KDE Plasma との連携機能がこのバージョンの Tessera と一致しません
ui-integration-script-off = KDE Plasma との連携機能が無効です
ui-integration-script-waiting = KWin の応答を待っています。
ui-integration-script-consent-install = KWin 用の Tessera スクリプトを { $path } にインストールしますか？ KDE Plasma Wayland 上で Tessera がウィンドウの一覧取得、フォーカス、移動、サイズ変更を行えるようになります。Tessera は KWin の設定 (kwinrc) でこのスクリプトを有効にします。自動配置が有効な場合は、その直後にウィンドウが整列します。ほかには何も変更されません。
ui-integration-shell-missing = GNOME との連携機能がありません
ui-integration-shell-question-enable = GNOME との連携機能を有効にしますか？
ui-integration-shell-question-install = GNOME との連携機能をインストールしますか？
ui-integration-shell-question-remove = GNOME との連携機能を削除しますか？
ui-integration-shell-question-update = GNOME との連携機能を更新しますか？
ui-integration-shell-old = GNOME との連携機能がこのバージョンの Tessera と一致しません
ui-integration-shell-off = GNOME との連携機能が無効です
ui-integration-shell-waiting = GNOME Shell の応答を待っています。
ui-integration-script-consent-remove = KWin 用の Tessera スクリプトを無効にして { $path } を削除しますか？ Tessera は KDE Plasma Wayland 上でウィンドウを整列しなくなります。
cli-kwin-script-enable-failed = KWin が有効にしませんでした ({ $detail })。システム設定の「KWin スクリプト」ページで有効にしてください。
cli-kwin-script-cleanup-warning = 後片付けの手順を完了できませんでした ({ $detail })。システム設定の「KWin スクリプト」ページを確認してください。
cli-gnome-ext-next-login = 有効にするには、ログアウトして再度ログインしてください。
ui-control-unavailable-integration = Tessera はまだウィンドウマネージャーに接続できません。不足しているものは「エリアとウィンドウ」ページで確認できます。
ui-integration-paused = ウィンドウ整理は一時停止中です。
cli-kwin-script-next-login = 有効にするには、ログアウトして再度ログインしてください。
ui-integration-missing-detail = 連携機能がないため、Tessera はウィンドウを移動できません。
ui-integration-old-detail = インストールされているバージョンでは、Tessera はウィンドウを移動できません。
ui-integration-off-detail = 連携機能が無効なため、Tessera はウィンドウを移動できません。
ui-integration-installing = 連携機能をインストール中…
ui-integration-updating = 連携機能を更新中…
ui-integration-enabling = 連携機能を有効化中…
ui-integration-install-failed = 連携機能をインストールできませんでした
ui-integration-update-failed = 連携機能を更新できませんでした
ui-integration-enable-failed = 連携機能を有効にできませんでした
ui-integration-tray-install = 連携機能をインストール…
ui-integration-tray-update = 連携機能を更新…
ui-integration-tray-enable = 連携機能を有効にする…
ui-integration-confirm-update = 更新
ui-integration-confirm-enable = 有効にする

ui-command-show-shortcuts = ショートカットを画面に表示
ui-tray-shortcuts = ショートカット一覧
ui-panel-hold = 押しながら入力
ui-panel-toggle = 開閉
ui-panel-close = 閉じる
ui-panel-change = ショートカットを変更…
ui-panel-active = 使用中
ui-panel-title = ショートカット
ui-panel-layouts = レイアウト
ui-panel-windows = ウィンドウ
ui-panel-monitors = モニター
ui-panel-areas = モニターとワークスペース
ui-panel-line-size = メインペイン: 縮小 · 拡大
ui-panel-line-count = メインのウィンドウ: 増やす · 減らす
ui-panel-line-focus = フォーカス: 前 · 次
ui-panel-line-swap = 入れ替え: 前 · 次
ui-panel-line-focus-main = メインをフォーカス
ui-panel-line-swap-main = メインと入れ替え
ui-panel-line-float = フローティングまたは整列
ui-panel-line-tiling = 自動配置のオン/オフ
ui-panel-line-focus-side = フォーカス: 前 · 次
ui-panel-line-focus-number = { $count ->
        [2] モニター { $first } または { $last } をフォーカス
       *[other] モニター { $first }～{ $last } をフォーカス
    }
ui-panel-line-move-side = 移動: 前 · 次
ui-panel-line-move-number = { $count ->
        [2] モニター { $first } または { $last } へ移動
       *[other] モニター { $first }～{ $last } へ移動
    }
ui-panel-line-area-side = 隣のワークスペースへ移動
ui-panel-line-area-number = { $count ->
        [2] ワークスペース { $first } または { $last } へ移動
       *[other] ワークスペース { $first }～{ $last } へ移動
    }



ui-welcome-title = Tessera へようこそ
ui-welcome-intro = Tessera は開いているウインドウが重ならないように並べます。
ui-welcome-before = 変更前
ui-welcome-after = 変更後: { $layout }
ui-welcome-five = 最初に覚えるショートカット 5 つ
ui-welcome-all = すべてのショートカット
ui-welcome-login = ログイン時に Tessera を開く
ui-welcome-arrange = ウインドウを並べる
ui-welcome-later = 今はしない
ui-welcome-permission = 許可する…
ui-welcome-missing = アクセシビリティの許可がありません
ui-welcome-missing-detail = 許可がないため、Tessera はウィンドウを移動できません。
ui-welcome-missing-asked = システム設定の「プライバシーとセキュリティ」→「アクセシビリティ」で Tessera を有効にしてください。
ui-welcome-missing-asked-override = システム設定の「プライバシーとセキュリティ」→「システムとアプリの保護の上書き」で Tessera を有効にしてください。
ui-welcome-connecting = ウィンドウマネージャーの応答を待っています。
ui-welcome-wait = 回答を待っています
ui-welcome-granted = ウインドウはまだ移動していません。Tessera は回答を待っています。
hud-tiling-left-off = Tessera は起動中で、整列はオフです
hud-first-arrangement = ウインドウを並べました
ui-welcome-tray = トレイの Tessera メニュー
ui-welcome-menu = メニューバーの Tessera メニュー
ui-welcome-tooltip = Tessera はウィンドウを整列する前に回答を待っています
ui-welcome-unavailable = ログイン時の起動は利用できません。
ui-welcome-installed = 連携機能をインストールしました
ui-welcome-relogin = ログアウトしてから再度ログインして有効にします。次に Tessera を開いてウィンドウを整列します。
ui-welcome-open = ようこそ画面を開く
ui-swap-offer-title = この位置では入れ替えられません
ui-swap-conflict-column = { $first } と { $second } は同じ列に収まりません。
ui-swap-conflict-row = { $first } と { $second } は同じ行に収まりません。
ui-swap-conflict-one-column = { $app } のウィンドウは同じ列に収まりません。
ui-swap-conflict-one-row = { $app } のウィンドウは同じ行に収まりません。
ui-swap-conflict-anonymous = アプリケーション
ui-swap-conflict-single = { $app } は割り当てられた場所に収まりません。
ui-swap-conflict-unknown = これらのウィンドウはここに一緒に収まりません。
ui-swap-offer-fits = この別のレイアウトなら収まります。
ui-swap-offer-outside = このレイアウトは切り替え順に含まれていません。
ui-swap-offer-incomplete = Tessera は他のレイアウトの確認を完了できませんでした。
ui-swap-offer-no-fit = 他のレイアウトにも { $count } 個のウィンドウを配置する余地がありません。
ui-swap-offer-apply = このレイアウトを使って入れ替える
ui-swap-offer-dismiss = 閉じる
ui-swap-offer-undo = 元に戻す
ui-swap-offer-receipt = { $first } と { $second } を入れ替えました。
ui-swap-offer-receipt-one = { $app } のウィンドウを入れ替えました。
ui-swap-offer-now = 現在
ui-swap-offer-suggested = 提案
ui-swap-offer-description-now = 現在のレイアウト: { $layout }。
ui-swap-offer-description-suggested = 提案されたレイアウト: { $layout }。
ui-swap-offer-open-layouts = レイアウトを開いて選択してください。

error-profile-time-missing = 時間条件に { $key } がありません。
