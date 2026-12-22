# libgoodtui — build the C library, examples and the Python binding.
CC      ?= cc
AR      ?= ar
PREFIX  ?= /usr/local
CFLAGS  ?= -Os -Wall -Wextra
NC_CFLAGS := $(shell pkg-config --cflags ncursesw 2>/dev/null)
NC_LIBS   := $(shell pkg-config --libs ncursesw 2>/dev/null || echo -lncursesw)
SO := $(if $(filter Darwin,$(shell uname -s)),dylib,so)

all: build/libgoodtui.$(SO) build/libgoodtui.a

build/goodtui.o: c/goodtui.c c/goodtui.h
	@mkdir -p build
	$(CC) $(CFLAGS) $(NC_CFLAGS) -fPIC -c $< -o $@

build/libgoodtui.$(SO): build/goodtui.o
	$(CC) -shared -o $@ $< $(NC_LIBS)
	strip -x $@ 2>/dev/null || true

build/libgoodtui.a: build/goodtui.o
	$(AR) crs $@ $<

build/demo: c/examples/demo.c build/libgoodtui.a
	$(CC) $(CFLAGS) -Ic $< build/libgoodtui.a $(NC_LIBS) -o $@

examples: build/demo

# Copy the shared library next to the Python package so `import goodtui` works.
python: build/libgoodtui.$(SO)
	cp $< python/goodtui/

install: all
	install -Dm644 c/goodtui.h $(DESTDIR)$(PREFIX)/include/goodtui.h
	install -Dm755 build/libgoodtui.$(SO) $(DESTDIR)$(PREFIX)/lib/libgoodtui.$(SO)
	install -Dm644 build/libgoodtui.a $(DESTDIR)$(PREFIX)/lib/libgoodtui.a

clean:
	rm -rf build python/goodtui/libgoodtui.* rust/target

.PHONY: all examples python install clean

# --- documentation (MkDocs, readthedocs theme) ---
build/shot: docs/tools/shot.c build/libgoodtui.a
	$(CC) $(CFLAGS) -Ic $< build/libgoodtui.a $(NC_LIBS) -o $@

docs-screens: build/shot
	python3 docs/tools/make_screens.py

docs:
	mkdocs build

docs-serve:
	mkdocs serve

.PHONY: docs docs-screens docs-serve
