# AET-244 e AET-245 · Relógio em nanossegundos

Base `d2e6c1cf`, macOS 27.0 (26A428) arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171). O consumidor de lançamento conserva `UptimeRaw`, que exclui suspensão, e o tipo `io::Result<i64>`. A leitura POSIX original permanece disponível para quem precisa do par. A nova conversão aceita marcas não negativas até `i64::MAX` inclusive e devolve `InvalidData` para componentes inválidos e estouro. Uma falha da leitura chega intacta ao consumidor. A escolha da origem do tempo continua com cada consumidor.

Cada ID abaixo tem prefixo local `run-20261228-`. Todos os comandos selecionaram um teste, com um filtrado. O Red saiu com 101 e as duas execuções seguintes com 0.

| Caso do harness | Red | Green | Refactor |
| --- | --- | --- | --- |
| R244-T1 · `reconstrucao_relogio::checked_clock_conversion_respects_signed_boundary` | 165250.Jk8t51xU | 165305.utT9vp8g | 165321.FL3DsWia |
| R244-T2 · `reconstrucao_atividade::uptime_uses_checked_clock` | 165250.QA6JwNHV | 165307.isrIjelL | 165323.HX0I4W6z |

T1 usou o teste novo de `src/platforms/macos/process.rs`. No Red, com o teste escrito e antes da implementação, o harness extraiu a expressão de `uptime_ns` e obteve `Ok(-1)`. A fixture exige erro para segundo negativo, nanossegundos negativos ou iguais a um bilhão, estouro da soma no segundo limite e estouro da multiplicação. Cobre zero, fração máxima e o máximo representável.

T2 existe apenas no harness. Ele injeta amostras determinísticas em `clock_time` e usa o corpo real de `src/core/app/activity.rs::uptime_ns`. No Red, a fração malformada resultou em `Ok(1000000000)`. A fixture exige a seleção de `UptimeRaw`, o valor correto para sete segundos e 23 ns, erro de dados para a fração e preservação de errno 5. No Green ambos passaram a usar o código do produto. O refino nomeou a escala e documentou o motivo de validar a fração antes da soma.

## Reprodução de um caso

Substituir `nome` pelo identificador completo acima. O comando roda na raiz, compila em diretório temporário privado e preserva os códigos de saída. O aviso de cinco variantes sem construção é esperado no recorte que só consulta `UptimeRaw`. O ensaio não chama a FFI do Darwin nem mede estágios. A integração de `stages`, a compilação do produto e a validação em lote são independentes.

```sh
nome=reconstrucao_relogio::checked_clock_conversion_respects_signed_boundary
mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run sh -c 'umask "$1"; shift;exec "$@"' sh "$mask" python3 -B - "$nome" <<'PY'
from pathlib import Path
import subprocess, sys, tempfile
host = Path("src/platforms/macos/process.rs").read_text()
app = Path("src/core/app/activity.rs").read_text()
clock = host[host.index("pub(crate) enum Clock"):host.index("pub(crate) fn clock_time")]
after = host.split("Ok((stamp.tv_sec, stamp.tv_nsec))\n}",1)[1].split("/// Classe POSIX",1)[0]
uptime = "fn uptime_ns()" + app.split("fn uptime_ns()",1)[1].split("\n}",1)[0] + "\n}"
source = '''extern crate self as process;
use std::{io, sync::atomic::{AtomicU8, Ordering::SeqCst}};
static SAMPLE: AtomicU8 = AtomicU8::new(0);
fn clock_time(clock: Clock) -> io::Result<(i64,i64)> {
    assert!(matches!(clock,Clock::UptimeRaw));
    match SAMPLE.load(SeqCst) {
        0 => Ok((7, 23)),
        1 => Ok((0, 1_000_000_000)),
        2 => Err(io::Error::from_raw_os_error(5)),
        _ => unreachable!(),
    }
}
''' + clock + after + uptime
if "fn checked_clock_ns(" not in after:
    # Red inicial. Usar a expressão original que compunha o tempo na atividade.
    expr = next(line for line in uptime.splitlines() if line.strip().startswith("Ok("))
    source += "\nfn checked_clock_ns(seconds:i64, nanos:i64)->io::Result<i64>{" + expr + "}\n"
source += '''
mod reconstrucao_atividade {
    use super::*;
    #[test]
    fn uptime_uses_checked_clock() {
        assert_eq!(uptime_ns().unwrap(), 7_000_000_023);
        SAMPLE.store(1,SeqCst);
        assert_eq!(uptime_ns().unwrap_err().kind(), io::ErrorKind::InvalidData);
        SAMPLE.store(2,SeqCst);
        assert_eq!(uptime_ns().unwrap_err().raw_os_error(),Some(5));
    }
}
'''
with tempfile.TemporaryDirectory() as work:
    exe = str(Path(work) / "clock")
    rc = subprocess.run(["rustc","--edition=2024","--test","--cfg",'feature="keystore"',"-o",exe,"-"],input=source,text=True).returncode
    if rc: sys.exit(rc)
    sys.exit(subprocess.run([exe,sys.argv[1],"--exact","--nocapture"]).returncode)
PY
```
