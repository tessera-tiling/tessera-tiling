# Machine-assisted translation; pending native-speaker review.
#
# Simplified Chinese messages for Tessera, translated from `en/tessera.ftl`: every id
# there must exist here.
#
# Ids are lowercase and hyphen-separated by area: error-*, ui-*, hud-*.
# Fluent identifiers cannot contain dots.

# The name of this catalog's language, in that language (its autonym). The
# language selector lists every shipped locale by this name.
language-name = 简体中文
language-direction = ltr

ui-tray-state-on = 窗口整理已开启
ui-tray-state-off = 窗口整理已关闭
ui-tray-organize = 整理窗口
ui-tray-give-permission = 授予权限…
ui-tray-layout = 布局：{ $layout }
ui-tray-layout-in = { $where } 上的布局
ui-tray-profile = 配置文件
ui-tray-profile-automatic = 自动
ui-tray-state-line = { $state } · { $layout }
ui-tray-state-permission = 窗口整理已暂停：缺少辅助功能权限
ui-feedback-open-permissions = 授予权限…
ui-tray-preferences = 首选项…
ui-tray-quit = 退出 Tessera
ui-verbatim = { $value }
ui-tray-help = 帮助
ui-tray-about = 关于与诊断
ui-tray-copy-report = 复制报告
ui-tray-reset-layouts = 从配置恢复布局…
ui-tray-relaunch = 重新启动 Tessera
error-ui-clipboard-failed = 无法将报告复制到剪贴板（{ $reason }）
error-ui-license-open-failed = 无法打开许可证页面（{ $reason }）
error-ui-clipboard-no-display = 无法将报告复制到剪贴板：没有可用的显示器
error-ui-clipboard-not-kept = 无法将报告复制到剪贴板：合成器未保留复制的文本
ui-tray-tooltip = Tessera：{ $state }，布局 { $layout }
ui-tray-tooltip-permission = Tessera：窗口整理已暂停，缺少辅助功能权限
ui-tray-attention-name = { $label }。{ $reason }
error-tray-unsupported = 平台不支持托盘：{ $platform }
error-tray-service-unavailable = 托盘服务不可用：{ $reason }
error-tray-spawn-failed = 启动托盘服务失败：{ $reason }

error-layout-empty-area = 应用边距后区域为空
error-layout-invalid-main-pane-count = 主窗格窗口数必须至少为 1
error-layout-invalid-main-pane-ratio = 主窗格比例必须是 0 到 1 之间的有限值
error-layout-degenerate-geometry = 区域太小，无法容纳所请求的布局
error-layout-floors-exceed-area = 窗口按最小尺寸也无法放入该区域
error-control-stored-no-room = 值已保存，但没有窗口移动：显示器上的窗口放不下


ui-workspace-name = 工作区 { $number }

# --- Configuration diagnostics ---
# The YAML layer reports a message id plus untranslated data, so these
# sentences take no arguments on purpose: the offending key or layout name is
# rendered by the caller, not baked into the translation.

error-config-parse = 配置文件不是有效的 YAML
error-config-unknown-layout = 配置中列出了此版本未提供的布局
error-config-unsupported-key = Tessera 不认识此设置
error-config-missing-file = 在预期位置未找到配置文件
error-config-read-failed = 无法读取配置文件
error-config-save-failed = 无法保存配置文件
error-config-serialize-failed = 无法将配置转换回文件
error-config-save-not-editable = 配置文件无法原地编辑。已保持原样
error-config-saved-unsynced = 配置文件已写入，但无法确认其已持久保存到磁盘。生效的是已写入的配置
error-config-changed-during-save = 配置文件在保存过程中被修改。未写入任何内容
error-config-invalid-regex = 窗口标题正则表达式模式无效
error-config-invalid-workspace-assignment = 某条工作区分配格式错误，未被应用
error-config-invalid-workspace-layout = 某个工作区布局选项超出范围或格式错误，未被应用
error-config-layout-workspace-index = 已存储的工作区布局的键不是工作区编号
error-config-layout-unknown = 已存储的工作区布局指定了此版本未提供的布局 { $layout }
error-config-layout-missing = 已存储的工作区布局条目没有有效的布局
error-config-layout-ratio = 已存储的工作区布局的主窗格比例超出范围：{ $got }
error-config-layout-count = 已存储的工作区布局的主窗格数量小于 1：{ $got }
error-config-layout-shape = 已存储的工作区布局条目必须是布局名称或映射，实际为 { $got }
error-config-layout-outputs-shape = 工作区的各显示器布局必须将显示器名称映射到布局，实际为 { $got }
error-config-layout-splits-shape = 工作区的分割位置必须将显示器名称映射到列表，实际为 { $got }
error-config-layout-splits-range = 分割位置必须是 { $low } 到 { $high } 之间的整数，实际为 { $got }
error-config-layout-flips-shape = 工作区的翻转分割必须将显示器名称映射到由 true 和 false 组成的列表，实际为 { $got }
error-config-legacy-glob-window-title = 窗口标题模式需要使用正则表达式。请手动更新旧版 glob 模式
error-config-unknown-language = 配置中指定了此版本未提供的语言。将跟随系统语言
error-config-unknown-preference-value = 配置给某项设置指定了此版本不认识的值。将使用其默认值
error-config-unknown-layout-shortcut = 请为您的快捷键 { $field } 选择内置布局。
error-config-invalid-shortcut = 快捷键配置无效
error-config-invalid-chord-empty = { $field } 的快捷键含有空的修饰键、按键或修饰键组
error-config-invalid-chord-unknown-group = { $field } 的快捷键使用了未定义的修饰键组 { $group }
error-config-invalid-chord-duplicate-group = { $field } 的快捷键两次使用了修饰键组 { $group }
error-config-invalid-chord-unknown-key = { $field } 的快捷键使用了未定义的按键 { $key }
error-config-invalid-expected-mod-and-key = { $field } 的快捷键需要修饰键组和按键，两者都必须是文本
error-config-invalid-expected-binding-value = { $field } 的快捷键必须是 false，或是包含修饰键组和按键的映射
error-config-invalid-extension-shadows-chord = { $field } 的额外字段不能使用 mod 或 key 这两个名称
error-config-invalid-expected-modifier-list = 修饰键组 { $field } 必须是列表
error-config-invalid-expected-modifier-strings = 修饰键组 { $field } 只能包含文本值
error-config-invalid-default-binding-removed = 快捷键 { $field } 已被删除。请改为停用它
error-config-invalid-unknown-command = { $field } 不是此版本提供的命令
error-config-invalid-duplicate-chord = { $field } 的快捷键已被另一个命令使用
error-config-invalid-expected-sequence = { $field } 必须是列表
error-config-invalid-expected-identity-or-mapping = { $field } 的每个条目必须是标识符或映射
error-config-invalid-expected-window-title-strings = { $field } 中的窗口标题必须是文本
error-config-invalid-expected-window-title-sequence = { $field } 中的窗口标题必须是列表
error-config-invalid-expected-identity = { $field } 的每个条目需要 id 或非空的标识信息
error-config-invalid-unrecognized-identity-keys = { $field } 的某个条目使用了未知的标识键（{ $found }）。可用的键：{ $accepted }
error-config-invalid-unmatched-extension-template = { $field } 中的某条规则带有额外字段，会丢失。请先明确删除它
error-config-invalid-preference-type = 设置项 { $field } 的值类型不正确
error-config-invalid-preferences-unreadable = 无法读取 { $field } 设置：{ $detail }
error-config-invalid-percentage-out-of-range = 设置项 { $field } 必须是 { $min } 到 { $max } 之间的百分比
error-config-invalid-null-value = 设置项 { $field } 不能为 null
error-config-invalid-resize-step-refused = 设置项 { $field } 不接受调整步长
error-config-invalid-layouts-refused = 设置项 { $field } 不接受布局
# --- Application startup and runtime diagnostics ---

error-app-config-path = 无法确定配置文件路径
error-app-config-migration = 无法将配置移动到新文件夹
error-app-config-load = 无法加载配置文件
error-app-config-save = 无法保存配置文件
error-app-config-save-open = 无法保存。更改现已生效，Tessera 会再次尝试。在此之前重新加载配置会丢失该更改。
log-info-app-config-defaults = 未找到配置文件。使用内置默认值
log-info-app-config-migrated = 配置已从 { $from } 移动到 { $to }
log-info-app-config-linked = 配置已从 { $from } 链接到 { $to }
log-warning-app-config-duplicate = 在 { $former } 和 { $current } 中都找到了配置：保留 { $current } 中的配置
log-warning-app-language-override = 不支持所请求的语言。使用英语
error-app-backend = 无法初始化窗口管理后端
error-app-backend-runtime = 窗口管理后端无法完成该操作
error-app-backend-unsupported = 窗口管理后端不支持此操作
error-app-output-without-window = 该显示器上没有可聚焦的窗口
error-app-backend-unsupported-picker = 窗口选择器
# The operation the backend could not serve. The sentences below take no
# arguments on purpose: the operation is named by the caller, in the detail.
error-app-backend-capability-unavailable = 此操作所需的能力在本次会话中不可用
error-app-backend-missing-operation = 窗口管理后端未提供窗口整理所需的操作
error-app-tiling-needs-permission = 窗口整理需要辅助功能权限，但该权限尚未授予。
error-app-kwin-service-name-taken = 另一个进程已在会话总线上拥有 app.tesseratiling.Tessera.KWin，KWin 脚本会与它而不是 Tessera 通信。请停止该进程并重新启动 Tessera
# Probe refusals: the technical values are arguments; the sentences are fixed.
error-app-unavailable-x11-connection = 无法连接到 X11 显示器
error-app-unavailable-x11-screen = X11 设置中没有列出任何屏幕
error-app-unavailable-ewmh-atoms = 无法读取 EWMH 原子属性
error-app-unavailable-wm-check-absent = 没有运行支持 EWMH 的窗口管理器
error-app-unavailable-wrong-wm = 窗口管理器是 { $found }，而不是 { $expected }
error-app-unavailable-wm-query-failed = 无法读取窗口管理器名称：{ $detail }
error-app-unavailable-gnome-extension = 缺少与 GNOME 的集成。请用 `tessera gnome-extension install` 安装，然后注销并重新登录
error-app-unavailable-gnome-extension-incompatible = GNOME Shell 的 Wayland 集成扩展不兼容：{ $detail }
error-app-unavailable-gnome-extension-unverified = GNOME Shell 的 Wayland 集成扩展未通过验证：{ $detail }
error-app-gnome-extension-drifted = 已安装的 GNOME Shell 扩展与 Tessera 随附的副本不同：{ $detail }
error-app-gnome-extension-missing = 未找到已安装的 GNOME Shell 扩展，因此无法与随附副本比较：{ $detail }
error-app-gnome-extension-unreadable = 无法读取已安装的 GNOME Shell 扩展：{ $detail }
error-app-unavailable-gnome-extension-refused-peer = GNOME Shell 的 Wayland 集成扩展拒绝将此进程作为控制器：{ $detail }
error-app-unavailable-kwin-script = 缺少与 KDE Plasma 的集成。请用 `tessera kwin-script install` 安装
error-app-unavailable-kwin-script-incompatible = KWin 的 Wayland 集成脚本不兼容：{ $detail }
error-app-unavailable-kwin-peer-unverified = 无法确认 KWin 集成的调用方为 KWin：{ $detail }
error-app-unavailable-missing-operation = 会话缺少窗口整理所需的 { $operation } 操作
error-app-unavailable-inspection-failed = 无法打开检查会话：{ $detail }
error-app-unavailable-win32-client = Win32 客户端无法启动：{ $detail }
error-app-degraded-physical-outputs = 仅可使用物理显示器。无法使用逻辑显示器分组。
error-app-degraded-shortcut-inventory = 缺少 xfconf-query：无法读取已被占用的 XFCE 快捷键
error-app-degraded-accessibility-permission = 未授予 macOS 辅助功能权限：无法移动窗口或调整其大小
error-app-degraded-drag-drop-polled = 此显示器上窗口拖动跟踪效率较低
error-app-degraded-kwin-script-drifted = 已安装的 KWin 脚本来自另一版本的 Tessera：窗口平铺可正常使用，更新脚本可获得缺少的功能，例如显示器换接口后窗口仍会回到该显示器
error-app-degraded-gnome-extension-drifted = 已安装的 GNOME Shell 扩展来自另一版本的 Tessera：窗口平铺可正常使用，更新扩展并重新登录可获得缺少的功能，例如显示器换接口后窗口仍会回到该显示器
# The reason an operation the backend cannot perform is unsupported.
error-app-unsupported-not-implemented = 此适配器未实现 { $operation }
error-app-unsupported-inspection-read-only = 只读检查会话不支持获取快照
error-app-unsupported-output-not-connected = 显示器 { $output } 未连接
error-app-unsupported-undocumented-com = 这只能通过未公开的 COM 接口访问，而 Tessera 不使用这些接口
error-app-unsupported-permission-required = 需要尚未授予的权限
error-app-unsupported-no-public-workspace-api = 该平台没有面向工作区的公开 API，而 Tessera 不使用私有 API
error-app-unsupported-no-public-maximize-api = 该平台没有用于最大化窗口的公开 API
error-app-unsupported-attribute-not-settable = 无法在此窗口上设置 { $attribute }
error-app-unsupported-attribute-unsupported = 此窗口不支持 { $attribute }
error-app-unsupported-platform-call = 不支持 { $call }（代码 { $code }）
error-app-unsupported-not-applied = 操作未被应用（{ $reason }）
error-app-operation-permission-required = 请求被拒绝：需要权限
ui-autostart-approval-title = 需要在登录项中允许
error-app-autostart-requires-approval = 请在系统设置 › 登录项中允许 Tessera。
error-app-operation-request-failed = 无法送达请求
error-app-autostart-failed = 无法更改登录时启动
error-app-operation-confirmation-timeout = 请求在截止时间前未得到确认
error-app-operation-incomplete-observation = 请求仅被部分应用
error-app-operation-superseded = 请求已被更新的请求取代
error-app-operation-external-change = 请求被另一项更改覆盖
error-app-operation-decorations-refused = 无法更改此窗口的标题栏和边框
error-app-operation-window-fullscreen = 全屏窗口无法移动或调整大小
error-app-operation-window-fixed = 该窗口为固定大小，无法移动或调整大小
error-app-operation-extension-disabled = 请求待处理期间，窗口管理器集成已被停用
error-app-operation-stale-epoch = 该请求属于窗口管理器集成的先前连接
error-app-operation-window-not-found = 该窗口已不存在
error-app-operation-workspace-not-found = 该工作区不存在
error-app-lifecycle = 无法完成应用程序生命周期
error-app-decorations-restore = 无法还原某个窗口的标题栏和边框
error-app-windows-not-back = 部分窗口尚未回到原来的位置。响应较慢的应用的窗口可能稍后才会到位
error-app-logging-init = 无法启动日志输出
error-app-command = 无法完成所请求的窗口整理命令
error-command-unavailable = 此 Tessera 版本不包含此命令
error-app-application-id = 应用程序的应用程序 ID 不符合预期
error-app-already-running = Tessera 已在此会话中运行
error-app-service-not-running = Tessera 未在此会话中运行，因此没有可重新加载的内容
error-app-not-running = Tessera 未在此会话中运行。请启动后重试
error-app-starting = Tessera 仍在启动，暂时无法执行该命令。请几秒后重试
error-app-awaiting-desktop = Tessera 尚未连接到桌面，因此无法排列窗口。它会自动连接；崩溃后可能需要半分钟。如果仍未连接，请运行 `tessera --debug-info` 查看原因
ui-app-reopen-forwarded = Tessera 已在运行，正在现有实例中打开首选项
error-app-usage = 命令行参数无效
error-app-platform-unsupported = 此平台不支持所请求的功能
error-app-tray = 无法显示托盘图标
error-app-platform-unsupported-backend = 此桌面会话没有窗口管理后端
error-app-platform-unsupported-ui = 此平台没有用户界面提供方
error-app-gui-exe-gui-only = 此可执行文件仅用于启动 Tessera，帮助和其他命令请使用 tessera 命令
error-app-command-unknown-output = 所请求的窗口整理命令指定了未知的显示器
error-app-command-no-window = 没有可操作的活动窗口
error-app-command-no-tiled-window = 活动显示器上没有已整理的窗口
error-app-command-no-output = 没有与请求匹配的已连接显示器
error-app-command-monitor-without-workspaces = 此显示器在每个工作区都显示相同的窗口，因此该窗口留在此处
error-app-command-unsupported = 此平台不支持该命令
error-app-command-invalid-value = 命令收到了 Tessera 无法使用的值
error-app-command-geometry-refused = 布局无法将窗口放入可用区域
error-app-relaunch-current-exe = 无法读取正在运行的可执行文件的路径
error-app-relaunch-exec = Tessera 无法重新启动自身
error-app-not-debug-mode = 此命令不是诊断模式
error-service-unit-status = systemd 报告了意外的服务状态
error-service-timeout = 服务管理器未在限定时间内响应
cli-debug-info-config-missing = 缺失
cli-debug-info-config-loaded = 已加载，{ $diagnostics ->
        *[other] { $diagnostics } 条诊断
    }
