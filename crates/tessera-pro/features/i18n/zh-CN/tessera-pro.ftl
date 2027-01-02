error-custom-layout-invalid-request = 自定义布局请求无效
error-custom-layout-protocol-version = 自定义布局工作进程使用了不兼容的协议版本
error-custom-layout-js-exception = 自定义布局脚本运行失败
error-custom-layout-invalid-geometry = 自定义布局返回了无效的窗口几何信息
error-custom-layout-timeout = 自定义布局超出了执行时间限制
error-custom-layout-unsupported-operation = 不支持该自定义布局操作
error-custom-layout-internal = 自定义布局工作进程运行失败
error-custom-layout-sandbox-unavailable = 自定义布局操作系统沙箱不可用
ui-nav-label-pro = Pro
log-warning-custom-layout-load-failed = 无法加载自定义布局脚本
log-warning-custom-layout-too-large = 自定义布局脚本超出大小限制
log-warning-mcp-allowed-tool-unknown = 此构建无法识别所配置的允许 MCP 工具
# A window's frame cannot be evaluated by a custom layout.
error-layout-window-frame-empty = 窗口几何信息为空
# A script extends a native layout this build does not know.
error-layout-unknown-extension = 未知的原生布局扩展 { $extension }
# A script names a window this request does not carry.
error-layout-invalid-window-id = 无效的窗口 ID { $id }
# A script calls a command its layout does not expose.
error-layout-missing-command = 布局 { $layout } 未提供 { $command }
# The layout evaluation worker thread panicked.
error-layout-worker-panicked = 布局评估线程已崩溃
ui-tab-agents = AI 代理
ui-header-desc-agents = 让 Claude、Codex 或其他代理操作您的窗口。由您决定它能查看和更改什么。
ui-search-entry-agents = AI 代理 (MCP)
ui-preferences-mcp-enabled-help = 只有您在这台计算机上打开的程序才能连接。
ui-search-synonym-mcp = AI 代理 MCP 助手
ui-mcp-permission-title = 权限
ui-mcp-connect-title = 连接代理
ui-mcp-command-copied = 文本已复制。
ui-button-mcp-copy = 复制
ui-mcp-activity-title = 代理执行的操作
ui-mcp-activity-undo-title = 上次布局更改
ui-mcp-connect-format-cli = CLI 命令
ui-mcp-connect-format-json = mcpServers JSON 配置
ui-mcp-connect-format-label = 连接格式
# Pro page
ui-tab-activate = 激活
ui-header-desc-pro = 您的许可证密钥及其解锁的功能。
error-license-malformed = 此许可证密钥的格式无效。
error-license-unknown-key-id = 此许可证密钥由本版本不认识的密钥签名。请更新 Tessera 后重试。
error-license-bad-signature = 此许可证密钥的签名无效。
error-license-unsupported-version = 此许可证密钥使用了本版本不支持的格式。请更新 Tessera 后重试。
error-license-id-not-allowed = 此许可证密钥已不再被接受。
error-license-no-pro-entitlement = 此许可证密钥不包含 Tessera Pro。
error-license-too-large = 此许可证密钥过长。
error-license-file-unreadable = 无法读取许可证文件 { $path }，或其中没有有效的密钥。该文件未被更改。
error-license-file-write = 无法写入许可证文件 { $path }。
error-license-removed-meanwhile = 激活期间已从此计算机移除许可证，因此未保存密钥。要使用 Pro，请重新激活密钥。
error-license-backup-exists = 无法移开许可证文件 { $path }，因为其备份已存在。请稍后重试。
cli-license-status = Tessera Pro：{ $status ->
        [licensed] 已激活
       *[free] 未激活
    }（许可证文件 { $path }）
cli-license-mismatch = 警告：此命令读取 { $path }，发现 Tessera Pro { $status ->
        [licensed] 已激活
       *[free] 未激活
    }，与正在运行的 Tessera 不一致。两者可能使用了不同的状态文件夹。
