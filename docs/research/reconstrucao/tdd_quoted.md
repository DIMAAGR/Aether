# AET-252 · T10 · escape JSON da biblioteca e da CLI

Em `f97f329e`, [apps.rs](../../../src/interfaces/cli/apps.rs) e [json.rs](../../../src/shared/codecs/json.rs) tinham dois corpos de `quoted` equivalentes. Cada invocação percorre uma string. Em duas linhas da CLI o mesmo argumento era enviado duas vezes. Cada controle ASCII também criava uma String temporária com `format!`. O [plano](plano_host.md) e o [grupo T10](duplicacoes.md) pedem uma única regra entre binário e biblioteca.

A [fachada](../../../src/lib.rs) reexporta somente `quoted_json` para o binário sob keystore. O módulo shared e o parser continuam internos. `apps::quoted` é um alias visível ao módulo da CLI, sem outra inclusão do codec e sem wrapper. O codec grava as sequências de controle diretamente na saída. Mantém aspas externas, aspas e barra invertida escapadas, controle em quatro dígitos hexadecimais minúsculos, barra normal e demais escalares UTF-8 preservados. Os bytes por campo continuam definidos pelo mesmo contrato. O nome é formatado uma vez e referenciado em dois campos nas linhas de pacote pendente e container avulso.

## Chamadores inspecionados

Linhas da árvore após a alteração. O inventário de arestas não basta para contar argumentos dentro de macros e callbacks passados como função. A conferência no fonte incluiu ambos. Cada chamada ainda aloca a String de saída. Crescimento por expansão de escapes pode exigir realocação.

| Origem em src | Trabalho por emissão e distinções preservadas |
|---|---|
| `interfaces/cli/apps.rs` · json 31–46 | Seis campos distintos para admitido. Stem e pacote têm significado próprio. Para pendente, três chamadas em vez de quatro. Pacote serve aos dois campos, digest e launcher permanecem independentes. |
| Mesmo arquivo · run 138–141 | Só o ramo JSON de container fora das outras listas usa o nome duas vezes. Agora há uma chamada para o nome e outra para o estado. Texto humano permanece separado. |
| Mesmo arquivo · installation 173–193 | Pacote, estado, caminho, cada signatário e textos opcionais presentes. A conversão de caminho ocorre antes do escape. A construção antecipada de null por map_or permanece um custo possível fora deste recorte. |
| `interfaces/cli/mod.rs` · accounts_command 851–887 | Três valores por conta, quatro por concessão de token. As listas têm fontes distintas. Nenhuma decisão sobre credenciais ou seleção de contas foi movida para o codec. |
| `interfaces/cli/bench.rs` · single_json 44–47 e `environments.rs` · list_json 25 | Regime, alvo e pressão por amostra. Nome por ambiente. Sem mudança na janela do cronômetro, nas unidades e nos campos numéricos. |
| `interfaces/cli/installer.rs` · preview 28–60 e lose 209–210 | Ramo opcional e dados da versão, dez expressões do registro principal e uma por permissão. Versão e código de fontes diferentes permanecem separados. A perda informa nome e pacote. |
| `interfaces/cli/permissions.rs` · optional 13 e json 19–47 | Escape do opcional presente, pacote, erro somente na falha e nome de cada solicitação. O codec não escolhe se uma mensagem pode ser exibida. |
| `subsystems/android/package/gapps/render.rs` · properties 56–60, component 67–68 e to_json 93–113 | Quatro campos de propriedades, dois de componente, seis por item, alternativa composta, lugar, digest global e nomes externos. O caminho composto exige a junção antes de escapar. Já usava o codec compartilhado. |
| `subsystems/environment/manifest.rs` · installed 216–264 | Elementos de listas, versão e opcionais, par nome e digest por split, pacote, base, digest e instância. Já usava o codec. O formato persistido depende da estabilidade byte a byte. |

O identificador local `quoted` de `platforms/macos/confinement.rs` pertence à sintaxe de sandbox. Não é consumidor JSON. Não houve extensão de API de Settings ou ativação, mudança de filtro ou de contrato do convidado. CLI e leitores administrativos continuam consumindo as mesmas representações. A reversão do grupo deve restaurar juntos o corpo da CLI, a visibilidade do codec, a fachada e os dois pontos de reuso.

## TDD focal

[Fixture](../../../tests/reconstrucao/custo_json.py) em macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1, Rust 2024 em processo temporário privado por caso. Evidências sob `run-20261228-`. Cada Red retornou 1 e cada Green e Refactor retornou 0 com um teste.

| ID e método | Red | Green | Refactor |
|---|---|---|---|
| P252-01 test_shared_escape | 172638.PNglVIfz | 172656.WoJjMydf | 172717.VpQKs2FI |
| P252-02 test_control_cost | 172639.E9XjxmQB | 172658.KLXEt5gc | 172718.VZOiSHj5 |
| P252-03 test_package_once | 172640.aNWPO0sh | 172658.70mZqTzF | 172719.Bkbk5Lx6 |

- P252-01 comparou os corpos originais com bytes independentes antes de falhar pela ausência de fachada. Usa json de Python com Unicode literal e a representação explícita dos 32 controles, inclusive os que admitem forma curta. Inclui vazio, barra, aspas, barra invertida, sequência literal, DEL, caracteres combinantes, suplementares e separadores Unicode. O piloto compila declarações extraídas e os aliases em uma crate com nome externo simulado. A integração de features no binário depende de compilação posterior.
- P252-02 conta chamadas novas ao alocador Rust, excluindo realloc. A entrada de seis bytes sem controle resultou em oito bytes e uma alocação em todas as passagens. A entrada de 32 controles resultou em 194 bytes e passou de 33 alocações novas para uma. Sem inferência de tempo ou pico de memória.
- P252-03 executa json e run com registros sintéticos e substitui o escape por uma função observadora para pacotes ASCII. As contagens por nome pendente e avulso caíram de (2, 2) para (1, 1). A repetição conferiu também os dois registros completos com campos na ordem original.
- A [fixture de alocação](../../../tests/reconstrucao/allocations.py) foi extraída de P244-JSON. Após a extração, `tests.reconstrucao.custo_perfil.Cost.test_detail_numbers_in_place` passou isolado em 172559.0mH4pI0k, uma alocação nova e 17.025 bytes. O piloto de hex inclui realocações na contagem e mantém sua própria regra.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.custo_json.Cost.$metodo"
```

Sem Cargo de produto, bateria ou medição da abertura. A prova se restringe a T10. Outros contratos de AET-252 e a recontagem global seguem pendentes.
