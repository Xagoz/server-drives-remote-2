# remotedisk - see README.md
PREFIX ?= /usr/local
ARCH   := $(shell uname -m)
TARGET ?= $(ARCH)-unknown-linux-gnu
HARCH  := $(firstword $(subst -, ,$(TARGET)))

all: build/remotedisk build/helper-$(ARCH)

FORCE:
build/remotedisk: FORCE
	@mkdir -p build
	cargo build --release -p remotedisk
	@cmp -s target/release/remotedisk $@ || install -m755 target/release/remotedisk $@

# The helper runs on the other machine, so it must not depend on any library
# there. For another architecture: make helper TARGET=aarch64-unknown-linux-gnu
helper build/helper-$(ARCH): FORCE
	@mkdir -p build
	RUSTFLAGS="-C target-feature=+crt-static" cargo build --release -p remotedisk-helper --target $(TARGET) --target-dir target/static
	@cmp -s target/static/$(TARGET)/release/remotedisk-helper build/helper-$(HARCH) || install -m755 target/static/$(TARGET)/release/remotedisk-helper build/helper-$(HARCH)

install:
	install -Dm755 build/remotedisk $(DESTDIR)$(PREFIX)/bin/remotedisk
	for h in build/helper-*; do install -Dm755 $$h $(DESTDIR)$(PREFIX)/lib/remotedisk/$${h##*/}; done
	install -Dm755 contrib/remotedisk-open $(DESTDIR)$(PREFIX)/lib/remotedisk/remotedisk-open
	mkdir -p $(DESTDIR)$(PREFIX)/share/applications
	sed 's|@PREFIX@|$(PREFIX)|g' contrib/remotedisk.desktop > $(DESTDIR)$(PREFIX)/share/applications/remotedisk.desktop

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/remotedisk $(DESTDIR)$(PREFIX)/share/applications/remotedisk.desktop
	rm -rf $(DESTDIR)$(PREFIX)/lib/remotedisk

# Fast tests, then the real thing in two virtual machines.
check:
	cargo test --release
# Takes a few minutes; T= selects groups or tests.
vmtest: all
	python3 tests/vm/run.py $(T)
test: check vmtest

clean:
	rm -rf build target

.PHONY: all helper install uninstall check vmtest test clean FORCE