cli-debug-info-config-invalid = 无效：{ $error }
cli-debug-info-ui-provider-none = 无（{ $error }）
cli-debug-info-ui-override-unused = 未使用 { $forced }
cli-debug-info-monitor-primary = （主）
cli-debug-info-desktops = { $count }（当前 { $current }）
cli-debug-info-desktops-unavailable = 不可用（此系统没有桌面 API）
cli-debug-info-hidden-controls-none = 无
cli-debug-info-not-implemented = 此适配器未实现
cli-debug-info-stage-manager = 台前调度已开启：其他台前调度分组中隐藏的窗口可能不会被整理。
cli-debug-info-ui-provider = 用户界面使用 { $provider } 提供方
cli-debug-info-ui-provider-fallback = { $forced ->
        [none] 用户界面已回退到 { $provider } 提供方
       *[other] 无法使用 { $forced }。用户界面已回退到 { $provider } 提供方
    }{ $reasons ->
        [none] {""}
       *[other] {": "}{ $reasons }
    }
cli-help =
    用法：tessera [OPTIONS] [COMMAND]

    选项：
      -h, --help       显示此帮助信息
      --version        显示版本
      --preferences    打开首选项
      --autostart     在后台运行
      --debug-info    显示诊断信息
      --log, -v       启用详细日志

    命令：
      debug windows|apps
      service install|uninstall|status|start|stop|enable|disable|reload|restart
      gnome-extension install|remove [--yes]
      gnome-extension status
      kwin-script install|remove [--yes]
      kwin-script status
      layout suggest [--output <key>] [--apply]
      config doctor|diff
      do <action>
error-app-gtk = 应用程序无法成功启动
error-service-command = 无法完成服务命令
error-service-entry-exec = 自动启动条目没有可用的 Exec 行
error-service-not-installed = 未安装 Tessera 的 LaunchAgent。请先运行 `tessera service install`
cli-mcp-disabled = MCP 服务器已关闭。请在配置中设置 mcp-enabled: true
cli-mcp-daemon-not-running = Tessera 守护进程未运行，或其 MCP 监听器未能启动，因此无法建立连接
cli-mcp-daemon-closed = Tessera 守护进程未响应就关闭了连接。可能已达到 MCP 代理的数量上限
cli-mcp-daemon-untrusted = Tessera 的 MCP 套接字不可信：其文件夹或套接字不是当前用户私有的（所有者或权限），或由其他用户的进程应答。未转发任何内容
error-service-exit-status = 服务命令以错误状态码退出
error-service-terminated = 服务命令在完成前被终止
cli-service-status = Tessera LaunchAgent：{ $plist ->
        [installed] 已安装
       *[missing] 未安装
    }。{ $state ->
        [running] 已载入 launchd 并正在运行（PID { $pid }）
        [loaded] 已载入 launchd，已停止
       *[unloaded] 未载入 launchd，已停止
    }
cli-service-status-systemd = Tessera 用户服务：{ $unit ->
        [installed] 已安装
       *[missing] 未安装
    }。{ $enabled ->
        [enabled] 已启用
       *[disabled] 未启用
    }。{ $state ->
        [running] 正在运行
        [failed] 已失败
        [starting] 正在启动
        [stopping] 正在停止
       *[stopped] 已停止
    }
error-app-preferences-change = 无法应用首选项更改
error-app-preferences-partial = 首选项已部分应用。运行时配置或已保存的配置可能已更改
error-app-preferences-config = 无法将首选项应用到配置

# --- GTK interface: preferences window, application actions, HUD ---

ui-preferences-title = Tessera 首选项
ui-section-layout = 布局
ui-section-scope = 窗口整理范围
ui-section-arrangement = 排列方式
ui-section-shortcuts = 键盘快捷键
ui-section-actions = 操作
ui-label-layout = 默认布局
ui-label-scope = 范围
ui-label-output = 显示器
ui-label-independent-per-output = 每个显示器独立布局
ui-label-padding = 与屏幕边缘的距离
ui-label-padding-slider = 与屏幕边缘的距离（滑块）
ui-tooltip-padding = 四边使用相同数值。
ui-disabled-padding-uneven = 四边的值不同。请通过“{ ui-label-padding-sides }”逐边修改。
ui-label-padding-sides = 分别调整每一边
ui-tooltip-padding-sides = 用于只在一边为栏或面板留出空间。
ui-label-padding-each-side = 每一边的距离
ui-label-padding-top = 上
ui-label-padding-right = 右
ui-label-padding-bottom = 下
ui-label-padding-left = 左
ui-label-hud-duration = 显示时长
ui-label-hud-duration-slider = 显示时长（滑块）
ui-tooltip-hud-duration = 600 到 5000 毫秒。
ui-label-main-pane-count = 主窗格窗口数
ui-label-main-pane-ratio = 主窗格比例
ui-section-main-pane = 主窗格
ui-label-small-window-threshold = 宽度和高度小于
ui-tooltip-small-window-threshold = 宽度和高度都必须小于该值。
ui-disabled-small-window-threshold = 打开“{ ui-label-float-small-windows }”后，才能设置此限值。
ui-limit-minimum = 最小值为 { $value }。
ui-limit-maximum = 最大值为 { $value }。
ui-unit-pixels = px
ui-unit-points = pt
ui-unit-windows = 窗口
ui-unit-milliseconds = 毫秒
ui-unit-percent = %
ui-caption-with-unit = { $label }（{ $unit }）
ui-help-number-commit = 按回车键或离开输入框后生效。
ui-button-close = 关闭
ui-window-minimize = 最小化
ui-window-maximize = 最大化
ui-label-rule-app = 应用程序
ui-action-scope-all-outputs = 所有显示器
ui-action-scope-output = 单个显示器
ui-action-scope-output-named = 显示器 { $name }
ui-monitor-fallback-name = 显示器 { $number }
ui-action-arrangement-shared = 各显示器共享布局
ui-action-arrangement-independent = 每个显示器独立布局
error-ui-margin-invalid = 边距只接受 0 到 4294967295 之间的整数。
error-ui-padding-invalid = 与屏幕边缘的距离只接受 0 到 4294967295 的整数。
error-ui-main-pane-count-invalid = 主窗格只接受 1 到 32 个窗口。
error-ui-main-pane-ratio-invalid = 主窗格比例只接受 { $min } 到 { $max } 之间的整数。
error-ui-small-window-threshold-invalid = 小窗口阈值只接受 { $min } 到 { $max } 之间的整数。
error-ui-shortcut-accelerator-invalid = 快捷键需要一个修饰键和一个按键，例如 <Alt>space。
error-ui-window-rule-invalid = 窗口规则是以逗号分隔的非空模式。
error-ui-accent-color-invalid = 颜色由 # 和六位十六进制数字组成，例如 #336699。

ui-layout-tall = 主区在左
ui-layout-tall-right = 主区在右
ui-layout-wide = 主区在上
ui-layout-two-pane = 双窗格
ui-layout-two-pane-right = 双窗格（右）
ui-layout-three-column-left = 三列居左
ui-layout-middle-wide = 主区居中
ui-layout-three-column-right = 三列居右
ui-layout-four-column-left = 四列居左
ui-layout-four-column-right = 四列居右
ui-layout-maximized = 最大化
ui-layout-column = 列
ui-layout-row = 行
ui-layout-floating = 浮动
ui-layout-widescreen-tall = 宽屏主区在左
ui-layout-widescreen-tall-right = 宽屏主区在右
ui-layout-bsp = 二叉划分
ui-layout-grid = 网格
ui-layout-centered = 居中
ui-layout-adaptive-columns = 自适应列

hud-layout-changed = 布局：{ $name }
hud-layout-changed-in = 布局：{ $name }（{ $detail }）
hud-card-detail = { $place } · { $windows }
hud-card-detail-layout = 布局
hud-scope-changed = 范围：{ $name }
hud-arrangement-changed = 排列方式：{ $name }
hud-geometry-adjusted = 窗口管理器已将 { $requested } 调整为 { $effective }
hud-geometry-rejected = 窗口管理器拒绝了 { $layout } 的几何信息
hud-window-count = { $count } 个窗口
hud-window-not-placed = 无法放置 { $app }
hud-mcp-agent-changed = 已连接的 AI 代理：{ $count }

hud-window-title = Tessera HUD
ui-no-output = 未检测到显示器

# --- 6-Tab Preferences Window (Parity) ---

# Preferences tabs
ui-tab-application = 应用程序
ui-header-desc-application = Tessera 的呈现方式：语言、启动、图标和通知。
ui-tab-session = 工作区和窗口
ui-header-desc-session = Tessera 当前正在整理的内容。可在此更改工作区的布局或直接移动窗口。
ui-header-desc-session-monitors = Tessera 在各显示器上整理的内容。可在此更换布局或直接移动窗口。
ui-tab-layouts = 布局
ui-tab-shortcuts = 快捷键
ui-tab-mouse = 鼠标

# General preferences pane
ui-label-window-margins = 在窗口之间使用边距
ui-tooltip-window-margins = 关闭不会清除所选大小。
ui-label-window-margin-size = 边距大小
ui-label-window-margin-size-slider = 边距大小（滑块）
ui-tooltip-window-margin-size = 窗口之间的边距大小。
ui-label-smart-window-margins = 仅有一个窗口时移除边距
ui-tooltip-smart-window-margins = 只有一个窗口时使用全部空间。
ui-disabled-smart-window-margins = 打开“{ ui-label-window-margins }”后，才能使用此选项。
ui-label-window-minimum-width = 最小宽度
ui-tooltip-window-minimum-width = 已整理窗口的尺寸下限。 要让小窗口浮动，请参阅 { ui-tab-rules } → { ui-label-float-small-windows }。
ui-label-window-minimum-height = 最小高度
ui-tooltip-window-minimum-height = 已整理窗口的尺寸下限。
ui-label-window-max-count = 最大窗口数
ui-tooltip-window-max-count = 同时整理的最大窗口数。
ui-label-new-windows-to-main = 在主窗格中打开新窗口
ui-tooltip-new-windows-to-main = 新窗口会进入布局的主窗格。
ui-section-return-monitors = 显示器
ui-label-return-monitor = 重新连接显示器时还原窗口
ui-return-monitor-workspace = 每个打开的窗口都会回到原来的显示器、工作区和位置。
ui-return-monitor-place = 每个打开的窗口都会回到原来的显示器和位置。
ui-label-follow-space-thrown-windows = 随窗口切换到目标工作区
ui-tooltip-follow-space-thrown-windows = 关闭时，您留在原处，窗口自行移动。
ui-tooltip-independent-per-output = 关闭时，所有显示器使用同一布局。
ui-tooltip-independent-per-output-on = 开启时，每个显示器使用各自的布局。
ui-label-disable-padding-on-builtin-display = 在内置显示器上移除边框
ui-tooltip-disable-padding-on-builtin-display = 在外接显示器上保留间距。
ui-label-restore-layouts-on-launch = 启动时恢复布局
ui-tooltip-restore-layouts-on-launch = 恢复上次会话的整理状态。
ui-label-show-tray-icon = 在托盘中显示图标
ui-label-autostart = 登录时启动
ui-tooltip-show-tray-icon = 没有图标时，请从应用程序菜单打开 Tessera。
ui-label-show-menubar-icon = 在菜单栏中显示图标
ui-tooltip-show-menubar-icon = 没有图标时，请从 Finder 或 Spotlight 打开 Tessera。
ui-tooltip-autostart = 登录桌面时自动打开 Tessera。
ui-label-ignore-menu-bar = 使用面板预留的区域
ui-label-ignore-menu-bar-gnome = 使用 GNOME 面板预留的区域
ui-label-ignore-menu-bar-plasma = 使用 Plasma 面板预留的区域
ui-label-ignore-menu-bar-xfce = 使用 XFCE 面板预留的区域
ui-label-ignore-menu-bar-windows = 使用 Windows 面板预留的区域
ui-tooltip-ignore-menu-bar = 窗口可能位于系统面板和栏下方。
ui-tooltip-ignore-menu-bar-macos = 可将窗口放置在菜单栏和 Dock 之下。
ui-label-enables-layout-hud = 切换布局时
ui-tooltip-enables-layout-hud = 显示所选布局的名称和示意图。
ui-label-enables-layout-hud-on-space-change = 切换工作区时
ui-tooltip-enables-layout-hud-on-space-change = 显示当前工作区的名称。
ui-label-enables-window-count-hud = 包含窗口数量
ui-tooltip-enables-window-count-hud = 在通知中加入窗口数量。
ui-label-notification-style = 通知显示位置
ui-notification-style-system-help = 通知会保留在通知中心。
ui-notification-style-system = 系统通知
ui-notification-style-system-macos = macOS 通知
ui-notification-style-system-windows = Windows 通知
ui-notification-style-system-gnome = GNOME 通知
ui-notification-style-system-plasma = Plasma 通知
ui-notification-style-system-xfce = XFCE 通知
ui-notification-style-overlay-help = 显示在显示器中央的简短卡片，带有布局示意图。
ui-notification-style-hud = 屏显提示（HUD）
ui-label-language = 语言
ui-tooltip-language = “自动”将跟随系统语言。
ui-language-auto = 自动（跟随系统）
ui-label-theme = 主题
ui-description-theme = 跟随系统与系统外观保持一致。
ui-choice-theme-auto = 跟随系统
ui-choice-theme-light = 浅色
ui-choice-theme-dark = 深色
ui-label-accent-follow = 跟随系统颜色
ui-description-accent-follow = 使用操作系统的强调色。关闭后可选择颜色。
ui-label-accent-color = 强调色
ui-description-accent-color-locked = 关闭“跟随系统颜色”后可选择颜色。
ui-description-accent-color = 强调和预览所使用的颜色。
ui-label-window-decorations = 标题栏和边框
ui-window-decorations-keep = 在所有窗口上保留
ui-window-decorations-hide-tiled = 在已整理的窗口上隐藏
ui-window-decorations-hide-tiled-help = 已整理的窗口可占满整个区域。浮动窗口保留各自的装饰。
ui-unavailable-workspace-move = 此系统无法将窗口移到另一个工作区，因此不可用。
ui-workspace-assignments-unsupported = 窗口系统不允许 Tessera 将窗口发送到工作区，因此不提供工作区分配。
ui-decorations-refused-client-side = { $count ->
    *[other] { $count } 个已整理的窗口保留了标题栏：由窗口自行绘制标题栏。
}
ui-decorations-refused-fullscreen = { $count ->
    *[other] { $count } 个已整理的窗口在全屏时保留了窗口装饰，之后会将其隐藏。
}
ui-decorations-refused-shaped = { $count ->
    *[other] { $count } 个已整理的窗口保留了窗口装饰：它们是异形窗口，窗口管理器从不更改此类窗口的装饰。
}
ui-decorations-refused-window-type = { $count ->
    *[other] { $count } 个已整理的窗口属于窗口管理器从不添加装饰的类型（桌面、面板或启动画面）。
}

# Layouts preferences pane
ui-label-add-layout = 添加布局
ui-button-add-layout = 添加布局…
ui-layouts-added = 已将 { $name } 添加到循环末尾。
ui-label-remove-layout = 将 { $name } 移出循环
ui-label-move-layout = 移动 { $name }
ui-layouts-move = 移动…
ui-layouts-move-start = 移到开头
ui-layouts-move-earlier = 前移
ui-layouts-move-later = 后移
ui-layouts-move-end = 移到末尾
ui-label-open-custom-layouts-folder = 布局文件夹
ui-layouts-custom-error-title = 自定义布局出错
ui-button-open-custom-layouts-folder = 打开文件夹
ui-button-relaunch-now = 立即重启
ui-label-test-notification = 测试通知
ui-help-test-notification = 立即在所选位置显示示例通知。
ui-button-test-notification = 测试通知
ui-test-notification-message = Tessera 的通知会像这样显示。
ui-label-window-resize-interval = 窗口调整步长
ui-tooltip-window-resize-interval = 每个快捷键放大或缩小主窗格的幅度。
error-ui-window-resize-interval = 请输入 1 到 100 之间的百分比。

# Floating preferences pane
ui-label-floating-is-blacklist = 没有规则的窗口
ui-label-float-small-windows = 浮动小窗口
ui-tooltip-float-small-windows = 适用于任何应用程序。宽度和高度都必须小于该值。 排列的最小值位于 { ui-tab-layouts } → { ui-label-window-minimum-width }。

# Mouse preferences pane
ui-label-mouse-follows-focus = 将指针移到被激活的窗口
ui-tooltip-mouse-follows-focus = 用键盘切换窗口时，指针会移到该窗口中央。
ui-label-focus-follows-mouse = 激活指针下方的窗口
ui-tooltip-focus-follows-mouse = 将指针悬停在窗口上即可切换键盘输入焦点。
ui-label-mouse-swaps-windows = 拖动窗口时交换位置
ui-tooltip-mouse-swaps-windows = 放到另一个窗口上会交换两者的位置。
ui-label-mouse-resizes-windows = 拖动边框时调整分割
ui-button-open-shortcuts = 打开快捷键
ui-tooltip-mouse-resizes-windows = 窗口之间的分隔线会随拖动移动。
ui-diagram-mouse-follows-focus = 指针跳到被激活窗口的中心。
ui-diagram-focus-follows-mouse = 指针下的窗口无需点击即成为活动窗口。
ui-diagram-mouse-swaps-windows = 两个窗口互换位置。
ui-diagram-mouse-resizes-windows = 两个窗口之间的分隔线随之移动。

