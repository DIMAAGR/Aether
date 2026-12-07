# AET-112 — Separar estaticamente a integração ARM64/Linux

**Estado** — Concluída com a fronteira de admissão documentada.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-105](105-pilares-fisicos.md), [AET-110](110-responsabilidades-linux.md), [AET-111](111-contexto-sinais-vm.md)

## Entrega do lote 9

Após 1, 2b e a fixação dos destinos em 7/8. 9a. Separar janela medida, célula TLV e emissor concreto de `thread_pointer`. 9b. Mover as regras por identidade para `linux/arch/aarch64_darwin/images` junto da única tabela ART e de seu consumidor. 9c. Aprovar separadamente extração de `gates`/`linux_entry.S` e passagem de alvos no preparo.

## Critérios de conclusão e validação

A–F. Conferir hashes/intervalos e saída gerada por sítio, ligação única, cinco `bl`, frames, retorno da thread, bytes antes/depois normalizados por relocação, alcance e alinhamento. Medir TLV, ABI, SVC e bootstrap com mesmo perfil. Se 9c introduzir salto, consulta ou custo adicional, reverter 9c e conservar o contrato de 1.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter janela, inventário e ponte separadamente, junto com o consumidor de caminhos em cada movimento.

## Subpassos aceitos

A janela de medição TLV e sua reserva foram isoladas em `6a08a19`. O emissor concreto dos sítios foi separado em `27cc310`. Ambos passaram na M00, nos dois perfis da ABI, na transferência de controle, no caminho de sinais e na comparação da API pública. [Logs por subpasso](evidencias/112-validacoes.tsv)

## Bloqueio na extração do inventário

O candidato `a0d1b01` está na branch local `investigacao/aet-112-admissao-x18`. Move a admissão Linux e o catálogo de imagens, mantendo o SHA-256 `0af22dba4da50e907cba08c4bf3ae306a3b2bef85bea8b0db64a203519e47020` de `art-images.tsv`. O controle imediato é `27cc310`. O candidato passou na M00, na comparação da API, no inventário de testes, nas transferências e nos cinco quadros da AET-104 nos dois perfis. A inspeção específica da restauração encontrou os seguintes caminhos.

| Driver release | Restauração após o handler convidado |
| --- | --- |
| Controle convencional e JIT | Chamada direta ao acessor de `x18::VALUE`, um thunk TLV e gravação na célula retornada. |
| Candidato convencional | `LocalKey::initialize_with` chama indiretamente o acessor de `x18::VALUE`. O acessor chama o mesmo thunk TLV. |
| Candidato JIT | O compilador resolve o TLV na leitura antes do callback, guarda a célula na pilha e a reutiliza na gravação após o callback. |

O perfil convencional repetiu a indireção adicional com diretório Cargo vazio. A chave no endereço `0x1000f7110` aponta para o acessor de `x18::VALUE` em `0x100067d48`. A chave da máscara ocupa outro slot e tem outro alvo. No JIT, o descritor `0x1000fd080` é passado ao thunk em `0x100069f10`. O retorno é salvo em `[sp, #0x10]` antes do callback e recarregado para a gravação em `0x10006a094`. O gate exige a rota direta de restauração após o callback nos dois perfis. A diferença no JIT não acrescenta outra chamada indireta. [Desmontagem e identidades dos drivers](evidencias/112-restauracao-x18.txt) · [Builds e códigos de saída](evidencias/112-validacoes.tsv)

A regressão no convencional é estrutural. O custo temporal não foi medido neste candidato. O corpo Rust da escrita de x18 e o código de sinais são iguais aos do controle. A extração de 9b permanece na branch de investigação. A retomada preserva os resultados dessa investigação.

## Retomada e fronteira aceita

Separar toda a admissão reproduziu a reprovação nos dois perfis mesmo quando as constantes de x18 ficaram junto ao emissor. Em `69b9f43`, o catálogo canônico passou a morar na integração ARM64/Linux. A leitura por identidade, a seleção de sítios e a publicação continuam agrupadas no módulo original. O backend lê a tabela como dado embutido. O script APEX usa o mesmo arquivo e o mesmo SHA-256. Esta exceção mantém a composição de Rust que passou no gate de sinais e evita uma dependência Rust do backend para Linux.

Em `b93de61`, as pontes Linux passaram a `linux_entry.S`. O quadro compartilhado tem uma definição de montagem. O acoplamento TLS e a resolução estática dos destinos durante a preparação preservam as chamadas existentes. O verificador usa os arquivos de montagem da revisão, com as mesmas instruções, destinos, digests e checagens de delimitação. Os drivers convencional e experimental conservaram os vinte símbolos, os cinco quadros e o caminho de x18. A M00, os diferenciais, Bionic, TLS, SVC, AET-042, a matriz de publicação e APEX 0004 passaram. [Execuções](evidencias/112-validacoes.tsv)

### Reuso da célula após o callback

No candidato convencional, `initialize_with` acrescenta um quadro auxiliar de 32 bytes, checagens condicionais e uma chamada indireta ao acessor. No JIT do mesmo candidato, a célula volta do thunk na leitura anterior ao callback e seu endereço fica em `[sp, #0x10]`. O retorno reutiliza esse endereço. A inspeção não mede a latência e a hipótese de reduzir uma resolução TLV deve ser avaliada na trilha existente de x18. Ela exige comprovar a validade do endereço ao longo do callback e sob reentrância e sinais aninhados, além de mostrar ganho em comparação alternada. A refatoração aceita preserva a segunda resolução. [Trilha de x18](091-x18-e-shadow-call-stack.md) · [Desmontagem](evidencias/112-restauracao-x18.txt)

GETPID, m111contextfix: 96 amostras aquecidas, p50 18.09 ns e p95 25.42 ns por chamada.

GETPID, m112assembly: 96 amostras aquecidas, p50 17.40 ns e p95 25.97 ns por chamada.

TLS AET-090: medianas de 14.1 ns na janela e 1.93792 ns no cenário dependente. A janela TLS e a entrega de sinal são medições distintas.
