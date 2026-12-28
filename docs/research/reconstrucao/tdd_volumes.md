# AET-247 · Abertura de volume e validação de arquivo

Em 18bc9ea0, a cadeia launch_named → Area::check → Room::open → open → open_with_preverified → resolve_locked_with_preverified → resolve_locked → Entry::resolve exigia verificações em dois momentos. O arquivo submetido estabelece a admissão e o ambiente nomeado precisa pertencer ao mesmo APK. O usuário recebe recusa antes da reserva se o conteúdo divergir. Depois da reserva e do lease, o catálogo exige o digest dos bytes realmente abertos. Uma autorização anterior não substitui a segunda decisão.

## Custo e motivo por operação

- Area::open confirma que a pasta nomeada permanece a mesma depois do lock. Para um ambiente instalado, launch_named solta os bytes de entrada antes de Area::check. Para criação, prepare ainda os recebe. Area::check usa sha256_matches com comprimento exato e reconfere same_version. A comparação anterior materializava todo o APK num Vec mesmo quando o único resultado consumido era o digest. Na fixture de 128 KiB, 131.072 bytes foram entregues ao comparador de vetor antes, zero depois. O leitor em blocos recebeu todos os 131.072 bytes. A produção usa o [leitor limitado](tdd_metadados.md) e o limite do pacote de 256 MiB. Isso não mede RSS nem elimina a leitura pós-reserva.
- private_files::open_private_object reúne tipo regular, modo 0600, link único, titular do diretório e limite. read_object usa read_versioned_object. O leitor aceita vazio e lê no máximo o tamanho observado mais um byte, saturando a soma. Antes somar um a usize::MAX em 64 bits causava panic no piloto. map_versioned_object recusa vazio e compara novamente a versão antes do mapa. Essa conferência não impede uma futura alteração externa. A fixture substitui a criação do mapa, sem incorrer em mmap.
- Entry::resolve recebe os bytes da instalação e delega a resolve_with_digest. O registro launcher-v1 usa dispositivo e inode da mesma observação do volume, com uma consulta explícita aos metadados desse descritor em vez de duas. A leitura de identidade em cada diretório é independente. Ignorar o número de dispositivo persistido continua permitido somente na comparação do registro entre montagens. Dispositivos atuais diferentes ainda impedem a resolução. O método record anterior permanece no adaptador dos testes. record_for conserva os bytes do esquema.
- Room::open confirma o layout ao abrir volume em runtime. Agora Lease::existing toma posse desse descritor. Antes era fechado e reaberto por Lease::acquire. A raiz já permanece viva em reservation e serve como pai de configurações. No layout separado, só NotFound no primeiro diretório permite selecionar data. Erro ao localizar o filho data dentro do volume aberto nunca escolhe o outro layout. O pai separado permanece vivo. A criação temporária em create_admitted toma a mesma referência da reserva. Lease::lock_root preserva validação, flock exclusivo e inicialização exclusiva para o ramo que cria o volume. Binding::checked reabre por nome após o lock e novamente na entrada do despacho. Essas verificações protegem momentos distintos.

## TDD e conferência

macOS 27.0 arm64, Rust 1.100.1 e Python 3.11.6. Usar os IDs de [cases.tsv](../../../tests/reconstrucao/cases.tsv) com focused.py para a biblioteca e python3 -B -m unittest NOME para os pilotos, um por evidência. Prefixo run-20261228-. Os Reds dos pilotos saíram com código 1 e os demais com 0.

| ID | Red | Green | Refactor |
|---|---|---|---|
| R247-VOL2 | 174723.OEN28YUd | 174741.spCVu1Ki | 174825.zKv5T5Pi |
| R247-VOL3 | 174803.tikYf6Nq | 174823.xYjo4y7o | 174825.FDlgtSy1 |
| R247-VOL4 | 174847.NsayTepZ | 174904.XV1Lk1co | 174906.WyszNQ2G |
| R247-VOL6 | 175033.iFUcuzOH | 175053.wy29A606 | 175123.LFbopCwr |

Os [pilotos](../../../tests/reconstrucao/volumes.py) usam arquivos temporários com digest substituído e mutação injetada em VOL2, permissões, links e arquivos reais em VOL3 e observadores de descritores e registros em VOL4 e VOL6. Em VOL6, o caso de volume local passou de duas aberturas e uma duplicação do pai para uma abertura e nenhuma duplicação. O ensaio exige a conferência final mesmo quando o vínculo acaba revogado.

VOL5 e VOL7 complementam os Reds de VOL e VOL6 com descritores reais na biblioteca, keystore e telemetry. Em 174931.Ck6MLCzo e 175220.PXkQNcV5 a contenção no último lock liberou todo o prefixo. Em 175124.EKgnw4bC um operador ? excedente sobre bool impediu compilar VOL7. Corrigida apenas a chamada no teste novo. Em 175143.SGCh8awI os dois layouts recusaram concorrência e substituição de data. Um caso aprovado e 1.525 filtrados na execução final de cada nome. Onze avisos de compilação. Nenhum APK ou Android real.

Cargo check com lock offline em 174825.ARGfRY1V para binário com keystore e telemetry, 40 avisos. Em 174907.iyEmKnZn biblioteca sem recursos padrão, 110 avisos, e em 174909.z9UGurw5 binário com keystore,telemetry,rust-window, 39 avisos. Todos passaram. Inventário histórico sem execução verificado em 174906.VEcqlGR6 e 175147.vxMFtqZr. O segundo engloba os ajustes de Room. Nenhuma configuração de CLI ou Settings mudou. Reverter seleção e posse de volume juntas. Altos volumes, falha de armazenamento e execução integrada continuam pendentes.

Em 175149.eNr9mJZe e 175305.d0Vf1RKt, 6.585 corpos, 75.247 pontos, 4.606 grupos e 142 decisões sobre corpos com 2.140 pontos. Das decisões, 98 alteraram trabalho e 44 o preservaram. Restam 6.443 corpos, incluindo 435 com chamadas em laço sem grupo repetido.
