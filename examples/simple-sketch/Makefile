# Minimal libreink AppLoad example for reMarkable 2.
#
#   make                 cross-compile a static ARMv7 binary
#   make deploy          install it over SSH (USB address by default)
#   make log             follow its println!/error output
#   make restart-ui      reload AppLoad after a first install
#   make uninstall       remove it from the tablet

HOST ?= root@10.11.99.1
TARGET := armv7-unknown-linux-musleabihf
PACKAGE := libreink-simple-sketch
BUILT := ../../target/$(TARGET)/release/$(PACKAGE)
DEVICE_DIR := /home/root/xovi/exthome/appload/$(PACKAGE)
SSH := ssh -o ConnectTimeout=8 $(HOST)

.PHONY: all build deploy log restart-ui kill uninstall clean

all: build

build:
	cargo build --release -p $(PACKAGE)
	file $(BUILT)

# The device has pgrep but not pkill. The bracket avoids matching the SSH
# command itself. Stream files over SSH because the stock sshd has no SFTP.
KILL_APP := systemctl stop sketch-takeover 2>/dev/null; \
            p=$$(pgrep -f 'appload/libreink-simple-sketch/[l]ibreink-simple-sketch'); \
            if [ -n "$$p" ]; then kill $$p; sleep 1; kill -9 $$p 2>/dev/null; fi

deploy: build app/icon.png
	$(SSH) '$(KILL_APP); mkdir -p $(DEVICE_DIR)'
	cat $(BUILT) | $(SSH) 'cat > $(DEVICE_DIR)/$(PACKAGE) && chmod +x $(DEVICE_DIR)/$(PACKAGE)'
	cat scripts/appload-launch.sh | $(SSH) 'cat > $(DEVICE_DIR)/appload-launch.sh && chmod +x $(DEVICE_DIR)/appload-launch.sh'
	cat scripts/takeover.sh | $(SSH) 'cat > $(DEVICE_DIR)/takeover.sh && chmod +x $(DEVICE_DIR)/takeover.sh'
	cat app/external.manifest.json | $(SSH) 'cat > $(DEVICE_DIR)/external.manifest.json'
	cat app/icon.png | $(SSH) 'cat > $(DEVICE_DIR)/icon.png'
	@echo
	@echo 'Installed. Open AppLoad on the tablet and tap "Libreink Sketch".'
	@echo 'If this is the first install and it is not listed, run: make restart-ui'

log:
	$(SSH) 'tail -f /tmp/libreink-sketch.log'

restart-ui:
	$(SSH) '/home/root/xovi/start'

kill:
	$(SSH) '$(KILL_APP); true'

uninstall:
	$(SSH) '$(KILL_APP); rm -rf $(DEVICE_DIR); systemctl start xochitl 2>/dev/null; true'

clean:
	cargo clean -p $(PACKAGE)
