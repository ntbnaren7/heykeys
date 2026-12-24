#!/bin/bash
# HeyKeys for the Mac. This installs it, and once installed it is the "heykeys" command:
#
#   curl -fsSL https://raw.githubusercontent.com/ntbnaren7/heykeys/main/install.sh | bash
#
# Everything goes in your own user folder, so it never asks for a password. Only installing, "check" and "update"
# use the internet, and only to read this project's releases on GitHub.
# Keep this file plain ASCII, and working in the bash 3.2 that every Mac has.

ID=app.heykeys.desktop
RELEASES="${HEYKEYS_RELEASES:-https://github.com/ntbnaren7/heykeys/releases}"
FOLDER="${HOME:?}/.heykeys"
DATA="$HOME/Library/Application Support/HeyKeys"
MARK='# HeyKeys'
REGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
stage=

if [ -t 1 ]; then yellow=$'\033[33m' green=$'\033[32m' red=$'\033[31m' plain=$'\033[0m'; else yellow='' green='' red='' plain=''; fi

fail() { printf '\n  %s%s%s\n\n' "$red" "$1" "$plain" >&2; exit 1; }
fact() { /usr/libexec/PlistBuddy -c "Print :$2" "$1/Contents/Info.plist" 2>/dev/null; }
ours() { [ "$(fact "$1" CFBundleIdentifier)" = "$ID" ]; }
installed() { fact "$app" CFBundleShortVersionString; }
running() { pgrep -u "$UID" -x HeyKeys > /dev/null; }
tidy() { if [ -n "$stage" ]; then rm -rf "$stage"; fi; }

# A copy that was already put in the shared Applications folder is updated there.
find_app() {
    app="$HOME/Applications/HeyKeys.app"
    if ! ours "$app" && ours /Applications/HeyKeys.app && [ -w /Applications ] && [ -w /Applications/HeyKeys.app ]; then app=/Applications/HeyKeys.app; fi
}

get() { curl -fsSL --retry 2 --connect-timeout 15 -o "$2" "$1" || fail "Could not download $1. Check your connection and try again."; }

# Reads the version, and the SHA-256 of each file, that the newest release has.
get_latest() {
    list="$(curl -fsSL --retry 2 --connect-timeout 15 "$RELEASES/latest/download/heykeys.json")" || fail 'Could not reach the releases on GitHub. Check your connection and try again.'
    latest="$(printf '%s\n' "$list" | sed -n 's/.*"version": *"\([0-9]*\.[0-9]*\.[0-9]*\)".*/\1/p')"
    [ -n "$latest" ] || fail 'The release list could not be read.'
}
hash_of() { printf '%s\n' "$list" | sed -n "s/.*\"$1\": *\"\([0-9a-f]\{64\}\)\".*/\1/p"; }

# Whether version $1 is newer than version $2.
newer() {
    local a b
    IFS=. read -r -a a <<< "$1"
    IFS=. read -r -a b <<< "$2"
    for at in 0 1 2; do
        if [ "${a[at]:-0}" -ne "${b[at]:-0}" ]; then [ "${a[at]:-0}" -gt "${b[at]:-0}" ]; return; fi
    done
    return 1
}

# Asks HeyKeys to quit, so that it saves its settings. Only a copy that ignores that is stopped.
close_app() {
    running || return 1
    if [ -x "$app/Contents/MacOS/HeyKeys" ]; then "$app/Contents/MacOS/HeyKeys" --quit; fi
    for signal in TERM KILL ''; do
        for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do running || return 0; sleep 0.2; done
        if [ -n "$signal" ]; then pkill "-$signal" -u "$UID" -x HeyKeys; fi
    done
    fail 'HeyKeys is still open and would not quit. Quit it from the top of the screen, then try again.'
}