# Pro page.
ui-pro-about-license-summary = 本程序受《Tessera 最终用户许可协议》约束。其核心是自由软件，遵循 GNU 通用公共许可证第 3 版或更高版本。第三方组件保留各自的许可证。本软件按“原样”提供，不提供任何形式的担保。
ui-pro-heading = Tessera Pro
ui-pro-description = 个人许可证。一次付费，无需订阅。
ui-pro-features-heading = Pro 解锁的功能
ui-pro-feature-custom-layouts = 自定义 JavaScript 布局
ui-pro-feature-mcp = 面向 AI 代理的 MCP 服务器
ui-pro-feature-presets = 命名布局预设
ui-pro-feature-custom-layouts-detail = 编写自己的规则来放置窗口。
ui-pro-feature-mcp-detail = 用兼容的代理和工具控制 Tessera。
ui-pro-feature-presets-detail = 保存布局组合以便再次使用。
ui-pro-feature-context-profiles-detail = 随工作情境切换设置。
ui-pro-feature-sync-detail = 通过您自己的文件夹，在所有电脑上使用相同的设置。
ui-pro-feature-window-sessions-detail = 保存当前打开的内容和每个窗口的位置，以后再全部重新打开。
ui-pro-license-heading = 您的许可证
ui-pro-status-free = 免费版：Pro 功能已锁定。
ui-pro-status-licensed = 授权给 { $name }
ui-pro-status-licensed-generic = 已授权
ui-pro-key-activate = 激活
ui-pro-remove-confirm = 从此计算机移除许可证
ui-pro-remove-effect = Pro 页面将消失，其功能将停止。不会删除任何数据。
ui-pro-buy = 购买 Pro
ui-pro-recover = 找回密钥
cli-profile-list-empty = 配置中未定义任何配置方案。
cli-profile-status-active = 当前配置方案：{ $name }
cli-profile-status-none = 没有启用的配置方案：使用基础配置。
cli-profile-status-manual = 手动选择。运行“tessera profile auto”可让条件重新选择。
cli-profile-status-automatic = 根据配置方案条件自动选择。
cli-profile-used = 配置方案 { $name } 将一直使用，直到您运行“tessera profile auto”。
cli-profile-auto = 配置方案条件重新选择当前配置方案。
# Context profiles: the Preferences page and the tray submenu.
ui-tab-profiles = 配置文件
ui-header-desc-profiles = 配置在其条件成立时更改部分设置。条件不再成立时，恢复基础配置。
ui-profiles-heading = 情境配置文件
ui-profiles-order-hint = 自动模式下，第一个条件全部成立的配置生效。移动按钮可更改顺序。
ui-profiles-use-now = 立即使用
ui-profiles-active = 当前配置文件：{ $name }
ui-profiles-default = 没有启用的配置文件：使用基础配置。
ui-profiles-invalid = 无效：{ $reason }
ui-profiles-in-use = 使用中
ui-profiles-changes = 更改 { $changes }
ui-profiles-set = { $name }：{ $value }
ui-profiles-reason = { $reason ->
        [manual] 由您选择。在您恢复自动模式之前一直有效。
        [matched] 它是列表中第一个当前条件全部成立的配置。
        [settling] 条件稳定后将应用另一个配置文件。
        [held] 另一个配置文件正在等待焦点应用稳定。
       *[none] 没有配置文件满足其全部条件。
    }
ui-profiles-fact-unknown = { $fact ->
        [outputs] 已连接的显示器
        [time] 本地时间
        [focused-app] 焦点应用
       *[network] 网络
    }在此无法读取，因此相关条件不成立。
