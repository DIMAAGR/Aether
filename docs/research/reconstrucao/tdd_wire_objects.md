# AET-249 · Posições de objetos nas mensagens privadas

Plano sobre `8c853e88`. A divisão aprovada refina a [revisão do Parcel](revisao_binder_wire.md). WIRE4 mede visitas e WIRE5 cobre retenção e vetores intermediários. O antigo candidato de cursor ganha WIRE6 e fica fora da implementação desta unidade.

## Consumidores e limites

Busca de símbolos na árvore inteira, incluindo testes, ferramentas, interfaces e documentação. O único consumidor de `Reader::{local_binders_in,handles_in}` é `binder/bundle.rs:275–289`, em `PrivateExtras::read`. Os métodos percorrem as mesmas posições e constroem duas coleções de tuplas da mesma fatia antes de separar tipos. `PrivateExtras::objects_in` (467) é outro método, que parte de uma subfatia do corpo já preservado para responder a `activity/authority/accounts/adding.rs:49`. Preservá-lo. As ocorrências externas aos fontes incluem inventários e históricos. Os pilotos binder_domain, binder_observation, health_cost e wire_text incluem o módulo ou sua parte de produção. power_source extrai apenas constantes e o escritor. Nenhum deles chama os filtros antigos. Não adicionar dependência de bundle a wire.

- `bundle::envelope` (99–116) trata qualquer comprimento negativo como ausência, zero como vazio e exige alinhamento, MAGIC e contagem plausível para corpo não vazio. MAX_PARCEL limita o corpo antes da classificação. A cópia precisa sobreviver à chamada. Não resolver classes da aplicação.
- `intent.rs:88,114,298,468` recebe e reemite os extras. Há leituras em facades/accounts e na autoridade de handoff, jobs, accounts, broadcasts, media, package_changes, accounts/consent e package_installer. Persistem saídas por activity/transaction, services e neighbors/screens. Um leitor sem tabela não concede autoridade a padrões de bytes.
- `activity/authority/handoff.rs:905–929` retém uma referência por ocorrência de handle e reverte as anteriores se hold falhar. Avalia nós de remetentes ou contas. `PrivateExtras::{handles,nodes,strange,keep}` (292–318) preserva multiplicidade e mantém a decisão com o dono. `Kept::drop` devolve todos os handles ao último descarte. A classificação não adquire referências.
- `filled`, `inner`, `objects_in` e `with` dependem das posições relativas. `write_with_objects` (597–619) combina null, nós permitidos naquele envio e posições retidas. Somente aí ordena e remove duplicações para anexar ao destino.

Proposta de um iterador privado à família Binder em Reader. Calcular a origem pelo cursor atual menos a extensão alinhada. Excluir por aritmética verificada posições anteriores, incompletas ou fora do corpo. Classificar somente 24 bytes completos, em LE. Aceitar TYPE_BINDER com igualdade entre ponteiro e cookie. Zero/zero é Null, preservado na lista como zero para escrita sem autorização de nó e excluído da retenção. Aceitar TYPE_HANDLE se os 64 bits couberem em u32, sem impor nova checagem de cookie. Ignorar demais tipos, inclusive FD. Manter a avaliação de strange no dono. Preencher na mesma passagem os dois conjuntos finais em ordem por categoria. Não presumir posições ordenadas. Reversão conjunta da produção e consumo sem alterar as caixas persistidas.

