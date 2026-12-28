# Arquitetura observada e custo de mudança

Fase 1 sobre 9d4aa120. [Mapa de importações](referencias.tsv), [superfície](indices/superficie.tsv), [arestas](indices/arestas.tsv) e [indicadores para revisão](indices/pressao.tsv). A leitura de código e os limites abaixo precedem qualquer decisão de migração.

## A concentração do Core

De 524 arquivos Rust de src, 69 estão no Core. São 28.120 linhas, incluindo testes. Apenas 289 ficam fora de app. Dos 59 arquivos Rust de app, as 27.831 linhas incluem módulos de teste. Constants soma cinco linhas, contracts 231, domain 30, foundation 16 e a fachada do Core sete. Não há grupo físico services. O tamanho de units ou supervision não constitui defeito. [Governo](governo.md) e [seleção](core.md) mostram que aquisição, decisão, controle de processo e diagnóstico têm razões de mudança diferentes na composição. A separação deve começar por dependências e identidade dos dados que passam de uma fase para outra.

```mermaid
flowchart TD
    I[CLI e modos internos] --> C[core/app]
    I --> A[Android]
    I --> M[macOS]
    C --> A
    C --> L[Linux]
    C --> E[execution]
    C --> Z[Zephyr]
    C --> V[environment]
    C --> M
    C --> F[Conceitos e contratos do Core]
    V --> A
    A -->|12 referências| L
    L -->|66 referências| A
    A --> Z
    A --> E
    L --> E
    Z --> F
    L --> M
    A --> M
    E --> M
    M --> U[shared]
```

Recorte por responsabilidade. Cada linha de arestas registra população, origem, destino, quantidade e posições arquivo:linha do [inventário](base.tsv) numerado desde 1 sem cabeçalho. Das referências qualificadas escritas, 1.202 atravessam grupos em 36 direções candidatas fora dos testes reconhecidos. Outras 300 pertencem a provas reconhecidas pelos caminhos de teste ou por atributos test e cfg(test), inclusive conjunção positiva simples. O recorte resolve reexports conhecidos de lib.rs:14–51, inclusive follow_parent, sem confundir a visibilidade pub(in crate::core) de diagnosis.rs:18 com importação. Não representa todas as features nem a resolução de nomes do compilador. Desconsidera a fachada lib, super relativo, macros, chamadas dinâmicas, símbolos de Assembly e cruzamentos de linguagem. O código do produto não depende de private_display pelo caminho inverso sugerido pela busca bruta. Os onze usos de subsystems estão em provas. O mesmo ocorre com testing.rs em shared.

## Componente fortemente conexo

O fechamento transitivo dessas 36 direções encontrou somente Android e Linux alcançando a si mesmos. É um ciclo de dependências entre grupos lógicos no mesmo crate, sem implicar recursão na pilha. As 66 referências Linux → Android incluem 19 em linux/binder.rs que consomem o protocolo Binder e seis em network_config.rs. A direção de volta é pequena e discriminável.

| Android → Linux | Contrato efetivo e consumidor | Limite |
|---|---|---|
| binder/mod.rs:63,103,119,175,311 e lmkd/mod.rs:574 | PAGE_SIZE definido em linux/memory/mod.rs:32, reexportado em linux/mod.rs:45. Capacidade, aritmética, limpeza e unidade do convidado. | Não substituir pela página real do hospedeiro ou por unidade de armazenamento. |
| netd/apps.rs:242,330 | errno::of em linux/errno.rs:11 e socket_address em linux/sockets/inet.rs:67 convertem retorno do host e endereço para o solicitante. | Porta big-endian, família e escopo little-endian, 16 ou 28 bytes. Erro positivo e sinal no retorno da syscall são etapas distintas. |
| netd/control.rs:306 e netd/mod.rs:126,153,185 | ip_available e admitted_family em linux/sockets/mod.rs:525–531,637–651. Somente AF_UNIX passa no predicado direto. IPv4 e IPv6 mediados para app têm outra decisão. | Declarar IP direto porque existe broker mudaria a semântica de estatística, limiar e rede. Conferir ambos os caminhos. |

A saída de menor abrangência é um contrato folha de ABI do convidado, com a política de família direta expressa separadamente do codec. Ele pode ser consumido por ambos os subsistemas e manter a fachada Linux. O Core não deve decidir o errno de netd nem a autorização do Android. Não introduzir uma interface virtual por syscall. Confirmar com compilação por features, inventário de símbolos e diferenciais antes de concluir a quebra do ciclo.

