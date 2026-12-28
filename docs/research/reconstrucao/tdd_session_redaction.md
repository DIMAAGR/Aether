# AET-165 · R165-REDACT, proteção de texto por linha

[Investigação](revisao_admin_sessions.md) em 6cf2f2a7. A consulta começa em `interfaces/admin/src/sessions.rs::line` 743. No caminho simples o mesmo texto limpo passa duas vezes pelo mascarador. Em threadtime passa uma. Cada chamada cria uma cópia em caixa baixa, procura as chaves em ordem fixa e retorna após a primeira ocorrência. A segunda passagem pode encontrar o mesmo campo mascarado. O resultado alimenta `records.rs::session`, a apresentação, `Record::line` para exportação, e leituras auxiliares de ART e diagnóstico de falhas. A regra deve continuar no ponto de interpretação em vez de depender da tela que exibe o dado.

## Oráculo antes de editar

O [piloto](../../../tests/reconstrucao/session_redaction.py) compila os corpos reais de line, clean e Record::line com `selecao.pilot`, metadados de exportação inertes e entradas inteiramente artificiais. Os marcadores são fictícios. Confere texto exato e ausência das sentinelas na exportação. Os contadores de entrada e de alocações novas delimitam somente o corpo do mascarador, sem contar limpeza, classificação de severidade, fonte ou cópia final. O alocador reutilizado em allocations.py não mede realocações. Nenhuma leitura de arquivo de execução, dado pessoal, argumento de processo ou credencial faz parte da fixture.

- R165-REDACT1 verifica chaves repetidas em ordens diferentes, caixa ASCII, Unicode, valor citado, valor sem fechamento e repetição da operação.
- R165-REDACT2 verifica corpo e tag de threadtime, autorização simples ou com esquema e preservação de horário, PID, TID, nível e texto posterior.
- R165-REDACT3 mantém a semântica do exemplo de campo único e inclui linhas neutras. Meta de uma entrada no mascarador por corpo, zero alocação nova para texto neutro e no máximo uma alocação nova para corpo a mascarar.

## Evidência focal

