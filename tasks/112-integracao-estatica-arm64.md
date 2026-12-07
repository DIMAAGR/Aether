# AET-112 — Separar estaticamente a integração ARM64/Linux

**Estado** — Bloqueada em 9b. A extração do inventário reintroduziu uma chamada indireta na restauração de x18 no release convencional.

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

A regressão no convencional é estrutural. O custo temporal não foi medido neste candidato. O corpo Rust da escrita de x18 e o código de sinais são iguais aos do controle. A extração de 9b permanece na branch de investigação. O avanço de 9c, AET-113 e AET-114 depende de uma variante que passe o gate nos dois perfis.
