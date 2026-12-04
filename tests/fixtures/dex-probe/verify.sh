#!/bin/sh
set -eu

cd "$(dirname "$0")/build"
shasum -a 256 -c ../sha256.lock
