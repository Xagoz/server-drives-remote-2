# Installation

libgoodtui needs a C compiler and the **ncursesw** development files (the wide-character build of ncurses, which handles UTF-8).

| System | Command |
|---|---|
| Debian, Ubuntu, Raspberry Pi OS | `sudo apt install build-essential libncurses-dev pkg-config` |
| Fedora | `sudo dnf install gcc make ncurses-devel pkgconf` |
| Arch Linux | `sudo pacman -S base-devel ncurses pkgconf` |
| macOS (Homebrew) | `brew install ncurses pkg-config` |

## Build the library

From the root of the repository:

```sh
make            # build/libgoodtui.so and build/libgoodtui.a
make examples   # build/demo, a small demo tool
./build/demo
```

To install the header and libraries system-wide (default prefix `/usr/local`):

```sh
sudo make install
sudo make install PREFIX=/usr   # or somewhere else
```

## Python

The Python package is a thin `ctypes` wrapper. It needs the shared library at run time.

### Option 1: inside the source tree

```sh
make python              # copies libgoodtui.so into python/goodtui/
PYTHONPATH=python python3 python/examples/demo.py
```

### Option 2: install with pip

```sh
make python
pip install .            # the package includes the shared library
```

The package looks for the library in this order:

1. the path in the `GOODTUI_LIB` environment variable
2. next to the package (`python/goodtui/libgoodtui.so`)
3. `build/libgoodtui.so` in the source tree
4. the system library path (after `sudo make install`)

Check that it works:

```sh
python3 -c "import goodtui as ui; ui.msgbox('It works!')"
```

## Rust

The crate has no dependencies. Its `build.rs` compiles the bundled C file and links ncursesw, so you don't need to run `make` first. Add it to your `Cargo.toml`:

```toml
[dependencies]
goodtui = { path = "/path/to/libgoodtui/rust" }
```

Try the demo:

```sh
cd rust
cargo run --example demo
```

`build.rs` respects the usual `CC` and `AR` environment variables and uses `pkg-config` to find ncursesw.
It falls back to `-lncursesw` if `pkg-config` isn't available.

## C

After `make install`, compile and link like this:

```sh
cc mytool.c -lgoodtui -lncursesw -o mytool
```

Or skip installing and link the static library straight from the source tree:

```sh
cc -I/path/to/libgoodtui/c mytool.c /path/to/libgoodtui/build/libgoodtui.a -lncursesw -o mytool
```

The library is a single file, so you can also copy `c/goodtui.c` and `c/goodtui.h` into your project and build them with the rest of your code.

## Building these docs

The docs use [MkDocs](https://www.mkdocs.org/) with the built-in Read the Docs theme. The repository includes a `.readthedocs.yaml`, so you can import it on readthedocs.org as it is.

```sh
pip install -r docs/requirements.txt
make docs          # HTML in build/site/
make docs-serve    # live preview at http://127.0.0.1:8000
make docs-screens  # re-capture the screenshots (needs tmux)
```