ui-pro-feature-context-profiles = 情境配置文件
# Configuration sync through a folder: `tessera sync` and its refusals.
cli-sync-off = 同步：关闭
cli-sync-folder = 同步：开启，通过 { $folder }
cli-sync-machine = 本机：{ $label }（{ $machine }）
cli-sync-last-export = 上次导出：{ $when }
cli-sync-last-import = 上次导入：{ $when }
cli-sync-never = 从未
cli-sync-ago = { $seconds } 秒前
cli-sync-machines = 已发现的计算机：{ $machines }
cli-sync-waiting = 正在等待同步客户端：{ $machines }
cli-sync-conflict = { $key } 有冲突：本机为 { $local }，{ $label } 为 { $remote }
cli-sync-absent = （无）
cli-sync-last-error = 上次错误：{ $error }
ui-tab-sync = 同步
ui-header-desc-sync = 通过共享文件夹让每台电脑上的设置保持一致。
ui-sync-heading = 在电脑之间同步
ui-sync-description = 通过自己的文件夹在 macOS、Windows 和 Linux 上使用相同的设置。
ui-sync-folder-unset = 尚未选择文件夹
ui-sync-disable = 关闭
ui-sync-status-idle = 已是最新
ui-sync-status-waiting-client = 正在等待同步客户端送达：{ $machines }
ui-sync-take-local = 保留此值
ui-sync-take-remote = 使用 { $label } 的值
ui-sync-restored = 这些文件或文件夹已丢失，因此 Tessera 恢复了上次同步的内容。
ui-sync-conflict-notice = 没有丢失任何更改。您做出选择之前，每台电脑都会保留自己的值。两台电脑的其他更改均已应用。
ui-sync-privacy-note = 该文件夹以未加密的纯文本文件保存您的设置。已保存的会话会列出您使用的应用程序。
# Window sessions: the Preferences page, tray submenu, restore report and session file errors.
ui-tab-window-sessions = 窗口会话
ui-header-desc-window-sessions = 保存已打开的应用及每个窗口的位置，以后再恢复。
ui-window-sessions-heading = 保存当前会话
ui-window-sessions-name = 名称
ui-window-sessions-name-help = 小写字母、数字和连字符。
ui-window-sessions-launch-missing-help = 恢复时，启动已安装但未运行的应用。
ui-window-sessions-saved-heading = 已保存的会话
ui-window-sessions-empty = 没有已保存的会话
ui-window-sessions-misnamed = 未列出的文件：{ $files }。会话名称只能包含小写字母 a 到 z、数字和连字符，最多 64 个字符。
ui-window-sessions-delete-confirm = 将删除会话“{ $name }”。应用和窗口不会改变。
ui-window-sessions-entries = { $count } 个窗口
ui-window-sessions-saved-at = { $entries } · 保存于 { $date }
ui-window-sessions-report = 上次恢复：{ $name }
ui-window-sessions-outcome-placed = 已放置
ui-window-sessions-outcome-already-placed = 已在原位
ui-window-sessions-outcome-launched = 已启动并放置
ui-window-sessions-outcome-not-launchable = 未找到可启动的应用
ui-window-sessions-outcome-not-running = 未运行
ui-window-sessions-outcome-unmanaged = 不是应用程序窗口；已跳过
ui-window-sessions-outcome-timed-out = 未及时出现
ui-window-sessions-outcome-output-missing = 显示器缺失；已放置到主显示器
ui-window-sessions-outcome-workspace-unsupported = 此系统或显示器不支持工作区
ui-window-sessions-outcome-failed = 无法放置
ui-tray-restore-session = 恢复会话
cli-session-list-empty = 没有已保存的窗口会话。
error-lease-pending = 此许可证密钥需要在这台电脑上在线激活。
error-lease-too-large = 席位租约过长。
error-lease-malformed = 席位租约格式无效。请重新激活密钥。
error-lease-unknown-key-id = 席位租约使用了此版本不认识的密钥签名。请更新 Tessera。
error-lease-bad-signature = 席位租约的签名无效。请重新激活密钥。
error-lease-unsupported-version = 席位租约使用了此版本不支持的格式。请更新 Tessera。
error-lease-seat-mismatch = 席位租约属于另一台电脑或另一个席位。请重新激活密钥。
error-lease-lifetime-too-long = 席位租约的有效期超出允许范围。请重新激活密钥。
error-lease-future-issued = 席位租约的签发时间在未来。请检查系统时钟。
error-lease-expired = 席位租约已过期。请连接互联网，以便 Tessera 续期。
error-lease-clock-rollback = 系统时钟落后于上次可信时间。请校正时钟。如果时钟已经正确，请连接互联网以使用 Tessera Pro。
error-seat-damaged = 安装记录已损坏。请您重新激活密钥。
error-seat-confirm = 重新激活可能会再占用您许可证 3 个席位中的一个，您要继续吗？
ui-pro-install-yes = 是
error-seat-store-locked = 系统凭据存储已锁定。请解锁后重试。
error-seat-store-waiting = 正在等待系统凭据存储。若出现访问提示，请予以回应。
error-seat-store-denied = 无法访问系统凭据存储。请检查访问设置并重试。
error-seat-issuer-unreachable = 无法连接激活服务。请检查互联网连接后重试。
error-seat-issuer-uncertain = 激活服务未及时响应。请重试：将继续同一个请求。
error-seat-issuer-unavailable = 激活服务暂不可用。请稍后重试。
error-seat-invalid-key = 激活服务无法识别此许可证密钥。
error-seat-update-required = 此版本的 Tessera 已无法续期席位。请更新 Tessera。
error-seat-rate-limited = 激活请求过多。请几分钟后重试。
error-seat-license-inactive = 此许可证已不再有效。
error-seat-exists = 这台电脑已占用此密钥的一个席位，但本地凭据缺失。租约结束时席位会被释放；届时请重试，或使用恢复页面。
error-seat-limit-reached = 此许可证的 3 个席位均已占用。请在另一台电脑上停用 Tessera，并在其租约结束后重试，最早为 { $time }。
error-seat-cloned = 此席位已被复制到另一台电脑，因此已被暂停。请在这台电脑上重新激活密钥。
error-seat-inactive = 这台电脑的席位已被释放。请重新激活密钥以在此使用 Tessera Pro。
ui-pro-activation-note = 激活需要联网，并占用许可证 3 个席位中的一个。Tessera 每 7 天续期一次席位，也可离线使用。
ui-pro-license-waiting = 正在等待系统凭据存储或激活服务响应。系统可能会要求您解锁该存储。Tessera 会继续排列窗口。
ui-pro-lease-until = 席位租约有效期至 { $time }
ui-pro-deactivate-confirm = 释放这台电脑的席位
ui-pro-data-retained = 以前在这台电脑上用过 Pro 吗？您的会话、配置文件、自定义布局和预设仍然保留，激活后即可再次使用。
ui-pro-remove-note = 移除密钥可离线进行，但不会释放席位；请先停用，以便将席位留给另一台电脑。
cli-license-lease = 席位租约有效期至 { $time }

