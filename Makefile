NAME:=rps
VERSION:=$(shell git describe --always --match='v*' --dirty --tags)

BUILD_DATE=$(shell date -u +'%Y-%m-%dT%H:%M:%SZ')
GIT_COMMIT?=$(shell git rev-parse --short HEAD)
GIT_DESCRIBE?=$(shell git describe --tags --always)
GIT_TREE_STATE?=$(shell test -n "`git status --porcelain`" && echo "dirty" || echo "clean")
GIT_VERSION?=$(shell git describe --long --match='v*' --dirty 2>/dev/null || echo "v0.1.0")
GIT_MAJOR_VERSION=$(shell echo $(GIT_VERSION) | cut -f1 -d'.' | cut -f2 -d'v')
GIT_MINOR_VERSION=$(shell echo $(GIT_VERSION) | cut -f2 -d'.')

export BUILD_DATE
export GIT_COMMIT
export GIT_DESCRIBE
export GIT_TREE_STATE
export GIT_VERSION

#:help: help    | Displays the GNU makefile help
.PHONY: help
help: ; @sed -n 's/^#:help://p' Makefile

#:help: build   | Builds the binary for current users' platform and architecture
.PHONY: build
build:
	@exec cargo build --workspace --locked

#:help: test    | Runs the tests
.PHONY: test
test:
	@exec cargo test --workspace --locked

#:help: install | Installs the binary to the cargo bin directory
.PHONY: install
install:
	@exec cargo install --path apps/cli --locked --force

#:help: check   | Checks the code formatting
.PHONY: check
check:
	@exec cargo fmt --all -- --check
	@exec cargo check --workspace --all-targets

#:help: clippy  | Runs clippy linter
.PHONY: clippy
clippy:
	@exec cargo clippy --workspace --locked --all-targets --all-features -- -D warnings

#:help: fix     | Fixes the code using clippy linter
.PHONY: fix
fix:
	@exec cargo clippy --fix --allow-dirty --allow-staged --workspace --all-targets -- -D warnings

#:help: clean   | Cleans the build environment
.PHONY: clean
clean:
	@exec cargo clean
	@rm -fr target

#:help: all     | Runs build, test and clippy
.PHONY: all
all: build test clippy
