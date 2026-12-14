#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
umask 077
stage=$(mktemp -d target/keystore-proof.XXXXXXXX)
trap 'rm -f "$stage"/owner "$stage"/wrapped "$stage"/ciphertext "$stage"/probe; rmdir "$stage"' EXIT
swiftc -warnings-as-errors src/platforms/macos/key_wrapping.swift \
    tests/fixtures/system-server/keystore_wrapping.swift -o "$stage/probe"
"$stage/probe" create "$stage"
"$stage/probe" reopen "$stage"