## Superfície, recursos e erros

Em superficie.tsv, caminho, linha, nome, espécie sintática, visibilidade escrita e frequência do identificador nos Rust da base. Dos 10.979 itens selecionados fora de provas reconhecidas, 577 usam pub. Módulo privado e reexportação mudam a acessibilidade. Os doze nomes solitários não são doze remoções. ALLOC é o alocador global, deref_mut implementa trait, STAGING_PREFIX e RULES são interpolados. Sete símbolos atendem ABI, diagnóstico ou Assembly, inclusive slot.S:11. supervise_session_properties_fixture em linux/mod.rs:273 é pub oculto no rustdoc e precisa de conferência de consumidores externos. A função de teste manifest_from_bytes em inspection.rs:357 saiu do segundo filtro por cfg(all(test, feature)). Nenhuma remoção por ausência de referência textual.

Em pressao.tsv as colunas são caminho, área, linhas, linhas de teste reconhecidas, pub, blocos unsafe, tipos dyn, módulos externos, grafias .clone(, .lock(, .unwrap(, .ok( e macros de impressão ou panic. Os últimos cinco são contagens lexicais sobre linhas restantes. Incluem comentários e perdem formas multilinha. Em 232.848 linhas de src Rust, 72.923 marcadas de teste, há 593 blocos unsafe, 68 tipos dyn, 38 módulos externos, 622 grafias de clone, 490 de lock, 132 de unwrap, 401 de ok e 902 de impressão ou panic sob esses critérios. Não são contagens dinâmicas nem violações confirmadas. Em particular, .ok() pode significar ausência esperada. Em [armazenamento](armazenamento.md) a distinção entre operação aceita e efeito confirmado importa. Em [encerramento](encerramento.md), recibo escrito e recursos livres são fatos distintos.

## Arquivos prioritários

Cinquenta arquivos Rust de src passam de mil linhas, incluindo testes. Contar volume total sem separar os 5.941 linhas de testes da autoridade de Activity, por exemplo, daria prioridade à alteração de um oráculo congelado. A comparação abaixo combina as métricas de [syn](functions.tsv) com leitura individual.

| Arquivo resumido | Linhas | Corpos | Maior corpo | Decisões + 1 máx. | Responsabilidades a separar ou proteger |
|---|---:|---:|---:|---:|---|
| linux/descriptors/private_directory.rs | 3654 | 81 | 146 | 35 | Resolução por descritor, metadados, mutações, sincronização, notificações. Conservar a ordem de validação e os pins. |
| surface_flinger/presentation.rs | 3481 | 125 | 662 | 216 | Aquisição, decisão de exibição, composição e recibos. Não transportar o estado da fila por clone. |
| android/package/manifest.rs | 2950 | 66 | 546 | 134 | Decodificação, gramática de componentes, atributos e recursos. Separar parsing de autorização. |
| android/activity/authority.rs | 2721 | 77 | 321 | 136 | Entrada Binder, escopo do chamador, máquina de Activity e efeitos externos. Não distribuir a autoridade por cópias. |
| visual/container.rs | 1937 | 81 | 171 | 40 | Recibo, raiz privada, publicação, atualização, remoção e launcher. A recuperação deve funcionar sem a UI. |
| visual/neighbors.rs | 1460 | 60 | 92 | 24 | Identidade de vizinhos, conexão, servidor de código e fim. O vizinho Android homônimo é um contrato diferente. |
| activity/visual.rs | 1313 | 58 | 82 | 27 | Descoberta, instalação e execução. Não repetir seleção válida entre consumidores da mesma tentativa. |
| activity/regime.rs | 753 | 19 | 320 | 70 | Admissão, decisão de regime e preparação. Uma única função longa concentra mais decisões que a maioria dos arquivos maiores. |

Registros locais 153949.lnyWj05M, 154023.IqKlTXlJ e 154055.2e2ySLuz em 28/12/2026. A primeira versão do filtro perdeu identificadores de tipo e produziu 113 nomes solitários. Incluir type_identifier e separar a conjunção de teste reduziu esse total a doze. A comparação não estabelece um número de APIs removíveis.
