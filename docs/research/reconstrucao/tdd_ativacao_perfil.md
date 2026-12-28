# AET-245 · Ativação de uma coleta

28/12/2026 · início em `859660e8`, [serviço de telemetria](../../../src/core/services/telemetry/mod.rs) integrado em `90578167` antes da declaração de [activation](../../../src/core/services/telemetry/activation.rs). macOS 27.0 26A428 arm64, SDK 27.0, rustc 1.100.1 20ddd0171. Os [casos](../../../tests/reconstrucao/cases.tsv) usam o mesmo módulo e filtros exatos no harness privado. Nenhuma bateria, CLI de produção, instalação pessoal ou interface gráfica foi executada neste recorte.

## Fronteira da autorização

A reserva serve à operação administrativa da CLI e do Settings e ao fluxo autorizado de abertura do launcher. As interfaces ainda precisam ser ligadas pela composição, que possui a autoridade real. `Store` recebe um descritor fixado de diretório privado 0700 por instalação e geração, fora da árvore acessível ao convidado. Cabe ao dono evitar troca da instalação durante a operação e prover `authorize` com os dados já autenticados. Nenhum campo dessa função deve vir de flags, variáveis de ambiente ou links do launcher. Cada operação revalida a autoridade depois de tomar o lock. A aplicação verifica o processo e o canal. A camada de armazenamento sozinha não distingue dois processos arbitrários do mesmo usuário do host.