# Debug preferences pane
ui-label-show-debug-info = 显示调试信息
ui-tooltip-show-debug-info = 在日志中记录更多技术细节。
ui-button-copy-debug-info = 复制报告
ui-tooltip-copy-debug-info = 将系统、显示器和布局的诊断数据复制到剪贴板
ui-preferences-unconnected = 这些设置尚未连接到本次会话，更改无法保存。
error-ui-preference-number = 请输入 0 到 4294967295 之间的整数。
error-ui-adwaita-init-failed = libadwaita 初始化失败：{ $reason }
error-notification-unsupported-platform = 此平台不支持系统通知
error-notification-hud-unavailable = HUD 通知覆盖层不可用
error-notification-delivery-failed = 发送通知失败（{ $reason }）
error-notification-server-silent = 通知服务器未响应上一次发送
ui-hint-screen-padding-asymmetric = 屏幕边距在各边不一致，因此按配置原样显示，无法在此编辑。请编辑配置文件来更改。
ui-label-floating-applications = 应用程序类模式
error-ui-rule-empty = 请输入非空模式并选择一个应用程序，然后再添加标题。
ui-debug-no-snapshot = 本次会话未提供诊断快照。
ui-feedback-retry = 再试一次
ui-feedback-retry-saved = 已保存。
ui-change-no-answer = 会话未及时响应，更改未生效。
ui-toast-tiling-on = 窗口整理已开启。
ui-toast-tiling-off = 窗口整理已关闭。
ui-feedback-retry-failed = 仍未保存。
ui-feedback-not-saved = 无法保存
ui-feedback-not-saved-detail-hint = 您的更改仍显示在屏幕上，但尚未保存。原因见“关于与诊断”。
ui-feedback-not-saved-toast = 无法保存。更改现已生效，但尚未写入。
ui-feedback-rule-not-saved-toast = 无法保存。规则保持原样。
ui-preference-draft-not-saved = 尚未保存或确认。此控件当前显示的是未提交的草稿值。
ui-preference-pending = { $control }：{ ui-preference-draft-not-saved } { $reason }
ui-shortcuts-hint = 使用 GTK 组合键，例如 <Control><Alt>Return。清空字段可禁用该命令。
ui-shortcut-disabled = 已禁用
ui-key-ctrl = Ctrl
ui-key-alt = Alt
ui-key-shift = 上档
ui-key-super = Super
ui-key-win = Win
ui-key-space = 空格
ui-key-return = 回车
ui-key-escape = Esc
ui-key-tab = Tab
ui-key-backspace = 退格
ui-key-delete = 删除
ui-key-insert = 插入
ui-key-home = 起始
ui-key-end = 结束
ui-key-page-up = 上页
ui-key-page-down = 下页
ui-shortcut-change = 更改
ui-shortcut-disable = 停用
ui-shortcut-dialog-restore = 恢复默认
ui-shortcuts-filter = 搜索快捷键
ui-shortcuts-filter-placeholder = 例如：布局或空格
ui-shortcuts-group-layouts = 布局
ui-shortcuts-group-windows = 窗口
ui-shortcuts-group-monitors = 显示器
ui-shortcuts-group-areas = 工作区
ui-shortcuts-group-session = 会话
ui-shortcuts-group-conflicts = 冲突
ui-shortcuts-not-registered-title = 快捷键未注册
ui-shortcuts-not-registered = 快捷键尚未向桌面注册，因此无法检查冲突，这些组合键可能无法使用。
ui-shortcuts-integration-disconnected = 与窗口管理器的集成已断开。您的更改已保存，重新连接后将再次注册快捷键。
ui-shortcuts-filter-all = 全部
ui-shortcuts-filter-primary = 主要
ui-shortcuts-filter-conflicts = 冲突（{ $count }）
ui-shortcuts-more = 更多…
ui-shortcuts-bases-title = 基础组合
ui-shortcuts-bases-summary = 快捷键共用的修饰键
ui-shortcuts-bases-hint = 每个快捷键由一个基础组合加一个按键构成。更改基础组合会同时更改所有使用它的快捷键。
ui-shortcuts-base = 基础组合 { $number }
ui-shortcuts-base-uses = { $count ->
       *[other] 被 { $count } 个快捷键使用。
    }
ui-shortcuts-base-unset = 尚未设置。勾选按键即可创建。
error-ui-modifier-group-empty = 基础组合 { $number } 至少需要一个按键。
error-ui-modifier-group-in-use = 基础组合 { $number } 仍被快捷键使用：{ $count } 个。
error-ui-modifier-group-shift-only = 基础组合需要包含 Ctrl、Alt 或 Super。
ui-shortcuts-empty-title = 未找到快捷键
ui-shortcuts-empty-hint = 试试其他名称或按键。
ui-shortcuts-bases-note = 快捷键共用的修饰键
ui-shortcut-change-for = 更改“{ $action }”的快捷键
ui-shortcut-disable-for = 停用“{ $action }”的快捷键
ui-shortcut-restore-default-for = 恢复“{ $action }”的默认快捷键
ui-shortcut-default-again = 已改回默认快捷键，因为另一个操作正在使用这些按键：{ $names }
ui-shortcut-announce-set = “{ $action }”的快捷键：{ $combination }
ui-shortcut-announce-disabled = “{ $action }”的快捷键已停用
ui-shortcut-collision-occupied = 已被 { $owner } 使用。
ui-shortcut-collision-occupied-unknown = 已被其他应用程序使用。
ui-shortcut-collision-duplicate = 另一个 Tessera 操作使用了相同的组合。
ui-shortcut-holder-other-app = 其他应用程序
ui-shortcut-holder-tessera = 另一个 Tessera 操作
ui-shortcut-collision-grabbed = 其他应用程序已占用此组合，因此无法使用。
ui-shortcut-collision-system = macOS 已将此组合保留给系统快捷键，因此无法使用。
ui-shortcut-collision-unmapped = 系统无法识别此按键，因此该快捷键无法使用。
ui-shortcut-collision-absent = 当前键盘布局中没有此按键，因此该快捷键无法使用。
ui-shortcut-collision-unmodified = 此按键会输入文本，因此 GNOME 不允许在没有 Ctrl、Alt 或 Super 的情况下将其用作全局快捷键。该条目仍保留在配置中。
error-ui-shortcut-in-use = 此组合已被 { $owner } 使用。
error-ui-page-control-untitled = 无法重新生成页面：控件 { $control } 没有标题。
ui-command-cycle-layout = 切换到下一个布局
ui-command-cycle-layout-backward = 切换到上一个布局
ui-command-shrink-main = 缩小主窗格
ui-command-expand-main = 扩大主窗格
ui-command-increase-main = 主窗格中增加窗口
ui-command-decrease-main = 主窗格中减少窗口
ui-command-increase-window-max-count = 增大最大窗口数
ui-command-decrease-window-max-count = 减小最大窗口数
ui-command-custom = 自定义布局命令 { $number }
ui-command-focus-ccw = 聚焦上一个窗口
ui-command-focus-cw = 聚焦下一个窗口
ui-command-focus-main = 聚焦主窗口
ui-command-focus-screen-ccw = 聚焦上一个显示器
ui-command-focus-screen-cw = 聚焦下一个显示器
ui-command-swap-screen-ccw = 将窗口移到上一个显示器
ui-command-swap-screen-cw = 将窗口移到下一个显示器
ui-command-swap-ccw = 与上一个窗口交换
ui-command-swap-cw = 与下一个窗口交换
ui-command-swap-main = 与主窗口交换
ui-command-reevaluate-windows = 立即重新整理窗口
ui-command-throw-space-left = 将窗口移动到左侧工作区
ui-command-throw-space-right = 将窗口移动到右侧工作区
ui-command-throw-space = 将窗口移动到工作区 { $number }
ui-command-focus-screen = 聚焦显示器 { $number }
ui-command-throw-screen = 将窗口移到显示器 { $number }
ui-command-toggle-float = 浮动或整理窗口
ui-command-toggle-sticky = 切换焦点窗口的固定状态
ui-command-display-current-layout = 显示当前布局
ui-command-toggle-focus-follows-mouse = 切换“激活指针下方的窗口”
ui-command-toggle-tiling = 切换窗口整理
ui-command-enable-tiling = 启用窗口整理
ui-command-disable-tiling = 禁用窗口整理
ui-command-select-layout = 选择{ $layout }布局
ui-command-select-tall-layout = 使用主区在左
ui-command-select-wide-layout = 使用主区在上
ui-command-select-maximized-layout = 使用最大化
ui-command-select-column-layout = 使用列
ui-command-relaunch = 重新启动 Tessera

# --- Preferences redesign: lateral navigation, search, and section states ---

# Navigation shell
ui-nav-brand = Tessera
ui-nav-label-general = 通用
ui-nav-label-organization = 整理
ui-nav-label-input = 输入
ui-nav-search-placeholder = 搜索首选项
ui-nav-search-label = 搜索首选项
ui-nav-sections-label = 分区
ui-nav-section-label = 分区
ui-nav-back = 返回
ui-nav-search-shortcut = Ctrl K
ui-toast-undo = 撤销
ui-nav-search-no-results = 未找到任何内容。
ui-nav-search-no-results-hint = 请尝试其他关键词，或在“关于与诊断”中查看此系统允许的功能。
ui-nav-search-nothing-found = 未找到任何内容。请尝试其他关键词，或在“关于与诊断”中查看此系统允许的功能。
ui-nav-search-clear = 清除搜索
ui-nav-result-in-section = 位于{ $section }
ui-nav-search-result-count = { $count ->
   *[other] { $count } 个结果
}
ui-footer-autosave-notice = 有效的更改会自动保存

# Context headers (breadcrumbs, titles, and descriptions)
# Context headers (titles and descriptions)


# Context headers (descriptions)
ui-header-desc-layouts = 您的布局循环及各布局的应用位置。
ui-header-desc-shortcuts = Tessera 的每个命令都可以设置快捷键。可按操作或按键搜索，并直接在对应行中录制。
ui-header-desc-mouse = 每个选项都会说明效果。每个手势都有对应的键盘操作。

# Where an adjustment ends up
ui-destination-saved = 已保存
ui-destination-session = 本次会话
ui-destination-unavailable = 不可用
ui-destination-saved-hint = 此更改会写入配置文件，重启后仍然有效。
ui-destination-session-hint = 此更改仅对当前运行的会话有效，下次启动时不会保留。
ui-destination-unavailable-hint = 此选项暂时无法更改，因此保持原样。

# macOS 辅助功能权限
ui-permissions-title = 权限
ui-permission-accessibility-title = 辅助功能
ui-permission-accessibility-purpose = Tessera 需要辅助功能权限，才能移动其他 App 的窗口并调整其大小。没有该权限，不会触碰任何窗口。
ui-permission-status = 状态：{ $state }
ui-permission-state-granted = 已授权
ui-permission-state-denied = 未授权
ui-permission-state-revoked = 已撤销
ui-permission-state-unknown = 未知
ui-permission-granted = 已授予权限
ui-permission-granted-tiling-on = Tessera 正在整理您的窗口。
ui-permission-granted-tiling-off = 窗口整理已关闭。要开启，请使用标题栏中的开关。
ui-permission-revoked-hint = 权限已在系统设置中被撤销。在重新授权之前，窗口管理将暂停。
ui-permission-denied-hint = 如果您已允许 Tessera，但仍显示未授权，请在“隐私与安全性”>“辅助功能”中移除 Tessera 后重新添加。
ui-permission-denied-hint-override = 如果您已允许 Tessera，但仍显示未授权，请在“隐私与安全性”>“系统与App保护覆盖”中移除 Tessera 后重新添加。
ui-permission-request = 请求权限
ui-permission-open-settings = 打开系统设置
ui-permission-benefit-arrange = 按您的布局移动并调整窗口大小
ui-permission-benefit-no-recording = 绝不录制您的屏幕
ui-permission-benefit-local = 窗口信息只保留在您的 Mac 上

# Section groups and states
ui-section-mouse-focus = 焦点和指针
ui-section-mouse-movement = 拖动
ui-section-destination-group = { $title }（{ $destination }）
ui-section-general-monitors = 显示器
ui-section-application-notifications = 通知
ui-section-application-language-look = 语言与外观
ui-section-application-startup-tray = 启动和托盘
ui-section-spacing-between-windows = 窗口之间
ui-section-spacing-screen-edges = 屏幕边缘
ui-section-spacing-usable-area = 可用区域
ui-section-spacing-title-bars = 标题栏
ui-fold-more-options = 更多选项
ui-fold-spacing-more-summary = 智能间距、内置显示器
ui-spacing-preview-description = 间距示意预览
ui-spacing-preview-alt = 预览：{ $layout }，边距 { $gap } { $unit }，屏幕边缘距离 { $edge } { $unit }
ui-hint-window-margin-stored = 已保存为 { $px } { $unit }。重新开启边距后将再次生效。
ui-debug-report-settings = 设置
ui-section-debug-summary = 会话
ui-section-debug-details = 报告
ui-section-layouts-cycle = 您的循环
ui-section-layouts-initial = 启动时
ui-section-layouts-new-windows = 新窗口与调整
ui-section-layouts-capacity = 窗口放不下时
ui-section-layouts-monitors = 显示器
ui-section-layouts-custom = 自定义布局
ui-layouts-fold-new-windows = 新窗口的位置和快捷键步长
ui-layouts-fold-capacity = 限制及处理方式
ui-layouts-fold-custom = 脚本文件夹
ui-label-initial-layout = 初始布局
ui-tooltip-initial-layout = 没有记住的布局时使用。
ui-layouts-in-use = 使用中
ui-layouts-cycle-order = { $keys } 的顺序
ui-layouts-add-row = + 添加布局…
ui-section-layouts-available = 可用布局
ui-layout-in-cycle = 已在布局循环中
ui-layout-mark-default = 默认
ui-layout-preview-description = 布局示意图，并非实际应用的窗口几何。
ui-section-layouts-preview = 预览
ui-layouts-in-use-in = 在 { $areas } 中使用
ui-layout-tall-description = 主窗口在左侧，其余窗口堆叠在右侧。
ui-layout-tall-right-description = 主窗口在右侧，其余窗口堆叠在左侧。
ui-layout-wide-description = 主窗口在上方，其余窗口在下方排成一行。
ui-layout-two-pane-description = 两个窗口并排。其余窗口留在第二个窗口后面。
ui-layout-two-pane-right-description = 主窗口在右侧，其余所有窗口共用左侧。
ui-layout-three-column-left-description = 主窗口在左列，其余窗口分在两列。
ui-layout-middle-wide-description = 主窗口居中，其余窗口分列两侧。
ui-layout-three-column-right-description = 主窗口在右列，其余窗口分在两列。
ui-layout-four-column-left-description = 四列，主窗口在左起第二列。
ui-layout-four-column-right-description = 四列，主窗口在左起第三列。
ui-layout-maximized-description = 每次一个窗口占满整个屏幕。
ui-layout-column-description = 窗口并排显示；主窗格决定前几个窗口的宽度。
ui-layout-row-description = 窗口上下堆叠；主窗格决定前几个窗口的高度。
ui-layout-floating-description = 在此布局中，Tessera 不会摆放窗口。
ui-layout-widescreen-tall-description = 主窗口为全高的列，位于左侧，其余窗口堆叠在右侧。
ui-layout-widescreen-tall-right-description = 主窗口为全高的列，位于右侧，其余窗口堆叠在左侧。
ui-layout-bsp-description = 每个新窗口都会将前一个窗口的空间一分为二。
ui-layout-grid-description = 每个窗口获得屏幕的相等份额。
ui-layout-centered-description = 单个窗口居中显示；多个窗口时主窗口位于中间。
ui-layout-adaptive-columns-description = 列数随显示器的物理宽度而定。
ui-section-empty-shortcuts = 此命令尚未定义快捷键。

# Diagnostics
ui-debug-refresh = 刷新诊断
ui-debug-refreshed = 快照已刷新。
ui-debug-copy-confirmed = 报告已复制到剪贴板。
ui-debug-privacy-warning = 此报告描述了正在运行的会话：版本、环境、会话状态、窗口类和几何信息。其中绝不包含窗口标题或绝对路径。
ui-debug-snapshot-missing = 本次会话尚未提供快照。
ui-debug-snapshot-collected = 快照已从正在运行的会话中收集。
ui-debug-snapshot-failed = 无法收集快照。下方详情改为描述界面。
ui-section-debug-problems = 问题
ui-section-debug-recovery = 恢复
ui-section-debug-advanced = 高级日志
ui-debug-recovery-relaunch-keeps = 保留您的设置和已保存的布局。窗口会回到原位，Tessera 会重新整理它们。
ui-debug-recovery-reset-layouts-keeps = 将布局恢复为配置文件中的定义并重新整理窗口。您的设置和文件保持不变。
ui-reset-layouts-confirm-title = 恢复布局？
ui-reset-layouts-confirm-body = 循环和各工作区的布局将恢复为配置文件中的定义。规则和其他首选项保持不变。
ui-reset-layouts-confirm = 恢复
ui-reset-layouts-cancel = 取消
ui-reset-layouts-done = 布局已恢复。规则和其他首选项均已保留。
ui-debug-session-windows = 此会话中的窗口：{ $count }
ui-debug-session-row-layout = 布局
ui-debug-session-row-windows = 已整理的窗口
ui-button-debug-open-shortcuts = 在快捷键中查看
ui-debug-conflicts-count = { $count ->
   *[other] { $count } 个快捷键冲突
}
ui-debug-divergence-frame-mismatch = 窗口 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }位于 { $observed }，而不是 { $requested }。{ $exhausted ->
        [true] Tessera 在 { $attempts ->
            *[other] { $attempts } 次尝试
        }后放弃。
       *[other] 第 { $attempts } 次尝试。
    }
