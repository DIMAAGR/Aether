# AET-249 · Sessão de Activity

Plano antes da edição das fontes, base `1ad2897c`. [Revisão](revisao_activity_session.md). Cada foco em processo único com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.activity_session.ActivitySession.test_publication`, substituindo o último seletor. rustc standalone edição 2024 em temporário privado.

| ID | Seletor | Resultado exigido |
| --- | --- | --- |
| R249-ASE1 | test_publication | Oito providers com três alocações (offsets, handles e Writer), sem expansão, mantendo recusa por contexto, ID, tabela, flags, bytes e truncamento. |
| R249-ASE2 | test_drain | Tentar uma vez cada referência publicada e a thread, conservar erro inicial e precedência sobre callbacks. Rever independência antes de corrigir. |
| R249-ASE3 | test_web | Pacote Web com uma alocação inicial da pergunta, validação PM também no retorno só de nome, bytes e erros atuais para ausente e inválido. |
| R249-ASE4 | test_buffers | Um buffer de 256 KiB por lote iniciado, zero antes de abrir, nomes duplicados, arquivo curto entre dois longos, sem resíduo em falha. |
| R249-ASE5 | test_locales | Sem expansão para o conjunto de tags, gramática, duplicatas, RTL e atomicidade mantidos. |
| R249-ASE6 | test_retention | Diagnóstico separado de watch parcial, falta de forget Web e bifurcação por raiz simulada. Sem correção do protocolo. |

Não executar bateria, boot, emulador nem testes anteriores. Preservar posse, autorização e versão das estruturas. Reverter o método se mudar qualquer controle negativo.
## Resultados

macOS 27.0, rustc 1.100.1 (20ddd0171), Python 3.11.6. Chaves com prefixo `run-20261229-` no armazenamento de evidence-run. Cada Red saiu 1 por asserção do comportamento, cada Green e repetição saiu 0.

| ID | Red | Green | Após refatoração | Resultado observado |
| --- | --- | --- | --- | --- |
| ASE1 | 014005.jECgsl4E | 014133.rJdVuavK | 014204.NBTcYcqn | Oito declarações sintéticas, alocações iniciais de 11 para 3 e expansões de 6 para 0. |
| ASE2 | 014016.1qNkUJVP | 014135.lOJjzK1O | 014206.MkiHbew8 | Falha de 21 interrompia 22, 23 e thread 10. Agora as quatro tentativas ocorrem em ordem e o primeiro erro continua visível. PID e sequência distintos rejeitados no comprovante. |
| ASE3 | 014030.HOq0kWpE | 014135.8Gt8y9ST | 014207.BFbQDgjJ | De duas para uma alocação inicial em cada uma das três consultas. Três expansões internas da pergunta permanecem. |
| ASE4 | 014008.fHPq73rZ | 014136.DAiIE7CU | 014207.PrBuhuvG | Três buffers grandes passaram a um. Zero se a primeira abertura falha. A métrica considera apenas novas alocações de 256 KiB. |
| ASE5 | 014009.PvKb39cc | 014136.8Fg3k8bT | 014208.Wk9j6TjC | Expansões para sobreposição e aplicação de 3 e 2 para zero, com os mesmos idiomas e bits de direção. |
| ASE6 | diagnóstico | 014017.R3rlJ1pb | 014208.GyavXTaa | Watch 21 anterior à falha em 22 é retirado na drenagem. Watch Web 33 injetado não recebe forget explícito. A coincidência artificial de raiz e lease desvia da remoção pelo handle. |

Erros de extração de CHANGED em `014008.JNPuFAPr` e `014009.SUVMaGKf` e de constantes Web em `014008.1SUf9FqZ` não contam como Red. Em `014017.NSaCDl4V` o dublê PM decodificou o nome com alocação própria. A comparação integral da pergunta com os bytes pré-construídos preservou a validação e isolou o custo em ASE3.

Na refatoração, web_package passou a copiar diretamente da fatia validada para o Writer opcional. Assim o consumidor do nome não duplica os bytes e nenhum ramo recorta status por conta própria. Folder::add_buffered compõe o caminho sem copiar o primeiro nome e somente escreve a área recém-lida. A reserva inicial de apply_locales passou para depois da validação do primeiro idioma e fica limitada a 128 bytes antes do crescimento normal. Esse limite não restringe idiomas nem o comprimento final. ASE2 depende da exclusividade de cookie e tenta liberar as inscrições sem repetir uma tentativa falha, conforme [análise de posse](revisao_activity_session.md).

`git diff --check` sem diagnóstico no recorte. Não houve alteração dos casos anteriores, da política de idiomas ou do catálogo de permissões. Nenhuma opção configurável nova. Não houve execução diferencial ou integração com o broker. As contagens representam as operações sintéticas, sem estimativa de latência. ASE6 usa lista de handles, páginas e raiz artificiais e não comprova retenção de recurso pelo kernel.
