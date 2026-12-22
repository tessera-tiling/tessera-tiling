# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_tessera_global_optspecs
    string join \n h/help V/version preferences autostart preferences-window page= debug-info include-apps log v/verbose json tiling-enabled tiling-disabled window-margins no-window-margins window-max-count= window-margin-size=
end

function __fish_tessera_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_tessera_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_tessera_using_subcommand
    set -l cmd (__fish_tessera_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c tessera -n "__fish_tessera_needs_command" -l page -r
complete -c tessera -n "__fish_tessera_needs_command" -l window-max-count -r -f
complete -c tessera -n "__fish_tessera_needs_command" -l window-margin-size -r -f
complete -c tessera -n "__fish_tessera_needs_command" -s h -l help
complete -c tessera -n "__fish_tessera_needs_command" -s V -l version
complete -c tessera -n "__fish_tessera_needs_command" -l preferences
complete -c tessera -n "__fish_tessera_needs_command" -l autostart
complete -c tessera -n "__fish_tessera_needs_command" -l preferences-window
complete -c tessera -n "__fish_tessera_needs_command" -l debug-info
complete -c tessera -n "__fish_tessera_needs_command" -l include-apps
complete -c tessera -n "__fish_tessera_needs_command" -l log
complete -c tessera -n "__fish_tessera_needs_command" -s v -l verbose
complete -c tessera -n "__fish_tessera_needs_command" -l json
complete -c tessera -n "__fish_tessera_needs_command" -l tiling-enabled
complete -c tessera -n "__fish_tessera_needs_command" -l tiling-disabled
complete -c tessera -n "__fish_tessera_needs_command" -l window-margins
complete -c tessera -n "__fish_tessera_needs_command" -l no-window-margins
complete -c tessera -n "__fish_tessera_needs_command" -f -a "service"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "debug"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "gnome-extension"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "kwin-script"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "layout"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "config"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "sync"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "do"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "profile"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "session"
complete -c tessera -n "__fish_tessera_needs_command" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "uninstall"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "start"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "stop"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "enable"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "disable"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "reload"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "restart"
complete -c tessera -n "__fish_tessera_using_subcommand service; and not __fish_seen_subcommand_from install uninstall status start stop enable disable reload restart help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from install" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from install" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from install" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from install" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from install" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from uninstall" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from uninstall" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from uninstall" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from uninstall" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from uninstall" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from status" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from status" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from status" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from status" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from status" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from start" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from start" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from start" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from start" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from start" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from stop" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from stop" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from stop" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from stop" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from stop" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from enable" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from enable" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from enable" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from enable" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from enable" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from disable" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from disable" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from disable" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from disable" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from disable" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from reload" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from reload" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from reload" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from reload" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from reload" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from restart" -l json
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from restart" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from restart" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from restart" -l log
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from restart" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "uninstall"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "start"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "stop"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "enable"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "disable"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "reload"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "restart"
complete -c tessera -n "__fish_tessera_using_subcommand service; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -l include-unmanaged
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -l redact-window-titles
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -l json
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -f -a "windows"
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -f -a "apps"
complete -c tessera -n "__fish_tessera_using_subcommand debug; and not __fish_seen_subcommand_from windows apps help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from windows" -l include-unmanaged
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from windows" -l redact-window-titles
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from windows" -l json
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from windows" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from windows" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from windows" -l log
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from windows" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from apps" -l include-unmanaged
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from apps" -l json
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from apps" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from apps" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from apps" -l log
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from apps" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from help" -f -a "windows"
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from help" -f -a "apps"
complete -c tessera -n "__fish_tessera_using_subcommand debug; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -f -a "remove"
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and not __fish_seen_subcommand_from install remove status help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from install" -l yes
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from install" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from install" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from install" -l log
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from install" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from remove" -l yes
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from remove" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from remove" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from remove" -l log
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from remove" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from status" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from status" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from status" -l log
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from status" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from help" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from help" -f -a "remove"
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand gnome-extension; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -f -a "remove"
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and not __fish_seen_subcommand_from install remove status help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from install" -l yes
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from install" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from install" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from install" -l log
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from install" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from remove" -l yes
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from remove" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from remove" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from remove" -l log
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from remove" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from status" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from status" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from status" -l log
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from status" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from help" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from help" -f -a "remove"
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand kwin-script; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -l json
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -f -a "new"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -f -a "check"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -f -a "watch"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -f -a "suggest"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and not __fish_seen_subcommand_from new check watch suggest help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from new" -l json
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from new" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from new" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from new" -l log
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from new" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from check" -l json
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from check" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from check" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from check" -l log
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from check" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from watch" -l json
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from watch" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from watch" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from watch" -l log
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from watch" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from suggest" -l output -r
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from suggest" -l apply
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from suggest" -l json
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from suggest" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from suggest" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from suggest" -l log
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from suggest" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from help" -f -a "new"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from help" -f -a "check"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from help" -f -a "watch"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from help" -f -a "suggest"
complete -c tessera -n "__fish_tessera_using_subcommand layout; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -l json
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -f -a "doctor"
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -f -a "diff"
complete -c tessera -n "__fish_tessera_using_subcommand config; and not __fish_seen_subcommand_from doctor diff help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from doctor" -l json
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from doctor" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from doctor" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from doctor" -l log
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from doctor" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from diff" -l json
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from diff" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from diff" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from diff" -l log
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from diff" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from help" -f -a "doctor"
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from help" -f -a "diff"
complete -c tessera -n "__fish_tessera_using_subcommand config; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -f -a "set-folder"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -f -a "disable"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -f -a "now"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -f -a "resolve"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and not __fish_seen_subcommand_from status set-folder disable now resolve help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from status" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from status" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from status" -l log
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from status" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from set-folder" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from set-folder" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from set-folder" -l log
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from set-folder" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from disable" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from disable" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from disable" -l log
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from disable" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from now" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from now" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from now" -l log
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from now" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from resolve" -l take -r -f -a "local\t''
remote\t''"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from resolve" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from resolve" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from resolve" -l log
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from resolve" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from help" -f -a "set-folder"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from help" -f -a "disable"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from help" -f -a "now"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from help" -f -a "resolve"
complete -c tessera -n "__fish_tessera_using_subcommand sync; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand do" -l json
complete -c tessera -n "__fish_tessera_using_subcommand do" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand do" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand do" -l log
complete -c tessera -n "__fish_tessera_using_subcommand do" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -l json
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -f -a "list"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -f -a "use"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -f -a "auto"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and not __fish_seen_subcommand_from list status use auto help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from list" -l json
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from list" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from list" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from list" -l log
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from list" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from status" -l json
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from status" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from status" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from status" -l log
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from status" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from use" -l json
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from use" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from use" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from use" -l log
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from use" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from auto" -l json
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from auto" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from auto" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from auto" -l log
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from auto" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from help" -f -a "list"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from help" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from help" -f -a "use"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from help" -f -a "auto"
complete -c tessera -n "__fish_tessera_using_subcommand profile; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -l json
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -l log
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -f -a "save"
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -f -a "restore"
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -f -a "list"
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -f -a "show"
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -f -a "delete"
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -f -a "rename"
complete -c tessera -n "__fish_tessera_using_subcommand session; and not __fish_seen_subcommand_from save restore list show delete rename help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from save" -l replace
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from save" -l json
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from save" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from save" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from save" -l log
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from save" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from restore" -l no-launch
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from restore" -l json
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from restore" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from restore" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from restore" -l log
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from restore" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from list" -l json
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from list" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from list" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from list" -l log
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from list" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from show" -l json
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from show" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from show" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from show" -l log
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from show" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from delete" -l force
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from delete" -l json
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from delete" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from delete" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from delete" -l log
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from delete" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from rename" -l json
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from rename" -s h -l help
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from rename" -s V -l version
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from rename" -l log
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from rename" -s v -l verbose
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from help" -f -a "save"
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from help" -f -a "restore"
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from help" -f -a "list"
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from help" -f -a "show"
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from help" -f -a "delete"
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from help" -f -a "rename"
complete -c tessera -n "__fish_tessera_using_subcommand session; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "service"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "debug"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "gnome-extension"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "kwin-script"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "layout"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "config"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "sync"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "do"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "profile"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "session"
complete -c tessera -n "__fish_tessera_using_subcommand help; and not __fish_seen_subcommand_from service debug gnome-extension kwin-script layout config sync do profile session help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "uninstall"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "start"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "stop"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "enable"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "disable"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "reload"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from service" -f -a "restart"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from debug" -f -a "windows"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from debug" -f -a "apps"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from gnome-extension" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from gnome-extension" -f -a "remove"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from gnome-extension" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from kwin-script" -f -a "install"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from kwin-script" -f -a "remove"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from kwin-script" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from layout" -f -a "new"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from layout" -f -a "check"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from layout" -f -a "watch"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from layout" -f -a "suggest"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from config" -f -a "doctor"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from config" -f -a "diff"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from sync" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from sync" -f -a "set-folder"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from sync" -f -a "disable"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from sync" -f -a "now"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from sync" -f -a "resolve"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from profile" -f -a "list"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from profile" -f -a "status"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from profile" -f -a "use"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from profile" -f -a "auto"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from session" -f -a "save"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from session" -f -a "restore"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from session" -f -a "list"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from session" -f -a "show"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from session" -f -a "delete"
complete -c tessera -n "__fish_tessera_using_subcommand help; and __fish_seen_subcommand_from session" -f -a "rename"