ui-debug-divergence-still-mapped = 窗口 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }在 Tessera 将其最小化后仍显示在屏幕上。{ $exhausted ->
        [true] Tessera 在 { $attempts ->
            *[other] { $attempts } 次尝试
        }后放弃。
       *[other] 第 { $attempts } 次尝试。
    }
ui-debug-divergence-wrong-workspace = 窗口 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }位于 { $observed }，而不是 { $expected }。{ $exhausted ->
        [true] Tessera 在 { $attempts ->
            *[other] { $attempts } 次尝试
        }后放弃。
       *[other] 第 { $attempts } 次尝试。
    }
ui-debug-divergence-missing = 窗口 { $window }{ $named ->
        [true] { " " }({ $app })
       *[other] { "" }
    }有待处理指令，但已不在窗口列表中。
ui-debug-observation-stage-snapshot = 读取窗口列表失败：{ $detail }
ui-debug-observation-stage-event-drain = 读取窗口管理器事件失败：{ $detail }
ui-debug-observation-stage-workspace-data = 读取工作区失败：{ $detail }
ui-debug-observation-stage-active-window = 读取活动窗口失败：{ $detail }
ui-debug-observation-stage-lock-modifier-masks = 读取锁定修饰键（Caps Lock、Num Lock）失败：{ $detail }
ui-debug-observation-stage-window-metadata = 读取窗口的类和类型失败：{ $detail }
ui-debug-observation-stage-work-area = 读取显示器的工作区域失败：{ $detail }
ui-debug-observation-stage-settle = 读取几何信息请求的应答失败：{ $detail }
ui-debug-observation-stage-integration = 窗口管理器集成无法访问，窗口整理已暂停，直到它再次响应：{ $detail }
ui-debug-observation-stage-window-list = Tessera 已获得辅助功能权限，但无法读取任何其他 App 的窗口。请在系统设置的“隐私与安全性”>“辅助功能”中移除 Tessera，重新打开 Tessera 并再次授权。
ui-debug-observation-stage-window-list-override = Tessera 已获得辅助功能权限，但无法读取任何其他 App 的窗口。请在系统设置的“隐私与安全性”>“系统与App保护覆盖”中移除 Tessera，重新打开 Tessera 并再次授权。
ui-debug-observation-stage-window-read = Tessera 无法读取持续失败的窗口（{ $detail }），已不再等待它，现按其最后已知的位置和大小处理。通常关闭并重新打开该窗口即可解决。
ui-debug-operation-absent = 窗口整理已关闭。本次会话不支持“{ $operation }”功能。
ui-operation-window-enumerate = 列出窗口
ui-operation-window-observe = 监视窗口
ui-operation-window-geometry-read = 读取窗口几何信息
ui-operation-window-move = 移动窗口
ui-operation-window-resize = 调整窗口大小
ui-operation-window-focus-read = 读取焦点窗口
ui-operation-output-enumerate = 列出显示器
ui-operation-output-geometry-read = 读取显示器几何信息
ui-operation-output-observe = 监视显示器
ui-debug-config-preferences-undecodable = 无法读取已保存的首选项，因此显示默认值。已保存的值保持不变。
ui-debug-config-bindings-undecodable = 无法读取已保存的快捷键，因此不显示任何快捷键。已保存的值保持不变。
ui-debug-workspace-index-out-of-range = 已保存的布局指定了工作区索引 { $index }，但此桌面没有该工作区，因此已忽略。
ui-debug-workspace-assignment-out-of-range = 窗口 { $window } 被分配到工作区索引 { $index }，但此桌面没有该工作区。
ui-debug-workspace-assignment-without-workspaces = 窗口 { $window } 被分配到某个工作区，但其显示器在每个工作区都显示相同的窗口。
ui-debug-rule-monitor-unavailable = 规则无法将窗口 { $window } 移到指定显示器。
ui-debug-rule-workspace-unavailable = 规则无法将窗口 { $window } 移到指定工作区。
ui-debug-rule-monitor-ambiguous = 有多台已连接的显示器符合窗口 { $window } 的规则。

# Search synonyms, indexed in the active language
ui-search-synonym-spacing = 间距 窗口间距
ui-search-synonym-panels = 栏 面板 程序坞 重叠 遮挡
ui-search-synonym-margins = 边距 屏幕边距
ui-search-synonym-monitors = 显示器 屏幕 输出
ui-search-synonym-layouts = 布局 排列方式
ui-search-synonym-shortcuts = 快捷键 键盘快捷键
ui-search-synonym-floating = 浮动
ui-search-synonym-mouse = 鼠标
ui-search-synonym-debug = 调试 诊断 debug
ui-search-synonym-padding = 内边距
ui-search-synonym-padding-sides = 上 右 下 左 屏幕 内边距 屏幕上边距 屏幕右边距 屏幕下边距 屏幕左边距
ui-search-synonym-cycle = 循环 循环切换
ui-search-synonym-language = 语言 区域设置 翻译
ui-search-synonym-notifications = 通知 屏显提示 hud
ui-search-synonym-overflow = 溢出 策略 超出
ui-search-synonym-overflow-warning = 溢出 警告 提醒 提示
ui-search-synonym-tiling = 平铺 铺排 马赛克
ui-search-synonym-main-area = 主区域 主面板 主窗格
ui-search-synonym-workspaces = 工作区 工作空间 虚拟桌面

# --- Preferences search: the labels of the search index ---
ui-search-entry-move-between-areas = 在工作区之间移动窗口
ui-search-entry-move-between-monitors = 在显示器之间移动窗口
ui-search-entry-follow-to-area = 一起前往目标工作区
ui-search-entry-layouts-cycle = 布局循环
ui-search-entry-test-rule = 用已打开的窗口测试规则
ui-search-entry-area-rules-order = 工作区规则的顺序
ui-search-entry-window-margins = 窗口之间的边距
ui-search-entry-reserved-area = 面板预留的区域
ui-search-entry-swap-on-drag = 拖动时交换位置
ui-search-entry-tray-icon = 托盘图标
ui-search-entry-notices = 通知与屏显提示
ui-search-entry-notice-duration = 屏显提示时长
ui-search-entry-version-environment = 版本和环境
ui-search-entry-restore-layouts = 恢复布局

# --- Window overflow policy ---

ui-overflow-policy-move-to-output = 移到其他显示器
ui-overflow-policy-float = 保持浮动
ui-overflow-policy-shrink-neighbors = 缩小相邻窗口
ui-overflow-policy-minimize = 最小化
ui-overflow-policy-label = 超出上限时
ui-overflow-hud-warning-label = 达到上限时警告
ui-overflow-policy-help = 多出的窗口如何处理。
ui-overflow-hud-warning-help = 应用此行为时显示提示。
hud-overflow-applied = 已达到窗口数上限：对 { $window } 应用了{ $policy }
hud-size-limit-floated = 窗口 { $window } 无法满足其尺寸限制，现已浮动
hud-windows-do-not-fit = 显示器 { $output } 上的窗口放不下
hud-minimum-size-does-not-fit = 偏好设置中的最小窗口尺寸在显示器 { $output } 上放不下
hud-resize-clamped = 窗口 { $window } 已达到其尺寸限制
hud-reorganized = { $count } 个窗口已就位
hud-reorganized-nothing = 窗口已经就位
hud-reorganized-returned = 已回到布局：{ $windows }
hud-reorganized-waiting = 布局中没有空间：{ $windows }
hud-reorganized-blocked = 显示器 { $output } 未整理：{ $reason }

# --- Window picker: open windows as rule targets ---

ui-window-picker-empty = 未找到已打开的窗口。
ui-window-picker-unsupported = 此窗口系统无法列出已打开的窗口。请手动输入应用程序（类名、包标识符或名称）。
ui-window-picker-failed = 无法读取已打开的窗口。{ $detail }
ui-window-list-error-window-gone = 读取窗口时该窗口已关闭，请重试。
ui-window-list-error-protocol = 窗口系统未响应请求 { $operation }：{ $detail }
ui-window-list-error-malformed = 某个窗口发布了无效的 { $property } 属性：{ $detail }
ui-window-list-error-other = 窗口系统报告了错误：{ $detail }
ui-window-picker-no-title = （未显示标题）
ui-window-picker-candidate = { $app } — { $title }
ui-button-pick-by-click = 点击选取窗口
ui-tooltip-pick-by-click = 点击任意窗口即可填写其应用程序类。按 Esc 取消。{ $seconds ->
        *[other] { $seconds } 秒
    }后将放弃选取。
ui-click-pick-waiting = 请点击要选取的窗口… 按 Esc 取消。
ui-click-pick-cancelled = 未选取任何窗口。
ui-click-pick-failed = 无法选取该窗口。{ $detail }
ui-click-pick-unnamed = 该窗口未提供其应用程序名称。
ui-click-pick-picked = 已通过点击选取窗口：{ $app }。按 Esc 本可取消选取。

# --- Shortcut collisions ---

log-warning-shortcut-collision-occupied = 快捷键冲突：{ $chord } 已绑定到 { $command }
log-warning-events-session-invalidated = 会话已失效。窗口整理将暂停，直到收到经过验证的快照
log-warning-effects-dropped-session-resync = 目前未整理窗口：会话发生变化后，Tessera 正在等待重新读取窗口。它会自动恢复。
log-warning-events-permission-revoked = 辅助功能权限已被撤销。在重新授权之前，窗口管理将暂停
log-info-events-permission-granted = 辅助功能权限已授予。窗口管理恢复
log-warning-events-backend-reopen-failed = 权限变更后无法重新打开窗口管理后端
log-info-backend-experimental = 此窗口管理后端为实验性，尚未受支持
log-warning-shortcut-collision-duplicate = 快捷键冲突：{ $chord } 绑定到多个 Tessera 操作
log-warning-shortcut-collision-grabbed = 快捷键冲突：{ $chord } 已被其他应用程序占用
log-warning-shortcut-collision-system = 快捷键冲突：{ $chord } 已被系统快捷键保留
log-warning-shortcut-collision-unresolved = 快捷键冲突：无法注册 { $chord }：{ $reason }
log-warning-shortcut-unresolved-unmapped = 该按键没有已知的 keysym
log-warning-shortcut-unresolved-absent = 该按键不在当前键盘映射中
log-warning-shortcut-unresolved-unmodified = 该按键会输入文本，且没有 Ctrl、Alt 或 Super（GNOME 上不支持）

ui-label-per-workspace-layouts = 为每个工作区记住布局
ui-label-workspace-assignments = 窗口工作区分配
ui-label-assignment-id = 应用程序

ui-help-workspace-layouts = 每个工作区沿用自己的选择。
ui-disabled-per-workspace-layouts = 打开“{ ui-label-per-workspace-layouts }”后，才能为此工作区选择布局。
error-ui-provider-no-display = 无显示：DISPLAY 和 WAYLAND_DISPLAY 均未设置
error-ui-provider-winui-runtime-files-missing = 可执行文件旁缺少 WinUI 3 运行时文件
error-ui-provider-winui-framework-not-installed = 未安装 WinUI 3 运行时
error-ui-provider-not-compiled = 此平台的提供方未编译到此版本中
error-ui-provider-iced-renderers-failed = GPU 与软件渲染器均无法启动
error-ui-provider-adwaita-cannot-load = 无法加载 { $path }：{ $error }
error-ui-provider-adwaita-no-version = { $path } 没有版本信息：{ $error }
error-ui-provider-adwaita-too-old = libadwaita { $found } 低于最低版本 { $minimum }
error-ui-provider-adwaita-lacks = libadwaita { $version } 缺少 { $name }
error-ui-provider-adwaita-not-in-system-dirs = libadwaita { $soname } 不在系统库目录中，提权进程只在这些目录中查找
error-ui-provider-adwaita-unsafe = libadwaita 位置 { $path } 未打开，原因：{ $fault ->
    [writable] 其所属组或所有用户均可写入
    [owner] 它属于其他用户
   *[kind] 它不是所需类型的文件系统对象
}
error-ui-provider-plugin-missing = 未安装界面插件 { $path }
error-ui-provider-plugin-cannot-load = 无法加载界面插件 { $path }：{ $error }
error-ui-provider-plugin-entry-no-header = 界面插件入口函数未返回标头
error-ui-provider-plugin-entry-unaligned-header = 界面插件入口函数返回了未对齐的标头
error-ui-provider-plugin-entry-invalid-factories = 界面插件入口函数返回了无效的工厂
error-ui-provider-plugin-mismatch = 界面插件 { $path } 为 { $found }，但此构建需要 { $expected }
error-ui-provider-plugin-unsafe = 未打开界面插件位置 { $path }，原因：{ $fault ->
        [writable] 其所属组或所有用户均可写入
        [owner] 它属于其他用户
       *[kind] 它不是所需类型的文件系统对象
    }
error-ui-provider-not-desktop-toolkit = 这不是 { $desktop } 桌面的工具包
error-ui-provider-not-desktop-toolkit-unnamed = 这不是此会话的工具包（会话未指明桌面）
error-ui-macos-preferences-open = 无法打开首选项窗口：{ $reason }
log-ui-windows-tray-menu-build-failed = 无法创建托盘菜单：{ $detail }
error-ui-macos-preferences-main-thread = 首选项窗口需要主线程
error-ui-macos-preview-main-thread = 预览需要主线程
error-ui-macos-preview-bitmap = 无法分配预览位图
error-ui-macos-preview-png = 无法编码预览 PNG
error-ui-macos-preview-write = 无法写入预览 PNG（{ $reason }）
error-ui-adwaita-no-color-scheme = AdwStyleManager 没有 color-scheme 属性
error-ui-adwaita-no-color-scheme-value = AdwColorScheme 没有值 {$nick}
error-ui-adwaita-missing-symbol = libadwaita 没有符号 {$symbol}
error-ui-win32-runtime-window-create = 无法创建运行时窗口
error-ui-win32-no-runtime-window = 没有可用于唤醒界面的运行时窗口
error-ui-macos-pasteboard-refused = 剪贴板拒绝了该文本
error-ui-macos-pasteboard-unavailable = 剪贴板仅在 macOS 上可用
error-ui-macos-preferences-unavailable = AppKit 首选项窗口仅在 macOS 上可用
error-ui-macos-run-loop-descriptor = 运行循环无法监视该描述符（CFFileDescriptorCreate 失败）
error-ui-macos-run-loop-source = 运行循环无法监视该描述符（CFFileDescriptorCreateRunLoopSource 失败）
error-ui-macos-no-run-loop = 当前没有运行循环
error-ui-macos-status-item-main-thread = 状态栏项目需要在主线程上创建
error-ui-macos-status-symbol-missing = 无法读取菜单栏图标图像 `{ $name }`
error-ui-macos-status-item-no-button = 状态栏项目没有按钮
error-ui-win32-clipboard-lock = 无法锁定剪贴板数据块
error-ui-qt-watch-refused = Qt 无法监视该描述符
error-ui-adwaita-gtk-not-initialized = GTK 尚未在此线程中初始化
error-ui-adwaita-style-manager-null = adw_style_manager_get_default 返回了空值
log-ui-provider-adwaita-left-out = 不使用 libadwaita 外观：{ $reason }
log-ui-provider-portal-unavailable = 桌面外观门户不可用。将使用 GTK 主题
log-warning-app-descriptor-duplicate = 无法复制后端描述符。改为轮询
log-warning-app-descriptor-watch = 无法监视后端描述符。改为轮询
log-warning-app-wake-channel-duplicate = 无法复制唤醒通道。跨线程输入将等待心跳
log-warning-app-wake-channel-watch = 无法监视唤醒通道。跨线程输入将等待心跳
log-warning-app-backend-retry = 后端协调失败。正在重试
log-warning-app-tray-unavailable = 托盘不可用。将在没有托盘的情况下继续
log-warning-app-autostart-state-unreadable = 无法读取自动启动状态
log-warning-decorations-change-failed = 窗口装饰更改失败
log-warning-decorations-restore-forgotten-failed = 恢复已遗忘窗口的窗口装饰失败
log-warning-decorations-release-failed = 释放窗口装饰失败
log-warning-decorations-hold-frames-snapshot-failed = 恢复窗口装饰后未保持窗口几何
log-warning-decorations-hold-frames-reconcile-failed = 恢复窗口装饰后未保持窗口几何
log-warning-decorations-fullscreen-unfinished-at-exit = 退出时全屏窗口的窗口装饰尚未处理完成
log-warning-decorations-restore-failed = 无法恢复窗口的窗口装饰
log-warning-decorations-restore-no-frame = 窗口的边框未及时出现。已保存的提示将留待以后恢复
log-warning-preferences-create-dir-failed = 无法创建布局文件夹
log-warning-preferences-open-folder-failed = 无法在文件管理器中打开该文件夹
log-warning-diagnostics-observation-failed = 观测失败
log-warning-effects-transient-tiling-failed = 临时窗口整理效果失败
log-warning-events-shortcut-names-no-command = 快捷键未指定任何命令
log-warning-events-shortcut-reregister-failed = 重新注册快捷键失败
log-warning-events-shortcut-needs-accessibility = 已忽略快捷键：缺少辅助功能权限（系统设置 > 隐私与安全性 > 辅助功能）
log-warning-events-shortcut-needs-accessibility-override = 已忽略快捷键：缺少辅助功能权限（系统设置 > 隐私与安全性 > 系统与App保护覆盖）
log-warning-events-mouse-swap-failed = 鼠标交换失败
log-warning-events-mouse-resize-failed = 鼠标调整尺寸失败
log-debug-events-ignored-stale-shortcut-event = 已忽略已过期的快捷键事件
log-debug-events-ignored-stale-geometry-outcome = 已忽略已过期的几何信息结果
log-debug-events-ignored-focus-for-vanished-window = 已忽略已消失窗口的焦点
log-debug-events-pointer-resize-received = 已收到指针调整大小
log-debug-events-pointer-resize-ignored = 已忽略指针调整大小：同一批中有该窗口更晚的调整
log-debug-events-pointer-resize-applied = 已将指针调整大小应用到分割
log-debug-events-pointer-resize-ratio = 指针调整大小建议主窗格比例
log-debug-events-pointer-resize-kept = 没有比例能复现调整后的框架，已保留布局
log-debug-hud-pointer-unreadable = 无法读取指针位置，因此屏幕提示在不使用它的情况下选择屏幕
log-debug-overflow-learned-window-minimum-size = 已获知窗口的最小尺寸
log-debug-overflow-learned-window-size-ceiling = 已识别窗口的尺寸上限
log-debug-overflow-dropped-window-size-ceiling = 已移除识别出的窗口尺寸上限
log-warning-overflow-ignored-move = 已忽略溢出移动
log-warning-pick-cancel-failed = 无法取消点击选取
log-warning-kwin-origin-uid-unreadable = KWin 来源检查无法读取此进程的 uid，因此 KWin 集成仍不可用
log-warning-shortcuts-action-unsupported = 未知的快捷键操作
log-warning-startup-no-wake-channel = 没有唤醒通道。托盘和信号将等待下一个周期
log-warning-hud-placement-unsupported = 此会话中无法定位屏幕提示。它会显示在合成器放置的位置
log-warning-hud-above-unsupported = 此会话无法让屏幕提示保持在其他窗口之上。它与其他窗口一样按普通顺序堆叠
log-warning-startup-first-layout-pass-failed = 首次布局处理失败。就绪状态将等待后续尝试
log-warning-kwin-hello-unverified = 已拒绝来自 { $peer } 的 KWin 脚本 Hello：无法证明调用方是 KWin：{ $detail }
log-warning-kwin-hello-incompatible = 已拒绝来自 { $peer } 的 KWin 脚本 Hello：对端不兼容：{ $detail }