# The files that a terminal reads when it starts, and that may hold our line.
profiles() { printf '%s\n' "${ZDOTDIR:-$HOME}/.zshrc" "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; }

# Adds one marked line to the file that the user's own shell reads.
join_path() {
    local file line='export PATH="$HOME/.heykeys/bin:$PATH" '"$MARK"
    case "${SHELL##*/}" in
        zsh) file="${ZDOTDIR:-$HOME}/.zshrc" ;;
        bash) for file in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile" "$HOME/.bash_profile"; do if [ -f "$file" ]; then break; fi; done ;;
        fish)
            mkdir -p "$HOME/.config/fish/conf.d"
            printf 'fish_add_path --path "$HOME/.heykeys/bin" %s\n' "$MARK" > "$HOME/.config/fish/conf.d/heykeys.fish"
            return ;;
        *) printf '  Add %s to your PATH to use the heykeys command.\n' "$FOLDER/bin"; return ;;
    esac
    if grep -qF "$line" "$file" 2>/dev/null; then return; fi
    # The last line of the file may not have ended.
    if [ -s "$file" ] && [ -n "$(tail -c 1 "$file")" ]; then printf '\n' >> "$file"; fi
    printf '%s\n' "$line" >> "$file" || printf '  Add %s to your PATH to use the heykeys command.\n' "$FOLDER/bin"
}

leave_path() {
    local file kept
    rm -f "$HOME/.config/fish/conf.d/heykeys.fish"
    profiles | while IFS= read -r file; do
        grep -q "\.heykeys/bin.*$MARK\$" "$file" 2>/dev/null || continue
        # Written into the same file, which may be a link to somewhere else. The dot keeps empty lines at the end.
        kept="$(sed "/\.heykeys\/bin.*$MARK\$/d" "$file"; printf .)" && printf '%s' "${kept%.}" > "$file"
    done
}

# macOS ties Input Monitoring to one exact build. After an update the old permission still looks switched on in System
# Settings, but does nothing, so it is taken back and HeyKeys asks again.
forget_permission() { tccutil reset "$1" "$ID" > /dev/null 2>&1; }

install_app() {
    local name place script="$FOLDER/bin/heykeys"
    place="$(dirname "$app")"
    if [ -e "$app" ] && ! ours "$app"; then fail "Something else is at $app. Move it away, then try again."; fi
    [ -n "$(hash_of HeyKeys-macOS.zip)" ] || fail "HeyKeys $latest has no Mac version."
    mkdir -p "$place" "$FOLDER/bin" && stage="$(mktemp -d "$place/.heykeys.XXXXXX")" || fail "Could not write to $place."
    for name in HeyKeys-macOS.zip heykeys.sh; do
        get "$RELEASES/download/v$latest/$name" "$stage/$name"
        [ "$(shasum -a 256 "$stage/$name" | cut -d ' ' -f 1)" = "$(hash_of "$name")" ] || fail "$name arrived damaged. Nothing was changed; please try again."
    done
    ditto -x -k "$stage/HeyKeys-macOS.zip" "$stage/new" && codesign --verify --strict "$stage/new/HeyKeys.app" 2>/dev/null || fail 'The app could not be unpacked. Nothing was changed; please try again.'
    was_open=false
    if close_app; then was_open=true; fi
    trap '' HUP INT TERM # Stopping between the next two moves would leave no app at all.
    if [ -e "$app" ]; then mv "$app" "$stage/old" || fail "Could not replace $app."; fi
    if ! mv "$stage/new/HeyKeys.app" "$app"; then
        if [ -e "$stage/old" ]; then mv "$stage/old" "$app"; fi
        fail "Could not write to $place."
    fi
    trap - HUP INT TERM
    # This may be the script that is running. Moving the new one into place leaves the old one readable until it ends.
    chmod 755 "$stage/heykeys.sh" && mv -f "$stage/heykeys.sh" "$script" || fail "Could not write to $script."
    join_path
    "$REGISTER" -f "$app" > /dev/null 2>&1
    forget_permission ListenEvent
}

show_commands() {
    local name does
    while IFS='|' read -r name does; do printf '    %s%-20s%s%s\n' "$yellow" "$name" "$plain" "$does"; done << 'LIST'
heykeys|open it
heykeys version|see which version you have
heykeys check|look for an update
heykeys update|get the update
heykeys quit|close it completely
heykeys uninstall|remove every bit of it
heykeys help|see this list
LIST
    echo
}

