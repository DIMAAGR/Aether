#!/bin/sh
# Endereço acessado por uma função de falta de uma fixture, lido do
# disassembly: o destino do primeiro `str` ou `b` da função, com o endereço
# base calculado a partir de `adrp`, `adr` e `add` imediatos.
# Uso: access-target.sh <biblioteca> <função>   (exige ndk_bin no ambiente)
# Saída: `str 0x<endereço>` ou `b 0x<endereço>`; status 1 se não houver.
set -eu
"$ndk_bin/llvm-objdump" -d --no-show-raw-insn "$1" | awk -v fn="<$2>:" '
    function hex(s,   i, v) {
        v = 0; s = tolower(s); sub(/^#?0x/, "", s)
        for (i = 1; i <= length(s); i++) v = v * 16 + index("0123456789abcdef", substr(s, i, 1)) - 1
        return v
    }
    $2 == fn { inside = 1; next }
    inside && /^$/ { exit }
    inside {
        op = $2; a = $3; b = $4; c = $5
        sub(/,$/, "", a); sub(/,$/, "", b)
        if ((op == "adrp" || op == "adr") && b ~ /^0x/) { reg[a] = hex(b); known[a] = 1 }
        else if (op == "add" && (b in known) && c ~ /^#0x/) { reg[a] = reg[b] + hex(c); known[a] = 1 }
        else if (op == "str" && !done) {
            base = b; gsub(/[\[\]]/, "", base); offset = 0
            if (c != "") { o = c; gsub(/[\]!]/, "", o); offset = hex(o) }
            if (base in known) { printf "str 0x%x\n", reg[base] + offset; done = 1 }
        }
        else if (op == "b" && !done && a ~ /^0x/) { printf "b 0x%x\n", hex(a); done = 1 }
    }
    END { if (!done) exit 1 }'