# Prefix of the single stderr line a fatal failure prints: program name, then message.
cli-error-prefix = tessera: { $message }

# --- User-facing text that used to be a literal in Rust ---

# The whole command line was parsed, before any subcommand ran (debug log).
log-debug-cli-parsed = 已解析命令行
# A correction for a window that vanished was dropped (debug log).
log-debug-effects-correction-skipped = 已跳过对已消失窗口的修正
log-debug-effects-divergence = 检测到状态协调差异
log-debug-effects-correction-sent = 修正已发送至窗口管理器
log-debug-effects-give-up = 对窗口指令的协调已放弃
log-debug-effects-pending-confirmation = 帧指令已送达，等待确认
log-debug-effects-clamp-explained = 已记录窗口管理器对窗口尺寸的限制
log-debug-effects-settle-outcome = 窗口管理器已完成几何信息请求
log-debug-effects-relayout = 因上一个周期的变更需要重新布局，正在重排所有显示器
log-debug-effects-output-plan = 已向显示器下发窗口布局计划
log-debug-feedback-relayout-rate = 最近一秒内的重新布局原因
log-debug-feedback-output-change = 窗口在其布局指令未满足时更换了显示器
log-debug-feedback-short-lived = 已整理的窗口在接纳后不久消失
# The backend answered a frame request without an observation to apply.
error-app-backend-unusable-observation = 几何信息请求未返回可用的观测结果
# Runtime output identities cannot grow any further.
error-app-output-identity-space-exhausted = 核心显示器标识空间已耗尽
# A shortcut binding names a modifier group the configuration never defines.
error-config-shortcut-modifier-group-undefined = 快捷键配置引用了未定义的修饰键组 { $modifier }
# A shortcut binding uses a modifier word the configuration does not know.
error-config-shortcut-modifier-unsupported = 快捷键配置使用了未知的快捷键修饰键 { $modifier }
# The shortcut change was not confirmed before its deadline.
error-config-shortcut-operation-pending = 快捷键{ $operation }正在等待确认（{ $id }）
# The shortcut change was denied by the backend.
error-config-shortcut-operation-denied = 快捷键{ $operation }被拒绝（{ $reason }）
# The shortcut change is not supported by this session.
error-config-shortcut-operation-unsupported = 快捷键{ $operation }不受支持（{ $reason }）
# The shortcut change was only partly applied.
error-config-shortcut-operation-partial = 快捷键{ $operation }仅部分生效（{ $detail }）
# The accelerator written to the configuration cannot be parsed back.
error-config-shortcut-accelerator-invalid = 快捷键加速键无效或不受支持
# No free modifier group can carry the change without touching other bindings.
error-config-shortcut-no-free-modifier-group = 没有未使用的修饰键组可以在不更改其他绑定的情况下表示此快捷键
error-config-shortcut-update-failed = 快捷键更新失败：{ $registration }。配置回滚：{ $config }。活动快捷键回滚：{ $shortcut }
# A shortcut was recorded in a session whose window manager registers no global shortcuts.
error-config-shortcut-register-unsupported = 此窗口管理器无法注册快捷键，因此未保存该快捷键。
# The half of the rollback report that went through.
error-config-shortcut-rollback-succeeded = 回滚成功
# An observation record naming the output whose geometry failed.
error-observation-output-failed = 显示器 { $id }：{ $error }
# An observation record naming the window whose metadata failed.
error-observation-window-failed = 窗口 { $id }：{ $error }
# The backend reports no window metadata: rules and assignments cannot match.
error-observation-window-metadata-unsupported = 后端未提供窗口元数据，因此窗口规则和工作区分配无法匹配
# A folder path does not name an existing directory.
error-ui-folder-not-directory = 不是目录
# A delivery attempt reported failure without naming a reason.
error-notification-delivery-unconfirmed = 投递被报告为失败
error-app-ui-no-provider-available = 没有可用于此会话的用户界面提供方
error-ui-winui-run = 无法启动 WinUI 3 界面（{ $reason }）
error-ui-winui-callback-panicked = WinUI 3 回调意外失败（{ $reason }）
error-ui-win32-hud-open = 无法打开 HUD 窗口（{ $reason }）
error-ui-qt-preferences-open = 无法打开首选项窗口（{ $reason }）
error-ui-qt-hud-open = 无法打开 HUD 窗口（{ $reason }）
error-ui-qt-qml-engine-not-running = QML 引擎未运行

# About section
ui-tab-about-diagnostics = 关于与诊断
ui-header-desc-about = 版本、此系统支持的功能，以及出现问题时该怎么做。
ui-search-synonym-about = 关于 版本 许可证 信息
ui-search-synonym-environment = 环境 桌面 wayland x11 合成器
ui-tab-spacing = 间距
ui-header-desc-spacing = 窗口间距、屏幕边缘和标题栏。
ui-header-desc-spacing-no-title-bars = 窗口间距和屏幕边缘。
ui-search-synonym-appearance = 外观 样式 主题 界面
ui-label-ui-style = 偏好设置样式
ui-tooltip-ui-style = 此窗口使用的控件集。
ui-style-next-start = 下次启动 Tessera 时生效。
ui-ui-style-auto = 自动（最适合此桌面）
ui-ui-style-gtk = GTK
ui-ui-style-adwaita = Adwaita
ui-ui-style-qt = Qt
ui-ui-style-iced = Iced
ui-ui-style-appkit = AppKit
ui-ui-style-winui = WinUI
ui-label-about-version = 版本
ui-label-about-license = 许可证
ui-label-about-interface = 界面
ui-label-about-session = 环境
ui-label-about-window-manager = 窗口管理器
ui-label-about-language = 语言
ui-section-about-system = 此系统
ui-button-about-view-license = 查看许可证
ui-button-about-third-party-licenses = 第三方许可证
ui-button-about-copy = 复制版本和环境
ui-about-copy-confirmed = 版本和环境已复制到剪贴板。
ui-about-unknown = 未报告
ui-about-gnome-shell-extension = GNOME Shell（Tessera 扩展）
ui-about-kwin-script = KWin（Tessera 脚本）
ui-about-session-desktop = { $desktop } · { $display }
ui-about-session-macos = macOS { $major } · Aqua
ui-about-session-windows = Windows { $major }
ui-report-title = { $app } { $version } — 报告
ui-report-interface = 界面：{ $value }
ui-report-session = 会话：{ $value }
ui-report-tiling-on = 窗口整理：已开启
ui-report-tiling-off = 窗口整理：已关闭
ui-report-monitors = 显示器：{ $count }
ui-report-windows = 窗口：{ $count }
ui-report-rules = 规则：{ $count }
ui-report-cycle = 循环：{ $layouts }
ui-report-capability-available = { $capability }：可用
ui-report-capability-unavailable = { $capability }：不可用
ui-report-capability-workspaces = 工作区（列出和移动）
ui-report-capability-click-picker = 单击选取窗口
ui-report-capability-tray = 托盘图标
ui-report-capability-agents = AI 代理桥接
ui-report-privacy = 不含窗口标题和路径。
error-mcp-listen-failed = 无法启动 MCP 监听器
ui-preferences-mcp-enabled = 允许代理连接
ui-preferences-mcp-off-hint = Tessera 不会为代理打开任何连接。
ui-preferences-mcp-mode = 代理可以做什么
ui-preferences-mcp-mode-read-only = 只读
ui-preferences-mcp-mode-control = 控制
ui-preferences-mcp-tools-title = 允许的工具
ui-preferences-mcp-tools-read = 读取
ui-preferences-mcp-tools-control = 控制
ui-preferences-mcp-tools-count = 允许 { $chosen } 个工具，共 { $total } 个
error-ui-preferences-mcp-tools-empty = 请至少保持勾选一个工具。要关闭全部，请使用上方的开关。
error-mcp-socket-unsafe = MCP 套接字所在文件夹对其他用户开放，因此未启动 MCP 服务器
ui-preferences-mcp-status-on = 正在接受连接
ui-preferences-mcp-status-off = 已关闭
ui-preferences-mcp-status-read-only = 只读模式：代理只能看到窗口。
ui-preferences-mcp-status-control = 控制模式：代理可以移动、聚焦和浮动窗口。
ui-preferences-mcp-status-running = MCP 服务器正在运行
ui-preferences-mcp-status-failed = 无法启动 MCP 服务器
ui-preferences-mcp-status-unsupported = MCP 服务器仅在 Linux、macOS 和 Windows 上可用
ui-preferences-mcp-status-not-in-build = 此版本不包含 MCP 服务器，它随 Tessera Pro 提供
error-config-invalid-output-layout = 各显示器的布局格式错误，未被应用
error-app-layout-malformed = 布局未保存：配置中含有格式错误的值
error-config-rule-selector-unsupported = 规则选择器 { $field } 不会由 { $backend } 后端填充，因此该规则不会匹配任何窗口

# 规则页面
ui-tab-rules = 规则
ui-header-desc-rules = 决定如何处理新打开的窗口。除非您主动操作，当前不会移动任何窗口。
ui-search-synonym-rules = 规则 分配
ui-label-rules-list = 窗口规则
ui-rules-mode-tile-unlisted = 自动排列
ui-rules-mode-tile-unlisted-hint = 加入布局，例外除外。
ui-rules-mode-float-unlisted = 保持浮动
ui-rules-mode-float-unlisted-hint = 保持自由，例外除外。
ui-rules-condition-app = 所有窗口
ui-rules-condition-title-contains = 标题包含“{ $title }”
ui-rules-condition-title-exact = 标题为“{ $title }”
ui-rules-condition-regex = 标题匹配 { $pattern }
ui-rules-effect-float = 保持浮动
ui-rules-effect-workspace = 在 { $workspace } 中打开
ui-rules-effect-both = 在 { $workspace } 中浮动
ui-rules-row-detail = { $condition }，{ $effect }
ui-rules-undo = 撤销
ui-rules-removed = 规则已删除。
ui-rules-picked-by-click = 已通过单击选择窗口：{ $app }。
ui-rules-restored = 规则已恢复，所有字段和位置均保持不变。
ui-rule-disabled-kept = 规则已停用，但仍会保留。
ui-rules-empty-action = 选择窗口…
ui-rules-card-all = { $app } 的所有窗口
ui-rules-card-detail = { $app } · { $condition }
ui-rules-badge-area = 工作区：{ $area }
ui-rules-badge-float = 浮动
ui-rules-dialog-new = 新建规则
ui-rules-dialog-pick = 选择打开的窗口…
ui-rules-edit = 编辑规则
ui-rules-verdict-edit = 编辑
ui-rules-edit-title = 标题文本
ui-rules-edit-for = 编辑 { $app } 的规则
ui-rules-remove-for = 删除 { $app } 的规则
ui-rules-remove = 删除规则
ui-rules-card-disabled = 已停用
ui-rules-row-disabled = { $sentence }（已停用：{ $disabled }）
ui-rules-enabled-for = { $app } 的规则已启用
ui-rules-disabled-for = { $app } 的规则已停用
ui-rule-enabled = 规则已启用，将应用于之后打开的窗口。
ui-rules-new = 新建规则
ui-rule-editor-match-app = 此应用程序的全部窗口
ui-rule-editor-match-contains = 标题包含
ui-rule-editor-match-exact = 标题完全等于
ui-rule-editor-preview-count = { $count ->
        [0] 没有匹配的打开窗口
       *[other] { $count } 个打开的窗口匹配
    }
ui-rule-editor-preview-pick-app = 选择应用，以查看规则会作用于哪些窗口。
ui-rule-editor-preview-future = 规则将适用于此应用接下来打开的窗口。
ui-rule-editor-preview-item = { $marker } { $window }
ui-rule-editor-match-label = 哪些窗口
ui-rule-editor-title-hint = 字面文本：点和括号不会被当作表达式。
ui-rule-editor-area-label = 发送到工作区
ui-rule-editor-area-keep = 保持当前工作区
ui-rule-editor-mode-label = 排列方式
ui-rule-editor-apply-existing = 现在也应用到这些窗口
ui-rule-editor-apply-hint = 不勾选时，规则只适用于之后打开的窗口。
ui-rule-editor-needs-effect = 保存前请选择规则要做什么。
ui-rule-editor-save = 保存规则
ui-rule-editor-cancel = 取消

# --- tessera gnome-extension: opt-in install/remove of the GNOME Shell extension ---

cli-gnome-ext-consent-install = 要将适用于 GNOME Shell 的 Tessera 扩展安装到 { $path } 吗？它让 Tessera 能在 GNOME Wayland 上列出、聚焦、移动窗口并调整窗口大小。Tessera 会在 GNOME 扩展列表 (enabled-extensions) 中启用它。如果已启用平铺，扩展开始运行后会立即排列窗口。不会更改其他任何内容。继续吗？[y/N]
cli-gnome-ext-consent-remove = 停用 Tessera 扩展并删除 { $path }？Tessera 将不再管理 GNOME Wayland 上的窗口。继续吗？[y/N]
cli-gnome-ext-declined = 未做任何更改。
cli-gnome-ext-installed = 已将 Tessera 扩展安装到 { $path }。
cli-gnome-ext-enabled = 已安装并开启。
cli-gnome-ext-enable-pending = GNOME 没有启用它（{ $detail }）。请在 GNOME 的扩展设置中启用它，或运行：gnome-extensions enable { $uuid }
cli-gnome-ext-removed = 已从 { $path } 移除 Tessera 扩展。请注销并重新登录，以将其从正在运行的 GNOME Shell 中卸载。
cli-gnome-ext-not-installed = 未安装 Tessera 扩展（{ $path }）。
cli-gnome-ext-status-current = Tessera 扩展已安装，且与此 Tessera 构建一致（{ $path }）。
cli-gnome-ext-status-drifted = 已安装的 Tessera 扩展与此构建自带的副本不同（{ $path }）。请运行 `tessera gnome-extension install` 进行更新。
cli-gnome-ext-status-unreadable = 无法读取已安装的 Tessera 扩展（{ $path }）：{ $detail }
cli-gnome-ext-cleanup-warning = 某个清理步骤未能完成（{ $detail }）。请检查 GNOME 的扩展设置。
error-app-gnome-extension-needs-consent = 更改 GNOME Shell 扩展需要您的同意，但没有可供询问的终端。请加上 --yes 再次运行该命令以表示同意
error-app-gnome-extension-failed = 无法更改 GNOME Shell 扩展

