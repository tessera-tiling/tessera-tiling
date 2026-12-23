error-custom-layout-invalid-request = カスタムレイアウトのリクエストが無効です
error-custom-layout-protocol-version = カスタムレイアウトのワーカーが互換性のないプロトコルバージョンを使用しています
error-custom-layout-js-exception = カスタムレイアウトのスクリプトが失敗しました
error-custom-layout-invalid-geometry = カスタムレイアウトが無効なウィンドウのジオメトリを返しました
error-custom-layout-timeout = カスタムレイアウトが実行時間の上限を超えました
error-custom-layout-unsupported-operation = カスタムレイアウトの操作はサポートされていません
error-custom-layout-internal = カスタムレイアウトのワーカーが失敗しました
error-custom-layout-sandbox-unavailable = カスタムレイアウトのOSサンドボックスを利用できません
ui-nav-label-pro = Pro
ui-search-entry-agent-tools = エージェントに許可するツール
log-warning-custom-layout-load-failed = カスタムレイアウトのスクリプトを読み込めませんでした
log-warning-custom-layout-too-large = カスタムレイアウトのスクリプトがサイズ制限を超過しています
log-warning-mcp-allowed-tool-unknown = 設定された許可 MCP ツールはこのビルドで認識されません
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = ウィンドウのフレームが空です
# A script extends a native layout this build does not know.
error-layout-unknown-extension = 不明なネイティブレイアウト拡張 { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = 無効なウィンドウ ID { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = レイアウト { $layout } は { $command } を公開していません
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = レイアウト評価のスレッドがパニックしました
ui-tab-agents = AI エージェント
ui-header-desc-agents = 設定した AI エージェントがウィンドウを確認し、許可した場合はウィンドウを配置できるようにします。
ui-search-entry-agents = AI エージェント (MCP)
ui-preferences-mcp-enabled-help = 既定ではオフです。ご自身で設定したエージェントだけが接続できます。
ui-mcp-tools-scope = エージェントに見せるツール
ui-search-synonym-mcp = AI エージェント MCP アシスタント
ui-mcp-permission-title = 権限
ui-mcp-mode-read-only-help = ウィンドウ、エリア、レイアウトの一覧を見ます。何も変更しません。
ui-mcp-mode-control-help = ウィンドウの移動、フォーカス、フロート、固定も行います。信頼できるエージェントにのみ使用してください。
ui-mcp-tools-all-help = { $mode } モードで { $count } 個のツール。
ui-mcp-tools-chosen-help = エージェントには他のツールが見えません。
ui-mcp-connect-title = 接続方法
ui-label-mcp-command = エージェント用コマンド
ui-tooltip-mcp-command = このコマンドをエージェントの設定に入力してください。
ui-mcp-command-copied = コマンドをコピーしました。
ui-button-mcp-copy = コピー
ui-mcp-activity-title = アクティビティと元に戻す
ui-mcp-activity-undo-title = エージェントの直前の変更を元に戻す
ui-mcp-undo-nothing = 元に戻せるエージェントの操作はありません。
ui-mcp-undo-snapshots = { $count } 件の復元可能なスナップショット
ui-mcp-badge-read = 読み取り
ui-mcp-badge-mutation = 変更
ui-mcp-tools-allow-read-only = 読み取り専用のみ許可
ui-mcp-tools-select-all = すべて選択
ui-mcp-tools-unknown = 不明な名前
ui-mcp-badge-unknown = このバージョンにはありません
ui-mcp-connect-format-cli = CLI コマンド
ui-mcp-connect-format-json = mcpServers JSON 形式
ui-mcp-connect-format-label = 接続形式
# Pro page
ui-tab-activate = アクティベート
ui-header-desc-pro = ライセンスキーと、それで使えるようになる機能。
error-license-malformed = このライセンスキーの形式が正しくありません。
error-license-unknown-key-id = このライセンスキーは、このバージョンが知らないキーで署名されています。Tessera を更新して、もう一度お試しください。
error-license-bad-signature = このライセンスキーの署名が無効です。
error-license-unsupported-version = このライセンスキーは、このバージョンが対応していない形式です。Tessera を更新して、もう一度お試しください。
error-license-id-not-allowed = このライセンスキーは現在受け付けられていません。
error-license-no-pro-entitlement = このライセンスキーには Tessera Pro が含まれていません。
error-license-too-large = このライセンスキーは長すぎます。
error-license-file-unreadable = ライセンスファイル { $path } を読み取れないか、有効なキーが含まれていません。ファイルは変更されていません。
error-license-file-write = ライセンスファイル { $path } を書き込めませんでした。
error-license-removed-meanwhile = 認証中にこのコンピューターからライセンスが削除されたため、キーは保存されませんでした。Pro を使用するには、キーをもう一度認証してください。
error-license-backup-exists = ライセンスファイル { $path } のバックアップが既に存在するため、退避できませんでした。しばらくしてからもう一度お試しください。
cli-license-status = Tessera Pro：{ $status ->
        [licensed] 有効
       *[free] 無効
    }（ライセンスファイル { $path }）
cli-license-mismatch = 警告：このコマンドは { $path } を読み取り、Tessera Pro は { $status ->
        [licensed] 有効
       *[free] 無効
    } ですが、実行中の Tessera とは異なります。両者は異なる状態フォルダーを使用している可能性があります。
# Pro page.
ui-pro-heading = Tessera Pro
ui-pro-description = 個人ライセンス。一度の支払いで、サブスクリプションはありません。
ui-pro-features-heading = Pro で使えるもの
ui-pro-feature-custom-layouts = カスタム JavaScript レイアウト
ui-pro-feature-mcp = AI エージェント向け MCP サーバー
ui-pro-feature-presets = 名前付きレイアウトプリセット
ui-pro-feature-custom-layouts-detail = ウィンドウを配置する独自のルールを書けます。
ui-pro-feature-mcp-detail = 対応するエージェントとツールで Tessera を操作します。
ui-pro-feature-presets-detail = レイアウトの組み合わせを保存して再利用します。
ui-pro-feature-context-profiles-detail = 作業の状況に合わせて設定を切り替えます。
ui-pro-license-heading = ライセンス
ui-pro-status-free = 無料版: Pro 機能はロックされています。
ui-pro-status-licensed = { $name } にライセンス済み
ui-pro-status-licensed-generic = ライセンス済み
ui-pro-key-activate = 有効にする
ui-pro-remove-confirm = このコンピューターからライセンスを削除
ui-pro-buy = Pro を購入
ui-pro-recover = キーを復元
cli-profile-list-empty = 設定にプロファイルが定義されていません。
cli-profile-status-active = 有効なプロファイル: { $name }
cli-profile-status-none = 有効なプロファイルはありません。基本設定が適用されます。
cli-profile-status-manual = 手動で選択されています。条件による選択に戻すには「tessera profile auto」を実行してください。
cli-profile-status-automatic = プロファイルの条件により自動で選択されています。
cli-profile-used = 「tessera profile auto」を実行するまで、プロファイル { $name } を使います。
cli-profile-auto = プロファイルの条件が再び有効なプロファイルを選びます。
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = プロファイル
ui-header-desc-profiles = モニター、時刻、ネットワーク、フォーカス中のアプリが変わると、一部の設定を自動で変更します。
ui-profiles-heading = コンテキストプロファイル
ui-profiles-description = プロファイルは条件が満たされている間、一部の設定を変更します。プロファイルは設定ファイルに書きます。
ui-profiles-use-now = 今すぐ使う
ui-profiles-active = 有効なプロファイル: { $name }
ui-profiles-default = 有効なプロファイルはありません: 基本設定が適用されます。
ui-profiles-invalid = 無効: { $reason }
ui-profiles-row-meta = 優先度 { $priority } · { $keys } を変更
ui-profiles-reason = { $reason ->
        [manual] 手動で選択されています。
        [matched] 条件が満たされています。
        [settling] 条件が安定すると別のプロファイルが適用されます。
        [held] 別のプロファイルがフォーカス中のアプリの安定を待っています。
       *[none] すべての条件を満たすプロファイルはありません。
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] 接続中のモニター
        [time] 現地時刻
        [focused-app] フォーカス中のアプリ
       *[network] ネットワーク
    }はここでは読み取れないため、それに関する条件は満たされません。
ui-profiles-requires-pro-note = コンテキストプロファイルには Tessera Pro が必要です。
ui-pro-feature-context-profiles = コンテキストプロファイル
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = 同期: オフ
cli-sync-folder = 同期: オン（{ $folder } 経由）
cli-sync-machine = このマシン: { $label }（{ $machine }）
cli-sync-last-export = 最後のエクスポート: { $when }
cli-sync-last-import = 最後のインポート: { $when }
cli-sync-never = なし
cli-sync-ago = { $seconds } 秒前
cli-sync-machines = 確認したマシン: { $machines }
cli-sync-waiting = 同期クライアントを待っています: { $machines }
cli-sync-conflict = { $key } が競合しています: このマシンは { $local }、{ $label } は { $remote }
cli-sync-absent = （なし）
cli-sync-last-error = 最後のエラー: { $error }
ui-tab-sync = 同期
ui-header-desc-sync = 共有フォルダーを通じて、すべてのマシンで設定をそろえます。
ui-sync-heading = コンピュータ間で同期
ui-sync-description = 自分のフォルダを使って macOS、Windows、Linux で同じ設定を使用します。
ui-sync-folder-unset = フォルダーが選択されていません
ui-sync-disable = 同期をオフにする
ui-sync-machine-label = このマシン：{ $label }
ui-sync-status-idle = 最新です
ui-sync-status-waiting-client = 同期クライアントの配信を待っています：{ $machines }
ui-sync-last-export = 前回のエクスポート：{ $minutes } 分前
ui-sync-last-import = 前回のインポート：{ $minutes } 分前
ui-sync-last-exchange = { $export } · { $import }
ui-sync-machines = 確認したマシン：{ $machines }
ui-sync-take-local = この値を保持
ui-sync-take-remote = { $label } の値を使用
ui-sync-restored = 次のファイルまたはフォルダーがなくなっていたため、Tessera は最後に同期した内容を元に戻しました。
ui-sync-conflict-notice = 選択するまで各コンピュータの値を保持します。ほかの変更は適用済みです。
ui-sync-privacy-note = フォルダーには設定が暗号化されていないテキストファイルとして保存されます。保存したセッションには使用中のアプリケーション名が含まれます。
ui-pro-feature-config-sync = マシン間の同期には Tessera Pro が必要です。
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = ウィンドウセッション
ui-header-desc-window-sessions = 開いているアプリと各ウィンドウの位置を保存し、あとで復元します。
ui-window-sessions-heading = 現在のセッションを保存
ui-window-sessions-description = 開いている各ウィンドウのアプリ、モニター、ワークスペース、位置、サイズを保存します。
ui-window-sessions-requires-pro = セッションの保存と復元は Tessera Pro の機能です。保存したセッションはここに残ります。
ui-window-sessions-see-pro = Tessera Pro を見る
ui-window-sessions-name = 名前
ui-window-sessions-name-help = 小文字、数字、ハイフン。
ui-window-sessions-launch-missing-help = 復元時に、インストール済みで起動していないアプリを起動します。
ui-window-sessions-saved-heading = 保存したセッション
ui-window-sessions-empty = 保存したセッションはありません
ui-window-sessions-misnamed = 一覧に表示されないファイル: { $files }。セッション名に使えるのは小文字の a から z、数字、ハイフンだけで、64 文字までです。
ui-window-sessions-delete-confirm = セッション「{ $name }」を削除します。アプリとウィンドウは変わりません。
ui-window-sessions-entries = { $count } 個のウィンドウ
ui-window-sessions-saved-at = { $entries } · { $date } に保存
ui-window-sessions-report = 前回の復元：{ $name }
ui-window-sessions-outcome-placed = 配置しました
ui-window-sessions-outcome-already-placed = すでに配置済み
ui-window-sessions-outcome-launched = 起動して配置しました
ui-window-sessions-outcome-not-launchable = 起動するアプリが見つかりません
ui-window-sessions-outcome-not-running = 起動していません
ui-window-sessions-outcome-unmanaged = アプリケーションのウィンドウではないため、スキップしました
ui-window-sessions-outcome-timed-out = 時間内に表示されませんでした
ui-window-sessions-outcome-output-missing = モニターがないため、メインモニターに配置しました
ui-window-sessions-outcome-workspace-unsupported = このシステムまたはディスプレイではワークスペースに対応していません
ui-window-sessions-outcome-failed = 配置できませんでした
ui-tray-restore-session = セッションを復元
cli-session-list-empty = 保存されたウィンドウセッションはありません。
error-lease-pending = このライセンスキーは、このコンピューターでオンライン認証が必要です。
error-lease-too-large = シートのリースが長すぎます。
error-lease-malformed = シートのリースの形式が正しくありません。キーをもう一度認証してください。
error-lease-unknown-key-id = シートのリースは、このバージョンが知らない鍵で署名されています。Tessera を更新してください。
error-lease-bad-signature = シートのリースの署名が無効です。キーをもう一度認証してください。
error-lease-unsupported-version = シートのリースは、このバージョンが対応していない形式です。Tessera を更新してください。
error-lease-seat-mismatch = シートのリースは別のコンピューターまたは別のシートのものです。キーをもう一度認証してください。
error-lease-lifetime-too-long = シートのリースの有効期間が許可された長さを超えています。キーをもう一度認証してください。
error-lease-future-issued = シートのリースの発行時刻が未来になっています。システムの時計を確認してください。
error-lease-expired = シートのリースの期限が切れました。Tessera が更新できるよう、インターネットに接続してください。
error-lease-clock-rollback = システムの時計が最後に信頼できた時刻より遅れています。時計を修正してください。時計がすでに正しい場合は、Tessera Pro を使うためにインターネットに接続してください。
error-seat-store-locked = システムの資格情報ストアがロックされています。ロックを解除してもう一度お試しください。
error-seat-issuer-unreachable = 認証サービスに接続できません。インターネット接続を確認して、もう一度お試しください。
error-seat-issuer-uncertain = 認証サービスが時間内に応答しませんでした。もう一度お試しください。同じリクエストが再開されます。
error-seat-issuer-unavailable = 認証サービスを利用できません。しばらくしてからもう一度お試しください。
error-seat-invalid-key = 認証サービスはこのライセンスキーを認識していません。
error-seat-update-required = このバージョンの Tessera はシートを更新できなくなりました。Tessera を更新してください。
error-seat-rate-limited = 認証リクエストが多すぎます。数分後にもう一度お試しください。
error-seat-license-inactive = このライセンスはもう有効ではありません。
error-seat-exists = このコンピューターはすでにこのキーのシートを使用していますが、ローカルの資格情報がありません。シートはリースの終了時に解放されます。その後にもう一度試すか、復旧ページを使ってください。
error-seat-limit-reached = このライセンスの 3 つのシートはすべて使用中です。別のコンピューターで Tessera を認証解除し、そのリースが終了してからもう一度お試しください。最も早い終了は { $time } です。
error-seat-cloned = このシートは別のコンピューターにコピーされたため、停止されました。このコンピューターでキーをもう一度認証してください。
error-seat-inactive = このコンピューターのシートは解放されました。ここで Tessera Pro を使うには、キーをもう一度認証してください。
ui-pro-activation-note = 認証はオンラインで行われ、ライセンスの 3 つのシートのうち 1 つを使います。Tessera は 7 日ごとにシートを更新し、オフラインでも動作します。
ui-pro-license-waiting = 認証サービスの応答を待っています。その間も Tessera はウィンドウを整列します。
ui-pro-lease-until = シートのリースの有効期限: { $time }
ui-pro-deactivate-confirm = このコンピューターのシートを解放
ui-pro-remove-note = キーの削除はオフラインでもできますが、シートは解放されません。別のコンピューターで使えるようにするには、先に認証を解除してください。
cli-license-lease = シートのリースの有効期限: { $time }

ui-mcp-copy-confirmed = コマンドをクリップボードにコピーしました。
ui-mcp-tool-description-get-tiling-state = 現在のレイアウト、メインペインの比率と数、ウィンドウ整理の状態。
ui-mcp-tool-description-list-windows = 管理対象ウィンドウと配置。タイトルは公開しません。
ui-mcp-tool-description-list-workspaces = バックエンドが把握しているワークスペース。
ui-mcp-tool-description-list-outputs = 接続中ディスプレイの ID とジオメトリ。
ui-mcp-tool-description-get-active-window = フォーカス中のウィンドウ。なければ null。
ui-mcp-tool-description-get-capabilities = 実行中のバックエンドが観察・変更できる内容。
ui-mcp-tool-description-get-reconciliation = 観察したウィンドウ位置が要求位置と一致するか。
ui-mcp-tool-description-select-layout = キーでレイアウトを選択。
ui-mcp-tool-description-select-custom-layout = キーでカスタムレイアウトを選択。
ui-mcp-tool-description-cycle-layout = 設定済みレイアウトを次または前へ切り替え。
ui-mcp-tool-description-set-main-ratio = メインペインの比率を設定。
ui-mcp-tool-description-adjust-main-pane = 設定された幅でメインペインを拡大・縮小。
ui-mcp-tool-description-focus-direction = 指定方向の隣接ウィンドウにフォーカス。
ui-mcp-tool-description-swap-direction = 指定方向の隣接ウィンドウと入れ替え。
ui-mcp-tool-description-focus-main = メインペインにフォーカス。
ui-mcp-tool-description-swap-main = フォーカス中のウィンドウをメインペインと入れ替え。
ui-mcp-tool-description-swap-windows = ID を指定して 2 つのウィンドウを入れ替え。別々のディスプレイの配置ウィンドウ 2 つは、ディスプレイも入れ替わります。
ui-mcp-tool-description-move-window-to-output = ウィンドウを別のディスプレイへ移動。
ui-mcp-tool-description-throw-focused-to-workspace = フォーカス中のウィンドウをワークスペースへ移動。
ui-mcp-tool-description-set-tiling = ウィンドウの整理を有効または無効にする。
ui-mcp-tool-description-focus-window = ID を指定してウィンドウにフォーカス。
ui-mcp-tool-description-set-window-floating = ウィンドウのフローティング状態を設定。
ui-mcp-tool-description-set-window-sticky = すべてのワークスペースにウィンドウを表示。
ui-mcp-tool-description-move-window-to-workspace = ウィンドウをワークスペースへ移動。
ui-mcp-tool-description-restore-last-arrangement = エージェントによる直前の変更前の配置に戻す。
ui-mcp-tool-description-assign-scratchpad = フォーカス中のウィンドウをフローティング補助ウィンドウに指定。
ui-mcp-tool-description-toggle-scratchpad = 割り当て済み補助ウィンドウを表示または非表示。
ui-mcp-tool-description-toggle-zoom-focused = フォーカス中の配置ウィンドウを拡大または復元。
ui-mcp-tool-description-focus-previous-window = 直前にフォーカスしていたウィンドウに戻る。
ui-mcp-tool-description-select-previous-workspace = 直前にアクティブだったワークスペースに戻る。
ui-mcp-tool-description-toggle-presentation-mode = プレゼンテーションモードを切替。HUD を消音し、補助ウィンドウを隠してスマート余白を適用。
ui-mcp-tool-description-list-presets = 保存済みレイアウトプリセットを一覧表示。
ui-mcp-tool-description-save-preset = 現在の配置を名前付きプリセットとして保存。
ui-mcp-tool-description-apply-preset = 保存済みプリセットをアクティブなワークスペースに適用。
ui-mcp-tool-description-equalize-splits = ペインと分割の比率を均等な既定値に戻す。
ui-mcp-tool-description-flip-bsp-split = フォーカス中の BSP 分割方向を反転。
ui-mcp-tool-description-set-main-pane-count = メインペインに表示するウィンドウ数を設定。
ui-mcp-tool-description-focus-same-app = 同じアプリの次または前のウィンドウにフォーカス。
ui-mcp-tool-description-save-focused-window-rule = フォーカス中のウィンドウにフローティングまたは配置の規則を保存。
ui-mcp-tool-description-apply-batch = 状態を変更するコマンドを最大 8 件、原子的に適用。
ui-mcp-tool-description-session-rules = フローティングとワークスペースのルール。ウィンドウタイトルのパターンは表示されません。
ui-mcp-tool-description-config-current = 現在有効な設定。
ui-profiles-automatic = プロファイルを自動で選ぶ
ui-sync-folder = 同期フォルダー
ui-sync-now = 今すぐ同期
ui-sync-conflicts = 両方のコンピュータで変更済み
ui-pro-feature-window-sessions = ウィンドウセッション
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
ui-sync-change = フォルダを変更…
ui-sync-start = クラウドサービスがコピーしているフォルダを選ぶと同期が始まります。
ui-sync-saved = 最終保存日 { $date }
ui-sync-update-other = 相手のコンピュータで Tessera を更新してください。それまではデータの交換も消失もありません。
ui-sync-retire = もう使わないコンピュータですか？ { $path } で { $id } から始まるフォルダを削除してください。
ui-sync-newer = 新しいバージョンの Tessera を使用中
ui-sync-received = 最後の変更を { $minutes } 分前に受信
ui-sync-unreachable = Tessera がフォルダを見つけられません。設定は有効なままで、復旧すると変更を同期します。
ui-sync-update-here = このコンピュータで Tessera を更新してください。それまではデータの交換も消失もありません。
ui-sync-wait-update = ほかのコンピュータの更新を待っています
ui-sync-computers = コンピュータ
ui-sync-alone = ほかのコンピュータはまだありません。別のコンピュータの Tessera Pro でも同じフォルダを選んでください。
ui-sync-gap = ウィンドウの間隔
ui-sync-layouts = レイアウトと切り替え順
ui-sync-here = ここ：{ $value }
ui-sync-there = { $label }：{ $value }
ui-sync-shared = すべてのコンピュータに同期
ui-sync-rules = ウィンドウのルール
ui-sync-shortcuts = ショートカット
ui-sync-sessions = ウィンドウセッションとコンテキストプロファイル
ui-sync-local = このコンピュータのみ
ui-sync-monitors = モニターとレイアウト
ui-sync-edges = 画面の端からの距離
ui-sync-style = 環境設定のスタイル
ui-sync-tiling = ウィンドウの整列
ui-sync-paths = フォルダとファイルのパス
ui-sync-permissions = ライセンスキーとエージェントの権限

ui-working-open = 開く
ui-working-set = ショートカットを設定
ui-working-change = 変更
ui-working-remove = 削除
ui-working-choose = 開いているウィンドウを保存…
ui-working-windows = 開いているウィンドウ
ui-working-none = 保存できるウィンドウがありません
ui-working-pick = ウィンドウを選択
ui-working-one = 1 個保存
ui-working-save = { $count } 個保存
ui-working-replace = ウィンドウを置き換え、ショートカットを残します。
ui-working-space = 現在のワークスペースを使用します。
ui-working-refused = システムが拒否しました。



ui-pe-new = 新規プロファイル…
ui-pe-edit = プロファイルを編集
ui-pe-fix = 修正…
ui-pe-up = 上へ
ui-pe-down = 下へ
ui-pe-file = 設定ファイルで確認
ui-pe-empty = まだありません。現在の画面、配置、間隔から始めます。
ui-pe-name = 名前
ui-pe-slug = ファイル内 · { $value }
ui-pe-when = すべての条件を満たすとき
ui-pe-connected = 画面 { $value } 接続中
ui-pe-missing = 画面 { $value } 未接続
ui-pe-monitors = 接続中の画面
ui-pe-net = ネットワーク
ui-pe-network = ネットワーク · { $value }
ui-pe-mac = macOS では Wi-Fi 名が非表示です。このインターフェイスの全回線が対象です。
ui-pe-windows = Windows ではネットワークを取得できません。
ui-pe-offline = 利用可能な回線なし
ui-pe-app = 使用中のアプリ
ui-pe-time = 時間帯
ui-pe-from = 開始 (hh:mm)
ui-pe-to = 終了 (hh:mm)
ui-pe-mon = 月
ui-pe-tue = 火
ui-pe-wed = 水
ui-pe-thu = 木
ui-pe-fri = 金
ui-pe-sat = 土
ui-pe-sun = 日
ui-pe-changes = 変更内容
ui-pe-layout = { $value } の配置
ui-pe-gap = ウィンドウ間隔 (px)
ui-pe-pad = 画面の余白 (px)
ui-pe-kept = ファイルで手動設定済み
ui-pe-unknown = Tessera はこれらの項目を認識できません。保存すると、ファイル内のコメントになります：
ui-pe-preview = ファイルに保存する内容
ui-pe-save = プロファイルを保存
ui-pe-delete = プロファイルを削除
ui-pe-confirm = 「{ $value }」を削除しますか？
ui-pe-warning = 手動設定も削除されます。
ui-pe-failed = 変更はありません。{ $value }
ui-pe-now = 適用中
ui-pe-true = 条件を満たしています
ui-pe-false = 条件未達
ui-pe-manual = 条件に関係なく手動選択中
ui-pe-first = 「{ $value }」が優先
ui-pe-known = 取得済み
ui-pe-pending = 未確認
ui-pe-permission = 権限が必要
ui-pe-service = サービス利用不可
ui-pe-unsupported = このシステムでは利用不可
ui-pe-need-name = 名前を入力してください。
ui-pe-long = 64 文字以内にしてください。
ui-pe-duplicate = この名前は使用中です。
ui-pe-bad-time = 異なる開始・終了時刻を指定してください。
ui-pe-need-day = 曜日を選択してください。
ui-pe-need-when = 条件を選択してください。
ui-pe-need-set = 変更を選択してください。
ui-pe-bad-px = 0～100 px で指定してください。
ui-pe-invalid = 手動設定を確認してください。
