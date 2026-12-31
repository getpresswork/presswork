#!/usr/bin/env bash
# Functions for a script that uses Presswork on a Mac. drive-macos.yml reads this file first.

app=/Applications/Presswork.app
data="${HOME}/Library/Application Support/io.github.getpresswork.Presswork"
step=0

drive() {
  "${DRIVE}" "$@"
}

# shot NAME: a picture of the full screen, with a number that keeps the order.
shot() {
  step=$((step + 1))
  screencapture -x "${SHOTS}/$(printf '%03d' "${step}")-$1.png"
}

# keys TEXT: types the text.
keys() {
  osascript -e 'on run argv' -e 'tell application "System Events" to keystroke (item 1 of argv)' -e 'end run' -- "$1"
}

# press CODE [MODIFIERS]: pushes one key, for example "press 36" for Return or "press 1 command" for Cmd+S.
press() {
  local command="key code $1" name
  shift
  if [[ $# -ne 0 ]]; then
    command="${command} using {$1 down"
    for name in "${@:2}"; do
      command="${command}, ${name} down"
    done
    command="${command}}"
  fi
  osascript -e "tell application \"System Events\" to ${command}"
}

# window: the place and the size of the main window of Presswork.
window() {
  drive windows | awk -F '|' '$2 == "Presswork" || $2 == "presswork" { print $5; exit }'
}

# menus: the menus in the menu bar of Presswork, with their commands.
menus() {
  osascript -e 'tell application "System Events" to tell (first process whose bundle identifier is "io.github.getpresswork.Presswork")' \
    -e 'set found to {}' \
    -e 'repeat with entry in menu bar items of menu bar 1' \
    -e 'set end of found to {name of entry, name of menu items of menu 1 of entry}' \
    -e 'end repeat' -e 'return found' -e 'end tell'
}

is_running() {
  pgrep -x presswork > /dev/null
}

quit_app() {
  pkill -x presswork || true
  sleep 1
}
