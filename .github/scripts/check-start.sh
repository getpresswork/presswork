#!/usr/bin/env bash
set -euo pipefail

# Starts the installed Presswork in a container, on a screen that is only in the memory.

# Presswork loads these libraries at the start. The package must bring them, because not all
# desktops have them.
for library in libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 libwayland-client.so.0 \
  libxkbcommon.so.0 libxkbcommon-x11.so.0; do
  if ! ldconfig -p | grep -F "${library} " > /dev/null; then
    echo "Failed: the package of Presswork does not bring ${library}." >&2
    exit 1
  fi
done

if command -v apt-get > /dev/null; then
  apt-get install --yes --no-install-recommends xvfb
elif command -v rpm-ostree > /dev/null; then
  # Silverblue has mutter, but not the program that starts a session bus.
  rpm-ostree install dbus-daemon
else
  options=(--setopt=install_weak_deps=False)
  # AlmaLinux 10 has only Wayland.
  dnf install -y "${options[@]}" xorg-x11-server-Xvfb || dnf install -y "${options[@]}" dbus-daemon mutter
fi

HOME="$(mktemp -d)"
XDG_RUNTIME_DIR="$(mktemp -d)"
export HOME XDG_RUNTIME_DIR PRESSWORK_UPDATE_CHECK=off
printf '#!/usr/bin/env bash\ntimeout 15 presswork > "%s/output" 2>&1\necho $? > "%s/code"\n' \
  "${HOME}" "${HOME}" > "${HOME}/run"
chmod +x "${HOME}/run"
if command -v Xvfb > /dev/null; then
  Xvfb :9 -screen 0 1280x800x24 > /dev/null 2>&1 &
  sleep 1
  DISPLAY=:9 "${HOME}/run"
else
  timeout 30 dbus-run-session -- mutter --headless --wayland --no-x11 --virtual-monitor 1280x800 \
    -- "${HOME}/run" > /dev/null 2>&1 || true
fi
# After 15 seconds, timeout stops Presswork and has the exit code 124.
if [[ "$(cat "${HOME}/code")" != 124 ]]; then
  echo "Failed: Presswork does not start." >&2
  cat "${HOME}/output" >&2
  exit 1
fi
echo "Presswork starts."