- `Binding.owner` e `volume` usam UID efetivo e par dispositivo/inode da raiz conferida pelo [vínculo do volume](../../../src/core/app/activity/volume.rs#L16). A composição mantém a verificação de data e sua posse. O serviço também exige que o proprietário corresponda ao diretório fixado e ao arquivo de bloqueio.
- `instance` representa os 16 bytes da instância hexadecimal de 32 dígitos e `generation` usa o u32 do [manifesto](../../../src/subsystems/environment/manifest.rs#L47). [Instalação](../../../src/core/app/activity/visual/container.rs#L604) cria uma instância. [Atualização](../../../src/core/app/activity/visual/container.rs#L534) retém essa instância e incrementa a geração. Ler o recibo isolado não basta para admissão.
- `Binding.session` vem da geração de 16 bytes conferida no [canal privado](../../../src/core/app/activity/visual_request.rs#L419). O operador pode reservar Next antes do início de uma sessão. Somente o ponto de abertura autenticado pode pedir seu consumo. Para Target::Session é necessária igualdade também ao armar. Reservas destinadas a uma sessão não se aplicam a outras aberturas. Em cancelamento ou desconexão a composição deve retirar a reserva, sem propagá-la ao próximo lançamento.
- `Stamp` usa dois valores verificados em ns de [process::clock_time](../../../src/platforms/macos/process.rs#L503), BootTime contínuo incluindo suspensão e Realtime. O TTL de 300 s é exclusivo. Retrocesso ou diferença acima de 1 s entre durações invalida a reserva. Essa verificação detecta saltos observáveis, sem provar identidade do boot. A troca de boot precisa de invalidação explícita pelo dono antes de oferecer a garantia forte do plano. O boot-id Android por sessão não identifica o boot do host.

A composição fornece `private_files::{open,read_object,publish,remove}` e `memory::file::lock_exclusive` como funções. Em produção não há importação de platforms pelo serviço. O lock não bloqueante recai sobre arquivo 0600 regular, de um único link e abertura independente por transação. Nunca apagar o lock compartilhado enquanto o diretório estiver em uso. O arquivo de reserva é outro inode porque [publish](../../../src/platforms/macos/private_files.rs#L96) troca o nome por rename. A primeira reserva válida ocupa o slot. Contenção retorna WouldBlock, sem substituir o ocupante. Um concorrente que não adquiriu o lock não pode iniciar coleta.

O registro v1 contém 74 bytes de campos fixos, sem nomes, caminhos ou texto livre. Guarda a geração da sessão específica apenas nesse objeto privado, sem enviá-la a relatório ou log. O leitor exige formato, tamanho, identidade corrente e relógios compatíveis. Na mudança de geração o diretório antigo precisa ser retirado pelo dono. Registro malformado ou divergente fica bloqueado para recuperação administrada. Na remoção, somente o processo que removeu e sincronizou o diretório pode retornar o modo da coleta. Após falha de sincronização ou morte do consumidor, nenhuma reposição automática. Preferir perder aquela ativação a oferecer duas concessões. O contrato é de consumo no máximo uma vez. Falhas simultâneas de publicação e limpeza exigem inspeção do slot antes de nova autorização.

## Provas de comportamento

A prova A usa diretório temporário privado e duas cópias reais do executável de teste, ambas filtradas pelo mesmo nome exato. Cada filho recebe o diretório por pipe e abre o próprio descritor. O pai confere status, um caso aprovado por filho e soma as aquisições. O número de aquisições independe de os filhos chegarem antes ou depois da liberação do lock. A prova não mede a frequência de interleavings. Identidades e relógios são controlados pelo teste. O armazenamento e lock empregam as funções nativas da árvore. O controle inicial implementava apenas presença do arquivo publicado, sem reconhecimento de consumo. A prova D foi acrescentada após o primeiro Green porque um observador administrativo ainda podia consumir Next.

Registros sob `~/.local/share/aether-context-tools/logs/run-20261228-` mais o sufixo. Cada chamada de libtest executou um teste, zero ignorados, com stdout.log, stderr.log e exit.txt originais. Red 101, Green e Refactor 0. Durações do libtest em segundos, sem valor de benchmark.

| Caso | Falha verificada e controles | Red | Green | Refactor |
|---|---|---|---|---|
| P245-02A single_consumer | Dois vencedores no Red. Depois uma única concessão e tentativa tardia vazia | 163528.r6YoIFZ1 · 0,03 | 163620.mS4EH8dm · 0,06 | 163730.0wiV20ND · 0,06 |
| P245-02B scope_and_expiry | Próxima abertura recebia reserva para sessão. Verifica duplicação, geração, instalação, volume, sessão, UID, TTL e cancelamento | 163532.gWhXdHYr · 0,02 | 163624.hjK0WaQT · 0,05 | 163733.CNuOp3qz · 0,09 |
| P245-02C rejects_invalid_storage | Registro inválido aceito. Verifica também link, erro StorageFull injetado e erro após remoção sem rearmar | 163534.YW769TxE · 0,02 | 163626.cHTFi8Lv · 0,04 | 163736.PwJIFI5f · 0,05 |
| P245-02D observer_cannot_claim_next | Sem sessão o operador conseguia consumir a própria reserva. Recusar ausência e geração nula, preservar para sessão válida | 163656.tR8a4pCR · 0,02 | 163701.RRx8bXd6 · 0,02 | 163741.dKROPhBt · 0,11 |

O Refactor concentrou a verificação da sessão em Target. Compilações isoladas por rustc em 163524.1BhLmJkQ (Red A–C), 163617.LaaKrSTr (Green A–C), 163656.dT2PslUV (Red D), 163701.uFhgcu7W (Green D) e 163723.dVpniHKP (Refactor), de 0 a 2 s na resolução de segundos dos registros UTC. 163609.J1IX8xl1 falhou por inferência E0282 do vetor de sessão, antes da anotação explícita de 16 bytes. A compilação final apresentou cinco avisos restritos a imports e funções sem uso nos excertos do harness. Sem Cargo neste recorte.

## Reprodução isolada

A fixture de compilação em `target/p245.V0lyvkTw/harness.rs` reuniu excertos literais da árvore para não compilar testes antigos nem substituir as operações Darwin por simulações. Para reproduzir na mesma revisão e com o rlib de libc já disponível, criar um diretório privado em target. Usar somente o nome exato autorizado. Exemplo para A.

```sh
d=$(umask 077; mktemp -d target/p245.XXXXXXXX)
python3 - "$d" <<'PY'
from pathlib import Path
import sys
def source(name, *spans):
    lines = (Path("src/platforms/macos") / name).read_text().splitlines(True)
    return ''.join(''.join(lines[a-1:b]) for a,b in spans)
p = Path("src/core/services/telemetry/activation.rs").resolve()
(Path(sys.argv[1]) / "harness.rs").write_text(
    'mod platforms { pub(crate) mod process {\n' +
    source("process.rs", (466,474)) +
    '} pub(crate) mod memory { pub(crate) mod file {\n' +
    source("memory/file.rs", (3,3), (5,13)) +
    '} } pub(crate) mod private_files {\n' +
    source("private_files.rs", (1,64), (94,203)) +
    '} } mod core { pub(crate) mod services { pub(crate) mod telemetry {\n' +
    '#[path="' + str(p) + '"] pub(crate) mod activation; } } }')
PY
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal rustc --extern libc=target/debug/build/libc/355b5906a35eb1fc/out/liblibc-355b5906a35eb1fc.rlib --remap-path-prefix="$PWD/"= --edition 2024 --test --cfg 'feature="telemetry"' "$d/harness.rs" -o "$d/harness"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal "$d/harness" core::services::telemetry::activation::reconstrucao_activation::single_consumer --exact --nocapture
```

Em reversão, cancelar a reserva no mesmo diretório autenticado, desconectar o adaptador e manter desativada a coleta. Ainda faltam integração dos consumidores, decisão sobre a fonte de boot do host, orçamento de captura, leitura de versão e controle de recuperação pela interface. As provas acima não cobrem adulteração por processo igualmente privilegiado, reinício físico, falha real de armazenamento nem a equivalência entre interfaces.

## Conferência no produto

Sobre a árvore de 90578167 com os cortes de 137e3975, executar via evidence-run, uma vez por ID, python3 -B tools/architecture/focused.py ID. Os resultados individuais foram P245-02A (164128.1ESec1GV), P245-02B (164305.hNnfhHdk), P245-02C (164306.x0l2S534) e P245-02D (164306.9U2qQRw5), todos com saída zero e um caso aprovado em cada seleção. A compilação com keystore e telemetry registrou 11 avisos. O consumidor de abertura ainda precisa fornecer uma sessão autenticada.
