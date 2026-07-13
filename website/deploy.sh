#!/usr/bin/env bash
# Deploy the libreink website to libreink.exe.xyz. Static site, safe to re-run.
set -euo pipefail
cd "$(dirname "$0")"

VM=exedev@libreink.exe.xyz

echo "==> sync site"
ssh "$VM" 'mkdir -p ~/website'
rsync -a index.html "$VM":website/

echo "==> systemd service"
rsync -a libreink-web.service "$VM":/tmp/libreink-web.service
ssh "$VM" 'sudo mv /tmp/libreink-web.service /etc/systemd/system/libreink-web.service &&
           sudo systemctl daemon-reload &&
           sudo systemctl enable --now libreink-web.service &&
           sudo systemctl restart libreink-web.service'

echo "==> exe.dev proxy: :8080, public"
ssh exe.dev share port libreink 8080
ssh exe.dev share set-public libreink

echo "==> smoke test"
sleep 1
ssh "$VM" 'curl -sf localhost:8080/ >/dev/null' && echo " local ok"
curl -sf https://libreink.exe.xyz/ >/dev/null && echo "public ok: https://libreink.exe.xyz/"
echo "done."