ui-mcp-tool-description-get-tiling-state = 当前布局、主面板比例与窗口数，以及平铺状态。
ui-mcp-tool-description-list-windows = 受管理窗口及其位置；不会公开窗口标题。
ui-mcp-tool-description-list-workspaces = 后端已知的工作区。
ui-mcp-tool-description-list-outputs = 已连接显示器的 ID 和几何信息。
ui-mcp-tool-description-get-active-window = 当前聚焦窗口；没有则为空。
ui-mcp-tool-description-get-capabilities = 运行中的后端可观察和更改的内容。
ui-mcp-tool-description-get-reconciliation = 实际观察到的窗口位置是否符合请求位置。
ui-mcp-tool-description-select-layout = 按键选择布局。
ui-mcp-tool-description-select-custom-layout = 按键选择自定义布局。
ui-mcp-tool-description-cycle-layout = 切换到下一个或上一个已配置布局。
ui-mcp-tool-description-set-main-ratio = 设置主面板比例。
ui-mcp-tool-description-adjust-main-pane = 按配置步长放大或缩小主面板。
ui-mcp-tool-description-focus-direction = 聚焦指定方向的相邻窗口。
ui-mcp-tool-description-swap-direction = 与指定方向的相邻窗口交换聚焦窗口。
ui-mcp-tool-description-focus-main = 聚焦主面板。
ui-mcp-tool-description-swap-main = 将聚焦窗口与主面板交换，或恢复原状。
ui-mcp-tool-description-swap-windows = 按 ID 交换两个窗口。位于不同显示器上的两个平铺窗口也会互换显示器。
ui-mcp-tool-description-move-window-to-output = 将窗口移动到另一台显示器。
ui-mcp-tool-description-throw-focused-to-workspace = 将聚焦窗口移到指定工作区。
ui-mcp-tool-description-set-tiling = 开启或关闭平铺。
ui-mcp-tool-description-focus-window = 按 ID 聚焦窗口。
ui-mcp-tool-description-set-window-floating = 设置窗口浮动状态。
ui-mcp-tool-description-set-window-sticky = 在所有工作区显示窗口。
ui-mcp-tool-description-move-window-to-workspace = 将窗口移到指定工作区。
ui-mcp-tool-description-restore-last-arrangement = 恢复代理上次更改前的窗口布局。
ui-mcp-tool-description-assign-scratchpad = 将聚焦窗口指定为浮动便笺窗口。
ui-mcp-tool-description-toggle-scratchpad = 显示或隐藏已指定的便笺窗口。
ui-mcp-tool-description-toggle-zoom-focused = 放大或还原聚焦的平铺窗口。
ui-mcp-tool-description-focus-previous-window = 聚焦上一个聚焦过的窗口。
ui-mcp-tool-description-select-previous-workspace = 返回上一个活动工作区。
ui-mcp-tool-description-toggle-presentation-mode = 切换演示模式：静音 HUD、隐藏便笺窗口并应用智能间距。
ui-mcp-tool-description-list-presets = 列出已保存的布局预设。
ui-mcp-tool-description-save-preset = 将当前工作区布局保存为命名预设。
ui-mcp-tool-description-apply-preset = 将已保存预设应用到当前工作区。
ui-mcp-tool-description-equalize-splits = 将面板和分割比例重置为相等默认值。
ui-mcp-tool-description-flip-bsp-split = 翻转聚焦 BSP 分割方向。
ui-mcp-tool-description-set-main-pane-count = 设置主面板窗口数量。
ui-mcp-tool-description-focus-same-app = 聚焦同一应用的下一个或上一个窗口。
ui-mcp-tool-description-save-focused-window-rule = 为聚焦窗口保存浮动或平铺规则。
ui-mcp-tool-description-apply-batch = 原子应用最多 8 条状态变更命令。
ui-mcp-tool-description-session-rules = 浮动规则和工作区规则；窗口标题模式会被隐藏。
ui-mcp-tool-description-config-current = 当前生效的偏好设置。
ui-profiles-automatic = 自动选择配置文件
ui-sync-folder = 文件夹
ui-sync-now = 立即同步
ui-sync-conflicts = 两台电脑均有更改
ui-pro-feature-window-sessions = 窗口会话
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
ui-sync-change = 更换文件夹…
ui-sync-start = 选择云服务已在复制的文件夹即可开始同步。
ui-sync-saved = 上次保存于 { $date }
ui-sync-update-other = 请在那台电脑上更新 Tessera。在此之前不会与其交换数据，也不会丢失任何内容。
ui-sync-retire = 不再使用那台电脑？请删除 { $path } 中以 { $id } 开头的文件夹。
ui-sync-newer = 使用较新版本的 Tessera
ui-sync-received = { $minutes } 分钟前收到最新更改
ui-sync-unreachable = Tessera 找不到文件夹
ui-sync-missing-detail = 设置仍然有效，文件夹恢复后会同步更改。
ui-sync-retry = 重新查找
ui-sync-out-of-reach = 无法访问
ui-sync-wait-folder = 正在等待文件夹
ui-sync-update-here = 请在此电脑上更新 Tessera。在此之前不会交换数据，也不会丢失任何内容。
ui-sync-wait-update = 正在等待其他电脑更新
ui-sync-computers = 电脑
ui-sync-alone = 请在另一台使用 Tessera Pro 的电脑上选择同一个文件夹。
ui-sync-gap = 窗口间距
ui-sync-layouts = 布局和循环顺序
ui-sync-cycle = 您的布局循环
ui-sync-this = 此电脑 · { $status }
ui-sync-choice = 请为两台电脑上都更改过的设置选择要保留的值
ui-sync-macos = macOS
ui-sync-windows = Windows
ui-sync-linux = Linux
ui-sync-control = Control
ui-sync-option = Option
ui-sync-shift = Shift
ui-sync-command = Command
ui-sync-shortcuts-note = 基础组合键 1 会在每个系统上使用相应的按键：
ui-sync-monitors-note = 使用哪些显示器及各自的布局
ui-sync-edges-note = 此电脑和每台显示器各自的距离
ui-sync-style-note = 每个系统都有自己的样式
ui-sync-tiling-note = 在此处开启或关闭不会影响其他电脑
ui-sync-unknown = 未知布局
ui-sync-unknown-id = 未知布局（{ $id }）
ui-sync-empty-cycle = 无布局
ui-sync-size = { $value } { $unit }
ui-sync-alone-title = 还没有其他电脑
ui-sync-here = 此处：{ $value }
ui-sync-there = { $label }：{ $value }
ui-sync-removed = 此处省略了无法显示的字符。保存的值仍保留这些字符。
ui-sync-shared = 同步到所有电脑
ui-sync-rules = 窗口规则
ui-sync-shortcuts = 快捷键
ui-sync-sessions = 窗口会话和情境配置
ui-sync-local = 仅保留在此电脑上
ui-sync-monitors = 显示器
ui-sync-edges = 与屏幕边缘的距离
ui-sync-style = 偏好设置样式
ui-sync-tiling = 排列窗口
ui-sync-paths = 文件夹和文件路径
ui-sync-permissions = 许可证密钥和代理权限
ui-mcp-action-apply-batch = 合并更改
ui-mcp-action-list-windows = 查看窗口但不含标题
ui-mcp-action-get-active-window = 查看当前窗口
ui-mcp-action-focus-window = 聚焦窗口
ui-mcp-action-focus-direction = 聚焦相邻窗口
ui-mcp-action-focus-main = 聚焦主区域
ui-mcp-action-focus-previous-window = 返回上一个窗口
ui-mcp-action-focus-same-app = 聚焦同一应用的其他窗口
ui-mcp-action-swap-direction = 与相邻窗口交换
ui-mcp-action-swap-main = 与主区域交换
ui-mcp-action-swap-windows = 交换两个窗口
ui-mcp-action-set-window-floating = 浮动或平铺窗口
ui-mcp-action-set-window-sticky = 固定在所有工作区
ui-mcp-action-toggle-zoom-focused = 放大当前窗口
ui-mcp-action-assign-scratchpad = 收入抽屉
ui-mcp-action-toggle-scratchpad = 显示或隐藏抽屉
ui-mcp-action-get-tiling-state = 查看当前布局
ui-mcp-action-list-presets = 查看预设
ui-mcp-action-get-reconciliation = 检查窗口位置
ui-mcp-action-select-layout = 选择布局
ui-mcp-action-select-custom-layout = 选择自定义布局
ui-mcp-action-cycle-layout = 切换布局
ui-mcp-action-apply-preset = 应用保存的排列
ui-mcp-action-set-main-ratio = 设置主区域大小
ui-mcp-action-adjust-main-pane = 调整主区域
ui-mcp-action-set-main-pane-count = 设置主区域窗口数
ui-mcp-action-equalize-splits = 统一大小
ui-mcp-action-flip-bsp-split = 旋转分割线
ui-mcp-action-restore-last-arrangement = 撤销代理的上次更改
ui-mcp-action-list-workspaces = 查看工作区
ui-mcp-action-list-outputs = 查看显示器
ui-mcp-action-move-window-to-output = 移到其他显示器
ui-mcp-action-move-window-to-workspace = 移到其他工作区
ui-mcp-action-throw-focused-to-workspace = 发送当前窗口到工作区
ui-mcp-action-select-previous-workspace = 返回上一个工作区
ui-mcp-action-session-rules = 查看规则
ui-mcp-action-config-current = 查看偏好设置
ui-mcp-action-get-capabilities = 查看系统能力
ui-mcp-action-save-focused-window-rule = 创建窗口规则
ui-mcp-action-save-preset = 保存排列
ui-mcp-action-set-tiling = 开启或关闭平铺
ui-mcp-action-toggle-presentation-mode = 演示模式
ui-mcp-subject-windows = 窗口
ui-mcp-subject-layouts = 布局
ui-mcp-subject-places = 工作区和显示器
ui-mcp-subject-settings = Tessera 设置
ui-mcp-subject-monitors = 显示器
ui-mcp-level-none = 无
ui-mcp-level-see = 查看
ui-mcp-level-change = 更改
ui-mcp-tools-title = 代理可以执行的操作
ui-mcp-enabled-off = 已关闭，任何代理都无法连接 Tessera。
ui-mcp-all-see = 代理可以查看这些项目，但不能进行任何更改。
ui-mcp-all-see-off = 开启后，代理可以查看这些项目，但不能进行任何更改。
ui-mcp-change-subject = 代理可以查看和更改：{ $subject }。
ui-mcp-change-off = 开启后，代理可以查看和更改：{ $subject }。
ui-mcp-see-subject = 代理只能查看：{ $subject }。
ui-mcp-see-off = 开启后，代理只能查看：{ $subject }。
ui-mcp-only-see = 只能查看：{ $subject }。
ui-mcp-no-subject = 无法访问：{ $subject }。
ui-mcp-exceptions = 有例外：{ $subject }。
ui-mcp-partial = 仅允许部分操作：共 { $total } 项，允许 { $count } 项。
ui-mcp-word-windows = 窗口
ui-mcp-windows-none = 无法查看您的窗口。
ui-mcp-windows-see = 可以查看打开了哪些窗口，但看不到标题。
ui-mcp-windows-change = 可以查看、聚焦、交换、放大和收起窗口。
ui-mcp-word-layouts = 布局
ui-mcp-layouts-none = 无法查看当前布局。
ui-mcp-layouts-see = 可以查看当前布局和预设。
ui-mcp-layouts-change = 可以查看和切换布局并调整大小。
ui-mcp-word-places = 工作区和显示器
ui-mcp-places-none = 无法查看您的工作区和显示器。
ui-mcp-places-see = 可以查看有哪些可用项。
ui-mcp-places-change = 可以查看它们并在其间移动窗口。
ui-mcp-word-settings = 设置
ui-mcp-settings-none = 无法查看您的设置。
ui-mcp-settings-see = 可以查看您的规则和偏好设置。
ui-mcp-settings-change = 可以查看它们，创建永久保存的规则和预设，并暂停平铺。
ui-mcp-word-monitors = 显示器
ui-mcp-monitors-none = 无法查看您的显示器。
ui-mcp-monitors-change = 可以查看显示器并在显示器之间移动窗口。
ui-mcp-keep-one = 请保留一项权限。要禁止所有访问，请关闭上方开关。
ui-mcp-batch-help = 最多 8 项允许的更改，不含自定义布局和撤销。
ui-mcp-unknown-title = 未知名称
ui-mcp-no-access = 无访问权限
ui-mcp-remove = 移除
ui-mcp-undo = 撤销
ui-mcp-undone = 已撤销
ui-mcp-retry = 重试
ui-mcp-choose = 选择代理并复制文本。
ui-mcp-connect-button = 连接代理…
ui-mcp-which = 您使用哪个代理？
ui-mcp-other = 其他代理
ui-mcp-terminal = 在终端中运行。
ui-mcp-open-claude = 打开新的 Claude Code 会话。
ui-mcp-open-codex = 打开新的 Codex 会话。
ui-mcp-file = 在 Claude 中打开设置、开发者、编辑配置。将此内容添加到文件。
ui-mcp-open-desktop = 完全退出 Claude 后重新打开。
ui-mcp-server = 粘贴到代理的 MCP 服务器设置中。
ui-mcp-restart = 重启代理。
ui-mcp-keep-others = 如果已有 mcpServers，只添加“tessera”部分，保留其他项。
ui-mcp-path-refused = Tessera 所在文件夹的路径包含以下符号之一：$ ` % “ ” „。Windows 终端会改变这些符号，因此没有可复制的命令。请将 Tessera 移到不含这些符号的文件夹。
ui-mcp-check = 检查连接请运行
ui-mcp-active = 已启用

ui-mcp-none-connected = 没有已连接的代理
ui-mcp-connected = 已连接：{ $names }
ui-mcp-away = { $name } 未连接，上次联系是{ $time }。使用时会重新连接。
ui-mcp-reported = 名称由各代理自行提供。
ui-mcp-another = 连接其他代理…
ui-mcp-unnamed = 未命名代理
ui-mcp-now = 刚刚
ui-mcp-minutes = { $count } 分钟前
ui-mcp-wait = 正在等待连接。连接后会在此显示。
ui-mcp-arrived = { $name } 已连接。可以关闭此窗口。

ui-mcp-recent = 最近 { $count } 项操作
ui-mcp-see-all = 查看全部…
ui-mcp-done = 已完成
ui-mcp-no-change = 无需更改
ui-mcp-refused = 已拒绝
ui-mcp-unconfirmed = 未确认
ui-mcp-history = 代理活动
ui-mcp-history-note = Tessera 启动后最近的 50 项操作。不会保留窗口标题。
ui-mcp-kept = 您之后的更改会保留。
ui-mcp-refused-count = { $count }项被拒绝

ui-working-open = 打开
ui-working-set = 设置快捷键
ui-working-change = 更改
ui-working-remove = 移除
ui-working-choose = 保存当前打开的窗口…
ui-working-windows = 打开的窗口
ui-working-windows-help = 选择要加入会话的窗口。
ui-working-none = 没有可保存的打开窗口。
ui-working-set-for = 为“{ $name }”设置快捷键
ui-working-change-for = 更改“{ $name }”的快捷键
ui-working-remove-for = 移除“{ $name }”的快捷键
ui-working-pick = 选择窗口
ui-working-one = 保存 1 个窗口
ui-working-save = 保存 { $count } 个窗口
ui-working-replace = 保存会替换窗口并保留快捷键。
ui-working-space = 会话使用当前工作区。
ui-working-refused = 系统拒绝了此快捷键。



ui-pe-new = 新建配置…
ui-pe-edit = 编辑配置
ui-pe-fix = 修复…
ui-pe-up = 上移
ui-pe-down = 下移
ui-pe-file = 查看配置文件
ui-pe-empty = 尚无配置。从当前显示器、布局和间距开始。
ui-pe-name = 名称
ui-pe-slug = 文件中 · { $value }
ui-pe-when = 满足以下所有条件时
ui-pe-connected = 显示器 { $value } 已连接
ui-pe-missing = 显示器 { $value } 未连接
ui-pe-monitors = 已连接显示器
ui-pe-net = 网络
ui-pe-network = 网络 · { $value }
ui-pe-mac = macOS 隐藏 Wi-Fi 名称。此接口的任何网络均可。
ui-pe-windows = Tessera 无法在 Windows 上读取网络。
ui-pe-offline = 无可用网络
ui-pe-app = 当前应用
ui-pe-time = 时段
ui-pe-from = 开始 (hh:mm)
ui-pe-to = 结束 (hh:mm)
ui-pe-mon = 周一
ui-pe-tue = 周二
ui-pe-wed = 周三
ui-pe-thu = 周四
ui-pe-fri = 周五
ui-pe-sat = 周六
ui-pe-sun = 周日
ui-pe-changes = 更改内容
ui-pe-layout = { $value } 的布局
ui-pe-gap = 窗口间距 (px)
ui-pe-pad = 屏幕边距 (px)
ui-pe-kept = 文件中手动编写的内容
ui-pe-unknown = Tessera 无法识别这些字段。保存后，它们会变成文件中的注释：
ui-pe-preview = 写入文件的内容
ui-pe-save = 保存配置
ui-pe-delete = 删除配置
ui-pe-confirm = 删除“{ $value }”？
ui-pe-warning = 也会删除手动设置。
ui-pe-failed = 未更改。{ $value }
ui-pe-now = 正在生效
ui-pe-true = 条件已满足
ui-pe-false = 未满足条件
ui-pe-manual = 条件未满足，已手动选择
ui-pe-first = “{ $value }” 优先
ui-pe-because = { $verdict }：{ $reasons }。
ui-pe-and = { $first }，且{ $next }
ui-pe-comma = { $first }，{ $next }
ui-pe-is-connected =
    { $count ->
        [one] { $names } 已连接
       *[other] { $names } 已连接
    }
ui-pe-not-connected =
    { $count ->
        [one] { $names } 未连接
       *[other] { $names } 未连接
    }
ui-pe-none-connected = { $names } 均未连接
ui-pe-at-least = 已连接 { $count } 台显示器，至少需要 { $limit } 台
ui-pe-at-most = 已连接 { $count } 台显示器，最多允许 { $limit } 台
ui-pe-in-time = { $now } 在 { $range } 之内
ui-pe-out-of-time = { $now } 不在 { $range } 之内
ui-pe-moment = { $day } { $time }
ui-pe-range = { $from }–{ $to }（{ $days }）
ui-pe-every-day = 每天
ui-pe-weekdays = 周一至周五
ui-pe-in-focus = { $name } 处于焦点
ui-pe-not-in-focus = { $name } 未处于焦点
ui-pe-on-network = 网络为 { $name }
ui-pe-other-network = 网络不是 { $name }
ui-pe-on-interface = 网络经由 { $name }
ui-pe-other-interface = 网络未经由 { $name }
ui-pe-no-network = 无网络
ui-pe-name-hidden = macOS 不提供 Wi-Fi 名称（{ $name }）
ui-pe-name-unread = Tessera 无法在此系统上读取 Wi-Fi 名称（{ $name }）
ui-pe-unread = { $fact }（{ $reason }）
ui-pe-known = 已知
ui-pe-pending = 尚未检测
ui-pe-permission = 缺少权限
ui-pe-service = 服务不可用
ui-pe-unsupported = 当前系统不支持
ui-pe-need-name = 请输入名称。
ui-pe-long = 最多 64 个字符。
ui-pe-duplicate = 名称已使用。
ui-pe-bad-time = 起止时间必须不同。
ui-pe-need-day = 至少选择一天。
ui-pe-need-when = 至少选择一个条件。
ui-pe-need-set = 至少选择一项更改。
ui-pe-bad-px = 间距须在 0 到 100 px 之间。
ui-pe-invalid = 检查手动设置。

ui-pe-range-overnight = 从{ $days }的 { $from } 到次日 { $to }

ui-pe-in-range = 当前时间在 { $range } 之内

ui-pe-out-of-range = 当前时间不在 { $range } 之内