# --- tessera kwin-script: opt-in install/remove of the KWin script ---
cli-kwin-script-consent-install = 要将适用于 KWin 的 Tessera 脚本安装到 { $path } 吗？它让 Tessera 能在 KDE Plasma Wayland 上列出、聚焦、移动窗口并调整窗口大小。Tessera 会在 KWin 的设置 (kwinrc) 中启用它。如果已启用平铺，随后会立即排列窗口。不会更改其他任何内容。继续吗？[y/N]
cli-kwin-script-consent-remove = 要禁用 Tessera KWin 脚本并删除 { $path } 吗？Tessera 将不再管理 KDE Plasma Wayland 上的窗口。继续吗？[y/N]
cli-kwin-script-declined = 未更改任何内容。
cli-kwin-script-installed = Tessera KWin 脚本已安装到 { $path }。
cli-layout-suggest-line = { $output } ({ $class }, { $width ->
        [measured] 实测宽度
       *[estimated] 估算宽度
    } { $mm } mm): { $outcome ->
        [suggest] 建议 { $layout }
        [off] 无建议，布局建议已关闭
        [remembered] 无建议，配置中已记住此显示器的布局
        [chosen] 无建议，已为此显示器选择了布局
        [dismissed] 无建议，已针对此形状忽略
        [fits] 无建议，当前布局适合此形状
       *[seen] 无建议，仅在显示器连接或形状改变时提供
    }
cli-layout-suggest-applied = 已将 { $layout } 应用于 { $output }
cli-kwin-script-enabled = 已安装并开启。
cli-kwin-script-removed = 已从 { $path } 删除 Tessera KWin 脚本。
cli-kwin-script-not-installed = Tessera KWin 脚本未安装 ({ $path })。
cli-kwin-script-status-current = Tessera KWin 脚本已安装，且与此 Tessera 构建一致 ({ $path })。
cli-kwin-script-status-drifted = 已安装的 Tessera KWin 脚本与此构建的副本不同 ({ $path })。运行 `tessera kwin-script install` 进行更新。
cli-kwin-script-status-unreadable = 无法读取已安装的 Tessera KWin 脚本 ({ $path }): { $detail }
error-app-kwin-script-needs-consent = 更改 Tessera KWin 脚本需要您的同意，但没有可用的终端。要同意，请使用 --yes 重新运行该命令
error-app-kwin-script-failed = 无法更改 Tessera KWin 脚本

# --- Diagnostics: install/remove the opt-in window manager integration (GNOME Shell extension) ---
ui-section-integration = 与 GNOME 的集成
ui-section-integration-script = 与 KDE Plasma 的集成
ui-integration-gnome-title = GNOME Shell 扩展
ui-integration-gnome-description = 让 Tessera 在 GNOME Wayland 上列出、聚焦、移动和调整窗口大小。只有在您提出要求时才会安装。
ui-integration-state-absent = 未安装。
ui-integration-state-installed = 集成已关闭。
ui-integration-state-outdated = 已安装，但来自另一版本的 Tessera。请更新以获得全部功能，例如显示器换接口后窗口仍会回到该显示器。
ui-integration-state-unreadable = 无法读取已安装的集成（{ $detail }）。
ui-integration-state-connected = 已安装并已开启。
ui-integration-action-install = 安装…
ui-integration-action-update = 更新…
ui-integration-action-remove = 移除…
ui-integration-consent-install = 要将适用于 GNOME Shell 的 Tessera 扩展安装到 { $path } 吗？它让 Tessera 能在 GNOME Wayland 上列出、聚焦、移动窗口并调整窗口大小。Tessera 会在 GNOME 扩展列表 (enabled-extensions) 中启用它。如果已启用平铺，扩展开始运行后会立即排列窗口。不会更改其他任何内容。
ui-integration-consent-remove = 要停用 Tessera 扩展并删除 { $path } 吗？Tessera 将不再在 GNOME Wayland 上排列窗口。
ui-integration-confirm-install = 安装
ui-integration-confirm-remove = 移除
ui-integration-cancel = 取消
ui-integration-working = 正在应用更改…
ui-control-unavailable-mouse-resize = 此系统不支持通过拖动边框调整分割。
ui-control-unavailable-unreachable = 在此会话中，Tessera 无法连接窗口管理器。
ui-mouse-native-tiling-title = macOS 原生窗口平铺
ui-mouse-native-tiling-warning = 请关闭 macOS 自带的窗口平铺（系统设置 → 桌面与程序坞 → 窗口：拖到边缘平铺、按住 Option 拖动平铺以及台前调度）。否则系统会在您松开窗口后调整其大小，Tessera 又会把它放回原位。
ui-integration-result-installed = 已安装。请注销后重新登录以启用它。
ui-integration-result-installed-unenabled = 已安装，但 GNOME 没有启用它（{ $detail }）。请在 GNOME 的扩展设置中启用它。
ui-integration-result-all-off = 已安装，但 GNOME 中的所有扩展都已关闭。请在 GNOME 的扩展设置中打开它们。
ui-integration-script-result-unenabled = 已安装，但 KWin 没有启用它（{ $detail }）。请在系统设置的“KWin 脚本”页面中启用它。
ui-integration-result-removed = 已移除。请注销后重新登录，将其从正在运行的 GNOME Shell 中卸载。
ui-integration-script-result-removed = 已移除。KWin 不再运行该脚本。
ui-integration-result-removed-warning = 已移除，但有一个清理步骤未完成（{ $detail }）。请检查 GNOME 的扩展设置。
ui-integration-script-result-removed-warning = 已移除，但有一个清理步骤未完成（{ $detail }）。请检查系统设置中的“KWin 脚本”页面。
ui-integration-error-data-directory = 无法更改集成：找不到数据目录（{ $detail }）。
ui-integration-error-files = 无法更改集成的文件（{ $detail }）。
ui-integration-error-interrupted = 更改在完成前被中断。请查看此处显示的状态。

# Header switch: whether the session organizes windows (shown as text, never colour alone).
ui-header-tiling-on = 窗口已整理
ui-header-tiling-off = 窗口未整理
ui-header-tiling-paused = 窗口整理已暂停
ui-header-window-lists-unreadable = 无法读取窗口
ui-header-window-lists-unreadable-hint = Tessera 已获得辅助功能权限，但无法读取任何其他 App 的窗口，因此没有整理任何窗口。请在系统设置的“隐私与安全性”>“辅助功能”中移除 Tessera，重新打开 Tessera 并再次授权。
ui-header-window-lists-unreadable-hint-override = Tessera 已获得辅助功能权限，但无法读取任何其他 App 的窗口，因此没有整理任何窗口。请在系统设置的“隐私与安全性”>“系统与App保护覆盖”中移除 Tessera，重新打开 Tessera 并再次授权。
ui-header-tiling-switch = 整理窗口
ui-header-tiling-switch-permission = 整理窗口：缺少辅助功能权限

# Areas and windows page: the windows by workspace, the move between them and its undo.
ui-areas-area = 工作区
ui-areas-layout-in-use = 当前布局
ui-areas-layout-in-use-for = { $area }的当前布局
ui-areas-layout-in-use-for-on = { $monitor } 上 { $area }的当前布局
ui-areas-no-area = 未报告任何工作区
ui-areas-unsupported = 此窗口系统无法列出已打开的窗口，因此无法在此处移动窗口。
ui-areas-search = 搜索应用程序或标题
ui-areas-search-placeholder = 按应用程序或标题筛选
ui-areas-filter-for = 筛选 { $name } 中的窗口
ui-areas-select-hint = 选择一个或多个窗口
ui-areas-selected = { $count ->
       *[other] 已选择 { $count } 个窗口
    }
ui-areas-selected-hidden = { $count ->
       *[other] 已选择 { $count } 个窗口
    } · { $hidden } 个在筛选范围外
ui-areas-move = 移动
ui-areas-create-rule = 创建规则…
ui-areas-group = { $name } · { $count ->
       *[other] { $count } 个窗口
    }
ui-areas-empty-area = 这里没有窗口
ui-areas-empty-search = 没有窗口符合筛选条件
ui-areas-empty-search-hint = 清除筛选条件即可看到全部窗口。
ui-areas-heading = { $name } 中的窗口
ui-areas-window-label = { $app }，{ $title }，工作区 { $area }
ui-areas-window-label-untitled = { $app }，工作区 { $area }
ui-areas-organized = 已整理
ui-areas-floating = 浮动
ui-areas-full-screen = 全屏
ui-areas-moved = { $moved ->
       *[1] 已将 { $app } 窗口移动到 { $area }。
        [other] 已将 { $moved } 个窗口移动到 { $area }。
    }
ui-areas-moved-partial = { $moved ->
       *[other] 已将 { $moved } 个窗口移动到 { $area }。
    } { $failed ->
       *[other] { $failed } 个无法移动，仍保持选中。
    }
ui-areas-move-failed = { $failed ->
       *[other] { $failed } 个窗口无法移动到 { $area }，仍保持选中。
    }
ui-areas-move-reason = { $result }原因：{ $reason }
ui-areas-undo = 撤销
ui-areas-move-undone = 已撤销移动。
ui-areas-count = { $count ->
       *[other] { $count } 个窗口
    }
ui-areas-card-label = { $name }，已整理 { $tiled } 个，浮动 { $floating } 个，布局 { $layout }
ui-areas-card-tiled = { $count ->
       *[other] { $layout } 中 { $count } 个已整理窗口
    }
ui-areas-card-floating = { $count ->
       *[other] { $count } 个浮动窗口
    }
ui-areas-card-resolution = { $width } × { $height }
ui-areas-card-caption-2 = { $first } · { $second }
ui-areas-card-caption-3 = { $first } · { $second } · { $third }
ui-areas-here = 您当前所在
ui-areas-move-to = 移动到…
ui-areas-move-to-for = 将 { $app } 移动到
ui-areas-clear-selection = 清除选择
ui-areas-empty-hint = 在这里打开的窗口会显示在此列表中。
ui-section-areas-on-move = 移动时
ui-session-main-ratio-label = 主窗格大小
log-warning-operation-trace-start-failed = 无法启动操作跟踪
log-warning-operation-trace-ndjson-write-failed = 操作跟踪无法写入 NDJSON 文件
log-warning-operation-trace-csv-write-failed = 操作跟踪无法写入 CSV 文件
log-warning-open-windows-snapshot-failed = 无法确定已打开窗口的位置：无法读取后端快照
ui-macos-menu-edit = 编辑
ui-macos-menu-undo = 撤销
ui-macos-menu-redo = 重做
ui-macos-menu-cut = 剪切
ui-macos-menu-copy = 拷贝
ui-macos-menu-paste = 粘贴
ui-macos-menu-select-all = 全选
ui-macos-menu-window = 窗口
ui-macos-menu-close-window = 关闭窗口
ui-macos-menu-minimize = 最小化
ui-macos-menu-hide = 隐藏 Tessera
ui-macos-menu-hide-others = 隐藏其他
ui-macos-menu-show-all = 全部显示
ui-macos-fatal-title = Tessera 无法启动
ui-windows-fatal-title = Tessera 无法启动
log-error-app-panic = 内部错误：Tessera 遇到意外故障。请连同此行一起报告

# Notification permission, macOS
error-notification-permission-denied = 系统设置中已关闭 Tessera 的通知。
error-notification-permission-pending = 尚未回应通知权限请求。
error-notification-no-app-bundle = 通知要求 Tessera 作为已安装的应用运行。
ui-label-open-notification-settings = 通知设置
ui-button-open-notification-settings = 打开系统设置
ui-label-open-autostart-settings = 登录项
ui-button-open-autostart-settings = 在登录项中允许…
ui-notification-access-title = 通知访问权限
ui-notification-access-not-determined = 尚未询问
ui-notification-access-denied = 已在系统设置中拒绝
ui-notification-access-alerts-off = 已允许，但提醒已关闭
hud-permission-revoked = 窗口整理已暂停：辅助功能权限已被撤销
hud-shortcut-needs-accessibility = Tessera 需要辅助功能：{ $path }
hud-permission-granted = 窗口整理已恢复：已授予辅助功能权限
hud-focus-follows-mouse-on = 焦点跟随指针：开
hud-focus-follows-mouse-off = 焦点跟随指针：关
hud-tiling-off = 窗口整理已暂停
hud-tiling-on = 窗口整理已恢复
hud-new-windows-to-main-on = 在主窗格中打开新窗口：开
hud-new-windows-to-main-off = 在主窗格中打开新窗口：关
hud-presentation-mode-on = 演示模式：开
hud-presentation-mode-off = 演示模式：关
hud-rule-saved = 已为 { $app } 保存规则
hud-rule-not-saved = 未保存规则：此窗口没有应用程序名称
hud-monitor-outside-scope = 未做更改：显示器不在窗口整理范围内
hud-scratchpad-empty = 未设置便笺窗口
hud-window-maximum = { $count ->
    [0] 最大窗口数：无限制
   *[other] 最大窗口数：{ $count }
}
hud-scratchpad-assigned = 便笺窗口：{ $app }
error-ui-freedesktop-tray-stopped = StatusNotifierItem 服务已停止
ui-macos-translocated-title = 请将 Tessera 移到“应用程序”文件夹
ui-macos-translocated-message = Tessera 正从磁盘映像或被隔离的位置运行，此处为只读且是临时的。请退出，将 Tessera.app 拖到“应用程序”文件夹，从那里打开，然后在“隐私与安全性”>“辅助功能”中允许它。
ui-macos-translocated-message-override = Tessera 正从磁盘映像或被隔离的位置运行，此处为只读且是临时的。请退出，将 Tessera.app 拖到“应用程序”文件夹，从那里打开，然后在“隐私与安全性”>“系统与App保护覆盖”中允许它。
ui-layouts-folder-label = 布局文件夹
ui-layouts-folder-hint = 布局脚本位于此文件夹中，并出现在“添加布局”中。
ui-label-about-license-named = 许可证 { $license }
ui-about-hidden-title = 此系统不提供的功能
ui-about-hidden-hint = 此系统不允许的功能不会出现在其他页面中。原因显示在这里，以及 { $command } 中。
ui-about-hidden-none = Tessera 提供的所有功能在此系统上都可用。
ui-about-hidden-reason-generic = 此系统无法做到这一点。
ui-about-hidden-area-rules = { $count } 条未生效的工作区规则。它们仍保存在配置文件中，但此系统无法在选定的工作区中打开窗口。
ui-about-area-rules-title = { $count } 条未生效的工作区规则
ui-about-area-rules-body = 它们仍保存在配置文件中，但此系统无法在选定的工作区中打开窗口。
ui-about-warning-save-failed-title = 保存失败
ui-about-warning-line = { $title } — { $note }
ui-about-cap-areas = 工作区（列出和移动）
ui-about-cap-click-pick = 单击选择窗口
ui-about-cap-mcp-bridge = AI 代理桥接
ui-about-window-manager-macos = WindowServer（辅助功能）
ui-about-fold-report-note = 不含窗口标题和路径
ui-about-fold-recovery-note = 恢复布局、重启或退出
ui-about-fold-log-note = 用于排查问题
ui-about-fold-license-note = { $license } · { $copyright }
ui-about-version-line = { $label } { $version } · { $license }
ui-about-fold-expanded = 已展开
ui-about-fold-collapsed = 已折叠
ui-about-license-summary = 依据 GNU 通用公共许可证第 3 版或更高版本发布的自由软件。第三方组件保留各自的许可证，列在许可证正文之后。本软件按“原样”提供，不附带任何担保。
ui-section-about-help = 帮助
ui-debug-no-warnings = 没有警告
ui-debug-recovery-hint = 恢复布局会将循环和各工作区的布局恢复为配置文件中的定义。规则和其他首选项保持不变。
ui-button-reset-layouts = 恢复布局…
ui-unavailable-workspaces = 此系统不允许应用程序列出其工作区。
ui-unavailable-workspaces-windows = Windows 不允许应用程序列出虚拟桌面，也不允许把其他应用程序的窗口移到虚拟桌面。
ui-unavailable-workspaces-macos = macOS 没有用于列出或控制 Spaces 的公开 API。
ui-unavailable-follow-space-thrown-windows-macos = 此 macOS 设置窗口不提供自动跟随窗口到目标区域的功能。
ui-unavailable-usable-area = 系统会让窗口保持在菜单栏下方。
ui-unavailable-builtin-display = 这台电脑没有内置显示器。
ui-unavailable-workspace-switches = 此会话不报告工作区切换。
ui-unavailable-window-pick = 此窗口管理器无法通过点击选择窗口。
ui-unavailable-autostart-flatpak = 无法在 Flatpak 沙箱内设置登录时启动。