uninstall_app() {
    local answer copy path stuck='' copies=()
    # The name alone isn't proof, so the app has to say that it is HeyKeys.
    for copy in "$HOME/Applications/HeyKeys.app" /Applications/HeyKeys.app; do if ours "$copy"; then copies+=("$copy"); fi; done
    case "$1" in
        -y | yes) ;;
        *)
            printf '\n  This removes HeyKeys, your settings and favourites, and recordings you added to it.\n'
            read -r -p '  Remove everything? (y/n) ' answer
            case "$answer" in [yY] | [yY][eE][sS]) ;; *) printf '  Nothing was removed.\n\n'; return ;; esac ;;
    esac
    close_app
    # Only the app itself can take itself off the list of what opens at login.
    if [ -x "$app/Contents/MacOS/HeyKeys" ]; then "$app/Contents/MacOS/HeyKeys" --forget; fi
    forget_permission All
    leave_path
    defaults delete "$ID" > /dev/null 2>&1
    for copy in ${copies[@]+"${copies[@]}"}; do "$REGISTER" -u "$copy" > /dev/null 2>&1; done
    for path in ${copies[@]+"${copies[@]}"} "$DATA" "$HOME/Library/Preferences/$ID.plist" "$HOME/Library/Caches/$ID" "$HOME/Library/HTTPStorages/$ID" \
        "$HOME/Library/Saved Application State/$ID.savedState" "$HOME/Library/Logs/DiagnosticReports/"HeyKeys-*.ips "$FOLDER"; do
        [ -e "$path" ] || continue
        rm -rf "$path" 2>/dev/null
        if [ -e "$path" ]; then stuck="$stuck $path"; fi
    done
    [ -z "$stuck" ] || fail "Everything else is gone, but these could not be deleted:$stuck"
    printf '\n  HeyKeys is gone. Thanks for typing with it.\n\n'
}

# The last line calls this, so a download that breaks off halfway does nothing.
main() {
    local command="${1:-}" have
    trap tidy EXIT
    [ "$(uname)" = Darwin ] || fail 'This is for the Mac. On Windows, see https://github.com/ntbnaren7/heykeys'
    [ "$(id -u)" -ne 0 ] || fail 'Run this without sudo. HeyKeys goes in your own user folder.'
    find_app
    case "$0" in */heykeys) ;; *) command=install ;; esac
    case "$command" in
        install)
            [ "$(sw_vers -productVersion | cut -d . -f 1)" -ge 12 ] || fail 'HeyKeys needs macOS 12 or later.'
            printf '\n  Getting HeyKeys...\n'
            get_latest
            install_app
            printf '\n  %sHey! HeyKeys %s is ready.%s\n' "$green" "$latest" "$plain"
            printf "  It's opening now. Pick a switch, and let it hear your keys when it asks.\n\n"
            printf '  These work in every new terminal window:\n\n'
            show_commands
            open "$app" ;;
        '' | open | start) [ -d "$app" ] || fail 'HeyKeys is not where it was installed. Install it again to get it back.'; open "$app" ;;
        version | -v | --version) echo "HeyKeys $(installed)" ;;
        check)
            have="$(installed)"
            get_latest
            if newer "$latest" "$have"; then echo "HeyKeys $latest is out, and you have $have. Type ${yellow}heykeys update${plain} to get it."
            else echo "You have the latest version, $have."; fi ;;
        update)
            have="$(installed)"
            get_latest
            if ! newer "$latest" "$have"; then echo "You have the latest version, $have."; return; fi
            echo "Updating HeyKeys $have to $latest..."
            install_app
            echo "${green}Done. You now have HeyKeys $latest.${plain}"
            echo 'macOS wants you to allow Input Monitoring again after each update. HeyKeys asks when it opens.'
            if $was_open; then open "$app"; fi ;;
        quit) if close_app; then echo 'HeyKeys has quit.'; else echo "HeyKeys isn't running."; fi ;;
        uninstall) uninstall_app "${2:-}" ;;
        help | -h | --help) printf '\n  HeyKeys %s\n\n' "$(installed)"; show_commands ;;
        *) printf '\n  There is no "heykeys %s". These work:\n\n' "$command"; show_commands; exit 1 ;;
    esac
}

main "$@"
