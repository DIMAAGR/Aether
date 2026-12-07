# AET-112 — Separar estaticamente a integração ARM64/Linux

**Estado** — Autorizada na sequência AET-109 a AET-114, após aceite de AET-108 em `de3b2a4`.

**Dependências** — [AET-104](104-contratos-origem-worker.md), [AET-105](105-pilares-fisicos.md), [AET-110](110-responsabilidades-linux.md), [AET-111](111-contexto-sinais-vm.md)

## Entrega do lote 9

Após 1, 2b e a fixação dos destinos em 7/8. 9a. Separar janela medida, célula TLV e emissor concreto de `thread_pointer`. 9b. Mover as regras por identidade para `linux/arch/aarch64_darwin/images` junto da única tabela ART e de seu consumidor. 9c. Aprovar separadamente extração de `gates`/`linux_entry.S` e passagem de alvos no preparo.

## Critérios de conclusão e validação

A–F. Conferir hashes/intervalos e saída gerada por sítio, ligação única, cinco `bl`, frames, retorno da thread, bytes antes/depois normalizados por relocação, alcance e alinhamento. Medir TLV, ABI, SVC e bootstrap com mesmo perfil. Se 9c introduzir salto, consulta ou custo adicional, reverter 9c e conservar o contrato de 1.

Executar e registrar os conjuntos aplicáveis do [plano A–F](../docs/research/architecture-migration.md#validações-reproduzíveis) e a [baseline M00](../docs/engineering/baseline-m00.md). O [mapa de responsabilidades](../docs/research/architecture-proposal.md#árvore-proposta-e-destinos) fixa as fronteiras.

## Unidade de rollback

Reverter janela, inventário e ponte separadamente, junto com o consumidor de caminhos em cada movimento.