## Pilotos planejados

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.wire_objects.WireObjects.MÉTODO
```

Um seletor por vez. Binários temporários com wire, bundle e kept reais, limite de parcel.rs e medidor de WIRE1. O marcador de visita envolve o iterador da tabela. Os corpos são opacos de propósito e não atestam a desserialização Java.

1. **R249-WIRE4 · test_scan.** Treze posições incluindo anteriores e posteriores, sobreposição parcial no fim, extremo u64, ordem não monotônica e repetição. Nó fora da tabela, cookie divergente, null, handle com cookie não zero, máximo de u32 e valor fora da faixa, FD e tipo estranho. Conferir sentinela, strange, leitor sem posições, envelopes negativos, vazios, truncados, inválidos, limite exato e excesso. Meta de 26 para 13 visitas.
2. **R249-WIRE5 · test_keep.** Dois handles de mesmo valor em locais distintos, nós autorizados em momentos diferentes e null. Conferir corpo e posições em nova base antes e depois de keep, deduplicação, cópia, liberação de duas ocorrências somente no último descarte. Para 64 objetos FD não repassáveis medir só a leitura. Meta de uma alocação para a cópia do corpo e zero realocações. Não prova aquisição nativa nem falha de hold em outra camada.

## Estudo de WIRE6 · sem edição do cursor

`activity/authority.rs:2134–2155,2561` exige cliente de sessão no despacho e usa owns/known na resposta de capacidade. `cursor.rs:117–171` reconhece o nó comum e a faixa de 64 nós, códigos 1 a 7 e consultas especiais. PING e INTERFACE precedem qualquer token. Os demais passam pela construção de uma String por descriptor seguida de igualdade literal com android.content.IBulkCursor. A troca por interface manteria a mesma recusa externa EX_SECURITY para erro de conteúdo ou formato. A mensagem de recusa, o registro e o despacho devem permanecer no mesmo ponto. A igualdade já é exigida hoje.

Provar com dois cursores simultâneos. Medir a visita de descriptor e a alocação na validação separada da escrita da resposta. Comparar bytes de GET_EXTRAS, PING, INTERFACE, recusa dos códigos 3, 4 e 6 e GET_WINDOW em linha válida, negativa, ausente e fora do intervalo. CLOSE e DEACTIVATE com token errado, truncado ou substituto solitário devem preservar os dois nós. Com token válido devem retirar apenas o escolhido, inclusive com argumento residual já tolerado. Retestar leitura após retirada. A prova legada em `activity/authority/media/tests.rs:328–374` percorre 900 linhas e fecha o cursor com sucesso, mas não exercita a recusa prévia com estado vivo. Não foi executada.

`Cursors::describe` (92–113) chama room na busca de linha grande, no total e em push_window. A busca de linha excessiva continua obrigatória após exceder o tamanho da janela. Uma soma saturada e a verificação individual poderiam compartilhar uma passagem em recorte distinto com prova de recusa tardia sem alteração de reply ou open. Não misturar esse custo com a validação do token.

## Resultados de 28/12/2026

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25), mesmo piloto Rust edition 2024. Prefixo de evidência `run-20261228-`. Todas as etapas em série, uma seleção por processo. Os dois Reds falharam somente na contagem após verificar os comportamentos esperados.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R249-WIRE4 | 222405.lXXAQws8 | 222426.71ewynxt | 222441.rR6eF6CU |
| R249-WIRE5 | 222408.fw9VhWBd | 222429.oMkX8JkB | 222445.uBcprp7g |

Em WIRE4, 13 posições passaram de 26 a 13 visitas. Em WIRE5, 64 FDs ignorados passaram de 3 alocações e 8 realocações para 1 alocação e nenhuma realocação. O custo remanescente é a cópia do corpo. Os vetores separados continuam necessários quando há referências aceitas. As contagens descrevem essas entradas no processo de prova, sem extrapolação de tempo.

`Reader::objects_in` (82) passou a iterador tipado e absorveu local_binders_in e handles_in. No Refactor a leitura do cookie ficou exclusiva de TYPE_BINDER. `PrivateExtras::read` (275) separa as ocorrências nos vetores finais. Null volta à posição com valor zero sem invocar os predicados de autorização em strange, keep ou write_with_objects, verificados por sentinelas no piloto. Sem alterações no ciclo Kept.

SHA-256 antes e depois desde o primeiro bloco cfg(test) até o fim de cada fonte.

- wire.rs `a3b43ec03c82bb3c8a41dedc81cd3d267d3059949326c0a00f18bc6d0781c608`
- bundle.rs `fc5d68f43603ae9dcf7839df830477367e1160e8f2e238decd24ba2b5faa5d46`

Não houve execução de legado, Cargo ou validação integrada nesta unidade. Os controles indiretos ficam com a integração.