ui-rules-test-label = 用已打开的窗口测试
ui-rules-test-none = 没有已打开的窗口
ui-rules-verdict-float = 保持浮动
ui-rules-verdict-tile = 加入布局
ui-rules-verdict-area-open = 在 { $area } 打开
ui-rules-verdict-area-current = 在当前工作区打开
ui-rules-cause-rule = — 例外“{ $rule }”
ui-rules-cause-small = — 小于 { $size } { $unit } 的窗口会浮动
ui-rules-cause-default = — 其他窗口的默认设置
ui-rules-cause-area-rule = — 工作区规则 #{ $position }：“{ $rule }”
ui-rules-cause-monitor-rule = — 第 { $position } 条显示器规则：“{ $rule }”
ui-rules-cause-area-none = — 没有工作区规则
ui-rules-effect-tile = 整理
ui-rules-row-sentence = { $app } · { $condition } → { $effect }
ui-rules-row-name = 应用 { $app}；匹配条件：{ $condition}；操作：{ $effect}
ui-rules-regex-tag = 正则表达式
ui-rules-row-condition = · { $condition }
ui-rules-area-title = 在工作区打开
ui-rules-area-hint = 第一条匹配的规则决定工作区。
ui-rules-monitor-title = 在显示器上打开
ui-rules-monitor-hint = 第一条匹配的规则决定显示器。
ui-rules-order-moved = { $rule } 现在是第 { $position } 条工作区规则。
ui-rules-order-moved-monitor = { $rule } 现在是第 { $position } 条显示器规则。
ui-rules-move-earlier = 将规则 { $rule } 上移
ui-rules-move-later = 将规则 { $rule } 下移
ui-rules-already-first = 已经是第一条规则。
ui-rules-already-last = 已经是最后一条规则。
ui-rules-only-rule = 这是唯一的规则。
ui-rules-order-keys = 要更改顺序，请拖动、使用按钮，或在焦点位于规则上时按 { $modifier } 加向上或向下箭头键。
ui-rules-order-hint = 要更改顺序，请拖动、使用按钮，或在焦点位于规则上时按 { $alt }+{ $up } 或 { $down }
ui-rules-order-key-up = Alt+↑
ui-rules-order-key-down = Alt+↓
ui-preferences-window-title = { $page } — Tessera
ui-rules-exceptions-title = 默认设置的例外
ui-rules-exceptions-hint = 与下方默认设置做法相反的窗口。
ui-rules-exceptions-today = 当前的例外行为是“{ $effect }”。
ui-rules-exceptions-description = 与下方默认设置做法相反的窗口。当前的例外行为是“{ $effect }”。
ui-rules-others-title = 所有其他窗口
ui-rules-default-flips = { $count ->
       *[other] 选择此项后，{ $count } 个例外将显示为“{ $effect }”。
    }
ui-rule-editor-when = 当
ui-rule-editor-then = 则
ui-rule-editor-effect-area = 在工作区打开
ui-rule-editor-effect-monitor = 在显示器上打开
ui-rule-editor-monitor-any = 任意显示器
ui-rule-editor-monitor-missing = 已保存的显示器未连接：{ $monitor }
ui-rule-editor-monitor-ambiguous = 多台已连接的显示器与 { $monitor } 匹配
ui-rule-editor-current-workspace = 当前工作区
ui-rules-badge-monitor = 显示器：{ $monitor }
ui-rules-effect-on-monitor = 在 { $monitor } 上{ $effect }
ui-rules-verdict-monitor-open = 在 { $monitor } 上打开
ui-rule-editor-effect-float-help = 窗口保持在布局之外。
ui-rule-editor-effect-tile-help = 与其他窗口不同，这个窗口进入布局。
ui-rule-editor-needs-app = 请指定规则适用于哪个应用。
ui-rule-editor-app-help = 窗口的类。选择一个打开的窗口会自动填入。
ui-rule-editor-app-placeholder = 例如 Firefox
ui-rule-editor-needs-title = 请输入规则要匹配的窗口标题。
ui-rule-editor-regex-note = 已在配置文件中手动编写。Tessera 会显示并保留该表达式，此处仅可更改规则的执行动作。
ui-rules-saved = 规则已保存。已打开的窗口保持原样。
ui-rules-saved-applied = 规则已保存，并已应用到 { $count } 个已打开的窗口。
ui-rule-editor-save-failed = 无法保存规则。您填写的内容仍保留在此，请重试。
ui-rule-editor-save-failed-reason = 无法保存规则。您填写的内容仍保留在此，请重试。{ $reason }
ui-rule-editor-condition = 条件

ui-layouts-used-in = 使用于 { $places }
ui-layouts-where-title = 在哪里使用
ui-layouts-all-areas = 所有工作区
ui-layouts-all-areas-inline = 所有工作区
ui-layouts-all-monitors = 所有显示器
ui-layouts-use-in = 用于 { $place }
ui-layouts-used-notice = { $layout } 已用于 { $place }。循环顺序未变。
ui-layouts-sample-windows = 示例窗口
ui-layouts-no-main-pane = 此布局没有主窗格：其数量和大小在这里不起作用。
ui-layouts-main-pane-not-in-use = 使用此布局后才能更改其主窗格。
ui-layouts-main-pane-size-value = { $value } %
ui-layouts-position-changed = { $layout } 已移到第 { $position } 位，共 { $count } 位。
ui-layouts-change-refused = 更改未应用。{ $reason }
ui-layouts-count-no-room-on = { $count } 个放不下：{ $output } 上的窗口需要更多空间。
ui-layouts-count-no-room = { $count } 个放不下：窗口需要更多空间。
ui-layouts-add-title = 添加到循环
ui-layouts-gallery-count = 共 { $total } 种布局，其中 { $available } 种可添加。
ui-layouts-gallery-count-custom = 共 { $total } 种布局，其中 { $available } 种可添加，另有自定义布局。
ui-layouts-add-layout = 添加布局…
# The reorder hint runs around three keycaps. Preserve the spaces that touch the keys.
ui-layouts-reorder-hint = 拖动布局可更改其位置，或在布局获得焦点时按 { $alt } + ↑ 或 ↓ 键。
ui-layouts-reorder-hint-before-alt = 拖动布局可更改其位置，或在布局获得焦点时按{ " " }
ui-layouts-reorder-hint-before-down = { " " }或{ " " }
ui-layouts-reorder-hint-after-down = { " " }键。
ui-layouts-main-area = 主区域
ui-layouts-row-label = 第 { $position } 个: { $name }
ui-layouts-all-in-cycle = 所有布局都已在循环中
ui-macos-menu-about = 关于 Tessera
ui-shortcuts-filter-clear = 清除搜索
ui-shortcuts-recording-prompt = 请按下组合键…
ui-shortcuts-recording-started = 正在录制。请按下组合键。Esc 取消。
ui-shortcut-cancel = 取消
ui-shortcut-cancel-for = 取消录制“{ $action }”的快捷键
ui-nav-result-opened = “{ $label }”位于 { $section }。
ui-test-notification-shown = 示例提示已显示在屏幕上。
ui-test-notification-sent = 示例提示已发送到系统通知。

# N-01b
ui-nav-section = 分区
ui-rules-area-empty-title = 没有工作区规则
ui-rules-area-empty-hint = 创建规则并选择“在工作区打开”。
ui-rules-exceptions-empty-title = 没有例外
ui-rules-exceptions-empty-hint = 从已打开的窗口开始：选择应用并设定处理方式。
ui-areas-create-rule-for = 为 { $app } 创建规则
ui-areas-move-selected-to = 将所选窗口移动到
ui-shortcuts-conflict-system-uses = 系统已使用该组合键。
ui-shortcuts-group-label = 显示
ui-shortcut-more-for = “{ $action }”的更多选项
ui-shortcut-needs-modifier = 组合中需包含 { $ctrl }、{ $alt } 或 { $super }。
ui-shortcuts-bases-saved = 已保存。{ $count } 个快捷键已更改。
ui-about-warning-shortcut = 快捷键冲突：{ $action }。{ $owner } 已在使用该组合。
ui-about-warning-save-failed = 上次保存失败。{ $detail }
ui-form-label = { $label }：

error-app-rule-floating-whitelist = 默认行为为保持窗口浮动时，此规则无法使窗口浮动。请将默认行为改为排列窗口，然后保存规则。
error-app-rule-unsupported = 此规则不完整，或其效果在当前会话中不可用。未作任何更改。
log-debug-hud-background-requested-before-map = 已在窗口映射前请求 HUD 背景

ui-shortcut-row-spoken = { $action }，快捷键 { $combination }
ui-shortcuts-base-key-for = { $base }，键 { $key }
ui-shortcuts-count = { $count ->
   *[other] { $count } 个快捷键
}
ui-layouts-removed = 已移除布局：{ $layout }
ui-shortcuts-empty-announcement = 未找到快捷键。请尝试其他名称或按键。

ui-rules-shadowed-warning = 较早的规则已匹配此应用程序。
ui-layouts-family-main-stack = 主区域与堆叠
ui-layouts-family-grid-columns = 网格与列
ui-layouts-family-focus-full = 焦点与全屏
ui-layouts-family-spiral-flow = 螺旋与流式
ui-shortcut-swap = 交换快捷键
ui-preferences-mcp-undo-last-action = 撤销上一次代理操作
hud-zoom-on = 焦点缩放已启用
hud-zoom-off = 焦点缩放已停用
hud-profile-switched = 配置方案：{ $profile }
hud-profile-default = 配置方案：默认
ui-rule-editor-effect-open-in-main = 在主区域中打开
ui-rule-editor-effect-sticky = 固定到所有工作区
ui-rule-editor-effect-open-fullscreen = 全屏打开

ui-command-toggle-zoom-focused = 切换焦点窗口的缩放状态
ui-command-assign-scratchpad = 将焦点窗口设为便笺窗口
ui-command-toggle-scratchpad = 显示或隐藏便笺窗口
ui-command-focus-left = 聚焦左侧窗口
ui-command-focus-right = 聚焦右侧窗口
ui-command-focus-up = 聚焦上方窗口
ui-command-focus-down = 聚焦下方窗口
ui-command-swap-left = 将焦点窗口向左交换
ui-command-swap-right = 将焦点窗口向右交换
ui-command-swap-up = 将焦点窗口向上交换
ui-command-swap-down = 将焦点窗口向下交换
ui-command-focus-previous-window = 聚焦上一个窗口
ui-command-select-previous-workspace = 切换到上一个工作区
ui-command-toggle-presentation-mode = 切换演示模式
ui-command-equalize-splits = 均分分割比例
ui-command-flip-bsp-split = 翻转 BSP 分割方向
ui-command-focus-mru-back = 聚焦上一个最近窗口
ui-command-focus-next-same-app = 聚焦同应用下一个窗口
ui-command-focus-prev-same-app = 聚焦同应用上一个窗口
ui-command-save-focused-window-rule = 为当前聚焦窗口保存规则
ui-label-smart-gaps = 智能外边距
ui-tooltip-smart-gaps = 当仅有一个平铺窗口可见或窗口处于缩放状态时折叠屏幕外边距。
ui-smart-gaps-off = 关闭
ui-smart-gaps-single-tiled = 单个平铺窗口
ui-smart-gaps-single-or-zoomed = 单窗口或缩放窗口



ui-areas-monitor-topology = 显示器拓扑
ui-areas-monitor-scope = { $monitor } 上的工作区
ui-areas-main-pane = 主窗格
ui-areas-sticky = 置顶
ui-areas-scratchpad = 便签
ui-areas-zoomed = 已缩放
ui-mouse-drag-modifier = 拖动修饰键
ui-mouse-shortcuts-link = 在快捷键中编辑
ui-about-health-title = 会话健康状态
ui-about-health-compositor = 窗口合成器
ui-about-health-shortcuts = 全局快捷键
ui-about-health-reconciliation = 窗口协调
ui-about-health-autostart = 自动启动
ui-about-health-ok = 正常
ui-about-health-compositor-attention = 需要集成
ui-about-health-compositor-unavailable = 不可用
ui-about-health-shortcuts-collision = 快捷键冲突
ui-about-health-shortcuts-unregistered = 未注册
ui-about-health-shortcuts-disconnected = 集成已断开
ui-about-health-reconciliation-warn = 检测到差异
ui-about-health-reconciliation-unknown = 未检查
ui-about-health-autostart-on = 已启用
ui-about-health-autostart-off = 已禁用
ui-about-health-autostart-unavailable = 不可用


ui-shell-tiling-paused = 窗口整理已暂停。
ui-shell-tiling-resume = 恢复
ui-nav-search-showing-of = 显示 { $shown } / { $total } 项
ui-permission-polling = 每秒自动检查一次…
ui-permission-step-1 = 1. 点击下方的“打开系统设置”或“请求访问权限”。
ui-permission-step-2 = 2. 在“隐私与安全性” → “辅助功能”中启用 Tessera。
ui-permission-step-2-override = 2. 在“隐私与安全性” → “系统与App保护覆盖”中启用 Tessera。
ui-permission-step-3 = 3. 返回此处 — Tessera 会自动检测到授权。
ui-layouts-custom-fold-summary = 自定义脚本：{ $count }
ui-layouts-custom-status-valid = 有效
ui-layouts-custom-status-error = 错误
ui-layouts-cli-new = 新建
ui-layouts-cli-check = 检查
ui-layouts-cli-watch = 监听
ui-layouts-cli-copy = 复制命令
ui-layouts-cli-title = JS 工作室
ui-layouts-cli-description = 在终端中创建、验证和监视布局脚本。
ui-layouts-cli-copied = 命令已复制到剪贴板。
ui-shortcuts-cheat-sheet = 快捷键速查
ui-shortcuts-cheat-sheet-copy = 复制 Markdown
ui-shortcuts-cheat-sheet-copied = 快捷键已复制到剪贴板。



ui-label-workspace-auto-back-and-forth = 自动返回上一个工作区
ui-workspace-auto-back-and-forth-description = 再次选择当前工作区时切换回上一个工作区。
ui-rules-verdict-chain = { $window } → { $rule } → { $outcome }



# Licence: refusals of a Pro feature and of a licence key or file, and the HUD message on losing Pro.
error-pro-required = 此功能需要 Tessera Pro。请激活许可证密钥后使用。
error-access-platform-unavailable = 此平台不提供 Tessera Pro。
ui-pro-ended = Tessera Pro 已停用。
ui-custom-layout-not-restored = 未恢复自定义布局，脚本不存在或无法读取：{ $names }
ui-custom-layout-not-restored-without-pro = 未恢复自定义布局，需要 Tessera Pro：{ $names }

# Supporter key: errors the key row shows, and the name shown when a key carries none.

# --- layout suggestions per output ---
ui-layouts-suggestion = 在 { $output } 上试用{ $layout }
ui-layouts-suggestion-apply = 使用
ui-layouts-reason-portrait = 显示器为纵向。
ui-layouts-reason-ultrawide = 这是超宽显示器。
ui-layouts-reason-super-ultrawide = 这是超级超宽显示器。
ui-layouts-reason-large = 这是大屏显示器（{ $width } 毫米）。
ui-layouts-reason-estimated = 这是大屏显示器（约 { $width } 毫米）。
ui-layouts-suggestion-dismiss = 忽略
ui-layouts-suggestions-switch = 为每台显示器建议布局
ui-layouts-suggestions-switch-help = 显示器连接或形状改变时，提供适合它的布局。在您应用之前不会有任何改变。
ui-layouts-suggestion-class-portrait = 纵向
ui-layouts-suggestion-class-ultrawide = 超宽
ui-layouts-suggestion-class-super-ultrawide = 特超宽
ui-layouts-suggestion-class-large = 大屏
ui-layouts-width-measured = 宽 { $mm } 毫米
ui-layouts-width-estimated = 约 { $mm } 毫米宽（估计）
ui-layouts-centered-max-width = 居中布局宽度
ui-layouts-centered-max-width-help = 居中布局使用的显示器宽度比例。
ui-layouts-adaptive-min-column = 最小列宽
ui-layouts-adaptive-min-column-help = 自适应列布局生成的最窄列。
ui-unit-millimeters = 毫米
hud-layout-suggestion = { $output } 的布局建议正在偏好设置中等待
error-layout-suggestion-none = 此显示器没有待处理的布局建议。

ui-preferences-license-key-label = 已有 Pro 密钥？
ui-preferences-license-remove = 移除许可证
error-profile-not-found = 配置中没有名为 { $name } 的配置方案
error-profile-invalid = 某个配置方案无效，未被使用
error-profile-overlay-key = 配置方案 { $name } 设置了 { $key }，配置方案不能更改此项，因此未使用该配置方案。
error-profile-name-empty = 该配置没有名称。
error-profile-name-long = name 最多可有 { $max } 个字符。
error-profile-name-character = name 只能包含 a 到 z、0 到 9 和“-”，不能包含“{ $got }”。
error-profile-name-taken = 前面的另一个配置已使用相同名称。
error-profile-range = { $key } 必须在 { $min } 到 { $max } 之间，不能是 { $got }。
error-profile-number = { $key } 必须是从 0 开始的整数，不能是 { $got }。
error-profile-time = { $key } 必须是 00:00 到 23:59 之间的时间，不能是 { $got }。
error-profile-day = days 只能包含 mon, tue, wed, thu, fri, sat 和 sun，不能包含 { $got }。
error-profile-same-times = from 和 to 必须是不同的时间。
error-profile-no-condition = 该配置在“when”中没有条件。
error-profile-empty = { $key } 为空。至少需要一项。
error-profile-rule-twice = 规则 { $rule } 同时位于 rules-enabled 和 rules-disabled 中。
error-profile-malformed = Tessera 无法读取 { $key } 的值。
error-profile-unknown-field = Tessera 不认识字段 { $key }。

ui-preferences-open-config-folder = 在配置文件中编辑


error-sync-off = 同步已关闭：请先选择同步文件夹
error-sync-folder-invalid = 同步文件夹必须是以完整路径给出的已有文件夹
error-sync-folder-inside-tessera = 同步文件夹不能位于 Tessera 自己的配置或状态文件夹内
error-sync-folder-unwritable = 无法读取或写入同步文件夹
error-sync-symlink = 同步文件夹中快照文件的位置是一个符号链接；Tessera 从不跟随它
error-sync-file-too-large = 同步文件夹中的一个文件过大，无法读取，因此不会同步那台电脑
error-sync-session-invalid = 同步文件夹中的一个会话文件不是有效的已保存会话，因此未采用
error-sync-snapshot-invalid = 同步文件夹中有一台电脑的设置无法读取，因此不会同步那台电脑
error-sync-file-unread = 此文件或文件夹无法读取、过大或不是文本，因此不会同步，其他电脑保留各自的版本
error-sync-file-name-taken = 此处已有另一个文件使用此名称，仅大小写不同，因此此文件只保留在其他电脑上
error-sync-file-name-refused = Windows 不允许使用此文件名，因此在其他电脑上改名之前，此文件只保留在其他电脑上
error-sync-conflict-not-found = 该键没有记录冲突