Em 28/12/2026, macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 edição 2024. Na raiz, atribuir `metodo=test_multiple`, `metodo=test_threadtime` ou `metodo=test_work` e executar cada nome separadamente.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.session_redaction.Redaction.$metodo"
```

Prefixo dos IDs locais `run-20261228-`. Cada Red chegou a uma asserção do piloto, saída 1 no unittest. Os dois primeiros divergiram na comparação do texto. O terceiro falhou na meta de trabalho após verificar a semântica das entradas simples. Green e Refactor executaram um caso por comando com código 0. Não enviar o conteúdo das fixtures ou diferenças de texto ao índice como material de execução.

| Caso | Red | Green | Refactor |
| --- | --- | --- | --- |
| R165-REDACT1 | 192810.UJILQqDF | 192845.T92yxTyL | 192919.wdCMp2Xh |
| R165-REDACT2 | 192810.q8lBlF5b | 192847.itWLl8DJ | 192922.GOF0FNlB |
| R165-REDACT3 | 192811.Jl2eIdRt | 192848.1imKykmx | 192923.vOVXtZq1 |

| Corpo da linha | Chamadas antes | Alocações novas antes | Chamadas depois | Alocações novas depois |
| --- | --- | --- | --- | --- |
| Simples sem marcador | 2 | 4 | 1 | 0 |
| Threadtime com tag comum sem marcador | 1 | 2 | 1 | 0 |
| Simples com um único campo | 2 | 4 | 1 | 1 |

Uma tag que contenha sinal de igualdade recebe verificação própria. Os números representam apenas as três entradas do controle e o interior da função. Não medem o custo de uma consulta ao filesystem ou a latência de uma sessão.

## Decisões e limites

Em [sessions.rs](../../../interfaces/admin/src/sessions.rs), `line` 743 conserva a limpeza, o reconhecimento de threadtime, a classificação de nível sobre o mesmo texto e os metadados. O corpo passa uma vez a `redact` 840. Este recebe a String já limpa e devolve a própria alocação quando não encontra os campos previstos. Os delimitadores ASCII permitem consultar os bytes anteriores sem criar versão minúscula do texto inteiro. O resultado é materializado na primeira substituição. Ocorrências sucessivas preservam o texto entre campos. O cursor ignora delimitadores consumidos por um valor anterior.

`value_len` 812 delimita o valor simples por espaço ou respeita aspas simples ou duplas e escapes. Sem fechamento, protege até o fim. `authorization_len` 826 cobre o esquema e o valor para Basic e Bearer. Diante de esquema desconhecido ou ambíguo, protege o restante da linha. Isso pode ocultar texto adicional. A tag Authorization recebe o mesmo tratamento quando o delimitador de threadtime já separou o nome do cabeçalho. Os demais marcadores continuam os três nomes originais seguidos de igualdade, sem distinguir caixa ASCII. No Refactor, a verificação de sobreposição incluiu o limite exato do valor, e a leitura de bytes, o corte de aspas e a separação da tag ficaram documentados.

Esta heurística local não cobre dados pessoais arbitrários, formatos proprietários, campos multilinha ou todo esquema de autenticação. As provas exercitam campos conhecidos e a construção do texto de exportação com metadados inertes, sem integração gráfica, Cargo ou suíte anterior. SHA-256 do bloco de testes legado antes e depois `a86cff64decc2d2f57c18b15c57fc3e58a5a3e88e93d8fb6fa56a6e28063edbe`. Em caso de regressão, restringir a exposição dos campos atingidos enquanto se corrige a leitura. Retornar ao primeiro mascaramento isolado reintroduziria a exposição de campos posteriores.

## Segundo ciclo · separador de threadtime

A revisão levantou dois casos em que o separador de tag do threadtime muda a fronteira do campo antes da proteção. Os dois Reds adicionais confirmaram divergência textual. Um cabeçalho de autorização pode ser precedido por outro texto na tag. Um valor entre aspas pode conter o próprio separador, deixando o final na mensagem sem a chave original. Mesmo comando e ambiente acima.

| Caso e método | Red | Green | Refactor |
| --- | --- | --- | --- |
| R165-REDACT4 test_header_boundary | 193025.VPDz0xnf | 193046.7XB46YQ8 | 193107.QjWCK58p |
| R165-REDACT5 test_split_quote | 193027.A9D663uE | 193048.qYxydkWs | 193110.2D7XdYyc |

Os métodos anteriores foram repetidos separadamente em 193110.C8EcudRi, 193111.U1lKwtRM e 193112.56cX8TDj, respectivamente. Todos passaram com os mesmos contadores de trabalho. Os casos novos incluem Proxy-Authorization, prefixo arbitrário, ausência de espaço após dois-pontos, autorização em tag e ambas as formas de aspas. O controle de valor fechado antes do delimitador mantém o corpo visível.

Posições finais após o segundo ciclo em sessions.rs. `line` 745 reconhece por sufixo a autorização dividida na tag e examina também tags com dois-pontos. `value_len` 825 e `authorization_len` 839 distinguem fim conhecido de limite incerto. `ends_with_key` 853 concentra a comparação de bytes sem caixa. `redact` 860 informa ao chamador se o valor pode continuar além do fragmento. Na dúvida, line oculta o corpo inteiro que se segue à tag. O formato da linha e a regra de severidade foram mantidos. A proteção foi medida nos campos e limites acima, sem reivindicar cobertura universal de texto estruturado.

Check Studio com Admin atualizado em 193136.qS15YjPb. O leitor passou em R165-ADM6 193140.DgEs7GxU, ADM7 193143.yOVId29n e ADM8 193143.726DAEVh. Um caso exato por comando via focused.py, prefixo run-20261228-. Removidos 429,8 MiB do alvo temporário de check em 193152.rKxiM2mY. Inventário do legado em 193206.paiB2EmW sem execução. Sem validação visual nesta etapa.
