#!/bin/sh
# Bench separado da troca de ABI x18 (AET-090, AET-091). Assinatura ad hoc com
# o entitlement custom-x18-abi-toggle; fora do binário de testes sem assinatura.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$here"
mkdir -p build
xcrun clang -arch arm64 -std=c11 -O2 -Wall -Wextra -Werror -mmacosx-version-min=26.4 \
    transition.c transition.S -framework Security -framework CoreFoundation \
    -o build/transition
codesign --force --sign - --entitlements entitlements.plist build/transition
cp build/transition build/transition-sem-entitlement
codesign --force --sign - build/transition-sem-entitlement