ui-folder-chooser-title = 选择文件夹…
ui-folder-chooser-failed = 无法选择同步文件夹。


ui-window-sessions-save = 保存
ui-window-sessions-restore = 恢复
ui-window-sessions-launch-missing = 启动缺少的应用
ui-window-sessions-rename = 重命名
ui-window-sessions-delete = 删除
ui-window-sessions-restored = 会话已恢复：{ $name }
error-session-not-found = 没有名为 { $name } 的已保存会话
error-session-exists = 名为 { $name } 的已保存会话已存在
error-session-corrupt = 无法读取会话文件 { $path }，因此未作更改
error-session-version = 会话文件 { $path } 由更新版本的 Tessera 保存
error-session-too-large = 会话文件 { $path } 过大，无法读取
error-session-busy = 另一个会话正在恢复；请等待其完成
error-session-selection = 请至少选择一个窗口。
error-session-name = 会话名称只能使用小写字母、数字和连字符，最多 64 个字符
error-session-write = 无法保存会话文件 { $path }；已保留之前的文件
error-session-partial = 会话 { $name } 仅部分恢复

error-access-store-unavailable = 无法在这台电脑上读取或保存席位凭据。
ui-preferences-license-deactivate = 停用这台电脑

ui-setting-on = 开
ui-setting-off = 关
ui-setting-changed = 更改 · { $label }: { $old } → { $value }
ui-setting-undone = 已撤销{ $page }: { $label } → { $value }.
ui-setting-empty = 没有可撤销的更改。
ui-restore-page = 重置此页…
ui-restore-confirm = 重置 ({ $count })
ui-restore-standard = 所有设置均为默认值。
ui-restore-count = 已更改的设置: { $count }. { $key } — { ui-toast-undo }.
ui-restore-only = 只更改以下设置:
ui-restore-rules = 不会重置您的规则。
ui-restore-done = { $page } — 已恢复默认值 ({ $count }).
ui-setting-undo-in-area = 请返回“{ $area }”以撤销此更改。
ui-setting-stale = 已保留后续更改。
ui-restore-unreadable = 请检查文件中无法读取的快捷键。
ui-setting-unbound = 无快捷键
ui-setting-cycle = 您的循环
ui-restore-safe = 不会删除规则、布局、会话或配置文件。
ui-setting-cycle-removed = 已从循环中移除“{ $name }”。
ui-setting-cycle-added = 已将“{ $name }”添加到循环。
ui-setting-cycle-moved = 已将“{ $name }”移至循环中的第 { $position } 位。


ui-command-restore-window-positions = 停止整理并将窗口放回原位
hud-windows-restored =
    窗口已放回原位
    Tessera 已停止整理窗口。
hud-windows-already =
    窗口已在原位
    Tessera 已停止整理窗口。
hud-windows-empty =
    没有可还原的窗口
    Tessera 已停止整理窗口。
hud-windows-unavailable =
    窗口尚未放回原位
    Tessera 已停止整理窗口，但暂时无法读取窗口。请稍后重试。
ui-arrange-again = 重新排列
hud-arrange-tray = 在托盘中选择“{ $entry }”。

ui-working-progress = { $name } — { $total } 个窗口中 { $placed } 个已就位
ui-working-moving = 正在移动 { $app }
ui-working-opening = 正在打开 { $app }
ui-working-checking = 正在检查缺少的窗口
ui-working-cancel = 取消
ui-working-done = 所有窗口已就位。
ui-working-stopped = 已取消。移动的窗口会留在原位。
ui-working-monitor = 显示器已断开。使用主显示器。
ui-working-closed = 已关闭，且未启用启动。
ui-working-missing = 未安装应用。
ui-working-timeout = 窗口未及时出现。
ui-working-workspace = 工作区不可用。
ui-working-failed = 无法打开或移动窗口。
ui-working-canceled = 此窗口之前已取消。
ui-working-moved-by-user = 您移动了此窗口，它会留在您放置的位置。
ui-working-retry = 重试
ui-working-license = 打开会话需要 Tessera Pro。窗口未更改，会话仍已保存。
ui-working-close = 关闭



ui-section-application-updates = 更新
ui-label-notify-new-version = 有新版本时通知我
ui-help-notify-new-version = Tessera 每天读取一次公开的版本列表，不发送任何标识符。与访问其他网站一样，服务器能看到您的互联网地址。
ui-label-running-version = 版本 { $version }
ui-button-check-new-version = 立即检查
ui-new-version-never = 尚未检查。
ui-new-version-reading = 正在检查…
ui-new-version-none = 您使用的是最新版本。
ui-new-version-failed = 无法读取版本列表。请检查网络连接后重试。
ui-new-version-available = Tessera { $version } 已发布
ui-new-version-card = 您使用的是 { $version }。更新内容页面将在浏览器中打开。
ui-button-new-version-notes = 查看更新内容
hud-new-version = 您使用的是 { $version }。Tessera 不会下载或安装任何内容。请查看“关于和诊断”。
ui-unavailable-new-version-flatpak = Tessera 的 Flatpak 版本无法访问网络，因此不会检查新版本。

error-config-paused = 修复文件后才能更改设置
error-window-stopped = Tessera 已停止排列窗口：与窗口系统失去了联系
ui-config-back = 已读取配置：平铺已恢复。Tessera 读取了修正后的文件，无需重新启动。
ui-config-off = 已读取配置。平铺仍关闭：文件中有“tiling-enabled: false”。
ui-config-paused = 已暂停平铺
ui-config-line = 配置文件第 { $line } 行有误
ui-config-setting = 配置文件中 { $setting } 的值无效
ui-config-read = 无法读取配置文件
ui-config-paused-detail = 已暂停平铺。
ui-config-unchanged = Tessera 未更改文件。
ui-config-open = 打开文件
ui-config-preferences = 打开偏好设置
ui-config-unmoved = 未移动窗口，也未更改文件。
ui-config-tray = 已暂停平铺：第 { $line } 行有误
ui-config-resumed = Tessera 已恢复平铺
ui-config-restarted = Tessera 已重新启动
ui-config-still = 窗口保持原位。
ui-config-retry = 已重新读取文件，但仍有错误。
ui-config-retry-line = 已重新读取文件。第 { $line } 行的错误仍然存在。
ui-config-detail = Tessera 无法理解此行：{ $detail }
ui-config-lost = 与窗口系统失去联系：平铺已停止。请重新启动 Tessera。
ui-config-no-contact = 失去联系
ui-config-state-paused = 已暂停
ui-config-stopped = 平铺已停止
ui-config-tray-stopped = 平铺已停止：与窗口系统失去联系
ui-config-login-read = 已暂停平铺：Tessera 无法读取配置文件
ui-config-login-setting = 已暂停平铺：{ $setting } 的值无效
ui-config-login-line = 已暂停平铺：配置文件第 { $line } 行有误


hud-problem-sizes = 无法保存窗口大小。
hud-problem-disk = 磁盘已满或文件夹不可写。
hud-problem-keys = 系统拒绝了 { $count } 个快捷键。
hud-problem-held = 其他程序可能正在使用相同的按键。
hud-spoken = Tessera：{ $text }
hud-spoken-warning = Tessera，警告：{ $text }
hud-spoken-error = Tessera，错误：{ $text }
hud-notified-error = 错误：{ $text }
hud-problem-settings = 配置文件中有 { $count } 项设置未被使用
hud-problem-first = 首次排列窗口失败。
hud-problem-start = 启动时有 { $count } 条通知
hud-problem-held-count = 演示期间有 { $count } 条通知
hud-problem-count = { $count } 条通知
hud-problem-see = 请查看“关于和诊断”。
ui-problem-view = 查看问题
ui-problem-unknown = Tessera 不认识“{ $setting }”。
ui-problem-unknown-title = 配置文件中有未知设置
ui-problem-value = Tessera 无法使用“{ $setting }”的值。
ui-problem-value-title = 配置文件中有无效的值
ui-problem-rest = { $text }其他设置有效。
ui-problem-retry = 重试
ui-problem-file = 在文件中查看
ui-problem-arrange = 重新排列
ui-problem-log = Tessera 日志
ui-problem-open = 打开日志文件夹
ui-problem-register = 重新注册
ui-problem-reread = 已修复，重新读取
ui-problem-saved = 已保存大小和布局。
ui-problem-failed = 仍无法保存。
ui-problem-registered = 已注册快捷键。
ui-problem-read = 已重新读取文件，没有错误。
ui-problem-arranged = 已排列窗口。
ui-problem-no-answer = 有窗口未及时响应。所有窗口保持原位。

ui-integration-action-enable = 开启…
ui-integration-retry = 重试…
ui-integration-result-on = 已安装并开启。
ui-integration-script-title = KWin 脚本 (KDE Plasma)
ui-integration-script-description = 让 Tessera 在 KDE Plasma Wayland 上列出、聚焦、移动窗口并调整窗口大小。只有在您提出要求时才会安装。
ui-integration-script-missing = 缺少与 KDE Plasma 的集成
ui-integration-script-question-enable = 要启用与 KDE Plasma 的集成吗？
ui-integration-script-question-install = 要安装与 KDE Plasma 的集成吗？
ui-integration-script-question-remove = 要移除与 KDE Plasma 的集成吗？
ui-integration-script-question-update = 要更新与 KDE Plasma 的集成吗？
ui-integration-script-old = 与 KDE Plasma 的集成和此版本的 Tessera 不匹配
ui-integration-script-off = 与 KDE Plasma 的集成已关闭
ui-integration-script-waiting = 正在等待 KWin 响应。
ui-integration-script-consent-install = 要将适用于 KWin 的 Tessera 脚本安装到 { $path } 吗？它让 Tessera 能在 KDE Plasma Wayland 上列出、聚焦、移动窗口并调整窗口大小。Tessera 会在 KWin 的设置 (kwinrc) 中启用它。如果已启用平铺，随后会立即排列窗口。不会更改其他任何内容。
ui-integration-shell-missing = 缺少与 GNOME 的集成
ui-integration-shell-question-enable = 要启用与 GNOME 的集成吗？
ui-integration-shell-question-install = 要安装与 GNOME 的集成吗？
ui-integration-shell-question-remove = 要移除与 GNOME 的集成吗？
ui-integration-shell-question-update = 要更新与 GNOME 的集成吗？
ui-integration-shell-old = 与 GNOME 的集成和此版本的 Tessera 不匹配
ui-integration-shell-off = 与 GNOME 的集成已关闭
ui-integration-shell-waiting = 正在等待 GNOME Shell 响应。
ui-integration-script-consent-remove = 要停用适用于 KWin 的 Tessera 脚本并删除 { $path } 吗？Tessera 将不再在 KDE Plasma Wayland 上排列窗口。
cli-kwin-script-enable-failed = KWin 没有启用它（{ $detail }）。请在系统设置的“KWin 脚本”页面中启用它。
cli-kwin-script-cleanup-warning = 某个清理步骤未能完成（{ $detail }）。请检查系统设置中的“KWin 脚本”页面。
cli-gnome-ext-next-login = 请注销后重新登录以启用它。
ui-control-unavailable-integration = Tessera 暂时无法连接窗口管理器。请在“工作区和窗口”页面查看缺少的内容。
ui-integration-paused = 窗口整理已暂停。
cli-kwin-script-next-login = 请注销后重新登录以启用它。
ui-integration-missing-detail = 缺少集成功能，Tessera 无法移动窗口。
ui-integration-old-detail = 使用已安装的版本时，Tessera 无法移动窗口。
ui-integration-off-detail = 集成功能关闭时，Tessera 无法移动窗口。
ui-integration-installing = 正在安装集成功能…
ui-integration-updating = 正在更新集成功能…
ui-integration-enabling = 正在启用集成功能…
ui-integration-install-failed = 无法安装集成功能
ui-integration-update-failed = 无法更新集成功能
ui-integration-enable-failed = 无法启用集成功能
ui-integration-tray-install = 安装集成功能…
ui-integration-tray-update = 更新集成功能…
ui-integration-tray-enable = 启用集成功能…
ui-integration-confirm-update = 更新
ui-integration-confirm-enable = 启用

ui-command-show-shortcuts = 在屏幕上显示快捷键
ui-tray-shortcuts = 屏幕快捷键
ui-panel-hold = 按住后按键
ui-panel-toggle = 打开和关闭
ui-panel-close = 关闭
ui-panel-change = 更改快捷键…
ui-panel-active = 使用中
ui-panel-title = 快捷键
ui-panel-layouts = 布局
ui-panel-windows = 窗口
ui-panel-monitors = 显示器
ui-panel-areas = 显示器和工作区
ui-panel-line-size = 主窗格：缩小 · 扩大
ui-panel-line-count = 主窗格的窗口：增加 · 减少
ui-panel-line-focus = 聚焦：上一个 · 下一个
ui-panel-line-swap = 交换：上一个 · 下一个
ui-panel-line-focus-main = 聚焦主窗口
ui-panel-line-swap-main = 与主窗口交换
ui-panel-line-float = 浮动或平铺
ui-panel-line-tiling = 开启或暂停平铺
ui-panel-line-focus-side = 聚焦：上一个 · 下一个
ui-panel-line-focus-number = { $count ->
        [2] 聚焦显示器 { $first } 或 { $last }
       *[other] 聚焦显示器 { $first } 至 { $last }
    }
ui-panel-line-move-side = 移动：上一个 · 下一个
ui-panel-line-move-number = { $count ->
        [2] 移到显示器 { $first } 或 { $last }
       *[other] 移到显示器 { $first } 至 { $last }
    }
ui-panel-line-area-side = 移到相邻工作区
ui-panel-line-area-number = { $count ->
        [2] 移到工作区 { $first } 或 { $last }
       *[other] 移到工作区 { $first } 至 { $last }
    }



ui-welcome-title = 欢迎使用 Tessera
ui-welcome-intro = Tessera 会排列打开的窗口，使它们互不遮挡。
ui-welcome-before = 之前
ui-welcome-after = 之后：{ $layout }
ui-welcome-five = 五个入门快捷键
ui-welcome-all = 所有快捷键
ui-welcome-login = 登录时打开 Tessera
ui-welcome-arrange = 排列我的窗口
ui-welcome-later = 暂不
ui-welcome-permission = 授予权限…
ui-welcome-missing = 缺少辅助功能权限
ui-welcome-missing-detail = 没有此权限，Tessera 无法移动窗口。
ui-welcome-missing-asked = 在系统设置的“隐私与安全性” → “辅助功能”中启用 Tessera。
ui-welcome-missing-asked-override = 在系统设置的“隐私与安全性” → “系统与App保护覆盖”中启用 Tessera。
ui-welcome-connecting = 正在等待窗口管理器响应。
ui-welcome-wait = 等待您的答复
ui-welcome-granted = 尚未移动任何窗口。Tessera 正在等待您的答复。
hud-tiling-left-off = Tessera 已打开，窗口排列已关闭
hud-first-arrangement = 窗口已排列
ui-welcome-tray = 托盘中的 Tessera 菜单
ui-welcome-menu = 菜单栏中的 Tessera 菜单
ui-welcome-tooltip = Tessera 正在等待您的答复以排列窗口
ui-welcome-unavailable = 登录时启动不可用。
ui-welcome-installed = 集成功能已安装
ui-welcome-relogin = 注销并重新登录以启用集成。然后打开 Tessera 来排列窗口。
ui-welcome-open = 打开欢迎窗口
ui-swap-offer-title = 此处无法交换这些窗口
ui-swap-conflict-column = { $first } 和 { $second } 无法放在同一列中。
ui-swap-conflict-row = { $first } 和 { $second } 无法放在同一行中。
ui-swap-conflict-one-column = { $app } 的窗口无法放在同一列中。
ui-swap-conflict-one-row = { $app } 的窗口无法放在同一行中。
ui-swap-conflict-anonymous = 一个应用
ui-swap-conflict-single = { $app } 无法放入分配的空间。
ui-swap-conflict-unknown = 这些窗口无法同时放在这里。
ui-swap-offer-fits = 在这个其他布局中可以放下。
ui-swap-offer-outside = 此布局不在您的循环中。
ui-swap-offer-incomplete = Tessera 无法完成其他布局的检查。
ui-swap-offer-no-fit = 其他布局都没有空间容纳这 { $count } 个窗口。
ui-swap-offer-apply = 使用此布局并交换
ui-swap-offer-dismiss = 关闭
ui-swap-offer-undo = 撤销
ui-swap-offer-receipt = { $first } 和 { $second } 已交换位置。
ui-swap-offer-receipt-one = { $app } 的窗口已交换位置。
ui-swap-offer-now = 当前
ui-swap-offer-suggested = 建议
ui-swap-offer-description-now = 当前布局：{ $layout }。
ui-swap-offer-description-suggested = 建议布局：{ $layout }。
ui-swap-offer-open-layouts = 打开布局以作出选择。

error-profile-time-missing = 时间条件缺少 { $key }。
