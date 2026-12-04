#!/bin/sh
set -eu
install --directory --owner presswork --group presswork /var/lib/presswork/backups
chown presswork:presswork /var/lib/presswork
exec setpriv --reuid=presswork --regid=presswork --init-groups presswork-server "$@"